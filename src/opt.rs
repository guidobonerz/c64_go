//! Optimizer over the generated assembly of one function.
//!
//! The code generator works from memory to memory, one byte at a time.
//! This pass works on its output: it shortens the branches, follows the
//! values in the registers and in the function's own variables, and removes
//! what is never read (a backward data-flow analysis over the registers,
//! the flags, the frame of the function and the runtime's registers).
//!
//! What it may assume: the bytes of a function's frame whose address is
//! never taken ("tracked") are only read and written by the function
//! itself, with their names; the runtime's registers (rt_a..., zp_ptr0/1)
//! do not survive a call; everything else is memory that a call or a store
//! through a pointer can change, and hardware registers are never touched.

use std::collections::{HashMap, HashSet};

/// How a callee takes its arguments and returns its results.
#[derive(Clone, Copy, Default)]
pub struct Abi {
    /// argument bytes in A, X, Y
    pub arg_regs: u32,
    /// result bytes in A, X, Y
    pub ret_regs: u32,
    /// a compiled function: N and Z describe A when it returns a value
    pub go: bool,
}

pub struct Ctx<'a> {
    pub label: &'a str,
    /// bytes of the frame without the temporaries, and of the temporaries
    pub f_size: u32,
    pub t_size: u32,
    /// (temporary, offset, size) of everything that was allocated in the frame
    pub objects: &'a [(bool, u32, u32)],
    /// result bytes in the frame that are read by the caller
    pub ret_off: u32,
    pub ret_size: u32,
    pub abi: Abi,
    pub calls: &'a HashMap<String, Abi>,
    pub zp: &'a dyn Fn(&str) -> bool,
    pub volatile: &'a dyn Fn(&str) -> bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum M {
    Imp,
    Acc,
    Imm,
    Abs,
    AbsX,
    AbsY,
    IndY,
    IndX,
    Ind,
}

#[derive(Clone, Debug)]
struct Ins {
    op: &'static str,
    m: M,
    arg: String,
}

#[derive(Clone, Debug)]
enum K {
    Label(String),
    Ins(Ins),
    /// data in the code (the text after a call of rt_print_inline) and its size
    Raw(String, i32),
}

#[derive(Clone, Debug)]
struct Item {
    k: K,
    comment: Option<String>,
}

const OPS: &[&str] = &[
    "lda", "ldx", "ldy", "sta", "stx", "sty", "adc", "sbc", "and", "ora", "eor", "cmp", "cpx", "cpy", "bit", "asl", "lsr", "rol",
    "ror", "inc", "dec", "inx", "dex", "iny", "dey", "tax", "tay", "txa", "tya", "tsx", "txs", "clc", "sec", "cld", "sei", "cli",
    "clv", "nop", "pha", "pla", "php", "plp", "beq", "bne", "bcc", "bcs", "bmi", "bpl", "bvc", "bvs", "jmp", "jsr", "rts",
];

fn canon_imm(s: &str) -> String {
    let t = &s[1..];
    let v = if let Some(h) = t.strip_prefix('$') { u32::from_str_radix(h, 16).ok() } else { t.parse::<u32>().ok() };
    match v {
        Some(v) if v < 256 => format!("#${:02x}", v),
        _ => s.to_string(),
    }
}

fn parse(code: &str) -> Option<Vec<Item>> {
    let mut items = vec![];
    let mut comment: Option<String> = None;
    for line in code.split('\n') {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        if l.starts_with(';') {
            comment = Some(l.to_string());
            continue;
        }
        if let Some(name) = l.strip_suffix(':') {
            items.push(Item { k: K::Label(name.to_string()), comment: comment.take() });
            continue;
        }
        if let Some(data) = l.strip_prefix(".byte ") {
            let n = data.split(',').count() as i32;
            items.push(Item { k: K::Raw(l.to_string(), n), comment: comment.take() });
            continue;
        }
        let (mn, rest) = match l.find(' ') {
            Some(i) => (&l[..i], l[i + 1..].trim()),
            None => (l, ""),
        };
        let op = OPS.iter().find(|o| **o == mn)?;
        let (m, arg) = if rest.is_empty() {
            (M::Imp, String::new())
        } else if rest == "a" {
            (M::Acc, String::new())
        } else if rest.starts_with('#') {
            (M::Imm, canon_imm(rest))
        } else if rest.starts_with('(') {
            if let Some(inner) = rest.strip_suffix("),y") {
                (M::IndY, inner[1..].to_string())
            } else if let Some(inner) = rest.strip_suffix(",x)") {
                (M::IndX, inner[1..].to_string())
            } else {
                (M::Ind, rest[1..rest.len() - 1].to_string())
            }
        } else if let Some(a) = rest.strip_suffix(",x") {
            (M::AbsX, a.to_string())
        } else if let Some(a) = rest.strip_suffix(",y") {
            (M::AbsY, a.to_string())
        } else {
            (M::Abs, rest.to_string())
        };
        items.push(Item { k: K::Ins(Ins { op, m, arg }), comment: comment.take() });
    }
    Some(items)
}

fn print(items: &[Item]) -> String {
    let mut s = String::new();
    for it in items {
        if let Some(c) = &it.comment {
            s.push_str(c);
            s.push('\n');
        }
        match &it.k {
            K::Label(l) => {
                s.push_str(l);
                s.push_str(":\n");
            }
            K::Raw(t, _) => {
                s.push_str("        ");
                s.push_str(t);
                s.push('\n');
            }
            K::Ins(i) => {
                s.push_str("        ");
                s.push_str(i.op);
                match i.m {
                    M::Imp => {}
                    M::Acc => s.push_str(" a"),
                    M::Imm | M::Abs => {
                        s.push(' ');
                        s.push_str(&i.arg);
                    }
                    M::AbsX => {
                        s.push(' ');
                        s.push_str(&i.arg);
                        s.push_str(",x");
                    }
                    M::AbsY => {
                        s.push(' ');
                        s.push_str(&i.arg);
                        s.push_str(",y");
                    }
                    M::IndY => {
                        s.push_str(" (");
                        s.push_str(&i.arg);
                        s.push_str("),y");
                    }
                    M::IndX => {
                        s.push_str(" (");
                        s.push_str(&i.arg);
                        s.push_str(",x)");
                    }
                    M::Ind => {
                        s.push_str(" (");
                        s.push_str(&i.arg);
                        s.push(')');
                    }
                }
                s.push('\n');
            }
        }
    }
    s
}

/// "sym+3" -> ("sym", 3)
fn split(arg: &str) -> (&str, i32) {
    if let Some(i) = arg.rfind(['+', '-']) {
        if i > 0 {
            if let Ok(n) = arg[i + 1..].parse::<i32>() {
                return (&arg[..i], if arg.as_bytes()[i] == b'+' { n } else { -n });
            }
        }
    }
    (arg, 0)
}

fn join(sym: &str, off: i32) -> String {
    crate::opnd::sym_expr(sym, off)
}

fn is_branch(op: &str) -> bool {
    matches!(op, "beq" | "bne" | "bcc" | "bcs" | "bmi" | "bpl" | "bvc" | "bvs")
}

fn invert(op: &str) -> &'static str {
    match op {
        "beq" => "bne",
        "bne" => "beq",
        "bcc" => "bcs",
        "bcs" => "bcc",
        "bmi" => "bpl",
        "bpl" => "bmi",
        "bvc" => "bvs",
        _ => "bvc",
    }
}

const RA: u8 = 1;
const RX: u8 = 2;
const RY: u8 = 4;
const NZ: u8 = 8;
const FC: u8 = 16;
const FV: u8 = 32;

/// The runtime's registers that are followed like variables.
const RT: &[(&str, u32)] = &[("rt_a", 4), ("rt_b", 4), ("rt_r", 4), ("rt_n", 2), ("rt_t", 4), ("rt_jvec", 2), ("zp_ptr0", 2), ("zp_ptr1", 2)];
const RT_BYTES: u32 = 24;

#[derive(Clone, PartialEq)]
struct Live {
    regs: u8,
    locs: Vec<u64>,
}

impl Live {
    fn new(n: u32) -> Live {
        Live { regs: 0, locs: vec![0; (n as usize + 63) / 64] }
    }
    fn has(&self, i: u32) -> bool {
        self.locs[i as usize / 64] >> (i % 64) & 1 != 0
    }
    fn set(&mut self, i: u32) {
        self.locs[i as usize / 64] |= 1 << (i % 64);
    }
    fn clear(&mut self, i: u32) {
        self.locs[i as usize / 64] &= !(1 << (i % 64));
    }
    fn union(&mut self, o: &Live) {
        self.regs |= o.regs;
        for (a, b) in self.locs.iter_mut().zip(&o.locs) {
            *a |= *b;
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
enum V {
    Imm(String),
    Mem(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Cls {
    /// a byte of the function's frame whose address is not taken
    Local,
    /// a register of the runtime
    Rt,
    /// other memory: a call or a store through a pointer may change it
    Global,
    /// hardware, or a frame byte that is reached through pointers
    Opaque,
}

struct Opt<'a> {
    c: &'a Ctx<'a>,
    items: Vec<Item>,
    f_sym: String,
    t_sym: String,
    wild: Vec<bool>,
    nloc: u32,
}

fn regs_mask(n: u32) -> u8 {
    match n {
        0 => 0,
        1 => RA,
        2 => RA | RX,
        _ => RA | RX | RY,
    }
}

impl<'a> Opt<'a> {
    /// Index of a tracked byte: frame, temporaries, then the runtime's registers.
    fn loc(&self, arg: &str) -> Option<u32> {
        let (sym, off) = split(arg);
        if off < 0 {
            return None;
        }
        let off = off as u32;
        let fl = self.c.f_size + self.c.t_size;
        if sym == self.f_sym {
            return (off < self.c.f_size && !self.wild[off as usize]).then_some(off);
        }
        if sym == self.t_sym {
            let i = self.c.f_size + off;
            return (off < self.c.t_size && !self.wild[i as usize]).then_some(i);
        }
        let mut base = fl;
        for (name, n) in RT {
            if sym == *name {
                return (off < *n).then_some(base + off);
            }
            base += n;
        }
        None
    }

    fn own(&self, sym: &str) -> bool {
        sym == self.f_sym || sym == self.t_sym
    }

    fn class(&self, arg: &str) -> Cls {
        let (sym, _) = split(arg);
        if let Some(i) = self.loc(arg) {
            return if i < self.c.f_size + self.c.t_size { Cls::Local } else { Cls::Rt };
        }
        if self.own(sym) || sym.starts_with('$') || sym.starts_with("rt_") || sym.starts_with("zp_ptr") || (self.c.volatile)(sym) {
            return Cls::Opaque;
        }
        Cls::Global
    }

    fn mark_wild(&mut self) {
        let n = (self.c.f_size + self.c.t_size) as usize;
        self.wild = vec![false; n];
        let mut refs: Vec<(bool, i32)> = vec![];
        let mut all = false;
        for it in &self.items {
            let K::Ins(i) = &it.k else { continue };
            let arg = match i.m {
                M::AbsX | M::AbsY | M::IndX | M::Ind => i.arg.clone(),
                M::Imm => {
                    let a = i.arg.trim_start_matches('#').trim_start_matches(['<', '>']);
                    a.trim_start_matches('(').trim_end_matches(')').to_string()
                }
                _ => continue,
            };
            let (sym, off) = split(&arg);
            if sym == self.f_sym {
                refs.push((false, off));
            } else if sym == self.t_sym {
                refs.push((true, off));
            } else if arg.contains(&self.f_sym) || arg.contains(&self.t_sym) {
                all = true;
            }
        }
        for (t, off) in refs {
            let mut found = false;
            if off >= 0 {
                for &(ot, o, s) in self.c.objects {
                    if ot == t && o as i32 <= off && off < (o + s) as i32 {
                        found = true;
                        let base = if t { self.c.f_size } else { 0 };
                        for k in o..o + s {
                            if ((base + k) as usize) < n {
                                self.wild[(base + k) as usize] = true;
                            }
                        }
                    }
                }
            }
            if !found {
                all = true;
            }
        }
        if all {
            self.wild = vec![true; n];
        }
    }

    // ---- structure: labels, jumps, branches ----

    fn labels(&self) -> HashMap<String, usize> {
        let mut m = HashMap::new();
        for (i, it) in self.items.iter().enumerate() {
            if let K::Label(l) = &it.k {
                m.insert(l.clone(), i);
            }
        }
        m
    }

    fn remove(&mut self, i: usize) {
        let it = self.items.remove(i);
        if let (Some(c), Some(next)) = (it.comment, self.items.get_mut(i)) {
            if next.comment.is_none() {
                next.comment = Some(c);
            }
        }
    }

    /// Upper bound of the size of an instruction.
    fn size(&self, i: &Ins) -> i32 {
        match i.m {
            M::Imp | M::Acc => 1,
            M::Imm | M::IndY | M::IndX => 2,
            M::Ind => 3,
            M::Abs | M::AbsX | M::AbsY => {
                if is_branch(i.op) {
                    return 2;
                }
                if i.op == "jmp" || i.op == "jsr" {
                    return 3;
                }
                let zp_mode = i.m != M::AbsY || i.op == "ldx" || i.op == "stx";
                let (sym, _) = split(&i.arg);
                let zp = sym.starts_with("rt_") || sym.starts_with("zp_ptr") || (self.c.zp)(sym) || (sym.starts_with('$') && sym.len() <= 3);
                if zp && zp_mode {
                    2
                } else {
                    3
                }
            }
        }
    }

    /// Whether a branch at item `from` reaches the label at item `to`.
    fn near(&self, from: usize, to: usize) -> bool {
        let (a, b) = if to > from { (from + 1, to) } else { (to, from + 1) };
        let mut n = 0;
        for it in &self.items[a..b] {
            match &it.k {
                K::Ins(i) => n += self.size(i),
                K::Raw(_, k) => n += k,
                K::Label(_) => {}
            }
        }
        n <= 122
    }

    /// The first instruction at or after item i.
    fn first_ins(&self, mut i: usize) -> Option<&Ins> {
        while i < self.items.len() {
            if let K::Ins(x) = &self.items[i].k {
                return Some(x);
            }
            i += 1;
        }
        None
    }

    /// Whether the label `l` is one of the labels directly after item i.
    fn label_follows(&self, i: usize, l: &str) -> bool {
        let mut j = i + 1;
        while let Some(Item { k: K::Label(x), .. }) = self.items.get(j) {
            if x == l {
                return true;
            }
            j += 1;
        }
        false
    }

    fn structure(&mut self) -> bool {
        let mut changed = false;
        loop {
            let mut again = false;
            // unreachable code
            let mut i = 0;
            while i + 1 < self.items.len() {
                let dead_end = matches!(&self.items[i].k, K::Ins(x) if x.op == "rts" || x.op == "jmp");
                if dead_end && !matches!(self.items[i + 1].k, K::Label(_)) {
                    self.remove(i + 1);
                    again = true;
                } else {
                    i += 1;
                }
            }
            // labels nobody jumps to
            let mut used: HashSet<String> = HashSet::new();
            for it in &self.items {
                if let K::Ins(x) = &it.k {
                    if x.m == M::Abs && (is_branch(x.op) || x.op == "jmp" || x.op == "jsr") {
                        used.insert(x.arg.clone());
                    }
                }
            }
            let mut i = 0;
            while i < self.items.len() {
                let drop = matches!(&self.items[i].k, K::Label(l) if l != self.c.label && !used.contains(l));
                if drop {
                    self.remove(i);
                    again = true;
                } else {
                    i += 1;
                }
            }
            let labels = self.labels();
            let mut i = 0;
            while i < self.items.len() {
                let K::Ins(x) = self.items[i].k.clone() else {
                    i += 1;
                    continue;
                };
                // a jump or branch to what follows anyway
                if x.m == M::Abs && (x.op == "jmp" || is_branch(x.op)) && self.label_follows(i, &x.arg) {
                    self.remove(i);
                    again = true;
                    break;
                }
                if x.op == "jmp" && x.m == M::Abs {
                    // a jump to a jump or to a return
                    if let Some(&t) = labels.get(&x.arg) {
                        match self.first_ins(t) {
                            Some(n) if n.op == "jmp" && n.m == M::Abs && n.arg != x.arg => {
                                let arg = n.arg.clone();
                                if let K::Ins(y) = &mut self.items[i].k {
                                    y.arg = arg;
                                }
                                again = true;
                                continue;
                            }
                            Some(n) if n.op == "rts" => {
                                self.items[i].k = K::Ins(Ins { op: "rts", m: M::Imp, arg: String::new() });
                                again = true;
                                continue;
                            }
                            _ => {}
                        }
                    }
                }
                // bxx skip / jmp target / skip:  ->  b!xx target
                if is_branch(x.op) && i + 1 < self.items.len() {
                    if let K::Ins(j) = self.items[i + 1].k.clone() {
                        if j.op == "jmp" && j.m == M::Abs && self.label_follows(i + 1, &x.arg) {
                            if let Some(&t) = labels.get(&j.arg) {
                                if self.near(i, t) {
                                    self.items[i].k = K::Ins(Ins { op: invert(x.op), m: M::Abs, arg: j.arg.clone() });
                                    self.remove(i + 1);
                                    again = true;
                                    break;
                                }
                            }
                        }
                    }
                }
                // a branch to a jump whose target is near
                if is_branch(x.op) {
                    if let Some(&t) = labels.get(&x.arg) {
                        if let Some(n) = self.first_ins(t) {
                            if n.op == "jmp" && n.m == M::Abs && n.arg != x.arg {
                                if let Some(&t2) = labels.get(&n.arg) {
                                    if self.near(i, t2) {
                                        let arg = n.arg.clone();
                                        if let K::Ins(y) = &mut self.items[i].k {
                                            y.arg = arg;
                                        }
                                        again = true;
                                        continue;
                                    }
                                }
                            }
                        }
                    }
                }
                // jsr x / rts  ->  jmp x
                if x.op == "jsr" && x.m == M::Abs {
                    if let Some(K::Ins(n)) = self.items.get(i + 1).map(|it| &it.k) {
                        if n.op == "rts" {
                            if let K::Ins(y) = &mut self.items[i].k {
                                y.op = "jmp";
                            }
                            self.remove(i + 1);
                            again = true;
                            break;
                        }
                    }
                }
                i += 1;
            }
            if !again {
                break;
            }
            changed = true;
        }
        changed
    }

    /// Loops with the test at the top and a jump back at the bottom: the
    /// test moves to the bottom and is entered with one jump, which saves
    /// the jump back in every round at the same size.
    fn rotate_loops(&mut self) -> bool {
        let mut changed = false;
        let mut i = 0;
        while i < self.items.len() {
            let K::Ins(x) = self.items[i].k.clone() else {
                i += 1;
                continue;
            };
            i += 1;
            let at = i - 1;
            if x.op != "jmp" || x.m != M::Abs {
                continue;
            }
            let labels = self.labels();
            let Some(&top) = labels.get(&x.arg) else { continue };
            if top >= at || x.arg == self.c.label {
                continue;
            }
            // the test: straight code without stores up to one branch out of the loop
            let mut j = top + 1;
            let mut ok = false;
            while j < at && j - top <= 8 {
                match &self.items[j].k {
                    K::Label(_) | K::Raw(..) => break,
                    K::Ins(t) => {
                        if is_branch(t.op) {
                            ok = t.m == M::Abs && self.label_follows(at, &t.arg);
                            break;
                        }
                        if !matches!(t.op, "lda" | "cmp" | "sbc" | "ldx" | "ldy" | "cpx" | "cpy" | "ora" | "and" | "eor" | "sec" | "clc" | "bit") {
                            break;
                        }
                    }
                }
                j += 1;
            }
            if !ok {
                continue;
            }
            let body_label = format!("{}__r{}", self.c.label, self.items.len());
            if labels.contains_key(&body_label) {
                continue;
            }
            let mut dist = 0;
            for it in &self.items[top..at] {
                match &it.k {
                    K::Ins(t) => dist += self.size(t),
                    K::Raw(_, k) => dist += k,
                    K::Label(_) => {}
                }
            }
            if dist > 120 {
                continue;
            }
            // items top..=j (label, test, branch) move to the place of the jump
            self.items.remove(at);
            let mut test: Vec<Item> = self.items.drain(top..=j).collect();
            let n = test.len();
            if let Some(Item { k: K::Ins(b), .. }) = test.last_mut() {
                b.op = invert(b.op);
                b.arg = body_label.clone();
            }
            let pos = at - n;
            for (k, t) in test.into_iter().enumerate() {
                self.items.insert(pos + k, t);
            }
            self.items.insert(top, Item { k: K::Label(body_label), comment: None });
            self.items.insert(top, Item { k: K::Ins(Ins { op: "jmp", m: M::Abs, arg: x.arg.clone() }), comment: None });
            changed = true;
            i = at + 2;
        }
        changed
    }

    // ---- liveness ----

    fn rt_range(&self) -> (u32, u32) {
        let fl = self.c.f_size + self.c.t_size;
        (fl, fl + RT_BYTES)
    }

    fn exit_live(&self) -> Live {
        let mut l = Live::new(self.nloc);
        l.regs = regs_mask(self.c.abi.ret_regs);
        if self.c.abi.ret_regs > 0 {
            l.regs |= NZ;
        } else {
            for k in self.c.ret_off..self.c.ret_off + self.c.ret_size {
                if !self.wild[k as usize] {
                    l.set(k);
                }
            }
        }
        l
    }

    fn call_before(&self, target: &str, after: &Live) -> Live {
        let mut l = after.clone();
        l.regs = match self.c.calls.get(target) {
            Some(a) => regs_mask(a.arg_regs),
            None => RA | RX | RY,
        };
        let (lo, hi) = self.rt_range();
        for k in lo..hi {
            if target.starts_with("rt_") {
                l.set(k);
            } else {
                l.clear(k);
            }
        }
        l
    }

    /// (registers used, registers defined, bytes used, bytes defined, removable when dead)
    fn effects(&self, i: &Ins) -> (u8, u8, Vec<u32>, Vec<u32>, bool) {
        let mut ur = 0;
        let mut dr = 0;
        let mut ul = vec![];
        let mut dl = vec![];
        let direct = i.m == M::Abs;
        let loc = if direct { self.loc(&i.arg) } else { None };
        match i.m {
            M::AbsX | M::IndX => ur |= RX,
            M::AbsY => ur |= RY,
            M::IndY => {
                ur |= RY;
                for k in 0..2 {
                    let (s, o) = split(&i.arg);
                    if let Some(l) = self.loc(&join(s, o + k)) {
                        ul.push(l);
                    }
                }
            }
            _ => {}
        }
        // a read of memory can be dropped unless it is hardware or goes through a pointer
        let pure_read = match i.m {
            M::Imm | M::Acc | M::Imp => true,
            M::Abs => self.class(&i.arg) != Cls::Opaque || self.loc(&i.arg).is_some() || self.own(split(&i.arg).0),
            M::AbsX | M::AbsY => {
                let (s, _) = split(&i.arg);
                !(s.starts_with('$') || (self.c.volatile)(s))
            }
            _ => false,
        };
        let mut removable = false;
        let reads = |ul: &mut Vec<u32>| {
            if let Some(l) = loc {
                ul.push(l);
            }
        };
        match i.op {
            "lda" | "ldx" | "ldy" => {
                reads(&mut ul);
                dr |= NZ | match i.op {
                    "lda" => RA,
                    "ldx" => RX,
                    _ => RY,
                };
                removable = pure_read;
            }
            "sta" | "stx" | "sty" => {
                ur |= match i.op {
                    "sta" => RA,
                    "stx" => RX,
                    _ => RY,
                };
                if let Some(l) = loc {
                    dl.push(l);
                    removable = true;
                }
            }
            "adc" | "sbc" => {
                reads(&mut ul);
                ur |= RA | FC;
                dr |= RA | NZ | FC | FV;
                removable = pure_read;
            }
            "and" | "ora" | "eor" => {
                reads(&mut ul);
                ur |= RA;
                dr |= RA | NZ;
                removable = pure_read;
            }
            "cmp" | "cpx" | "cpy" => {
                reads(&mut ul);
                ur |= match i.op {
                    "cmp" => RA,
                    "cpx" => RX,
                    _ => RY,
                };
                dr |= NZ | FC;
                removable = pure_read;
            }
            "bit" => {
                reads(&mut ul);
                ur |= RA;
                dr |= NZ | FV;
                removable = pure_read;
            }
            "asl" | "lsr" | "rol" | "ror" | "inc" | "dec" => {
                let carry_in = matches!(i.op, "rol" | "ror");
                let carry_out = !matches!(i.op, "inc" | "dec");
                if carry_in {
                    ur |= FC;
                }
                dr |= NZ;
                if carry_out {
                    dr |= FC;
                }
                if i.m == M::Acc {
                    ur |= RA;
                    dr |= RA;
                    removable = true;
                } else if let Some(l) = loc {
                    ul.push(l);
                    dl.push(l);
                    removable = true;
                }
            }
            "inx" | "dex" => {
                ur |= RX;
                dr |= RX | NZ;
                removable = true;
            }
            "iny" | "dey" => {
                ur |= RY;
                dr |= RY | NZ;
                removable = true;
            }
            "tax" => {
                ur |= RA;
                dr |= RX | NZ;
                removable = true;
            }
            "tay" => {
                ur |= RA;
                dr |= RY | NZ;
                removable = true;
            }
            "txa" => {
                ur |= RX;
                dr |= RA | NZ;
                removable = true;
            }
            "tya" => {
                ur |= RY;
                dr |= RA | NZ;
                removable = true;
            }
            "tsx" => dr |= RX | NZ,
            "txs" => ur |= RX,
            "clc" | "sec" => {
                dr |= FC;
                removable = true;
            }
            "clv" => {
                dr |= FV;
                removable = true;
            }
            "pha" => ur |= RA,
            "pla" => dr |= RA | NZ,
            "php" => ur |= NZ | FC | FV,
            "plp" => dr |= NZ | FC | FV,
            "beq" | "bne" | "bmi" | "bpl" => ur |= NZ,
            "bcc" | "bcs" => ur |= FC,
            "bvc" | "bvs" => ur |= FV,
            _ => {}
        }
        // a partial definition (inc, shifts) reads the byte too: it is in ul
        (ur, dr, ul, dl, removable)
    }

    fn liveness(&self) -> Vec<Live> {
        let n = self.items.len();
        let labels = self.labels();
        let exit = self.exit_live();
        let mut live_in: Vec<Live> = vec![Live::new(self.nloc); n + 1];
        let mut changed = true;
        while changed {
            changed = false;
            for i in (0..n).rev() {
                let new = match &self.items[i].k {
                    K::Label(_) | K::Raw(..) => live_in[i + 1].clone(),
                    K::Ins(x) => self.transfer(x, i, &live_in, &labels, &exit),
                };
                if new != live_in[i] {
                    live_in[i] = new;
                    changed = true;
                }
            }
        }
        live_in
    }

    /// What is live after instruction i.
    fn live_out(&self, x: &Ins, i: usize, live_in: &[Live], labels: &HashMap<String, usize>, exit: &Live) -> Live {
        if x.op == "rts" {
            return exit.clone();
        }
        if x.op == "jmp" {
            if x.m == M::Abs {
                if let Some(&t) = labels.get(&x.arg) {
                    return live_in[t].clone();
                }
            }
            return exit.clone();
        }
        let mut out = live_in[i + 1].clone();
        if is_branch(x.op) {
            match labels.get(&x.arg) {
                Some(&t) => out.union(&live_in[t]),
                None => out.union(exit),
            }
        }
        out
    }

    fn transfer(&self, x: &Ins, i: usize, live_in: &[Live], labels: &HashMap<String, usize>, exit: &Live) -> Live {
        let out = self.live_out(x, i, live_in, labels, exit);
        if x.op == "jsr" {
            return self.call_before(&x.arg, &out);
        }
        if x.op == "jmp" && !(x.m == M::Abs && labels.contains_key(&x.arg)) {
            // a jump out of the function: a call that returns for us
            if x.m == M::Abs {
                return self.call_before(&x.arg, &out);
            }
            let mut l = out;
            l.regs = RA | RX | RY;
            let (lo, hi) = self.rt_range();
            for k in lo..hi {
                l.set(k);
            }
            return l;
        }
        let (ur, dr, ul, dl, _) = self.effects(x);
        let mut l = out;
        l.regs &= !dr;
        for d in dl {
            if !ul.contains(&d) {
                l.clear(d);
            }
        }
        l.regs |= ur;
        for u in ul {
            l.set(u);
        }
        l
    }

    /// Removes instructions whose results are never used.
    fn dead(&mut self) -> bool {
        let mut changed = false;
        loop {
            let live_in = self.liveness();
            let labels = self.labels();
            let exit = self.exit_live();
            let mut kill = vec![];
            for (i, it) in self.items.iter().enumerate() {
                let K::Ins(x) = &it.k else { continue };
                let (_, dr, _, dl, removable) = self.effects(x);
                if !removable {
                    continue;
                }
                let out = self.live_out(x, i, &live_in, &labels, &exit);
                if out.regs & dr == 0 && dl.iter().all(|d| !out.has(*d)) {
                    kill.push(i);
                }
            }
            if kill.is_empty() {
                break;
            }
            for i in kill.into_iter().rev() {
                self.remove(i);
            }
            changed = true;
        }
        changed
    }

    /// lda m / tax -> ldx m (and the like) when the first register is not needed.
    fn pairs(&mut self) -> bool {
        let live_in = self.liveness();
        let labels = self.labels();
        let exit = self.exit_live();
        let changed = false;
        let mut i = 0;
        while i + 1 < self.items.len() {
            let (K::Ins(a), K::Ins(b)) = (self.items[i].k.clone(), self.items[i + 1].k.clone()) else {
                i += 1;
                continue;
            };
            let out = self.live_out(&b, i + 1, &live_in, &labels, &exit);
            let new = match (a.op, b.op) {
                ("lda", "tax") if out.regs & RA == 0 && matches!(a.m, M::Imm | M::Abs | M::AbsY) => Some("ldx"),
                ("lda", "tay") if out.regs & RA == 0 && matches!(a.m, M::Imm | M::Abs | M::AbsX) => Some("ldy"),
                ("ldx", "txa") if out.regs & RX == 0 && matches!(a.m, M::Imm | M::Abs | M::AbsY) => Some("lda"),
                ("ldy", "tya") if out.regs & RY == 0 && matches!(a.m, M::Imm | M::Abs | M::AbsX) => Some("lda"),
                _ => None,
            };
            if let Some(op) = new {
                self.items[i].k = K::Ins(Ins { op, m: a.m, arg: a.arg.clone() });
                self.remove(i + 1);
                // the liveness is stale now: one change per pass
                return true;
            }
            i += 1;
        }
        changed
    }

    // ---- values ----

    fn forward(&mut self) -> bool {
        let live_in = self.liveness();
        let labels = self.labels();
        let exit = self.exit_live();
        let mut changed = false;
        let mut st = State::default();
        let mut kill: Vec<usize> = vec![];
        let out_of = |o: &Self, x: &Ins, i: usize| o.live_out(x, i, &live_in, &labels, &exit);
        for i in 0..self.items.len() {
            let x = match &self.items[i].k {
                K::Label(_) => {
                    st = State::default();
                    continue;
                }
                K::Raw(..) => continue,
                K::Ins(x) => x.clone(),
            };
            let (_, dr, _, _, _) = self.effects(&x);
            if dr & RA != 0 {
                st.eq = 0;
            }
            if dr & RX != 0 {
                st.eq &= !1;
            }
            if dr & RY != 0 {
                st.eq &= !2;
            }
            // d % g and d / g: the second division of the same numbers is
            // dropped, quotient and remainder are still in rt_a and rt_r
            if matches!(x.op, "sta" | "stx" | "sty") && x.m == M::Abs {
                let (sym, _) = split(&x.arg);
                if sym == "rt_a" || sym == "rt_b" {
                    st.div_stores.push(i);
                } else if sym == "rt_r" {
                    st.last_div = None;
                }
            }
            if x.op == "jsr" {
                let w = match x.arg.as_str() {
                    "rt_divu32" | "rt_divs32" => 4,
                    "rt_divu16" | "rt_divs16" => 2,
                    "rt_divu8" => 1,
                    _ => 0,
                };
                let mut sig: Option<Vec<V>> = if w > 0 { Some(vec![V::Imm(x.arg.clone())]) } else { None };
                for reg in ["rt_a", "rt_b"] {
                    for k in 0..w {
                        let v = st.mem.get(&join(reg, k)).cloned();
                        let ok = match &v {
                            Some(V::Imm(_)) => true,
                            Some(V::Mem(m)) => matches!(self.class(m), Cls::Local) || (self.class(m) == Cls::Global && !split(m).0.ends_with("__f")),
                            None => false,
                        };
                        match (&mut sig, ok) {
                            (Some(s), true) => s.push(v.unwrap()),
                            _ => sig = None,
                        }
                    }
                }
                if sig.is_some() && sig == st.last_div {
                    kill.append(&mut st.div_stores);
                    kill.push(i);
                    st.kill_cls(self, Cls::Rt);
                    st.last_div = sig;
                    changed = true;
                    continue;
                }
                st.div_stores.clear();
                let (new, _) = self.step(&mut st, x.clone(), &out_of(self, &x, i));
                let _ = new;
                st.last_div = sig;
                continue;
            }
            let out = out_of(self, &x, i);
            let (new, drop) = self.step(&mut st, x.clone(), &out);
            if drop {
                kill.push(i);
                changed = true;
            } else if new.op != x.op || new.m != x.m || new.arg != x.arg {
                self.items[i].k = K::Ins(new);
                changed = true;
            }
        }
        kill.sort();
        kill.dedup();
        for i in kill.into_iter().rev() {
            self.remove(i);
        }
        changed
    }

    fn cheap(&self, from: &str, to: &str) -> bool {
        let z = |a: &str| {
            let (s, _) = split(a);
            s.starts_with("rt_") || s.starts_with("zp_ptr") || (self.c.zp)(s)
        };
        z(to) || !z(from)
    }

    /// Replaces a memory operand whose content is known.
    fn operand(&self, st: &State, x: &mut Ins) {
        if x.m != M::Abs {
            return;
        }
        match st.mem.get(&x.arg) {
            Some(V::Imm(c)) => {
                x.m = M::Imm;
                x.arg = c.clone();
            }
            Some(V::Mem(src)) if self.cheap(&x.arg, src) && self.class(src) != Cls::Opaque => x.arg = src.clone(),
            _ => {}
        }
    }

    fn step(&self, st: &mut State, mut x: Ins, out: &Live) -> (Ins, bool) {
        let nz_dead = out.regs & NZ == 0;
        match x.op {
            "lda" | "ldx" | "ldy" => {
                let r = match x.op {
                    "lda" => 0,
                    "ldx" => 1,
                    _ => 2,
                };
                if x.m == M::IndY {
                    self.pointer(st, &mut x);
                }
                self.operand(st, &mut x);
                let v = match x.m {
                    M::Imm => Some(V::Imm(x.arg.clone())),
                    M::Abs if self.class(&x.arg) != Cls::Opaque => Some(V::Mem(x.arg.clone())),
                    _ => None,
                };
                if let Some(v) = &v {
                    if st.reg[r].contains(v) && (nz_dead || st.nz & (1 << r) != 0) {
                        return (x, true);
                    }
                    if r == 0 && st.reg[0].contains(v) && x.m == M::Abs {
                        // the value is in A, only the flags are missing: the
                        // byte in memory is not needed for them
                        st.nz = 1;
                        return (Ins { op: "ora", m: M::Imm, arg: "#$00".into() }, false);
                    }
                    // the value is in another register
                    for o in 0..3 {
                        if o != r && st.reg[o].contains(v) && (r == 0 || o == 0) {
                            let op = match (o, r) {
                                (0, 1) => "tax",
                                (0, 2) => "tay",
                                (1, 0) => "txa",
                                _ => "tya",
                            };
                            let mut vals = st.reg[o].clone();
                            if !vals.contains(v) {
                                vals.push(v.clone());
                            }
                            st.reg[r] = vals;
                            st.nz = (1 << r) | (1 << o);
                            st.eq |= if r == 1 || o == 1 { 1 } else { 2 };
                            return (Ins { op, m: M::Imp, arg: String::new() }, false);
                        }
                    }
                }
                st.reg[r] = v.into_iter().collect();
                st.nz = 1 << r;
            }
            "sta" | "stx" | "sty" => {
                // the value is in X or Y too: the store leaves A free
                if x.op == "sta" && x.m == M::Abs && st.eq != 0 {
                    x.op = if st.eq & 1 != 0 { "stx" } else { "sty" };
                }
                let r = match x.op {
                    "sta" => 0,
                    "stx" => 1,
                    _ => 2,
                };
                if x.m == M::IndY {
                    self.pointer(st, &mut x);
                }
                if x.m != M::Abs {
                    st.kill_cls(self, Cls::Global);
                    return (x, false);
                }
                let cls = self.class(&x.arg);
                if cls == Cls::Opaque {
                    return (x, false);
                }
                let me = V::Mem(x.arg.clone());
                if st.reg[r].contains(&me) {
                    return (x, true);
                }
                if let Some(V::Imm(c)) = st.mem.get(&x.arg) {
                    if st.reg[r].contains(&V::Imm(c.clone())) {
                        return (x, true);
                    }
                }
                st.kill_loc(&x.arg);
                if split(&x.arg).0.ends_with("__f") && cls == Cls::Global {
                    // the frame of a callee: the frames of two callees may be
                    // the same memory, so what is known of any of them is gone
                    st.kill_frames();
                }
                let imm = st.reg[r].iter().find(|v| matches!(v, V::Imm(_))).cloned();
                let src = st.reg[r].iter().find(|v| matches!(v, V::Mem(m) if self.class(m) == Cls::Local)).cloned();
                let src = src.or_else(|| st.reg[r].iter().find(|v| matches!(v, V::Mem(_))).cloned());
                if let Some(v) = imm.or(src) {
                    st.mem.insert(x.arg.clone(), v);
                }
                st.reg[r].push(me);
            }
            "adc" | "sbc" | "and" | "ora" | "eor" | "cmp" | "cpx" | "cpy" | "bit" => {
                if x.m == M::IndY {
                    self.pointer(st, &mut x);
                }
                if x.op != "bit" {
                    self.operand(st, &mut x);
                }
                match x.op {
                    "cmp" | "cpx" | "cpy" => {
                        let r = match x.op {
                            "cmp" => 0,
                            "cpx" => 1,
                            _ => 2,
                        };
                        // a comparison with 0 only sets the flags the load has set
                        if x.m == M::Imm && x.arg == "#$00" && st.nz & (1 << r) != 0 && out.regs & FC == 0 {
                            return (x, true);
                        }
                        st.nz = 0;
                        st.carry = None;
                    }
                    "bit" => st.nz = 0,
                    "adc" | "sbc" => {
                        st.reg[0].clear();
                        st.nz = 1;
                        st.carry = None;
                    }
                    _ => {
                        let noop = x.m == M::Imm && ((x.op == "and" && x.arg == "#$ff") || (x.op != "and" && x.arg == "#$00"));
                        if noop {
                            if nz_dead || st.nz & 1 != 0 {
                                return (x, true);
                            }
                        } else {
                            st.reg[0].clear();
                        }
                        st.nz = 1;
                    }
                }
            }
            "asl" | "lsr" | "rol" | "ror" | "inc" | "dec" => {
                st.carry = if matches!(x.op, "inc" | "dec") { st.carry } else { None };
                if x.m == M::Acc {
                    st.reg[0].clear();
                    st.nz = 1;
                } else {
                    if x.m == M::Abs {
                        st.kill_loc(&x.arg);
                    } else {
                        st.kill_cls(self, Cls::Global);
                    }
                    st.nz = 0;
                }
            }
            "inx" | "dex" => {
                st.reg[1].clear();
                st.nz = 2;
            }
            "iny" | "dey" => {
                st.reg[2].clear();
                st.nz = 4;
            }
            "tax" | "tay" | "txa" | "tya" => {
                let (s, d) = match x.op {
                    "tax" => (0, 1),
                    "tay" => (0, 2),
                    "txa" => (1, 0),
                    _ => (2, 0),
                };
                st.reg[d] = st.reg[s].clone();
                st.nz = (1 << s) | (1 << d);
                st.eq |= if s == 1 || d == 1 { 1 } else { 2 };
            }
            "tsx" => {
                st.reg[1].clear();
                st.nz = 2;
            }
            "clc" | "sec" => {
                let v = x.op == "sec";
                if st.carry == Some(v) {
                    return (x, true);
                }
                st.carry = Some(v);
            }
            "pla" => {
                st.reg[0].clear();
                st.nz = 1;
            }
            "plp" => {
                st.nz = 0;
                st.carry = None;
            }
            "jsr" => {
                let abi = self.c.calls.get(&x.arg).copied().unwrap_or_default();
                for r in 0..3 {
                    st.reg[r].clear();
                }
                st.nz = if abi.go && abi.ret_regs > 0 { 1 } else { 0 };
                st.carry = None;
                st.eq = 0;
                st.kill_cls(self, Cls::Rt);
                st.kill_cls(self, Cls::Global);
            }
            "jmp" | "rts" => *st = State::default(),
            _ => {}
        }
        (x, false)
    }

    /// (zp_ptr0),y where zp_ptr0 is a copy of a pointer in the zero page.
    fn pointer(&self, st: &State, x: &mut Ins) {
        let (ps, po) = split(&x.arg);
        if !ps.starts_with("zp_ptr") || po != 0 {
            return;
        }
        let (Some(V::Mem(lo)), Some(V::Mem(hi))) = (st.mem.get(ps), st.mem.get(&join(ps, 1))) else { return };
        let (s, o) = split(lo);
        if join(s, o + 1) != *hi || !(self.c.zp)(s) || self.class(lo) == Cls::Opaque || self.class(hi) == Cls::Opaque {
            return;
        }
        x.arg = lo.clone();
    }
}

#[derive(Default, Clone)]
struct State {
    /// what A, X and Y are known to be equal to
    reg: [Vec<V>; 3],
    /// what a byte of memory is known to hold: a constant, or a copy of another byte
    mem: HashMap<String, V>,
    /// registers that N and Z describe (bit 0: A, 1: X, 2: Y)
    nz: u8,
    carry: Option<bool>,
    /// bit 0: A and X hold the same value, bit 1: A and Y
    eq: u8,
    /// the last division (routine and what rt_a and rt_b were) whose
    /// results are still in rt_a and rt_r, and the stores to rt_a and
    /// rt_b since
    last_div: Option<Vec<V>>,
    div_stores: Vec<usize>,
}

impl State {
    fn kill_loc(&mut self, loc: &str) {
        let v = V::Mem(loc.to_string());
        if self.last_div.as_ref().is_some_and(|s| s.contains(&v)) {
            self.last_div = None;
        }
        self.mem.remove(loc);
        self.mem.retain(|_, x| *x != v);
        for r in &mut self.reg {
            r.retain(|x| *x != v);
        }
    }

    fn kill_frames(&mut self) {
        let hit = |m: &str| split(m).0.ends_with("__f");
        self.mem.retain(|k, v| !hit(k) && !matches!(v, V::Mem(m) if hit(m)));
        for r in &mut self.reg {
            r.retain(|v| !matches!(v, V::Mem(m) if hit(m)));
        }
    }

    fn kill_cls(&mut self, o: &Opt, cls: Cls) {
        let hit = |v: &V| matches!(v, V::Mem(m) if o.class(m) == cls);
        if self.last_div.as_ref().is_some_and(|s| s.iter().any(hit)) {
            self.last_div = None;
        }
        self.mem.retain(|k, v| o.class(k) != cls && !hit(v));
        for r in &mut self.reg {
            r.retain(|v| !hit(v));
        }
    }
}

/// Optimizes the code of one function. Code that is not understood is
/// returned as it is.
pub fn optimize(code: &str, c: &Ctx) -> String {
    let Some(items) = parse(code) else { return code.to_string() };
    let mut o = Opt {
        c,
        items,
        f_sym: format!("{}__f", c.label),
        t_sym: format!("{}__t", c.label),
        wild: vec![],
        nloc: c.f_size + c.t_size + RT_BYTES,
    };
    o.mark_wild();
    o.structure();
    for _ in 0..24 {
        let a = o.forward();
        let b = o.dead();
        let s = o.structure();
        let mut p = false;
        while o.pairs() {
            p = true;
        }
        if !(a || b || s || p) {
            break;
        }
    }
    if o.rotate_loops() {
        o.structure();
        for _ in 0..4 {
            let a = o.forward();
            let b = o.dead();
            let s = o.structure();
            if !(a || b || s) {
                break;
            }
        }
    }
    let mut s = String::from("\n");
    s.push_str(&print(&o.items));
    s
}
