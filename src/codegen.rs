//! 6510 code generation from the type-checked syntax tree.
//!
//! Every function has a static frame (parameters, results, locals,
//! temporaries) after the program. Expressions evaluate to operands
//! (constants, labels or memory); statements emit control flow.

use crate::ast::*;
use crate::check::*;
use crate::diag::{Error, Pos, Result};
use crate::opnd::*;
use crate::petscii::{to_petscii, Charset};
use crate::types::*;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::rc::Rc;

const ZP_FIRST: u32 = 0x16;
const ZP_LAST: u32 = 0x8f;

pub const RUNTIME: &str = include_str!("runtime.rat");

fn err<T>(pos: Pos, msg: impl Into<String>) -> Result<T> {
    Err(Error::new(pos, msg))
}

struct DataObj {
    label: String,
    bytes: Vec<String>,
    align: u32,
}

#[derive(Clone)]
struct FrameInfo {
    label: String,
    asm: bool,
    param_offs: Vec<u32>,
    arg_bytes: u32,
    ret_off: u32,
    ret_size: u32,
    size: u32,
    tmp: u32,
    /// (temporary, offset, size) of what was allocated in the frame
    objects: Vec<(bool, u32, u32)>,
}

impl FrameInfo {
    /// Up to three bytes of arguments are passed in A, X, Y.
    fn arg_regs(&self) -> u32 {
        if self.arg_bytes <= 3 {
            self.arg_bytes
        } else {
            0
        }
    }
    /// Up to three bytes of results are returned in A, X, Y.
    fn ret_regs(&self) -> u32 {
        if self.ret_size <= 3 {
            self.ret_size
        } else {
            0
        }
    }
    fn abi(&self) -> crate::opt::Abi {
        crate::opt::Abi { arg_regs: self.arg_regs(), ret_regs: self.ret_regs(), go: !self.asm }
    }
}

struct FixedBlock {
    addr: u32,
    label: String,
    data: Vec<u8>,
    what: String,
}

pub struct Gen<'a> {
    p: &'a Program,
    charset: Charset,
    labels: HashSet<String>,
    prefix: HashMap<PkgId, String>,
    frames: HashMap<InstId, FrameInfo>,
    queue: Vec<InstId>,
    queued: HashSet<InstId>,
    order: Vec<InstId>,
    callees: HashMap<String, HashSet<InstId>>,
    addr_taken: HashSet<InstId>,
    globals: HashMap<VarId, Opnd>,
    folded: HashMap<VarId, Vec<String>>,
    data: Vec<DataObj>,
    data_by: HashMap<String, usize>,
    str_lits: HashMap<Vec<u8>, String>,
    bss: Vec<(String, u32)>,
    equ: String,
    fixed: Vec<FixedBlock>,
    fixed_vars: Vec<(u32, String)>,
    zp_next: u32,
    active: HashSet<PkgId>,
    arg_blocks: HashSet<String>,
    /// compiled functions that assembly refers to or that run as goroutines
    threads: HashSet<InstId>,
    go_targets: HashSet<InstId>,
    /// symbols in the zero page, and symbols of hardware (//c64:at)
    zp_syms: HashSet<String>,
    at_syms: HashMap<String, (u32, u32)>,
    /// generated code per function: (label, code, instance)
    funcs_out: Vec<(String, String, Option<InstId>)>,
    uses_go: bool,
    pub optimize: bool,
    pub warnings: Vec<String>,
}

fn sanitize(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect()
}

impl<'a> Gen<'a> {
    pub fn new(p: &'a Program, charset: Charset) -> Gen<'a> {
        let mut labels = HashSet::new();
        for r in ["a", "x", "y", "rt"] {
            labels.insert(r.to_string());
        }
        Gen {
            p,
            charset,
            labels,
            prefix: HashMap::new(),
            frames: HashMap::new(),
            queue: vec![],
            queued: HashSet::new(),
            order: vec![],
            callees: HashMap::new(),
            addr_taken: HashSet::new(),
            globals: HashMap::new(),
            folded: HashMap::new(),
            data: vec![],
            data_by: HashMap::new(),
            str_lits: HashMap::new(),
            bss: vec![],
            equ: String::new(),
            fixed: vec![],
            fixed_vars: vec![],
            zp_next: ZP_FIRST,
            active: HashSet::new(),
            arg_blocks: HashSet::new(),
            threads: HashSet::new(),
            go_targets: HashSet::new(),
            zp_syms: HashSet::new(),
            at_syms: HashMap::new(),
            funcs_out: vec![],
            uses_go: false,
            optimize: true,
            warnings: vec![],
        }
    }

    fn unique(&mut self, base: &str) -> String {
        let mut l = base.to_string();
        let mut i = 2;
        while self.labels.contains(&l) {
            l = format!("{}_{}", base, i);
            i += 1;
        }
        self.labels.insert(l.clone());
        l
    }

    fn pkg_prefix(&mut self, pid: PkgId) -> String {
        if let Some(s) = self.prefix.get(&pid) {
            return s.clone();
        }
        let s = self.unique(&sanitize(&self.p.pkgs[pid].name));
        self.prefix.insert(pid, s.clone());
        s
    }

    fn func_base_label(&mut self, f: FuncId, targs: &[TypeId]) -> String {
        let fi = &self.p.funcs[f];
        let mut name = fi.name.clone();
        if let Some(rn) = fi.recv_named {
            if let Type::Named(n) = self.p.types.get(rn) {
                name = format!("{}__{}", self.p.types.named[*n].name, name);
            }
        }
        for t in targs {
            name.push_str("__");
            name.push_str(&self.p.types.label_name(*t));
        }
        let pre = self.pkg_prefix(fi.pkg);
        format!("{}__{}", pre, sanitize(&name))
    }

    /// Frame layout and label of an instance; queues it for generation.
    fn frame(&mut self, i: InstId) -> FrameInfo {
        if let Some(f) = self.frames.get(&i) {
            return f.clone();
        }
        let inst = &self.p.insts[i];
        let fi = &self.p.funcs[inst.func];
        let asm = !fi.has_body;
        let base = self.func_base_label(inst.func, &inst.targs.clone());
        let label = if asm {
            self.labels.insert(base.clone());
            base
        } else {
            self.unique(&base)
        };
        let mut offs = vec![];
        let mut off = 0;
        if let Some(r) = fi.recv {
            offs.push(0);
            off += self.p.size(r);
        }
        for t in &inst.sig.params {
            offs.push(off);
            off += self.p.size(*t);
        }
        let ret_size: u32 = inst.sig.results.iter().map(|t| self.p.size(*t)).sum();
        let f = FrameInfo { label, asm, param_offs: offs, arg_bytes: off, ret_off: off, ret_size, size: 0, tmp: 0, objects: vec![] };
        self.frames.insert(i, f.clone());
        if !self.queued.contains(&i) {
            self.queued.insert(i);
            self.queue.push(i);
        }
        self.activate(fi.pkg);
        if asm {
            if f.arg_bytes > 3 {
                self.arg_block(&format!("{}__args", f.label), f.arg_bytes);
            }
            if f.ret_size > 3 {
                self.arg_block(&format!("{}__res", f.label), f.ret_size);
            }
        }
        f
    }

    fn arg_block(&mut self, label: &str, n: u32) {
        if self.arg_blocks.insert(label.to_string()) {
            self.bss.push((label.to_string(), n));
        }
    }

    /// Makes the assembly of a package part of the program and resolves the
    /// Go names it refers to.
    fn activate(&mut self, pid: PkgId) {
        if !self.active.insert(pid) {
            return;
        }
        let text: String = self.p.pkgs[pid].asm.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join("\n");
        if text.is_empty() {
            return;
        }
        let pre = self.pkg_prefix(pid);
        for &v in &self.p.pkgs[pid].globals.clone() {
            let l = format!("{}__{}", pre, sanitize(&self.p.vars[v].name));
            if has_word(&text, &l) {
                self.global(v);
            }
        }
        for &f in &self.p.pkgs[pid].funcs.clone() {
            let fi = &self.p.funcs[f];
            if !fi.tparams.is_empty() || fi.is_init {
                continue;
            }
            let l = self.func_base_label(f, &[]);
            if has_word(&text, &l) || !fi.has_body {
                if let Some(i) = self.p.insts.iter().position(|x| x.func == f && x.targs.is_empty()) {
                    self.frame(i);
                    if fi.has_body {
                        self.threads.insert(i);
                    }
                }
            }
        }
    }

    fn new_data(&mut self, label: &str, size: u32, align: u32) -> usize {
        self.data.push(DataObj { label: label.to_string(), bytes: vec![String::new(); size as usize], align });
        let i = self.data.len() - 1;
        self.data_by.insert(label.to_string(), i);
        i
    }

    fn str_lit(&mut self, s: &[u8]) -> (String, u32) {
        let b = to_petscii(s, self.charset);
        if let Some(l) = self.str_lits.get(s) {
            return (l.clone(), b.len() as u32);
        }
        let l = self.unique(&format!("str_{}", self.str_lits.len()));
        self.str_lits.insert(s.to_vec(), l.clone());
        let d = self.new_data(&l, b.len() as u32, 0);
        for (i, c) in b.iter().enumerate() {
            self.data[d].bytes[i] = format!("${:02x}", c);
        }
        (l, b.len() as u32)
    }

    pub fn const_op(&mut self, v: &ConstVal, t: TypeId) -> Opnd {
        let size = if self.p.types.is_untyped(t) { self.p.size(self.p.types.default_type(t)).max(1) } else { self.p.size(t) };
        match v {
            ConstVal::Int(x) => Opnd::imm(*x, size),
            ConstVal::Bool(b) => Opnd::imm(*b as i128, 1),
            ConstVal::Str(s) => {
                if s.is_empty() {
                    return Opnd::imm(0, 4);
                }
                let (l, n) = self.str_lit(s);
                Opnd::parts(vec![Opnd::sym(&l, 0), Opnd::imm(n as i128, 2)])
            }
        }
    }

    /// Location of a global variable (allocated on first use).
    fn global(&mut self, v: VarId) -> Opnd {
        if let Some(o) = self.globals.get(&v) {
            return o.clone();
        }
        let vi = self.p.vars[v].clone();
        let size = self.p.size(vi.ty);
        let pre = self.pkg_prefix(vi.pkg);
        let label = self.unique(&format!("{}__{}", pre, sanitize(&vi.name)));
        let d = &vi.dirs;
        let op = Opnd::mem(&label, 0, size);
        self.globals.insert(v, op.clone());
        if d.embed.is_some() || d.sid.is_some() {
            // handled in place_special
            if let Err(e) = self.place_special(v, &label) {
                self.warnings.push(format!("ERROR {}", self.p.files.describe(&e)));
            }
        } else if let Some(at) = d.at {
            let _ = writeln!(self.equ, "{} = ${:04x}", label, at);
            self.at_syms.insert(label.clone(), (at, size));
            if at < 0x100 {
                self.zp_syms.insert(label.clone());
            }
            if (0x0801..0xa000).contains(&at) && size > 0 {
                self.fixed_vars.push((at, vi.name.clone()));
            }
        } else if d.zp {
            if self.zp_next + size - 1 > ZP_LAST {
                self.warnings.push(format!("ERROR {}: zero page is full: {} does not fit", self.p.files.pos(vi.pos), vi.name));
            }
            let _ = writeln!(self.equ, "{} = ${:02x}", label, self.zp_next);
            self.zp_syms.insert(label.clone());
            self.zp_next += size;
        } else {
            let di = self.new_data(&label, size, d.align);
            if let Some(bytes) = self.folded.get(&v) {
                self.data[di].bytes = bytes.clone();
            }
        }
        op
    }

    fn place_special(&mut self, v: VarId, label: &str) -> Result<()> {
        let vi = self.p.vars[v].clone();
        let pkg = &self.p.pkgs[vi.pkg];
        let size = self.p.size(vi.ty);
        let read = |name: &str| -> Result<Vec<u8>> {
            let rel = if pkg.dir.is_empty() { name.to_string() } else { format!("{}/{}", pkg.dir, name) };
            pkg.source.read(&rel).ok_or_else(|| Error::new(vi.pos, format!("cannot read {}", name)))
        };
        let payload = format!("{}__data", label);
        self.labels.insert(payload.clone());
        let di = self.new_data(label, size, 0);
        if let Some(f) = &vi.dirs.embed {
            let content = read(f)?;
            let is_str = self.p.types.is_string(vi.ty);
            let ok = is_str
                || matches!(self.p.types.under_type(vi.ty), Type::Slice(e) if self.p.types.basic_of(*e) == Some(Basic::Uint8));
            if !ok {
                return err(vi.pos, "//go:embed needs a string or []byte variable");
            }
            if let Some(at) = vi.dirs.at {
                if at < 0x0801 {
                    return err(vi.pos, format!("//c64:at ${:04x}: embedded data below $0801 cannot be part of the program file", at));
                }
                self.fixed.push(FixedBlock { addr: at, label: payload.clone(), data: content.clone(), what: vi.name.clone() });
            } else {
                let pd = self.new_data(&payload, content.len() as u32, vi.dirs.align);
                for (i, b) in content.iter().enumerate() {
                    self.data[pd].bytes[i] = format!("${:02x}", b);
                }
            }
            let n = content.len() as i128;
            let mut hdr = vec![Opnd::sym(&payload, 0), Opnd::imm(n, 2)];
            if !is_str {
                hdr.push(Opnd::imm(n, 2));
            }
            let h = Opnd::parts(hdr);
            for i in 0..h.size {
                self.data[di].bytes[i as usize] = h.data(i);
            }
            return Ok(());
        }
        let f = vi.dirs.sid.clone().unwrap();
        let raw = read(&f)?;
        let sid = crate::sid::parse(&raw).map_err(|m| Error::new(vi.pos, format!("//c64:sid {}: {}", f, m)))?;
        if sid.location < 0x0801 {
            return err(vi.pos, format!("//c64:sid {}: tune loads at ${:04x}, below the program", f, sid.location));
        }
        self.fixed.push(FixedBlock { addr: sid.location as u32, label: payload, data: sid.data.clone(), what: f.clone() });
        let Type::Struct(fields) = self.p.types.under_type(vi.ty).clone() else {
            return err(vi.pos, "//c64:sid needs a struct variable (sound.Tune)");
        };
        for (i, fl) in fields.iter().enumerate() {
            let val = match fl.name.as_str() {
                "Init" => sid.init as i128,
                "Play" => sid.play as i128,
                "Songs" => sid.songs as i128,
                "StartSong" => sid.start_song as i128,
                _ => continue,
            };
            let off = self.p.types.field_offset(vi.ty, i);
            let o = Opnd::imm(val, self.p.size(fl.ty));
            for j in 0..o.size {
                self.data[di].bytes[(off + j) as usize] = o.data(j);
            }
        }
        Ok(())
    }

    // ---- program ----

    pub fn program(&mut self, main_pkg: PkgId, order: &[PkgId]) -> Result<String> {
        let main_inst = self
            .p
            .insts
            .iter()
            .position(|i| {
                let f = &self.p.funcs[i.func];
                f.pkg == main_pkg && f.name == "main" && f.recv.is_none()
            })
            .ok_or_else(|| Error::new(Pos::NONE, "package main has no func main"))?;
        self.prefix.insert(main_pkg, "main".into());
        self.labels.insert("main".into());

        // constant initializers become data
        for &pid in order {
            let pkg = &self.p.pkgs[pid];
            let body = pkg.init_body.clone();
            for gi in &pkg.inits {
                if gi.vars.len() != gi.values.len() {
                    continue;
                }
                for (v, e) in gi.vars.iter().zip(&gi.values) {
                    let Some(v) = v else { continue };
                    let d = &self.p.vars[*v].dirs;
                    if d.at.is_some() || d.zp || d.embed.is_some() || d.sid.is_some() {
                        continue;
                    }
                    if let Some(bytes) = self.fold(&body, e, self.p.vars[*v].ty) {
                        self.folded.insert(*v, bytes);
                    }
                }
            }
        }

        // package initializers
        let mut init_labels = vec![];
        for &pid in order {
            let label = format!("{}__init", self.pkg_prefix(pid));
            self.labels.insert(label.clone());
            self.gen_package_init(pid, &label)?;
            init_labels.push(label);
        }
        let mf = self.frame(main_inst);
        while let Some(i) = self.queue.pop() {
            if self.frames[&i].asm {
                continue;
            }
            self.order.push(i);
            self.gen_func(i)?;
        }
        for w in &self.warnings {
            if let Some(m) = w.strip_prefix("ERROR ") {
                return Err(Error::new(Pos::NONE, m.to_string()));
            }
        }
        self.check_recursion()?;
        self.check_shared(main_inst, &init_labels);

        // where the frames are: overlaid along the call graph, in the zero
        // page as far as it has room
        let offs = self.layout(&mf.label, &init_labels);
        let zp_lo = self.zp_next;
        let cap = ZP_LAST + 1 - zp_lo.min(ZP_LAST + 1);
        let mut frames: Vec<FrameInfo> = self.frames.values().filter(|f| !f.asm && f.size > 0).cloned().collect();
        frames.sort_by(|a, b| a.label.cmp(&b.label));
        let mut zp_frames = String::new();
        let mut bss_frames = String::new();
        let mut zp_top = if zp_lo > ZP_FIRST { zp_lo - 1 } else { 0 };
        let mut frame_bss = 0;
        for f in &frames {
            let off = offs.get(&f.label).copied().unwrap_or(0);
            let w = if off + f.size <= cap && self.optimize {
                let _ = writeln!(zp_frames, "{}__f = ${:02x}", f.label, zp_lo + off);
                self.zp_syms.insert(format!("{}__f", f.label));
                self.zp_syms.insert(format!("{}__t", f.label));
                zp_top = zp_top.max(zp_lo + off + f.size - 1);
                &mut zp_frames
            } else {
                let _ = writeln!(bss_frames, "{}__f = __frames + {}", f.label, off);
                frame_bss = frame_bss.max(off + f.size);
                &mut bss_frames
            };
            let _ = writeln!(w, "{}__t = {}__f + {}", f.label, f.label, f.size - f.tmp);
        }

        // What is left of the zero page goes to the argument blocks of
        // assembly functions and to small variables that start as zero,
        // the most used first.
        let zp_extent = frames.iter().filter(|f| self.zp_syms.contains(&format!("{}__f", f.label))).map(|f| offs.get(&f.label).copied().unwrap_or(0) + f.size).max().unwrap_or(0);
        let mut zp_free = zp_lo + zp_extent;
        let mut zp_placed: HashSet<String> = HashSet::new();
        let mut zp_zero = zp_lo > ZP_FIRST;
        if self.optimize {
            let mut scan = String::new();
            for (_, text, _) in &self.funcs_out {
                scan.push_str(text);
            }
            for &pid in order {
                if self.active.contains(&pid) {
                    for (_, text) in &self.p.pkgs[pid].asm {
                        scan.push_str(text);
                    }
                }
            }
            // (label, size, zero-initialized variable)
            let mut cands: Vec<(String, u32, bool)> = self.bss.iter().filter(|(l, _)| self.arg_blocks.contains(l)).map(|(l, n)| (l.clone(), *n, false)).collect();
            for d in &self.data {
                let zero = d.align <= 1 && !d.bytes.is_empty() && d.bytes.len() <= 4 && d.bytes.iter().all(|b| b.is_empty() || b == "0" || b == "$00");
                if zero && !d.label.starts_with("str_") && !d.label.starts_with("lit") {
                    cands.push((d.label.clone(), d.bytes.len() as u32, true));
                }
            }
            let mut ranked: Vec<(usize, String, u32, bool)> = cands.into_iter().map(|(l, n, z)| (count_word(&scan, &l), l, n, z)).filter(|c| c.0 > 1).collect();
            // most references per byte first
            ranked.sort_by(|a, b| (b.0 as u64 * a.2 as u64).cmp(&(a.0 as u64 * b.2 as u64)).then(a.1.cmp(&b.1)));
            for (_, l, n, z) in ranked {
                if zp_free + n > ZP_LAST + 1 {
                    continue;
                }
                let _ = writeln!(zp_frames, "{} = ${:02x}", l, zp_free);
                self.zp_syms.insert(l.clone());
                zp_placed.insert(l);
                zp_free += n;
                zp_top = zp_top.max(zp_free - 1);
                zp_zero |= z;
            }
        }

        // the code of the functions, optimized
        let mut calls: HashMap<String, crate::opt::Abi> = self.frames.values().map(|f| (f.label.clone(), f.abi())).collect();
        for (name, arg_regs, ret) in [
            ("$ffd2", 1, false),
            ("rt_print_inline", 0, false),
            ("rt_print_str", 0, false),
            ("rt_print_bool", 1, false),
            ("rt_print_u16", 2, false),
            ("rt_print_i16", 2, false),
            ("rt_print_u32", 0, false),
            ("rt_print_i32", 0, false),
            ("rt_mul16", 0, false),
            ("rt_mul8", 0, false),
            ("rt_divu8", 0, false),
            ("rt_mul16u", 0, false),
            ("rt_mul16s", 0, false),
            ("rt_mul32", 0, false),
            ("rt_divu16", 0, false),
            ("rt_divs16", 0, false),
            ("rt_divu32", 0, false),
            ("rt_divs32", 0, false),
            ("rt_memcpy", 0, false),
            ("rt_memzero", 0, false),
            ("rt_streq", 0, true),
            ("rt_jsrind", 0, false),
            ("rt_go", 3, false),
            ("rt_panic", 0, false),
            ("rt_panic_msg", 0, false),
        ] {
            calls.insert(name.to_string(), crate::opt::Abi { arg_regs, ret_regs: ret as u32, go: ret });
        }
        let mut code = String::new();
        let mut live_inits = vec![];
        let funcs = std::mem::take(&mut self.funcs_out);
        for (label, text, inst) in &funcs {
            let fr = match inst {
                Some(i) => self.frames[i].clone(),
                None => self.frames.values().find(|f| f.label == *label).unwrap().clone(),
            };
            let text = if self.optimize {
                let zp = |s: &str| self.zp_syms.contains(s);
                let volatile = |s: &str| self.at_syms.contains_key(s);
                let ctx = crate::opt::Ctx {
                    label,
                    f_size: fr.size - fr.tmp,
                    t_size: fr.tmp,
                    objects: &fr.objects,
                    ret_off: fr.ret_off,
                    ret_size: fr.ret_size,
                    abi: fr.abi(),
                    calls: &calls,
                    zp: &zp,
                    volatile: &volatile,
                };
                crate::opt::optimize(text, &ctx)
            } else {
                text.clone()
            };
            if inst.is_none() {
                // a package initializer that does nothing is left out
                let empty = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';') && !l.ends_with(':')).all(|l| l == "rts");
                if empty {
                    continue;
                }
                live_inits.push(label.clone());
            }
            code.push_str(&text);
        }
        // Assembly of the packages and of the runtime: a file is a list of
        // sections separated by lines starting with ;;; — the first one is
        // always part of the program, the others only if the program
        // refers to a name they define.
        let mut always = String::new();
        let mut sections: Vec<(String, Vec<String>, bool)> = vec![];
        let mut files: Vec<(String, &str)> = vec![];
        for &pid in order {
            if !self.active.contains(&pid) {
                continue;
            }
            for (name, text) in &self.p.pkgs[pid].asm {
                files.push((name.clone(), text.as_str()));
            }
        }
        for (name, text) in &files {
            for (k, sec) in text.split("
;;;").enumerate() {
                if k == 0 {
                    let _ = write!(always, "
; ---- {} ----
{}
", name, sec);
                } else {
                    sections.push((format!("
; ---- {} ----
;{}
", name, sec), section_names(sec), false));
                }
            }
        }
        code.push_str(&always);
        let mut rt_sections: Vec<(String, Vec<String>, bool)> = vec![];
        for sec in RUNTIME.split("
;;;") {
            // the registers of the runtime are always there
            let header = !sec.lines().any(|l| !l.starts_with(char::is_whitespace) && l.split(';').next().unwrap_or("").contains(':'));
            rt_sections.push((format!("{}
", sec), section_names(sec), header));
        }
        let mut runtime = String::new();
        loop {
            // (comments do not count as references)
            let scan: String = format!("{}{}", code, runtime).lines().map(|l| l.split(';').next().unwrap_or("")).collect::<Vec<_>>().join("
");
            let mut added = false;
            for (list, out) in [(&mut sections, &mut code), (&mut rt_sections, &mut runtime)] {
                let mut k = 0;
                while k < list.len() {
                    let (text, names, header) = &list[k];
                    if *header || names.iter().any(|l| has_word(&scan, l)) {
                        out.push_str(text);
                        list.remove(k);
                        added = true;
                    } else {
                        k += 1;
                    }
                }
            }
            if !added {
                break;
            }
        }
        // what the program refers to: without the comments, and without the
        // definitions of the runtime's registers
        let strip = |t: &str| -> String {
            t.lines().map(|l| l.split(';').next().unwrap_or("")).filter(|l| !(l.starts_with("rt_") && l.contains(" = $")) && !l.starts_with("zp_ptr")).collect::<Vec<_>>().join("
")
        };
        let all = format!("{}
{}", strip(&code), strip(&runtime));
        let uses_rt = ["rt_a", "rt_b", "rt_r", "rt_n", "rt_t", "rt_jvec"].iter().any(|r| has_word(&all, r));
        if uses_rt || self.uses_go {
            zp_top = zp_top.max(0x15);
        }
        let mut rt_bss: Vec<(String, u32)> = vec![];
        // variables that start as zero are not part of the file: they are
        // cleared when the program starts
        self.data.retain(|d| !zp_placed.contains(&d.label));
        self.bss.retain(|(l, _)| !zp_placed.contains(l));
        let is_zero = |d: &DataObj| d.align <= 1 && !d.bytes.is_empty() && d.bytes.iter().all(|b| b.is_empty() || b == "0" || b == "$00");
        let mut zero_size: u32 = self.data.iter().filter(|d| is_zero(d)).map(|d| d.bytes.len() as u32).sum();
        if zero_size < 16 {
            zero_size = 0;
        }
        let start = self.start_exit(&all, &live_inits, &mf.label, zp_top, zp_zero, &mut rt_bss, zero_size);

        let mut out = String::new();
        out.push_str(".syntax rat\n; generated by c64_go\n.platform c64\n.basicupstart rt_start\n\n");
        out.push_str(&self.equ);
        out.push_str(&zp_frames);
        out.push_str(&start);
        out.push_str(&runtime);
        out.push_str(&code);
        out.push_str("\n; ---- data ----\n");
        for d in &self.data {
            if zero_size > 0 && is_zero(d) {
                continue;
            }
            if d.align > 1 {
                let _ = writeln!(out, "        .align {}", d.align);
            }
            let _ = writeln!(out, "{}:", d.label);
            write_bytes(&mut out, &d.bytes);
        }
        out.push_str("\n; ---- bss (not part of the file) ----\n__bss = *\n");
        let mut off = 0;
        if zero_size > 0 {
            for d in self.data.iter().filter(|d| is_zero(d)) {
                let _ = writeln!(out, "{} = __bss + {}", d.label, off);
                off += d.bytes.len() as u32;
            }
        }
        for (l, n) in &rt_bss {
            let _ = writeln!(out, "{} = __bss + {}", l, off);
            off += n;
        }
        let _ = writeln!(out, "__frames = __bss + {}", off);
        off += frame_bss;
        out.push_str(&bss_frames);
        for (l, n) in &self.bss {
            let _ = writeln!(out, "{} = __bss + {}", l, off);
            off += n;
        }
        let _ = writeln!(out, "__bss_end = __bss + {}", off);
        out.push_str(".assert __bss_end <= $a000, \"c64_go: program and variables do not fit below $a000\"\n");
        for (addr, what) in &self.fixed_vars {
            let _ = writeln!(out, ".assert __bss_end <= ${:04x}, \"c64_go: program overlaps {} at ${:04x}\"", addr, what, addr);
        }
        self.fixed.sort_by_key(|f| f.addr);
        for (i, f) in self.fixed.iter().enumerate() {
            if i > 0 {
                let p = &self.fixed[i - 1];
                if p.addr + p.data.len() as u32 > f.addr {
                    return err(Pos::NONE, format!("{} at ${:04x} overlaps {} at ${:04x}", f.what, f.addr, p.what, p.addr));
                }
            }
            let _ = write!(out, "\n; ---- {} at ${:04x} ----\n", f.what, f.addr);
            let _ = writeln!(out, ".assert __bss_end <= ${:04x}, \"c64_go: program overlaps {} at ${:04x}\"", f.addr, f.what, f.addr);
            let _ = write!(out, ".org ${:04x}\n{}:\n", f.addr, f.label);
            let bs: Vec<String> = f.data.iter().map(|b| format!("${:02x}", b)).collect();
            write_bytes(&mut out, &bs);
        }
        Ok(out)
    }

    /// Offsets of the frames. A function's frame starts where the frames of
    /// all its callers end, so functions that are never active together
    /// share memory. Functions that run in interrupts, from assembly or as
    /// goroutines can interrupt anything: each of them and what it calls
    /// gets memory after everything before.
    fn layout(&self, main: &str, inits: &[String]) -> HashMap<String, u32> {
        let sizes: HashMap<String, u32> = self.frames.values().filter(|f| !f.asm).map(|f| (f.label.clone(), f.size)).collect();
        let mut offs: HashMap<String, u32> = HashMap::new();
        let mut extent = 0u32;
        let place = |root: &str, base: u32, offs: &mut HashMap<String, u32>, extent: &mut u32| {
            let mut work = vec![(root.to_string(), base)];
            while let Some((l, at)) = work.pop() {
                let cur = offs.get(&l).copied();
                if cur.is_some_and(|c| c >= at) {
                    continue;
                }
                offs.insert(l.clone(), at);
                let end = at + sizes.get(&l).copied().unwrap_or(0);
                *extent = (*extent).max(end);
                if let Some(cs) = self.callees.get(&l) {
                    let mut cs: Vec<&FrameInfo> = cs.iter().filter_map(|i| self.frames.get(i)).filter(|f| !f.asm).collect();
                    cs.sort_by(|a, b| a.label.cmp(&b.label));
                    for c in cs {
                        work.push((c.label.clone(), end));
                    }
                }
            }
        };
        for l in inits {
            place(l, 0, &mut offs, &mut extent);
        }
        place(main, 0, &mut offs, &mut extent);
        let mut roots: Vec<String> = self.addr_taken.iter().chain(self.threads.iter()).filter_map(|i| self.frames.get(i)).filter(|f| !f.asm).map(|f| f.label.clone()).collect();
        roots.sort();
        roots.dedup();
        for r in roots {
            let base = extent;
            place(&r, base, &mut offs, &mut extent);
        }
        offs
    }

    /// The addresses that the program text names: hardware registers.
    fn touched(&self, text: &str) -> HashSet<u32> {
        let mut t = HashSet::new();
        let b = text.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'$' {
                let mut j = i + 1;
                while j < b.len() && b[j].is_ascii_hexdigit() {
                    j += 1;
                }
                if j - i == 5 {
                    if let Ok(v) = u32::from_str_radix(&text[i + 1..j], 16) {
                        t.insert(v);
                    }
                }
                i = j;
            } else {
                i += 1;
            }
        }
        for (sym, (base, size)) in &self.at_syms {
            let mut from = 0;
            while let Some(k) = text[from..].find(sym.as_str()) {
                let at = from + k;
                let end = at + sym.len();
                from = end;
                let before = at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_');
                let after = end < b.len() && (b[end].is_ascii_alphanumeric() || b[end] == b'_');
                if before || after {
                    continue;
                }
                let rest = &text[end..];
                let line = rest.split('\n').next().unwrap_or("");
                let mut off = 0u32;
                if let Some(n) = line.strip_prefix('+') {
                    let digits: String = n.chars().take_while(|c| c.is_ascii_digit()).collect();
                    off = digits.parse().unwrap_or(0);
                }
                if line.contains(",x") || line.contains(",y") || line.contains(')') {
                    // indexed, or the address itself: any byte of the variable
                    for a in *base..*base + (*size).max(1) {
                        t.insert(a);
                    }
                } else {
                    t.insert(base + off);
                }
            }
        }
        t
    }

    /// rt_start and rt_exit: what is saved at the start and restored when
    /// the program returns to BASIC depends on what the program touches.
    #[allow(clippy::too_many_arguments)]
    fn start_exit(&self, text: &str, inits: &[String], main: &str, zp_top: u32, zp_zero: bool, bss: &mut Vec<(String, u32)>, zero: u32) -> String {
        let t = self.touched(text);
        let any = |a: &[u32]| a.iter().any(|x| t.contains(x));
        let vic = any(&[0xd011, 0xd016, 0xd018, 0xdd00, 0xd015]) || has_word(text, "mem__Poke");
        let sid = (0xd400..=0xd418).any(|a| t.contains(&a));
        let irq = any(&[0x0314, 0x0315, 0xd01a]) || self.uses_go;
        let port = text.lines().any(|l| matches!(l.trim(), "sta $01" | "stx $01" | "sty $01" | "inc $01" | "dec $01"));
        let sp = has_word(text, "rt_exit") || self.uses_go;
        let zpn = if zp_top >= 2 { zp_top - 1 } else { 0 };
        let mut s = String::from("\nrt_start:\n");
        if has_word(text, "rt_go") {
            for (l, n) in [("rt_gsp", 4), ("rt_gcur", 1), ("rt_gold", 2)] {
                bss.push((l.into(), n));
            }
            // no goroutines yet: rt_go installs the switch on its first call
            s.push_str("        lda #0\n        sta rt_gold+1\n");
        }
        let mut e = String::new();
        let mut saved: Vec<(&str, &str)> = vec![];
        if zpn > 0 {
            bss.push(("rt_zpsave".into(), zpn));
            let _ = writeln!(s, "        ldx #{}", zpn);
            s.push_str("@save:  lda $01,x\n        sta rt_zpsave-1,x\n");
            if zp_zero {
                // variables in the zero page start as zero
                s.push_str("        lda #0\n        sta $01,x\n");
            }
            s.push_str("        dex\n        bne @save\n");
        }
        if sp {
            bss.push(("rt_sp".into(), 1));
            s.push_str("        tsx\n        stx rt_sp\n");
            e.push_str("        ldx rt_sp\n        txs\n");
        }
        if irq {
            e.push_str("        sei\n");
            saved.push(("$0314", "rt_irqsave"));
            saved.push(("$0315", "rt_irqsave+1"));
            bss.push(("rt_irqsave".into(), 2));
        }
        if port {
            saved.push(("$01", "rt_port"));
            bss.push(("rt_port".into(), 1));
        }
        if vic {
            for (r, l) in [("$dd00", "rt_dd00"), ("$d018", "rt_d018"), ("$d011", "rt_d011"), ("$d016", "rt_d016"), ("$d015", "rt_d015")] {
                saved.push((r, l));
                bss.push((l.into(), 1));
            }
        }
        for (r, l) in &saved {
            let _ = writeln!(s, "        lda {}\n        sta {}", r, l);
            let _ = writeln!(e, "        lda {}\n        sta {}", l, r);
        }
        if irq {
            e.push_str("        lda #0\n        sta $d01a\n        lda #$ff\n        sta $d019\n        lda #$81\n        sta $dc0d\n");
        }
        if sid {
            e.push_str("        lda #0\n        sta $d404\n        sta $d40b\n        sta $d412\n        sta $d418\n");
        }
        if irq {
            e.push_str("        cli\n");
        }
        if zpn > 0 {
            let _ = writeln!(e, "        ldx #{}", zpn);
            e.push_str("@rest:  lda rt_zpsave-1,x\n        sta $01,x\n        dex\n        bne @rest\n");
        }
        if zero > 0 && zero <= 255 {
            let _ = writeln!(s, "        lda #0\n        ldx #{}\n@zero:  sta __bss-1,x\n        dex\n        bne @zero", zero);
        } else if zero > 0 {
            // whole pages from the top down, then the rest of the first page
            let _ = writeln!(s, "        lda #<__bss\n        sta zp_ptr0\n        lda #>(__bss+{})\n        sta zp_ptr0+1", zero & !0xff);
            let _ = writeln!(s, "        lda #0\n        ldx #{}\n        ldy #{}", (zero >> 8) + 1, zero & 0xff);
            s.push_str("        beq @zpage\n@zero:  dey\n        sta (zp_ptr0),y\n        bne @zero\n@zpage: dec zp_ptr0+1\n        dex\n        bne @zero\n");
        }
        for l in inits {
            let _ = writeln!(s, "        jsr {}", l);
        }
        if e.is_empty() {
            // nothing to restore: main returns to BASIC itself
            let _ = writeln!(s, "        jmp {}\nrt_exit:\n        rts", main);
        } else {
            let _ = writeln!(s, "        jsr {}", main);
            s.push_str("; rt_exit returns to BASIC from anywhere (also from sys.Exit).\nrt_exit:\n");
            s.push_str(&e);
            s.push_str("        rts\n");
        }
        s
    }

    fn check_recursion(&self) -> Result<()> {
        let mut state: HashMap<String, u8> = HashMap::new();
        fn visit(g: &Gen, l: &str, state: &mut HashMap<String, u8>, stack: &mut Vec<String>) -> Option<Vec<String>> {
            state.insert(l.to_string(), 1);
            stack.push(l.to_string());
            if let Some(cs) = g.callees.get(l) {
                let mut cs: Vec<String> = cs.iter().filter_map(|i| g.frames.get(i)).filter(|f| !f.asm).map(|f| f.label.clone()).collect();
                cs.sort();
                for c in cs {
                    match state.get(&c) {
                        Some(1) => {
                            let start = stack.iter().position(|s| *s == c).unwrap();
                            let mut cyc = stack[start..].to_vec();
                            cyc.push(c);
                            return Some(cyc);
                        }
                        Some(_) => {}
                        None => {
                            if let Some(c) = visit(g, &c, state, stack) {
                                return Some(c);
                            }
                        }
                    }
                }
            }
            stack.pop();
            state.insert(l.to_string(), 2);
            None
        }
        let mut labels: Vec<String> = self.callees.keys().cloned().collect();
        labels.sort();
        for l in labels {
            if !state.contains_key(&l) {
                if let Some(c) = visit(self, &l, &mut state, &mut vec![]) {
                    let names: Vec<String> = c.iter().map(|l| l.replace("__", ".")).collect();
                    return err(Pos::NONE, format!("recursion is not supported (static frames): {}", names.join(" -> ")));
                }
            }
        }
        Ok(())
    }

    fn reach(&self, from: &[String]) -> HashSet<String> {
        let mut seen = HashSet::new();
        let mut work: Vec<String> = from.to_vec();
        while let Some(l) = work.pop() {
            if !seen.insert(l.clone()) {
                continue;
            }
            if let Some(cs) = self.callees.get(&l) {
                for i in cs {
                    if let Some(f) = self.frames.get(i) {
                        if !f.asm {
                            work.push(f.label.clone());
                        }
                    }
                }
            }
        }
        seen
    }

    fn check_shared(&mut self, main_inst: InstId, inits: &[String]) {
        let mut roots: Vec<String> = inits.to_vec();
        roots.push(self.frames[&main_inst].label.clone());
        let main_set = self.reach(&roots);
        let mut handlers: Vec<String> = self.addr_taken.iter().chain(self.go_targets.iter()).filter_map(|i| self.frames.get(i)).map(|f| f.label.clone()).collect();
        handlers.sort();
        handlers.dedup();
        for h in handlers {
            let mut shared: Vec<String> = self.reach(std::slice::from_ref(&h)).into_iter().filter(|l| main_set.contains(l)).collect();
            shared.sort();
            if !shared.is_empty() {
                self.warnings.push(format!(
                    "{} is used as a function value or goroutine and shares {} with the main program; if it runs in an interrupt or as a goroutine, the static frames of these functions can be overwritten (call them with interrupts disabled, sys.Sei/sys.Cli, or from one side only)",
                    h,
                    shared.join(", ")
                ));
            }
        }
    }

    // ---- constant folding of package-level initializers ----

    fn fold(&mut self, body: &Body, e: &Expr, t: TypeId) -> Option<Vec<String>> {
        let size = self.p.size(t) as usize;
        let info = body.info.get(&e.id)?;
        if let Some(v) = &info.val {
            let o = self.const_op(&v.clone(), t);
            return Some((0..size as u32).map(|i| o.data(i)).collect());
        }
        match &e.kind {
            ExprKind::Paren(x) => self.fold(body, x, t),
            ExprKind::Ident(_) | ExprKind::Selector(..) => match &info.kind {
                Kind::Nil => Some(vec!["0".into(); size]),
                Kind::Func(i) => {
                    let i = *i;
                    let f = self.frame(i);
                    self.addr_taken.insert(i);
                    let o = Opnd::sym(&f.label, 0);
                    Some((0..2).map(|k| o.data(k)).collect())
                }
                _ => None,
            },
            ExprKind::Composite { elts, .. } => {
                let ct = info.ty;
                let mut bytes = vec!["0".to_string(); size];
                match self.p.types.under_type(ct).clone() {
                    Type::Struct(fields) => {
                        for (k, el) in elts.iter().enumerate() {
                            let idx = match &el.key {
                                Some(key) => match body.sels.get(&key.id) {
                                    Some(Sel::Field(s)) => s[0].index,
                                    _ => return None,
                                },
                                None => k,
                            };
                            let off = self.p.types.field_offset(ct, idx) as usize;
                            let b = self.fold(body, &el.value, fields[idx].ty)?;
                            bytes[off..off + b.len()].clone_from_slice(&b);
                        }
                        Some(bytes)
                    }
                    Type::Array(_, et) => {
                        let es = self.p.size(et) as usize;
                        let mut next = 0usize;
                        for el in elts {
                            if let Some(k) = &el.key {
                                next = body.info.get(&k.id)?.val.as_ref()?.int()? as usize;
                            }
                            let b = self.fold(body, &el.value, et)?;
                            bytes[next * es..next * es + es].clone_from_slice(&b);
                            next += 1;
                        }
                        Some(bytes)
                    }
                    Type::Slice(et) => {
                        let es = self.p.size(et) as usize;
                        let mut n = 0usize;
                        let mut next = 0usize;
                        let mut items = vec![];
                        for el in elts {
                            if let Some(k) = &el.key {
                                next = body.info.get(&k.id)?.val.as_ref()?.int()? as usize;
                            }
                            items.push((next, self.fold(body, &el.value, et)?));
                            next += 1;
                            n = n.max(next);
                        }
                        let l = self.unique("lit");
                        let d = self.new_data(&l, (n * es) as u32, 0);
                        for (i, b) in items {
                            self.data[d].bytes[i * es..i * es + es].clone_from_slice(&b);
                        }
                        let h = Opnd::parts(vec![Opnd::sym(&l, 0), Opnd::imm(n as i128, 2), Opnd::imm(n as i128, 2)]);
                        Some((0..6).map(|i| h.data(i)).collect())
                    }
                    _ => None,
                }
            }
            ExprKind::Unary("&", x) => {
                let x = strip_paren(x);
                if let ExprKind::Composite { .. } = x.kind {
                    let xt = body.info.get(&x.id)?.ty;
                    let b = self.fold(body, x, xt)?;
                    let l = self.unique("lit");
                    let d = self.new_data(&l, b.len() as u32, 0);
                    self.data[d].bytes = b;
                    let o = Opnd::sym(&l, 0);
                    return Some((0..2).map(|k| o.data(k)).collect());
                }
                let a = self.static_addr(body, x)?;
                Some((0..2).map(|k| a.data(k)).collect())
            }
            ExprKind::Slice { x, lo, hi, max } => {
                let xt = body.info.get(&x.id)?.ty;
                let (base, len, es) = match self.p.types.under_type(xt).clone() {
                    Type::Array(n, et) => (self.static_addr(body, x)?, n as i128, self.p.size(et)),
                    _ => return None,
                };
                let c = |_g: &Gen, b: &Option<Box<Expr>>, d: i128| -> Option<i128> {
                    match b {
                        None => Some(d),
                        Some(b) => body.info.get(&b.id)?.val.as_ref()?.int(),
                    }
                };
                let l = c(self, lo, 0)?;
                let h = c(self, hi, len)?;
                let m = c(self, max, len)?;
                let a = Amode { base, off: (l * es as i128) as i32, idx: None, idx_signed: false, scale: 1, limit: 0 }.const_addr();
                let o = Opnd::parts(vec![a, Opnd::imm(h - l, 2), Opnd::imm(m - l, 2)]);
                Some((0..6).map(|i| o.data(i)).collect())
            }
            _ => None,
        }
    }

    /// The address of a global (or field/element of one) as a constant.
    fn static_addr(&mut self, body: &Body, e: &Expr) -> Option<Opnd> {
        let e = strip_paren(e);
        let info = body.info.get(&e.id)?;
        match &e.kind {
            ExprKind::Ident(_) | ExprKind::Selector(..) if matches!(info.kind, Kind::Var(_)) => {
                let Kind::Var(v) = info.kind else { return None };
                if !self.p.vars[v].global {
                    return None;
                }
                let g = self.global(v);
                Some(g.address())
            }
            ExprKind::Selector(x, _) => match body.sels.get(&e.id) {
                Some(Sel::Field(steps)) if steps.iter().all(|s| !s.deref) => {
                    let mut a = self.static_addr(body, x)?;
                    for s in steps {
                        a.off += self.p.types.field_offset(s.strukt, s.index) as i32;
                    }
                    Some(a)
                }
                _ => None,
            },
            ExprKind::Index(x, idx) => {
                let xt = body.info.get(&x.id)?.ty;
                if !matches!(self.p.types.under_type(xt), Type::Array(..)) {
                    return None;
                }
                let k = body.info.get(&idx[0].id)?.val.as_ref()?.int()?;
                let es = self.p.size(info.ty);
                let mut a = self.static_addr(body, x)?;
                a.off += (k * es as i128) as i32;
                Some(a)
            }
            _ => None,
        }
    }

    // ---- functions ----

    fn gen_package_init(&mut self, pid: PkgId, label: &str) -> Result<()> {
        let body = self.p.pkgs[pid].init_body.clone();
        let fi = FrameInfo { label: label.to_string(), asm: false, param_offs: vec![], arg_bytes: 0, ret_off: 0, ret_size: 0, size: 0, tmp: 0, objects: vec![] };
        let mut f = F::new(self, body, fi, None, true);
        let _ = writeln!(f.w, "\n; ---- {} init ----\n{}:", f.g.p.pkgs[pid].path, label);
        for gi in f.g.p.pkgs[pid].inits.clone() {
            f.tmp = 0;
            if gi.vars.len() == gi.values.len() {
                for (v, e) in gi.vars.iter().zip(&gi.values) {
                    f.tmp = 0;
                    f.comment(e.pos);
                    match v {
                        Some(v) if f.g.folded.contains_key(v) => {}
                        Some(v) => {
                            let dst = f.g.global(*v);
                            f.val_into(e, &dst)?;
                        }
                        None => {
                            f.discard(e)?;
                        }
                    }
                }
            } else {
                let t = f.call(&gi.values[0])?.unwrap();
                let tt = f.info(&gi.values[0]).ty;
                for (k, v) in gi.vars.iter().enumerate() {
                    if let Some(v) = v {
                        let off = f.g.p.types.tuple_offset(tt, k);
                        let dst = f.g.global(*v);
                        let n = dst.size;
                        f.copy(&dst, &t.shift(off, n), n);
                    }
                }
            }
        }
        for i in f.g.p.pkgs[pid].init_funcs.clone() {
            let fr = f.g.frame(i);
            f.note_call(i);
            f.ins(format!("jsr {}", fr.label));
        }
        f.ins("rts");
        let (fr, code) = f.finish();
        self.frames.insert(usize::MAX - pid, fr.clone());
        self.callees.entry(fr.label.clone()).or_default();
        self.funcs_out.push((fr.label.clone(), code, None));
        Ok(())
    }

    fn gen_func(&mut self, i: InstId) -> Result<()> {
        let inst = &self.p.insts[i];
        let body = inst.body.clone().unwrap();
        let fi = self.frames[&i].clone();
        let name = {
            let f = &self.p.funcs[inst.func];
            format!("{}.{}", self.p.pkgs[f.pkg].path, f.name)
        };
        let mut f = F::new(self, body.clone(), fi.clone(), Some(i), false);
        let _ = writeln!(f.w, "\n; ---- {} ----\n{}:", name, fi.label);
        // parameters and results are at fixed frame offsets
        for (k, v) in body.params.iter().enumerate() {
            let sz = f.g.p.size(f.g.p.vars[*v].ty);
            f.vars.insert(*v, Opnd::mem(&format!("{}__f", fi.label), fi.param_offs[k] as i32, sz));
        }
        for (k, v) in body.params.iter().enumerate() {
            let sz = f.g.p.size(f.g.p.vars[*v].ty);
            f.objects.push((false, fi.param_offs[k], sz));
        }
        let mut off = fi.ret_off;
        for v in &body.results {
            let sz = f.g.p.size(f.g.p.vars[*v].ty);
            let o = Opnd::mem(&format!("{}__f", fi.label), off as i32, sz);
            f.vars.insert(*v, o.clone());
            f.rets.push(o);
            f.objects.push((false, off, sz));
            off += sz;
        }
        f.frame_size = fi.arg_bytes + fi.ret_size;
        // arguments that arrive in registers
        let regs = ["sta", "stx", "sty"];
        for k in 0..fi.arg_regs() {
            f.ins(format!("{} {}", regs[k as usize], sym_expr(&format!("{}__f", fi.label), k as i32)));
        }
        if body.named_results {
            for r in f.rets.clone() {
                f.zero(&r, r.size);
            }
        }
        let decl = f.g.p.func_decl(f.g.p.insts[i].func).clone();
        if let Some(b) = &decl.body {
            f.find_escaping(&b.stmts);
            f.stmts(&b.stmts)?;
        }
        f.ret();
        let (fr, code) = f.finish();
        self.funcs_out.push((fr.label.clone(), code, Some(i)));
        self.frames.insert(i, fr);
        Ok(())
    }
}


/// The names a section of assembly defines: labels and equates.
fn section_names(sec: &str) -> Vec<String> {
    let mut names = vec![];
    for l in sec.lines() {
        let l = l.split(';').next().unwrap_or("");
        if l.starts_with(char::is_whitespace) || l.starts_with('@') || l.starts_with('.') {
            continue;
        }
        let name: String = l.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let rest = l[name.len()..].trim_start();
        if is_ident(&name) && (rest.starts_with(':') || rest.starts_with('=')) {
            names.push(name);
        }
    }
    names
}

fn is_ident(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !s.starts_with(|c: char| c.is_ascii_digit())
}

/// How often the text contains the name as a whole word.
fn count_word(text: &str, name: &str) -> usize {
    let b = text.as_bytes();
    let mut from = 0;
    let mut n = 0;
    while let Some(k) = text[from..].find(name) {
        let at = from + k;
        let end = at + name.len();
        let before = at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_');
        let after = end < b.len() && (b[end].is_ascii_alphanumeric() || b[end] == b'_');
        if !before && !after {
            n += 1;
        }
        from = end;
    }
    n
}

/// Whether the text contains the name as a whole word.
fn has_word(text: &str, name: &str) -> bool {
    let b = text.as_bytes();
    let mut from = 0;
    while let Some(k) = text[from..].find(name) {
        let at = from + k;
        let end = at + name.len();
        let before = at > 0 && (b[at - 1].is_ascii_alphanumeric() || b[at - 1] == b'_');
        let after = end < b.len() && (b[end].is_ascii_alphanumeric() || b[end] == b'_');
        if !before && !after {
            return true;
        }
        from = end;
    }
    false
}

fn write_bytes(w: &mut String, bytes: &[String]) {
    let zero = |b: &String| b.is_empty() || b == "$00" || b == "0";
    let mut i = 0;
    while i < bytes.len() {
        let mut j = i;
        while j < bytes.len() && zero(&bytes[j]) {
            j += 1;
        }
        if j - i >= 8 || (j == bytes.len() && j > i) {
            let _ = writeln!(w, "        .fill {}, 0", j - i);
            i = j;
            continue;
        }
        let end = (i + 16).min(bytes.len());
        let parts: Vec<String> = bytes[i..end].iter().map(|b| if b.is_empty() { "0".to_string() } else { b.clone() }).collect();
        let _ = writeln!(w, "        .byte {}", parts.join(", "));
        i = end;
    }
}

// ===========================================================================

struct Loop {
    label: Option<String>,
    brk: String,
    cont: Option<String>,
}

#[allow(dead_code)]
pub struct F<'g, 'a> {
    g: &'g mut Gen<'a>,
    body: Rc<Body>,
    fi: FrameInfo,
    inst: Option<InstId>,
    w: String,
    vars: HashMap<VarId, Opnd>,
    rets: Vec<Opnd>,
    frame_size: u32,
    tmp: u32,
    tmp_max: u32,
    nlab: u32,
    loops: Vec<Loop>,
    pending_label: Option<String>,
    last_line: String,
    is_init: bool,
    fallthrough: Vec<Option<String>>,
    objects: Vec<(bool, u32, u32)>,
    /// locals whose address is taken: they get storage of their own
    escaping: HashSet<VarId>,
    /// 16-bit loop counters that stay in 0..=255: one byte in memory
    narrow: HashSet<VarId>,
}

impl<'g, 'a> F<'g, 'a> {
    fn new(g: &'g mut Gen<'a>, body: Rc<Body>, fi: FrameInfo, inst: Option<InstId>, is_init: bool) -> F<'g, 'a> {
        F {
            g,
            body,
            fi,
            inst,
            w: String::new(),
            vars: HashMap::new(),
            rets: vec![],
            frame_size: 0,
            tmp: 0,
            tmp_max: 0,
            nlab: 0,
            loops: vec![],
            pending_label: None,
            last_line: String::new(),
            is_init,
            fallthrough: vec![],
            objects: vec![],
            escaping: HashSet::new(),
            narrow: HashSet::new(),
        }
    }

    fn finish(self) -> (FrameInfo, String) {
        let mut fi = self.fi.clone();
        fi.size = self.frame_size + self.tmp_max;
        fi.tmp = self.tmp_max;
        fi.objects = self.objects;
        (fi, self.w)
    }

    // ---- emission ----

    fn ins(&mut self, s: impl AsRef<str>) {
        self.w.push_str("        ");
        self.w.push_str(s.as_ref());
        self.w.push('\n');
    }

    fn label(&mut self, l: &str) {
        let _ = writeln!(self.w, "{}:", l);
    }

    fn new_label(&mut self) -> String {
        self.nlab += 1;
        format!("{}__l{}", self.fi.label, self.nlab)
    }

    fn comment(&mut self, pos: Pos) {
        if pos.file == u32::MAX {
            return;
        }
        let s = self.g.p.files.pos(pos);
        if s != self.last_line {
            let _ = writeln!(self.w, "; {}", s);
            self.last_line = s;
        }
    }

    fn frame_label(&self) -> String {
        format!("{}__f", self.fi.label)
    }

    fn alloc(&mut self, size: u32) -> Opnd {
        let o = Opnd::mem(&self.frame_label(), self.frame_size as i32, size);
        self.objects.push((false, self.frame_size, size));
        self.frame_size += size;
        o
    }

    fn temp(&mut self, size: u32) -> Opnd {
        let o = Opnd::mem(&format!("{}__t", self.fi.label), self.tmp as i32, size);
        self.objects.push((true, self.tmp, size));
        self.tmp += size;
        self.tmp_max = self.tmp_max.max(self.tmp);
        o
    }

    /// Storage for one allocation site (new, &T{}, make): a BSS block, or
    /// data in package initializers.
    fn storage(&mut self, size: u32) -> Opnd {
        let l = self.g.unique(&format!("{}__h", self.fi.label));
        if self.is_init {
            self.g.new_data(&l, size, 0);
        } else {
            self.g.bss.push((l.clone(), size));
        }
        Opnd::mem(&l, 0, size)
    }

    fn note_call(&mut self, i: InstId) {
        let l = self.fi.label.clone();
        self.g.callees.entry(l).or_default().insert(i);
    }

    fn info(&self, e: &Expr) -> Info {
        match self.body.info.get(&e.id) {
            Some(i) => i.clone(),
            None => Info { ty: self.g.p.types.basic(Basic::Invalid), val: None, kind: Kind::Value },
        }
    }

    fn ty(&self, e: &Expr) -> TypeId {
        self.info(e).ty
    }

    fn size(&self, t: TypeId) -> u32 {
        self.g.p.size(t)
    }

    fn signed(&self, t: TypeId) -> bool {
        self.g.p.types.is_signed(t)
    }

    fn var_loc(&mut self, v: VarId) -> Opnd {
        if self.g.p.vars[v].global {
            return self.g.global(v);
        }
        if let Some(o) = self.vars.get(&v) {
            return o.clone();
        }
        let ty = self.g.p.vars[v].ty;
        let sz = if self.narrow.contains(&v) { 1 } else { self.size(ty) };
        let big = match self.g.p.types.under_type(ty) {
            Type::Array(..) => sz > 4,
            Type::Struct(_) => sz > 8,
            _ => false,
        };
        let o = if big || self.escaping.contains(&v) {
            let l = self.g.unique(&format!("{}__h", self.fi.label));
            self.g.bss.push((l.clone(), sz));
            Opnd::mem(&l, 0, sz)
        } else {
            self.alloc(sz)
        };
        self.vars.insert(v, o.clone());
        o
    }

    fn is_narrow(&self, e: &Expr) -> bool {
        if self.narrow.is_empty() {
            return false;
        }
        match (&strip_paren(e).kind, self.info(e).kind) {
            (ExprKind::Ident(_), Kind::Var(v)) => self.narrow.contains(&v),
            _ => false,
        }
    }

    /// The size of what an assignment to e writes.
    fn lsize(&self, e: &Expr) -> u32 {
        if self.is_narrow(e) {
            1
        } else {
            self.size(self.ty(e))
        }
    }

    /// for i := c0; i < c1; i++ with a 16-bit counter that the body does
    /// not change and that stays in 0..=255: the counter is kept in one
    /// byte (its high byte is always 0).
    fn narrow_counter(&mut self, init: Option<&Stmt>, cond: Option<&Expr>, post: Option<&Stmt>, body: &Block) {
        let (Some(Stmt::Assign { lhs, op: ":=", rhs, .. }), Some(cond), Some(post)) = (init, cond, post) else { return };
        if lhs.len() != 1 || rhs.len() != 1 {
            return;
        }
        let Kind::Var(v) = self.info(&lhs[0]).kind else { return };
        let ty = self.g.p.vars[v].ty;
        // (a named type could have methods that take the counter's address)
        if self.g.p.vars[v].global || self.size(ty) != 2 || !matches!(self.g.p.types.get(ty), Type::Basic(b) if b.is_integer()) {
            return;
        }
        let konst = |f: &Self, e: &Expr| f.info(e).val.and_then(|x| x.int());
        let is_v = |f: &Self, e: &Expr| matches!((&strip_paren(e).kind, f.info(e).kind), (ExprKind::Ident(_), Kind::Var(w)) if w == v);
        let Some(start) = konst(self, &rhs[0]) else { return };
        let ExprKind::Binary(cop, cx, cy) = &strip_paren(cond).kind else { return };
        if !is_v(self, cx) {
            return;
        }
        let Some(bound) = konst(self, cy) else { return };
        // the step: positive counts up
        let step = match post {
            Stmt::IncDec { x, inc, .. } if is_v(self, x) => {
                if *inc {
                    1
                } else {
                    -1
                }
            }
            Stmt::Assign { lhs, op, rhs, .. } if lhs.len() == 1 && rhs.len() == 1 && is_v(self, &lhs[0]) && (*op == "+=" || *op == "-=") => match konst(self, &rhs[0]) {
                Some(k) if k > 0 => {
                    if *op == "+=" {
                        k
                    } else {
                        -k
                    }
                }
                _ => return,
            },
            _ => return,
        };
        // the largest and smallest value the counter can get
        let ok = match *cop {
            "<" => step > 0 && bound - 1 + step <= 255,
            "<=" => step > 0 && bound + step <= 255,
            "!=" => (step == 1 && start <= bound && bound <= 255) || (step == -1 && start >= bound && bound >= 0),
            ">" => step < 0 && bound + 1 + step >= 0,
            ">=" => step < 0 && bound + step >= 0,
            _ => false,
        };
        if !ok || !(0..=255).contains(&start) || !(0..=255).contains(&bound) || self.escaping.contains(&v) || self.vars.contains_key(&v) {
            return;
        }
        // the body must leave the counter alone
        let mut written = false;
        walk_lhs(&body.stmts, &mut |e: &Expr| {
            if is_v(self, e) {
                written = true;
            }
        });
        if !written {
            self.narrow.insert(v);
        }
    }

    /// The local variable that an addressable expression is part of.
    fn root_var(&self, e: &Expr) -> Option<VarId> {
        let e = strip_paren(e);
        match &e.kind {
            ExprKind::Ident(_) => match self.info(e).kind {
                Kind::Var(v) if !self.g.p.vars[v].global => Some(v),
                _ => None,
            },
            ExprKind::Selector(x, _) => match self.body.sels.get(&e.id) {
                Some(Sel::Field(steps)) if steps.iter().all(|s| !s.deref) => self.root_var(x),
                _ => None,
            },
            ExprKind::Index(x, _) => match self.g.p.types.under_type(self.ty(x)) {
                Type::Array(..) => self.root_var(x),
                _ => None,
            },
            _ => None,
        }
    }

    /// Finds the locals whose address is taken with & or by slicing: a
    /// pointer to them may be used after the function has returned, when
    /// its frame belongs to another function.
    fn find_escaping(&mut self, stmts: &[Stmt]) {
        let mut found = vec![];
        walk_stmts(stmts, &mut |e: &Expr| match &e.kind {
            ExprKind::Unary("&", x) => found.push((**x).clone()),
            ExprKind::Slice { x, .. } => found.push((**x).clone()),
            _ => {}
        });
        for x in found {
            let slice_of_array = matches!(self.g.p.types.under_type(self.ty(&x)), Type::Array(..));
            let amp = !matches!(strip_paren(&x).kind, ExprKind::Composite { .. });
            if slice_of_array || amp {
                if let Some(v) = self.root_var(&x) {
                    self.escaping.insert(v);
                }
            }
        }
    }

    /// Returns: the results go to A, X, Y when they fit.
    fn ret(&mut self) {
        let n = self.fi.ret_regs();
        if n > 0 {
            let r = Opnd::mem(&self.frame_label(), self.fi.ret_off as i32, n);
            let regs = ["lda", "ldx", "ldy"];
            for k in (0..n).rev() {
                self.ins(format!("{} {}", regs[k as usize], r.addr(k)));
            }
        }
        self.ins("rts");
    }

    // ---- data movement (ported from the Go implementation) ----

    fn copy(&mut self, dst: &Opnd, src: &Opnd, n: u32) {
        // (a hardware register is read and written even if it is the same one:
        // that acknowledges an interrupt)
        if n == 0 || (dst.same(src) && dst.size == src.size && !self.volatile(dst)) {
            return;
        }
        if n > 16 && src.kind == K::Mem {
            self.copy_loop(dst, src, n);
            return;
        }
        if n > 16 && src.is_zero() {
            self.zero(dst, n);
            return;
        }
        let mut last = String::new();
        for i in 0..n {
            let s = src.b(i);
            if s != last {
                self.ins(format!("lda {}", s));
                last = s;
            }
            self.ins(format!("sta {}", dst.addr(i)));
            if src.kind == K::Mem {
                last.clear();
            }
        }
    }

    /// Whether the operand is a hardware register (//c64:at, or an address).
    fn volatile(&self, o: &Opnd) -> bool {
        o.kind == K::Mem && (o.sym.starts_with('$') || self.g.at_syms.contains_key(&o.sym))
    }

    fn copy_loop(&mut self, dst: &Opnd, src: &Opnd, n: u32) {
        if n > 256 {
            self.set_ptr("zp_ptr0", &src.address());
            self.set_ptr("zp_ptr1", &dst.address());
            self.copy(&Opnd::mem("rt_n", 0, 2), &Opnd::imm(n as i128, 2), 2);
            self.ins("jsr rt_memcpy");
            return;
        }
        let l = self.new_label();
        self.ins("ldx #0");
        self.label(&l);
        self.ins(format!("lda {},x", src.addr(0)));
        self.ins(format!("sta {},x", dst.addr(0)));
        self.ins("inx");
        self.ins(format!("cpx #${:02x}", n & 0xff));
        self.ins(format!("bne {}", l));
    }

    fn zero(&mut self, dst: &Opnd, n: u32) {
        if n == 0 {
        } else if n <= 16 {
            self.ins("lda #0");
            for i in 0..n {
                self.ins(format!("sta {}", dst.addr(i)));
            }
        } else if n <= 256 {
            let l = self.new_label();
            self.ins("lda #0");
            self.ins("ldx #0");
            self.label(&l);
            self.ins(format!("sta {},x", dst.addr(0)));
            self.ins("inx");
            self.ins(format!("cpx #${:02x}", n & 0xff));
            self.ins(format!("bne {}", l));
        } else {
            self.set_ptr("zp_ptr1", &dst.address());
            self.copy(&Opnd::mem("rt_n", 0, 2), &Opnd::imm(n as i128, 2), 2);
            self.ins("jsr rt_memzero");
        }
    }

    fn set_ptr(&mut self, zp: &str, v: &Opnd) {
        self.copy(&Opnd::mem(zp, 0, 2), v, 2);
    }

    fn extend(&mut self, dst: &Opnd, dn: u32, src: &Opnd, sn: u32, signed: bool) {
        let m = dn.min(sn);
        self.copy(dst, src, m);
        if dn <= m {
            return;
        }
        if !signed {
            self.ins("lda #0");
            for i in m..dn {
                self.ins(format!("sta {}", dst.addr(i)));
            }
            return;
        }
        if let Some(v) = src.imm_byte(sn - 1) {
            let fill = if v & 0x80 != 0 { 0xff } else { 0 };
            self.ins(format!("lda #${:02x}", fill));
            for i in m..dn {
                self.ins(format!("sta {}", dst.addr(i)));
            }
            return;
        }
        let l = self.new_label();
        self.ins("ldx #0");
        self.ins(format!("lda {}", src.b(sn - 1)));
        self.ins(format!("bpl {}", l));
        self.ins("dex");
        self.label(&l);
        for i in m..dn {
            self.ins(format!("stx {}", dst.addr(i)));
        }
    }

    fn widen(&mut self, src: &Opnd, signed: bool, n: u32) -> Opnd {
        if src.size >= n {
            return src.shift(0, n);
        }
        if !signed {
            return src.clone(); // reads beyond size are zero
        }
        if src.kind == K::Imm {
            let v = src.imm_byte(src.size - 1).unwrap();
            let mut o = src.clone();
            o.neg = v & 0x80 != 0;
            o.size = n;
            return o;
        }
        let t = self.temp(n);
        self.extend(&t, n, src, src.size, true);
        t
    }

    fn br(&mut self, mn: &str, target: &str) {
        let inv = match mn {
            "beq" => "bne",
            "bne" => "beq",
            "bcc" => "bcs",
            "bcs" => "bcc",
            "bmi" => "bpl",
            "bpl" => "bmi",
            "bvc" => "bvs",
            _ => "bvc",
        };
        let skip = self.new_label();
        self.ins(format!("{} {}", inv, skip));
        self.ins(format!("jmp {}", target));
        self.label(&skip);
    }

    fn add(&mut self, dst: &Opnd, x: &Opnd, y: &Opnd, n: u32) {
        let (x, y) = if x.is_const() && !y.is_const() { (y, x) } else { (x, y) };
        if let (Some(a), Some(b)) = (Self::imm_value(x, n), Self::imm_value(y, n)) {
            self.copy(dst, &Opnd::imm(a.wrapping_add(b) as i128, n), n);
            return;
        }
        if self.step(dst, x, y, n, true) {
            return;
        }
        self.ins("clc");
        for i in 0..n {
            self.ins(format!("lda {}", x.b(i)));
            self.ins(format!("adc {}", y.b(i)));
            self.ins(format!("sta {}", dst.addr(i)));
        }
    }

    /// x += c and x -= c in place, for a constant below 256: inc and dec,
    /// or one addition and a carry into the high byte.
    fn step(&mut self, dst: &Opnd, x: &Opnd, y: &Opnd, n: u32, add: bool) -> bool {
        if !(dst.same(x) && dst.size >= n && x.size >= n) || n > 2 || y.kind != K::Imm {
            return false;
        }
        let (Some(c), hi) = (y.imm_byte(0), y.imm_byte(1)) else { return false };
        if n == 2 && hi != Some(0) {
            return false;
        }
        if c == 0 {
            return true;
        }
        if c == 1 && n == 1 {
            self.ins(format!("{} {}", if add { "inc" } else { "dec" }, dst.addr(0)));
            return true;
        }
        if c == 1 && add {
            let l = self.new_label();
            self.ins(format!("inc {}", dst.addr(0)));
            self.ins(format!("bne {}", l));
            self.ins(format!("inc {}", dst.addr(1)));
            self.label(&l);
            return true;
        }
        self.ins(if add { "clc" } else { "sec" });
        self.ins(format!("lda {}", dst.addr(0)));
        self.ins(format!("{} #${:02x}", if add { "adc" } else { "sbc" }, c));
        self.ins(format!("sta {}", dst.addr(0)));
        if n == 2 {
            let l = self.new_label();
            self.ins(format!("{} {}", if add { "bcc" } else { "bcs" }, l));
            self.ins(format!("{} {}", if add { "inc" } else { "dec" }, dst.addr(1)));
            self.label(&l);
        }
        true
    }

    fn imm_value(o: &Opnd, n: u32) -> Option<u64> {
        if o.kind != K::Imm || n > 8 {
            return None;
        }
        let mut v = 0u64;
        for i in 0..n {
            v |= (o.imm_byte(i)? as u64) << (8 * i);
        }
        Some(v)
    }

    fn sub(&mut self, dst: &Opnd, x: &Opnd, y: &Opnd, n: u32) {
        if let (Some(a), Some(b)) = (Self::imm_value(x, n), Self::imm_value(y, n)) {
            self.copy(dst, &Opnd::imm(a.wrapping_sub(b) as i128, n), n);
            return;
        }
        if self.step(dst, x, y, n, false) {
            return;
        }
        self.ins("sec");
        for i in 0..n {
            self.ins(format!("lda {}", x.b(i)));
            self.ins(format!("sbc {}", y.b(i)));
            self.ins(format!("sta {}", dst.addr(i)));
        }
    }

    fn shift1(&mut self, dst: &Opnd, lo: u32, n: u32, left: bool, signed: bool) {
        if left {
            self.ins(format!("asl {}", dst.addr(lo)));
            for i in lo + 1..n {
                self.ins(format!("rol {}", dst.addr(i)));
            }
            return;
        }
        if signed {
            self.ins(format!("lda {}", dst.addr(n - 1)));
            self.ins("cmp #$80");
            self.ins(format!("ror {}", dst.addr(n - 1)));
        } else {
            self.ins(format!("lsr {}", dst.addr(n - 1)));
        }
        let mut i = n as i32 - 2;
        while i >= lo as i32 {
            self.ins(format!("ror {}", dst.addr(i as u32)));
            i -= 1;
        }
    }

    fn sign_fill(&mut self, dst: &Opnd, from: u32, n: u32, src: &Opnd, top: u32) {
        let l = self.new_label();
        self.ins("ldx #0");
        self.ins(format!("lda {}", src.b(top)));
        self.ins(format!("bpl {}", l));
        self.ins("dex");
        self.label(&l);
        for i in from..n {
            self.ins(format!("stx {}", dst.addr(i)));
        }
    }

    fn shift_const(&mut self, dst: &Opnd, x: &Opnd, n: u32, k: u32, left: bool, signed: bool) {
        let bits = n * 8;
        if k >= bits {
            if left || !signed {
                self.zero(dst, n);
            } else {
                self.sign_fill(dst, 0, n, x, n - 1);
            }
            return;
        }
        let (q, r) = (k / 8, k % 8);
        if left {
            let mut i = n as i32 - 1;
            while i >= 0 {
                let iu = i as u32;
                if iu >= q {
                    self.ins(format!("lda {}", x.b(iu - q)));
                } else {
                    self.ins("lda #0");
                }
                self.ins(format!("sta {}", dst.addr(iu)));
                i -= 1;
            }
            self.shift_n(dst, q, n, r, true, false);
            return;
        }
        for i in 0..n - q {
            self.ins(format!("lda {}", x.b(i + q)));
            self.ins(format!("sta {}", dst.addr(i)));
        }
        if q > 0 {
            if signed {
                self.sign_fill(dst, n - q, n, x, n - 1);
            } else {
                self.ins("lda #0");
                for i in n - q..n {
                    self.ins(format!("sta {}", dst.addr(i)));
                }
            }
        }
        self.shift_n(&dst.shift(0, n - q), 0, n - q, r, false, signed);
    }

    /// r shifts by one bit of the bytes lo..n: in a loop if that is shorter.
    fn shift_n(&mut self, dst: &Opnd, lo: u32, n: u32, r: u32, left: bool, signed: bool) {
        let bytes = n - lo;
        if r >= 4 && bytes >= 2 {
            let l = self.new_label();
            self.ins(format!("ldx #{}", r));
            self.label(&l);
            self.shift1(dst, lo, n, left, signed);
            self.ins("dex");
            self.ins(format!("bne {}", l));
            return;
        }
        for _ in 0..r {
            self.shift1(dst, lo, n, left, signed);
        }
    }

    fn shift_var(&mut self, dst: &Opnd, x: &Opnd, cnt: &Opnd, n: u32, left: bool, signed: bool) {
        let cnt = if cnt.overlaps(dst) {
            let t = self.temp(cnt.size);
            self.copy(&t, cnt, cnt.size);
            t
        } else {
            cnt.clone()
        };
        self.copy(dst, x, n);
        let bits = n * 8;
        let (big, ok, done, lp) = (self.new_label(), self.new_label(), self.new_label(), self.new_label());
        if cnt.size > 1 {
            self.ins(format!("lda {}", cnt.b(1)));
            for i in 2..cnt.size {
                self.ins(format!("ora {}", cnt.b(i)));
            }
            self.ins(format!("bne {}", big));
        }
        self.ins(format!("lda {}", cnt.b(0)));
        self.ins(format!("cmp #{}", bits));
        self.ins(format!("bcc {}", ok));
        self.label(&big);
        self.ins(format!("lda #{}", bits));
        self.label(&ok);
        self.ins("tax");
        self.ins(format!("beq {}", done));
        self.label(&lp);
        self.shift1(dst, 0, n, left, signed);
        self.ins("dex");
        self.ins(format!("bne {}", lp));
        self.label(&done);
    }

    fn log2_const(o: &Opnd, n: u32) -> Option<u32> {
        let mut v: u64 = 0;
        for i in 0..n.min(8) {
            v |= (o.imm_byte(i)? as u64) << (8 * i);
        }
        if v == 0 || v & (v - 1) != 0 {
            return None;
        }
        Some(v.trailing_zeros())
    }

    fn muldiv(&mut self, op: &str, dst: &Opnd, x: &Opnd, y: &Opnd, n: u32, signed: bool, pos: Pos) -> Result<()> {
        if n > 4 {
            return err(pos, "64-bit multiplication and division are not supported");
        }
        let w = if n > 2 { 4 } else { 2 };
        if op == "*" {
            if let Some(k) = Self::log2_const(y, n) {
                self.shift_const(dst, x, n, k, true, false);
                return Ok(());
            }
            if let Some(k) = Self::log2_const(x, n) {
                self.shift_const(dst, y, n, k, true, false);
                return Ok(());
            }
            if n == 1 {
                self.copy(&Opnd::mem("rt_a", 0, 1), x, 1);
                self.copy(&Opnd::mem("rt_b", 0, 1), y, 1);
                self.ins("jsr rt_mul8");
                self.copy(dst, &Opnd::mem("rt_r", 0, 1), 1);
                return Ok(());
            }
            let xa = self.widen(x, signed, w);
            let yb = self.widen(y, signed, w);
            self.copy(&Opnd::mem("rt_a", 0, w), &xa, w);
            self.copy(&Opnd::mem("rt_b", 0, w), &yb, w);
            self.ins(format!("jsr rt_mul{}", w * 8));
            self.copy(dst, &Opnd::mem("rt_r", 0, w), n);
            return Ok(());
        }
        if n == 1 && !signed {
            self.copy(&Opnd::mem("rt_a", 0, 1), x, 1);
            self.copy(&Opnd::mem("rt_b", 0, 1), y, 1);
            self.ins("jsr rt_divu8");
            let r = if op == "/" { "rt_a" } else { "rt_r" };
            self.copy(dst, &Opnd::mem(r, 0, 1), 1);
            return Ok(());
        }
        if !signed {
            if let Some(k) = Self::log2_const(y, n) {
                if op == "/" {
                    self.shift_const(dst, x, n, k, false, false);
                } else {
                    let mask = Opnd::imm((1i128 << k) - 1, n);
                    for i in 0..n {
                        self.ins(format!("lda {}", x.b(i)));
                        self.ins(format!("and {}", mask.b(i)));
                        self.ins(format!("sta {}", dst.addr(i)));
                    }
                }
                return Ok(());
            }
        }
        let xa = self.widen(x, signed, w);
        let yb = self.widen(y, signed, w);
        self.copy(&Opnd::mem("rt_a", 0, w), &xa, w);
        self.copy(&Opnd::mem("rt_b", 0, w), &yb, w);
        self.ins(format!("jsr rt_div{}{}", if signed { "s" } else { "u" }, w * 8));
        let r = if op == "/" { "rt_a" } else { "rt_r" };
        self.copy(dst, &Opnd::mem(r, 0, w), n);
        Ok(())
    }

    // ---- comparisons ----

    fn eq_branch(&mut self, x: &Opnd, y: &Opnd, n: u32, t: &str, f: &str) {
        let (x, y) = if x.is_const() && !y.is_const() { (y, x) } else { (x, y) };
        for i in 0..n {
            self.ins(format!("lda {}", x.b(i)));
            if y.imm_byte(i) != Some(0) || x.is_const() {
                self.ins(format!("cmp {}", y.b(i)));
            }
            if i < n - 1 {
                self.br("bne", f);
            }
        }
        self.br("beq", t);
        self.ins(format!("jmp {}", f));
    }

    fn lt_branch(&mut self, x: &Opnd, y: &Opnd, n: u32, signed: bool, t: &str, f: &str) {
        if !signed {
            self.ins(format!("lda {}", x.b(0)));
            self.ins(format!("cmp {}", y.b(0)));
            for i in 1..n {
                self.ins(format!("lda {}", x.b(i)));
                self.ins(format!("sbc {}", y.b(i)));
            }
            self.br("bcc", t);
            self.ins(format!("jmp {}", f));
            return;
        }
        self.ins(format!("lda {}", x.b(0)));
        if n == 1 {
            self.ins("sec");
            self.ins(format!("sbc {}", y.b(0)));
        } else {
            self.ins(format!("cmp {}", y.b(0)));
            for i in 1..n {
                self.ins(format!("lda {}", x.b(i)));
                self.ins(format!("sbc {}", y.b(i)));
            }
        }
        let l = self.new_label();
        self.ins(format!("bvc {}", l));
        self.ins("eor #$80");
        self.label(&l);
        self.br("bmi", t);
        self.ins(format!("jmp {}", f));
    }

    fn cmp_values(&mut self, op: &str, x: &Opnd, y: &Opnd, ty: TypeId, t: &str, f: &str) {
        if self.g.p.types.is_string(ty) {
            self.set_ptr("zp_ptr0", &x.shift(0, 2));
            self.set_ptr("zp_ptr1", &y.shift(0, 2));
            self.copy(&Opnd::mem("rt_a", 0, 2), &x.shift(2, 2), 2);
            self.copy(&Opnd::mem("rt_b", 0, 2), &y.shift(2, 2), 2);
            self.ins("jsr rt_streq");
            let (t, f) = if op == "!=" { (f, t) } else { (t, f) };
            self.br("bne", t);
            self.ins(format!("jmp {}", f));
            return;
        }
        let n = self.size(ty).max(x.size.min(y.size)).max(1);
        let n = if self.size(ty) == 0 { x.size.max(y.size) } else { n };
        let mut s = self.signed(ty);
        // high bytes that are zero on both sides need no comparison, and
        // what is left is not negative
        let mut n = n;
        while n > 1 && x.imm_byte(n - 1) == Some(0) && y.imm_byte(n - 1) == Some(0) {
            n -= 1;
            s = false;
        }
        match op {
            "==" => self.eq_branch(x, y, n, t, f),
            "!=" => self.eq_branch(x, y, n, f, t),
            "<" => self.lt_branch(x, y, n, s, t, f),
            ">" => self.lt_branch(y, x, n, s, t, f),
            "<=" => self.lt_branch(y, x, n, s, f, t),
            _ => self.lt_branch(x, y, n, s, f, t),
        }
    }

    /// Branches to t if e is true, else to f.
    fn cond(&mut self, e: &Expr, t: &str, f: &str) -> Result<()> {
        let info = self.info(e);
        if let Some(ConstVal::Bool(b)) = info.val {
            self.ins(format!("jmp {}", if b { t } else { f }));
            return Ok(());
        }
        match &e.kind {
            ExprKind::Paren(x) => return self.cond(x, t, f),
            ExprKind::Unary("!", x) => return self.cond(x, f, t),
            ExprKind::Binary("&&", x, y) => {
                let mid = self.new_label();
                self.cond(x, &mid, f)?;
                self.label(&mid);
                return self.cond(y, t, f);
            }
            ExprKind::Binary("||", x, y) => {
                let mid = self.new_label();
                self.cond(x, t, &mid)?;
                self.label(&mid);
                return self.cond(y, t, f);
            }
            ExprKind::Binary(op, x, y) if is_comparison(op) => {
                let xt = self.ty(x);
                let yt = self.ty(y);
                let ty = if self.info(x).kind == Kind::Nil { yt } else { xt };
                let xo = self.val(x)?;
                let xo = self.stable(xo, y);
                let yo = self.val(y)?;
                self.cmp_values(op, &xo, &yo, ty, t, f);
                return Ok(());
            }
            _ => {}
        }
        let o = self.val(e)?;
        self.ins(format!("lda {}", o.b(0)));
        self.br("bne", t);
        self.ins(format!("jmp {}", f));
        Ok(())
    }

    /// Whether evaluating e runs code that can change variables: a call of
    /// a function (conversions, len and cap are not).
    fn has_call(&self, e: &Expr) -> bool {
        let mut found = false;
        walk_expr(e, &mut |x: &Expr| {
            if let ExprKind::Call { .. } = &x.kind {
                match self.body.calls.get(&x.id) {
                    Some(CallKind::Conversion) | Some(CallKind::Builtin(Builtin::Len)) | Some(CallKind::Builtin(Builtin::Cap)) => {}
                    _ => found = true,
                }
            }
        });
        found
    }

    /// Copies a memory operand into a temporary if evaluating `later` may
    /// change it (a call).
    fn stable(&mut self, o: Opnd, later: &Expr) -> Opnd {
        if o.kind == K::Mem && self.has_call(later) && !o.sym.ends_with("__t") {
            let t = self.temp(o.size);
            self.copy(&t, &o, o.size);
            return t;
        }
        o
    }

    // ---- addressing ----

    fn scaled_index(&mut self, idx: &Opnd, signed: bool, scale: u32) -> Opnd {
        let idx = self.widen(idx, signed, 2);
        if scale == 1 {
            return idx;
        }
        if scale.is_power_of_two() {
            let t = self.temp(2);
            self.copy(&t, &idx, 2);
            for _ in 0..scale.trailing_zeros() {
                self.shift1(&t, 0, 2, true, false);
            }
            return t;
        }
        self.copy(&Opnd::mem("rt_a", 0, 2), &idx, 2);
        self.copy(&Opnd::mem("rt_b", 0, 2), &Opnd::imm(scale as i128, 2), 2);
        self.ins("jsr rt_mul16");
        let t = self.temp(2);
        self.copy(&t, &Opnd::mem("rt_r", 0, 2), 2);
        t
    }

    /// Sets zp_ptr0 and returns the offset for Y.
    fn pointer(&mut self, a: &Amode, size: u32) -> i32 {
        let ptr = Opnd::mem("zp_ptr0", 0, 2);
        let (base, mut off) = if a.is_static() { (a.const_addr(), 0) } else { (a.base.clone(), a.off) };
        match &a.idx {
            Some(i) => {
                let si = self.scaled_index(i, a.idx_signed, a.scale);
                self.add(&ptr, &base, &si, 2);
            }
            None => self.copy(&ptr, &base, 2),
        }
        if off < 0 || off as u32 + size > 256 {
            self.add(&ptr, &ptr.clone(), &Opnd::imm(off as i128, 2), 2);
            off = 0;
        }
        off
    }

    fn small_index(&self, a: &Amode, size: u32) -> bool {
        let Some(i) = &a.idx else { return false };
        if !a.is_static() || size > 16 {
            return false;
        }
        if a.limit > 0 && a.limit <= 256 && a.scale.is_power_of_two() {
            return true;
        }
        a.scale == 1 && i.size == 1 && !a.idx_signed
    }

    fn load_y(&mut self, a: &Amode) {
        let i = a.idx.clone().unwrap();
        if a.scale == 1 {
            self.ins(format!("ldy {}", i.b(0)));
            return;
        }
        self.ins(format!("lda {}", i.b(0)));
        let mut s = a.scale;
        while s > 1 {
            self.ins("asl a");
            s >>= 1;
        }
        self.ins("tay");
    }

    fn load(&mut self, dst: &Opnd, a: &Amode, size: u32) {
        if a.is_static() && a.idx.is_none() {
            self.copy(dst, &a.as_mem(size), size);
        } else if self.small_index(a, size) {
            self.load_y(a);
            for i in 0..size {
                self.ins(format!("lda {},y", a.abs(i)));
                self.ins(format!("sta {}", dst.addr(i)));
            }
        } else {
            let off = self.pointer(a, size);
            if size > 16 {
                let p = Opnd::mem("zp_ptr0", 0, 2);
                self.add(&p, &p.clone(), &Opnd::imm(off as i128, 2), 2);
                self.set_ptr("zp_ptr1", &dst.address());
                self.copy(&Opnd::mem("rt_n", 0, 2), &Opnd::imm(size as i128, 2), 2);
                self.ins("jsr rt_memcpy");
                return;
            }
            for i in 0..size {
                self.ins(format!("ldy #{}", off as u32 + i));
                self.ins("lda (zp_ptr0),y");
                self.ins(format!("sta {}", dst.addr(i)));
            }
        }
    }

    fn store(&mut self, a: &Amode, src: &Opnd, size: u32) {
        if a.is_static() && a.idx.is_none() {
            let d = a.as_mem(size);
            self.copy(&d, src, size);
        } else if self.small_index(a, size) {
            self.load_y(a);
            for i in 0..size {
                self.ins(format!("lda {}", src.b(i)));
                self.ins(format!("sta {},y", a.abs(i)));
            }
        } else {
            if size > 16 {
                let src = if src.kind == K::Mem || src.is_zero() {
                    src.clone()
                } else {
                    let t = self.temp(size);
                    self.copy(&t, src, size);
                    t
                };
                let off = self.pointer(a, size);
                let p = Opnd::mem("zp_ptr0", 0, 2);
                self.add(&p, &p.clone(), &Opnd::imm(off as i128, 2), 2);
                self.copy(&Opnd::mem("zp_ptr1", 0, 2), &p, 2);
                self.copy(&Opnd::mem("rt_n", 0, 2), &Opnd::imm(size as i128, 2), 2);
                if src.is_zero() {
                    self.ins("jsr rt_memzero");
                } else {
                    self.set_ptr("zp_ptr0", &src.address());
                    self.ins("jsr rt_memcpy");
                }
                return;
            }
            let off = self.pointer(a, size);
            for i in 0..size {
                self.ins(format!("ldy #{}", off as u32 + i));
                self.ins(format!("lda {}", src.b(i)));
                self.ins("sta (zp_ptr0),y");
            }
        }
    }

    /// The address as a pointer value.
    fn addr_value(&mut self, a: &Amode) -> Opnd {
        if a.is_static() && a.idx.is_none() {
            return a.const_addr();
        }
        let dst = self.temp(2);
        let (base, off) = if a.is_static() { (a.const_addr(), 0) } else { (a.base.clone(), a.off) };
        match &a.idx {
            Some(i) => {
                let si = self.scaled_index(i, a.idx_signed, a.scale);
                self.add(&dst, &base, &si, 2);
                if off != 0 {
                    self.add(&dst, &dst.clone(), &Opnd::imm(off as i128, 2), 2);
                }
            }
            None => {
                if off != 0 {
                    self.add(&dst, &base, &Opnd::imm(off as i128, 2), 2);
                } else {
                    self.copy(&dst, &base, 2);
                }
            }
        }
        dst
    }

    fn is_addressable(&self, e: &Expr) -> bool {
        let e = strip_paren(e);
        match &e.kind {
            ExprKind::Ident(_) => matches!(self.info(e).kind, Kind::Var(_)),
            ExprKind::Selector(x, _) => match self.body.sels.get(&e.id) {
                Some(Sel::Field(steps)) => steps[0].deref || self.is_addressable(x),
                Some(Sel::Qualified) => matches!(self.info(e).kind, Kind::Var(_)),
                _ => false,
            },
            ExprKind::Index(x, _) => {
                let xt = self.ty(x);
                match self.g.p.types.under_type(xt) {
                    Type::Array(..) => self.is_addressable(x),
                    Type::Slice(_) | Type::Pointer(_) => true,
                    _ => false,
                }
            }
            ExprKind::Star(_) => true,
            _ => false,
        }
    }

    /// The address of an expression; values that are not addressable are
    /// stored in a temporary first.
    fn place(&mut self, e: &Expr) -> Result<Amode> {
        if self.is_addressable(e) {
            return self.addr(e);
        }
        let o = self.val(e)?;
        let o = if o.kind == K::Mem {
            o
        } else {
            let t = self.temp(o.size);
            self.copy(&t, &o, o.size);
            t
        };
        Ok(Amode { base: o.address(), off: 0, idx: None, idx_signed: false, scale: 1, limit: 0 })
    }

    fn addr(&mut self, e: &Expr) -> Result<Amode> {
        let e = strip_paren(e);
        match &e.kind {
            ExprKind::Ident(_) | ExprKind::Selector(..) if matches!(self.info(e).kind, Kind::Var(_)) => {
                let Kind::Var(v) = self.info(e).kind else { unreachable!() };
                let loc = self.var_loc(v);
                Ok(Amode { base: loc.address(), off: 0, idx: None, idx_signed: false, scale: 1, limit: 0 })
            }
            ExprKind::Selector(x, _) => {
                let Some(Sel::Field(steps)) = self.body.sels.get(&e.id).cloned() else {
                    return err(e.pos, "internal: selector is not a field");
                };
                let mut a = if steps[0].deref {
                    let p = self.val(x)?;
                    Amode::of_ptr(p)
                } else {
                    self.place(x)?
                };
                for (k, s) in steps.iter().enumerate() {
                    if k > 0 && s.deref {
                        let p = self.temp(2);
                        self.load(&p, &a, 2);
                        a = Amode::of_ptr(p);
                    }
                    a.off += self.g.p.types.field_offset(s.strukt, s.index) as i32;
                }
                Ok(a)
            }
            ExprKind::Index(x, idx) => {
                let xt = self.ty(x);
                let et = self.ty(e);
                let es = self.size(et);
                let (mut a, limit) = match self.g.p.types.under_type(xt).clone() {
                    Type::Array(n, _) => (self.place(x)?, n as u32 * es),
                    Type::Pointer(p) => {
                        let n = match self.g.p.types.under_type(p) {
                            Type::Array(n, _) => *n as u32,
                            _ => 0,
                        };
                        let pv = self.val(x)?;
                        (Amode::of_ptr(pv), n * es)
                    }
                    _ => {
                        let sv = self.val(x)?;
                        (Amode::of_ptr(sv), 0)
                    }
                };
                let i = &idx[0];
                if let Some(k) = self.info(i).val.and_then(|v| v.int()) {
                    a.off += (k * es as i128) as i32;
                    return Ok(a);
                }
                if a.idx.is_some() {
                    let p = self.addr_value(&a);
                    a = Amode::of_ptr(p);
                }
                let io = self.val(i)?;
                let io = if io.sym.ends_with("__t") || io.kind != K::Mem { io } else { io };
                a.idx = Some(io);
                a.idx_signed = self.signed(self.ty(i));
                a.scale = es;
                a.limit = if a.off >= 0 { limit } else { 0 };
                Ok(a)
            }
            ExprKind::Star(p) => {
                let pv = self.val(p)?;
                Ok(Amode::of_ptr(pv))
            }
            ExprKind::Composite { .. } => {
                let t = self.ty(e);
                let s = self.storage(self.size(t));
                self.val_into(e, &s)?;
                Ok(Amode { base: s.address(), off: 0, idx: None, idx_signed: false, scale: 1, limit: 0 })
            }
            _ => err(e.pos, format!("cannot take the address of {}", describe_expr(e))),
        }
    }

    // ---- expressions ----

    fn val(&mut self, e: &Expr) -> Result<Opnd> {
        let info = self.info(e);
        if let Some(v) = &info.val {
            return Ok(self.g.const_op(v, info.ty));
        }
        match &info.kind {
            Kind::Nil => return Ok(Opnd::imm(0, self.size(info.ty).max(2))),
            Kind::Func(i) => {
                let i = *i;
                let f = self.g.frame(i);
                self.g.addr_taken.insert(i);
                return Ok(Opnd::sym(&f.label, 0));
            }
            _ => {}
        }
        if self.is_addressable(e) {
            let size = self.size(info.ty);
            let a = self.addr(e)?;
            if self.is_narrow(e) {
                return Ok(Opnd::parts(vec![a.as_mem(1), Opnd::imm(0, size - 1)]));
            }
            if a.is_static() && a.idx.is_none() {
                return Ok(a.as_mem(size));
            }
            let t = self.temp(size);
            self.load(&t, &a, size);
            return Ok(t);
        }
        match &e.kind {
            ExprKind::Paren(x) => self.val(x),
            ExprKind::Selector(x, _) => {
                // field of a struct value
                let Some(Sel::Field(steps)) = self.body.sels.get(&e.id).cloned() else {
                    return err(e.pos, "method values are not supported; call the method");
                };
                let xo = self.val(x)?;
                let mut o = xo;
                for s in steps {
                    if s.deref {
                        return err(e.pos, "internal: deref of value");
                    }
                    let off = self.g.p.types.field_offset(s.strukt, s.index);
                    let ft = match self.g.p.types.under_type(s.strukt) {
                        Type::Struct(fs) => fs[s.index].ty,
                        _ => unreachable!(),
                    };
                    o = o.shift(off, self.size(ft));
                }
                Ok(o)
            }
            ExprKind::Index(x, idx) => {
                let xt = self.ty(x);
                let size = self.size(info.ty);
                if self.g.p.types.is_string(xt) {
                    let s = self.val(x)?;
                    let mut a = Amode::of_ptr(s);
                    let i = &idx[0];
                    if let Some(k) = self.info(i).val.and_then(|v| v.int()) {
                        a.off += k as i32;
                    } else {
                        a.idx = Some(self.val(i)?);
                        a.idx_signed = self.signed(self.ty(i));
                    }
                    let t = self.temp(1);
                    self.load(&t, &a, 1);
                    return Ok(t);
                }
                // element of an array value
                if let Some(k) = self.info(&idx[0]).val.and_then(|v| v.int()) {
                    let xo = self.val(x)?;
                    return Ok(xo.shift(k as u32 * size, size));
                }
                let a = self.addr(e)?;
                let t = self.temp(size);
                self.load(&t, &a, size);
                Ok(t)
            }
            ExprKind::Unary("&", x) => {
                let a = self.addr(x)?;
                Ok(self.addr_value(&a))
            }
            ExprKind::Call { .. } => match self.call(e)? {
                Some(o) => Ok(o),
                None => err(e.pos, format!("{} is used as a value", describe_expr(e))),
            },
            ExprKind::Binary(..) | ExprKind::Unary(..) | ExprKind::Composite { .. } | ExprKind::Slice { .. } => {
                let size = self.size(info.ty);
                let t = self.temp(size);
                self.val_into(e, &t)?;
                Ok(t)
            }
            _ => err(e.pos, format!("internal: cannot evaluate {}", describe_expr(e))),
        }
    }

    /// Evaluates an expression for its side effects.
    fn discard(&mut self, e: &Expr) -> Result<()> {
        if let ExprKind::Call { .. } = strip_paren(e).kind {
            self.call(strip_paren(e))?;
            return Ok(());
        }
        let o = self.val(e)?;
        if self.volatile(&o) {
            // reading a hardware register can be the point (_ = hw.CIA1.ICR)
            for i in 0..o.size {
                self.ins(format!("lda {}", o.b(i)));
            }
        }
        Ok(())
    }

    fn val_into(&mut self, e: &Expr, dst: &Opnd) -> Result<()> {
        let info = self.info(e);
        let n = dst.size;
        if info.val.is_some() || matches!(info.kind, Kind::Nil | Kind::Func(_)) {
            let o = self.val(e)?;
            self.copy(dst, &o, n);
            return Ok(());
        }
        match &e.kind {
            ExprKind::Paren(x) => self.val_into(x, dst),
            ExprKind::Binary(op, x, y) => self.binary_into(e, op, x, y, dst),
            ExprKind::Unary(op, x) if *op != "&" => self.unary_into(op, x, dst, info.ty),
            ExprKind::Composite { .. } => {
                if refers_to(e, dst, self) {
                    let t = self.temp(n);
                    self.composite_into(e, &t)?;
                    self.copy(dst, &t, n);
                    return Ok(());
                }
                self.composite_into(e, dst)
            }
            ExprKind::Slice { x, lo, hi, max } => self.slice_into(e, x, lo.as_deref(), hi.as_deref(), max.as_deref(), dst),
            ExprKind::Call { .. } => {
                if let Some(CallKind::Conversion) = self.body.calls.get(&e.id) {
                    return self.conversion_into(e, dst);
                }
                match self.call(e)? {
                    Some(o) => {
                        self.copy(dst, &o, n);
                        Ok(())
                    }
                    None => err(e.pos, format!("{} is used as a value", describe_expr(e))),
                }
            }
            _ => {
                let o = self.val(e)?;
                self.copy(dst, &o, n);
                Ok(())
            }
        }
    }

    fn bool_into(&mut self, e: &Expr, dst: &Opnd) -> Result<()> {
        let (t, f, end) = (self.new_label(), self.new_label(), self.new_label());
        self.cond(e, &t, &f)?;
        self.label(&t);
        self.ins("lda #1");
        self.ins(format!("sta {}", dst.addr(0)));
        self.ins(format!("jmp {}", end));
        self.label(&f);
        self.ins("lda #0");
        self.ins(format!("sta {}", dst.addr(0)));
        self.label(&end);
        Ok(())
    }

    fn binary_into(&mut self, e: &Expr, op: &str, x: &Expr, y: &Expr, dst: &Opnd) -> Result<()> {
        if is_comparison(op) || op == "&&" || op == "||" {
            return self.bool_into(e, dst);
        }
        let t = self.ty(e);
        let n = self.size(t);
        let signed = self.signed(t);
        if op == "*" && n == 4 {
            // two 16-bit values for a 32-bit product
            if let (Some((xe, xs)), Some((ye, ys))) = (self.narrow16(x), self.narrow16(y)) {
                let pow2 = |f: &Self, e: &Expr| f.info(e).val.and_then(|v| v.int()).is_some_and(|v| v > 0 && v & (v - 1) == 0);
                // an unsigned 16-bit value does not fit the signed routine
                let wide_unsigned = |f: &Self, e: &Expr, s: bool| !s && f.info(e).val.is_none() && f.size(f.ty(e)) == 2;
                let mixed = (xs || ys) && (wide_unsigned(self, xe, xs) || wide_unsigned(self, ye, ys));
                if !pow2(self, x) && !pow2(self, y) && !mixed {
                    let xo = self.val(xe)?;
                    let xo = self.stable(xo, ye);
                    let xo = self.widen(&xo, xs, 2);
                    let yo = self.val(ye)?;
                    let yo = self.widen(&yo, ys, 2);
                    self.copy(&Opnd::mem("rt_a", 0, 2), &xo, 2);
                    self.copy(&Opnd::mem("rt_b", 0, 2), &yo, 2);
                    self.ins(if xs || ys { "jsr rt_mul16s" } else { "jsr rt_mul16u" });
                    self.copy(dst, &Opnd::mem("rt_r", 0, 4), 4);
                    return Ok(());
                }
            }
        }
        if (op == "+" || op == "-") && n <= 4 {
            if let (Some(c2), ExprKind::Binary(op1, a, c1e)) = (self.info(y).val.and_then(|v| v.int()), &strip_paren(x).kind) {
                if (*op1 == "+" || *op1 == "-") && self.info(x).val.is_none() && self.ty(a) == t {
                    if let Some(c1) = self.info(c1e).val.and_then(|v| v.int()) {
                        // (a op1 c1) op c2: one addition of the sum
                        let k = (if *op1 == "+" { c1 } else { -c1 }) + (if op == "+" { c2 } else { -c2 });
                        let ao = self.val(a)?;
                        let mask = (1i128 << (8 * n)) - 1;
                        self.add(dst, &ao, &Opnd::imm(k & mask, n), n);
                        return Ok(());
                    }
                }
            }
        }
        let xo = self.val(x)?;
        let xo = self.stable(xo, y);
        if op == "<<" || op == ">>" {
            if let Some(k) = self.info(y).val.and_then(|v| v.int()) {
                let xo = if xo.overlaps(dst) && !xo.same(dst) {
                    let t = self.temp(n);
                    self.copy(&t, &xo, n);
                    t
                } else {
                    xo
                };
                if xo.same(dst) {
                    let t = self.temp(n);
                    self.copy(&t, &xo, n);
                    self.shift_const(dst, &t, n, k.min(255) as u32, op == "<<", signed);
                } else {
                    self.shift_const(dst, &xo, n, k.min(255) as u32, op == "<<", signed);
                }
                return Ok(());
            }
            let yo = self.val(y)?;
            self.shift_var(dst, &xo, &yo, n, op == "<<", signed);
            return Ok(());
        }
        let yo = self.val(y)?;
        match op {
            "+" => self.add(dst, &xo, &yo, n),
            "-" => self.sub(dst, &xo, &yo, n),
            "&" | "|" | "^" => {
                let mn = match op {
                    "&" => "and",
                    "|" => "ora",
                    _ => "eor",
                };
                for i in 0..n {
                    self.ins(format!("lda {}", xo.b(i)));
                    self.ins(format!("{} {}", mn, yo.b(i)));
                    self.ins(format!("sta {}", dst.addr(i)));
                }
            }
            "&^" => {
                for i in 0..n {
                    self.ins(format!("lda {}", yo.b(i)));
                    self.ins("eor #$ff");
                    self.ins(format!("and {}", xo.b(i)));
                    self.ins(format!("sta {}", dst.addr(i)));
                }
            }
            "*" | "/" | "%" => self.muldiv(op, dst, &xo, &yo, n, signed, e.pos)?,
            _ => return err(e.pos, format!("operator {} is not supported", op)),
        }
        Ok(())
    }

    /// An operand of a 32-bit multiplication that is a 16-bit value: a
    /// conversion from a smaller type, or a constant. Returns the value
    /// and whether it is signed.
    fn narrow16<'e>(&self, e: &'e Expr) -> Option<(&'e Expr, bool)> {
        let e = strip_paren(e);
        if let Some(v) = self.info(e).val.and_then(|v| v.int()) {
            return if (0..=0x7fff).contains(&v) { Some((e, false)) } else { None };
        }
        let ExprKind::Call { args, .. } = &e.kind else { return None };
        if !matches!(self.body.calls.get(&e.id), Some(CallKind::Conversion)) {
            return None;
        }
        let from = self.ty(&args[0]);
        let b = self.g.p.types.basic_of(from)?;
        if !b.is_integer() || self.size(from) > 2 || self.info(&args[0]).val.is_some() {
            return None;
        }
        Some((&args[0], self.signed(from)))
    }

    fn unary_into(&mut self, op: &str, x: &Expr, dst: &Opnd, t: TypeId) -> Result<()> {
        let n = self.size(t);
        match op {
            "!" => {
                let xe = strip_paren(x);
                if matches!(xe.kind, ExprKind::Binary(..)) {
                    let (tl, fl, end) = (self.new_label(), self.new_label(), self.new_label());
                    self.cond(x, &fl, &tl)?;
                    self.label(&tl);
                    self.ins("lda #1");
                    self.ins(format!("sta {}", dst.addr(0)));
                    self.ins(format!("jmp {}", end));
                    self.label(&fl);
                    self.ins("lda #0");
                    self.ins(format!("sta {}", dst.addr(0)));
                    self.label(&end);
                    return Ok(());
                }
                let xo = self.val(x)?;
                self.ins(format!("lda {}", xo.b(0)));
                self.ins("eor #1");
                self.ins(format!("sta {}", dst.addr(0)));
            }
            "-" => {
                let xo = self.val(x)?;
                self.sub(dst, &Opnd::imm(0, n), &xo, n);
            }
            "+" => {
                let xo = self.val(x)?;
                self.copy(dst, &xo, n);
            }
            "^" => {
                let xo = self.val(x)?;
                for i in 0..n {
                    self.ins(format!("lda {}", xo.b(i)));
                    self.ins("eor #$ff");
                    self.ins(format!("sta {}", dst.addr(i)));
                }
            }
            _ => return err(x.pos, format!("operator {} is not supported", op)),
        }
        Ok(())
    }

    fn composite_into(&mut self, e: &Expr, dst: &Opnd) -> Result<()> {
        let ExprKind::Composite { elts, .. } = &e.kind else { unreachable!() };
        let t = self.ty(e);
        match self.g.p.types.under_type(t).clone() {
            Type::Struct(fields) => {
                let mut set = vec![false; fields.len()];
                let mut items = vec![];
                for (k, el) in elts.iter().enumerate() {
                    let idx = match &el.key {
                        Some(key) => match self.body.sels.get(&key.id) {
                            Some(Sel::Field(s)) => s[0].index,
                            _ => return err(key.pos, "internal: struct key"),
                        },
                        None => k,
                    };
                    set[idx] = true;
                    items.push((idx, &el.value));
                }
                if set.iter().any(|s| !s) {
                    self.zero(dst, dst.size);
                }
                for (idx, v) in items {
                    let off = self.g.p.types.field_offset(t, idx);
                    let sz = self.size(fields[idx].ty);
                    self.val_into(v, &dst.shift(off, sz))?;
                }
            }
            Type::Array(n, et) => {
                let es = self.size(et);
                let cleared = (elts.len() as u64) < n || elts.iter().any(|el| el.key.is_some());
                if cleared {
                    self.zero(dst, dst.size);
                }
                let mut next = 0u32;
                for el in elts {
                    if let Some(k) = &el.key {
                        next = self.info(k).val.and_then(|v| v.int()).unwrap_or(0) as u32;
                    }
                    // zero elements need no code if the array was cleared
                    if !cleared || !self.info(&el.value).val.as_ref().is_some_and(|v| matches!(v, ConstVal::Int(0) | ConstVal::Bool(false))) {
                        self.val_into(&el.value, &dst.shift(next * es, es))?;
                    }
                    next += 1;
                }
            }
            Type::Slice(et) => {
                let es = self.size(et);
                let mut n = 0u32;
                let mut next = 0u32;
                for el in elts {
                    if let Some(k) = &el.key {
                        next = self.info(k).val.and_then(|v| v.int()).unwrap_or(0) as u32;
                    }
                    next += 1;
                    n = n.max(next);
                }
                let st = self.storage(n * es);
                self.zero(&st, n * es);
                let mut next = 0u32;
                for el in elts {
                    if let Some(k) = &el.key {
                        next = self.info(k).val.and_then(|v| v.int()).unwrap_or(0) as u32;
                    }
                    self.val_into(&el.value, &st.shift(next * es, es))?;
                    next += 1;
                }
                let h = Opnd::parts(vec![st.address(), Opnd::imm(n as i128, 2), Opnd::imm(n as i128, 2)]);
                self.copy(dst, &h, 6);
            }
            _ => return err(e.pos, "unsupported composite literal"),
        }
        Ok(())
    }

    fn slice_into(&mut self, e: &Expr, x: &Expr, lo: Option<&Expr>, hi: Option<&Expr>, max: Option<&Expr>, dst: &Opnd) -> Result<()> {
        let xt = self.ty(x);
        let rt = self.ty(e);
        let (base, length, capacity, es) = match self.g.p.types.under_type(xt).clone() {
            Type::Array(n, et) => {
                let a = self.addr(x)?;
                let b = self.addr_value(&a);
                (b, Opnd::imm(n as i128, 2), Opnd::imm(n as i128, 2), self.size(et))
            }
            Type::Pointer(p) => {
                let (n, et) = match self.g.p.types.under_type(p) {
                    Type::Array(n, et) => (*n, *et),
                    _ => unreachable!(),
                };
                let b = self.val(x)?;
                (b.shift(0, 2), Opnd::imm(n as i128, 2), Opnd::imm(n as i128, 2), self.size(et))
            }
            Type::Slice(et) => {
                let s = self.val(x)?;
                (s.shift(0, 2), s.shift(2, 2), s.shift(4, 2), self.size(et))
            }
            _ => {
                let s = self.val(x)?;
                (s.shift(0, 2), s.shift(2, 2), s.shift(2, 2), 1)
            }
        };
        let idx = |f: &mut Self, b: Option<&Expr>, d: Opnd| -> Result<Opnd> {
            match b {
                None => Ok(d),
                Some(b) => {
                    let o = f.val(b)?;
                    let s = f.signed(f.ty(b));
                    Ok(f.widen(&o, s, 2))
                }
            }
        };
        let lo = idx(self, lo, Opnd::imm(0, 2))?;
        let hi = idx(self, hi, length)?;
        let mx = idx(self, max, capacity)?;
        let target = if [&base, &hi, &mx, &lo].iter().any(|o| o.overlaps(dst)) { self.temp(dst.size) } else { dst.clone() };
        self.sub(&target.shift(2, 2), &hi, &lo, 2);
        if !self.g.p.types.is_string(rt) {
            self.sub(&target.shift(4, 2), &mx, &lo, 2);
        }
        if lo.is_zero() {
            self.copy(&target.shift(0, 2), &base, 2);
        } else {
            let si = self.scaled_index(&lo, false, es);
            self.add(&target.shift(0, 2), &base, &si, 2);
        }
        if !target.same(dst) {
            self.copy(dst, &target, dst.size);
        }
        Ok(())
    }

    fn conversion_into(&mut self, e: &Expr, dst: &Opnd) -> Result<()> {
        let ExprKind::Call { args, .. } = &e.kind else { unreachable!() };
        let a = &args[0];
        let to = self.ty(e);
        let from = self.ty(a);
        let xo = self.val(a)?;
        if self.g.p.types.is_string(to) && matches!(self.g.p.types.under_type(from), Type::Slice(_)) {
            self.copy(dst, &xo.shift(0, 4), 4);
            return Ok(());
        }
        let (sn, dn) = (self.size(from), self.size(to));
        let signed = self.signed(from);
        self.extend(dst, dn, &xo, sn, signed);
        Ok(())
    }

    // ---- calls ----

    /// Performs a call; returns the result (in a temporary) if there is one.
    fn call(&mut self, e: &Expr) -> Result<Option<Opnd>> {
        let ExprKind::Call { fun, args, .. } = &e.kind else { unreachable!() };
        let kind = self.body.calls.get(&e.id).cloned();
        match kind {
            Some(CallKind::Conversion) => {
                let t = self.ty(e);
                let n = self.size(t);
                let tmp = self.temp(n);
                self.conversion_into(e, &tmp)?;
                Ok(Some(tmp))
            }
            Some(CallKind::Builtin(b)) => self.builtin(e, b, args),
            Some(CallKind::Static(i)) => self.static_call(e, i, None, args, false),
            Some(CallKind::Method(i, mode)) => {
                let recv = self.receiver(e, fun, i, mode)?;
                self.static_call(e, i, Some(recv), args, false)
            }
            Some(CallKind::Dynamic) => {
                let ft = self.ty(fun);
                let Type::Func(sig) = self.g.p.types.under_type(ft).clone() else { unreachable!() };
                if !sig.params.is_empty() || !sig.results.is_empty() {
                    return err(e.pos, "calls through function values need a func() without parameters and results");
                }
                let fv = self.val(fun)?;
                self.copy(&Opnd::mem("rt_jvec", 0, 2), &fv, 2);
                self.ins("jsr rt_jsrind");
                Ok(None)
            }
            None => err(e.pos, "internal: call without kind"),
        }
    }

    fn receiver(&mut self, e: &Expr, fun: &Expr, i: InstId, mode: RecvMode) -> Result<Opnd> {
        let ExprKind::Selector(x, _) = &strip_paren(fun).kind else { unreachable!() };
        let recv = match mode {
            RecvMode::Value => self.val(x)?,
            RecvMode::AddrOf => {
                let a = self.addr(x)?;
                self.addr_value(&a)
            }
            RecvMode::Deref => {
                let p = self.val(x)?;
                let rt = self.g.p.funcs[self.g.p.insts[i].func].recv.unwrap();
                let n = self.size(rt);
                let t = self.temp(n);
                self.load(&t, &Amode::of_ptr(p), n);
                t
            }
        };
        Ok(self.stable(recv, e))
    }

    /// A call, or with `go` the start of the function as a goroutine.
    fn static_call(&mut self, e: &Expr, i: InstId, recv: Option<Opnd>, args: &[Expr], go: bool) -> Result<Option<Opnd>> {
        let fr = self.g.frame(i);
        if go {
            if fr.asm {
                return err(e.pos, "go needs a function written in Go");
            }
            self.g.threads.insert(i);
            self.g.go_targets.insert(i);
            self.g.uses_go = true;
        } else {
            self.note_call(i);
        }
        let sig = self.g.p.insts[i].sig.clone();
        // Without a call in the arguments nothing can change the callee's
        // argument block or frame while they are evaluated: they are
        // computed in place.
        let in_regs = fr.arg_regs() > 0 || fr.arg_bytes == 0;
        if !go && !in_regs && args.len() == sig.params.len() && !args.iter().any(|a| self.has_call(a)) {
            let base = if fr.asm { format!("{}__args", fr.label) } else { format!("{}__f", fr.label) };
            let mut k = 0;
            if let Some(r) = &recv {
                self.copy(&Opnd::mem(&base, fr.param_offs[0] as i32, r.size), r, r.size);
                k = 1;
            }
            for (j, a) in args.iter().enumerate() {
                let n = self.size(sig.params[j]);
                let dst = Opnd::mem(&base, fr.param_offs[k + j] as i32, n);
                self.val_into(a, &dst)?;
            }
            return self.finish_call(&fr);
        }
        // evaluate all arguments before writing the callee's frame
        let mut ops: Vec<Opnd> = vec![];
        if let Some(r) = recv {
            ops.push(r);
        }
        if args.len() == 1 && sig.params.len() > 1 {
            let t = self.call(&args[0])?.unwrap();
            let tt = self.ty(&args[0]);
            for k in 0..sig.params.len() {
                let off = self.g.p.types.tuple_offset(tt, k);
                ops.push(t.shift(off, self.size(sig.params[k])));
            }
        } else {
            for (k, a) in args.iter().enumerate() {
                let o = self.val(a)?;
                let o = if k + 1 < args.len() && args[k + 1..].iter().any(|a| self.has_call(a)) && o.kind == K::Mem && !o.sym.ends_with("__t") {
                    let t = self.temp(o.size);
                    self.copy(&t, &o, o.size);
                    t
                } else {
                    o
                };
                ops.push(o);
            }
        }
        let frame = format!("{}__f", fr.label);
        if go && fr.arg_regs() > 0 {
            self.copy(&Opnd::mem("rt_jvec", 0, 2), &Opnd::sym(&fr.label, 0), 2);
        }
        if fr.arg_regs() > 0 || fr.arg_bytes == 0 {
            let mut bytes = vec![];
            for o in &ops {
                for k in 0..o.size {
                    bytes.push(o.b(k));
                }
            }
            let regs = ["lda", "ldx", "ldy"];
            for k in (0..bytes.len()).rev() {
                self.ins(format!("{} {}", regs[k], bytes[k]));
            }
        } else if fr.asm {
            let mut off = 0;
            let lbl = format!("{}__args", fr.label);
            for o in &ops {
                self.copy(&Opnd::mem(&lbl, off as i32, o.size), o, o.size);
                off += o.size;
            }
        } else {
            for (k, o) in ops.iter().enumerate() {
                let n = o.size;
                self.copy(&Opnd::mem(&frame, fr.param_offs[k] as i32, n), o, n);
            }
        }
        if go {
            if fr.arg_regs() == 0 {
                self.copy(&Opnd::mem("rt_jvec", 0, 2), &Opnd::sym(&fr.label, 0), 2);
            }
            self.ins("jsr rt_go");
            return Ok(None);
        }
        self.finish_call(&fr)
    }

    /// The call itself and the result in a temporary.
    fn finish_call(&mut self, fr: &FrameInfo) -> Result<Option<Opnd>> {
        let frame = format!("{}__f", fr.label);
        self.ins(format!("jsr {}", fr.label));
        if fr.ret_size == 0 {
            return Ok(None);
        }
        let t = self.temp(fr.ret_size);
        if fr.ret_regs() > 0 {
            let regs = ["sta", "stx", "sty"];
            for k in 0..fr.ret_size {
                self.ins(format!("{} {}", regs[k as usize], t.addr(k)));
            }
        } else if fr.asm {
            self.copy(&t, &Opnd::mem(&format!("{}__res", fr.label), 0, fr.ret_size), fr.ret_size);
        } else {
            self.copy(&t, &Opnd::mem(&frame, fr.ret_off as i32, fr.ret_size), fr.ret_size);
        }
        Ok(Some(t))
    }

    fn builtin(&mut self, e: &Expr, b: Builtin, args: &[Expr]) -> Result<Option<Opnd>> {
        let rt = self.ty(e);
        match b {
            Builtin::Len | Builtin::Cap => {
                let xt = self.ty(&args[0]);
                let x = self.val(&args[0])?;
                let off = if b == Builtin::Cap && !self.g.p.types.is_string(xt) { 4 } else { 2 };
                Ok(Some(x.shift(off, 2)))
            }
            Builtin::Copy => {
                let d = self.val(&args[0])?;
                let d = self.stable(d, &args[1]);
                let s = self.val(&args[1])?;
                let es = self.size(self.g.p.types.elem(self.ty(&args[0])).unwrap());
                let n = self.temp(2);
                let (use_d, use_s, done) = (self.new_label(), self.new_label(), self.new_label());
                self.lt_branch(&d.shift(2, 2), &s.shift(2, 2), 2, false, &use_d, &use_s);
                self.label(&use_s);
                self.copy(&n, &s.shift(2, 2), 2);
                self.ins(format!("jmp {}", done));
                self.label(&use_d);
                self.copy(&n, &d.shift(2, 2), 2);
                self.label(&done);
                let bytes = self.scaled_index(&n, false, es);
                self.copy(&Opnd::mem("rt_n", 0, 2), &bytes, 2);
                self.set_ptr("zp_ptr0", &s.shift(0, 2));
                self.set_ptr("zp_ptr1", &d.shift(0, 2));
                self.ins("jsr rt_memcpy");
                Ok(Some(n))
            }
            Builtin::Clear => {
                let s = self.val(&args[0])?;
                let es = self.size(self.g.p.types.elem(self.ty(&args[0])).unwrap());
                let bytes = self.scaled_index(&s.shift(2, 2), false, es);
                self.copy(&Opnd::mem("rt_n", 0, 2), &bytes, 2);
                self.set_ptr("zp_ptr1", &s.shift(0, 2));
                self.ins("jsr rt_memzero");
                Ok(None)
            }
            Builtin::Min | Builtin::Max => {
                let n = self.size(rt);
                let dst = self.temp(n);
                let first = self.val(&args[0])?;
                self.copy(&dst, &first, n);
                let signed = self.signed(rt);
                for a in &args[1..] {
                    let ao = self.val(a)?;
                    let (keep, take) = (self.new_label(), self.new_label());
                    if self.g.p.types.is_string(rt) {
                        return err(a.pos, "min/max of strings is not supported");
                    }
                    if b == Builtin::Min {
                        self.lt_branch(&ao, &dst, n, signed, &take, &keep);
                    } else {
                        self.lt_branch(&dst, &ao, n, signed, &take, &keep);
                    }
                    self.label(&take);
                    self.copy(&dst, &ao, n);
                    self.label(&keep);
                }
                Ok(Some(dst))
            }
            Builtin::Print | Builtin::Println => {
                // constant text is collected and stored in the code
                let mut text: Vec<u8> = vec![];
                for (k, a) in args.iter().enumerate() {
                    if k > 0 && b == Builtin::Println {
                        text.push(0x20);
                    }
                    if let Some(ConstVal::Str(s)) = self.info(a).val {
                        text.extend(to_petscii(&s, self.g.charset));
                        continue;
                    }
                    self.print_text(&text);
                    text.clear();
                    self.print_value(a)?;
                }
                if b == Builtin::Println {
                    text.push(0x0d);
                }
                self.print_text(&text);
                Ok(None)
            }
            Builtin::Panic => {
                let t = self.ty(&args[0]);
                if self.g.p.types.is_string(t) {
                    let s = self.val(&args[0])?;
                    self.set_ptr("zp_ptr0", &s.shift(0, 2));
                    self.copy(&Opnd::mem("rt_n", 0, 2), &s.shift(2, 2), 2);
                    self.ins("jmp rt_panic_msg");
                } else {
                    self.ins("jmp rt_panic");
                }
                Ok(None)
            }
            Builtin::New => {
                let et = self.g.p.types.pointer_elem(rt).unwrap();
                let n = self.size(et);
                let s = self.storage(n);
                if !self.is_init {
                    self.zero(&s, n);
                }
                Ok(Some(s.address()))
            }
            Builtin::Make => {
                let et = self.g.p.types.elem(rt).unwrap();
                let es = self.size(et);
                let len = self.info(&args[1]).val.and_then(|v| v.int()).unwrap_or(0);
                let cap = if args.len() > 2 { self.info(&args[2]).val.and_then(|v| v.int()).unwrap_or(len) } else { len };
                let s = self.storage(cap as u32 * es);
                if !self.is_init {
                    self.zero(&s, cap as u32 * es);
                }
                Ok(Some(Opnd::parts(vec![s.address(), Opnd::imm(len, 2), Opnd::imm(cap, 2)])))
            }
            Builtin::USlice | Builtin::UString => {
                let p = self.val(&args[0])?;
                let p = self.stable(p, &args[1]);
                let no = self.val(&args[1])?;
                let s = self.signed(self.ty(&args[1]));
                let n = self.widen(&no, s, 2);
                let size = if b == Builtin::USlice { 6 } else { 4 };
                let t = self.temp(size);
                self.copy(&t.shift(0, 2), &p, 2);
                self.copy(&t.shift(2, 2), &n, 2);
                if b == Builtin::USlice {
                    self.copy(&t.shift(4, 2), &n, 2);
                }
                Ok(Some(t))
            }
            Builtin::UAdd => {
                let p = self.val(&args[0])?;
                let no = self.val(&args[1])?;
                let s = self.signed(self.ty(&args[1]));
                let n = self.widen(&no, s, 2);
                let t = self.temp(2);
                self.add(&t, &p, &n, 2);
                Ok(Some(t))
            }
            Builtin::UStringData | Builtin::USliceData => {
                let s = self.val(&args[0])?;
                Ok(Some(s.shift(0, 2)))
            }
            Builtin::Sizeof | Builtin::Alignof | Builtin::Offsetof => unreachable!("constant"),
            Builtin::Append | Builtin::Recover | Builtin::Unsupported(_) => err(e.pos, "unsupported builtin"),
        }
    }

    fn print_text(&mut self, text: &[u8]) {
        if text.len() == 1 {
            self.ins(format!("lda #${:02x}", text[0]));
            self.ins("jsr $ffd2");
            return;
        }
        for chunk in text.chunks(250) {
            self.ins("jsr rt_print_inline");
            let mut bytes = vec![format!("{}", chunk.len())];
            bytes.extend(chunk.iter().map(|c| format!("${:02x}", c)));
            for line in bytes.chunks(16) {
                self.ins(format!(".byte {}", line.join(", ")));
            }
        }
    }

    fn print_value(&mut self, a: &Expr) -> Result<()> {
        let t = self.ty(a);
        let o = self.val(a)?;
        let ty = &self.g.p.types;
        if ty.is_string(t) {
            self.set_ptr("zp_ptr0", &o.shift(0, 2));
            self.copy(&Opnd::mem("rt_n", 0, 2), &o.shift(2, 2), 2);
            self.ins("jsr rt_print_str");
        } else if ty.is_bool(t) {
            self.ins(format!("lda {}", o.b(0)));
            self.ins("jsr rt_print_bool");
        } else {
            let n = self.size(t);
            if n > 4 {
                return err(a.pos, format!("cannot print {}", self.g.p.types.name(t)));
            }
            let signed = self.signed(t);
            if n <= 2 {
                let w = self.widen(&o, signed, 2);
                self.ins(format!("ldx {}", w.b(1)));
                self.ins(format!("lda {}", w.b(0)));
                self.ins(if signed { "jsr rt_print_i16" } else { "jsr rt_print_u16" });
                return Ok(());
            }
            let w = self.widen(&o, signed, 4);
            self.copy(&Opnd::mem("rt_a", 0, 4), &w, 4);
            self.ins(if signed { "jsr rt_print_i32" } else { "jsr rt_print_u32" });
        }
        Ok(())
    }

    // ---- statements ----

    fn stmts(&mut self, list: &[Stmt]) -> Result<()> {
        for s in list {
            self.stmt(s)?;
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt) -> Result<()> {
        self.tmp = 0;
        self.comment(s.pos());
        match s {
            Stmt::Empty => Ok(()),
            Stmt::Unsupported { what, pos } => err(*pos, format!("{} not supported", what)),
            Stmt::Block(b) => self.stmts(&b.stmts),
            Stmt::Go { call, pos } => self.go_stmt(call, *pos),
            Stmt::Expr(e) => self.discard(e),
            Stmt::Decl(Decl::Var(specs)) => {
                for sp in specs {
                    self.tmp = 0;
                    let vars: Vec<Option<VarId>> = sp.names.iter().map(|n| self.body.decl_vars.get(&n.pos).copied()).collect();
                    if sp.values.is_empty() {
                        for v in vars.iter().flatten() {
                            let loc = self.var_loc(*v);
                            self.zero(&loc, loc.size);
                        }
                    } else if sp.values.len() == vars.len() {
                        let mut tmps = vec![];
                        for e in &sp.values {
                            tmps.push(self.val_stable(e)?);
                        }
                        for (v, o) in vars.iter().zip(tmps) {
                            if let Some(v) = v {
                                if self.g.p.vars[*v].name == "_" {
                                    continue;
                                }
                                let loc = self.var_loc(*v);
                                self.copy(&loc, &o, loc.size);
                            }
                        }
                    } else {
                        let t = self.call(&sp.values[0])?.unwrap();
                        let tt = self.ty(&sp.values[0]);
                        for (k, v) in vars.iter().enumerate() {
                            if let Some(v) = v {
                                let loc = self.var_loc(*v);
                                let off = self.g.p.types.tuple_offset(tt, k);
                                self.copy(&loc, &t.shift(off, loc.size), loc.size);
                            }
                        }
                    }
                }
                Ok(())
            }
            Stmt::Decl(_) => Ok(()),
            Stmt::IncDec { x, inc, .. } => self.incdec(x, *inc),
            Stmt::Assign { lhs, op, rhs, pos } => self.assign(lhs, op, rhs, *pos),
            Stmt::If { init, cond, then, els, .. } => {
                if let Some(i) = init {
                    self.stmt(i)?;
                }
                self.tmp = 0;
                let (t, f, end) = (self.new_label(), self.new_label(), self.new_label());
                self.cond(cond, &t, &f)?;
                self.label(&t);
                self.stmts(&then.stmts)?;
                if els.is_some() {
                    self.ins(format!("jmp {}", end));
                }
                self.label(&f);
                if let Some(e) = els {
                    self.stmt(e)?;
                    self.label(&end);
                }
                Ok(())
            }
            Stmt::For { init, cond, post, body, .. } => {
                let label = self.pending_label.take();
                self.narrow_counter(init.as_deref(), cond.as_ref(), post.as_deref(), body);
                if let Some(i) = init {
                    self.stmt(i)?;
                }
                let (top, bodyl, cont, end) = (self.new_label(), self.new_label(), self.new_label(), self.new_label());
                self.label(&top);
                self.tmp = 0;
                if let Some(c) = cond {
                    self.cond(c, &bodyl, &end)?;
                }
                self.label(&bodyl);
                self.loops.push(Loop { label, brk: end.clone(), cont: Some(cont.clone()) });
                self.stmts(&body.stmts)?;
                self.loops.pop();
                self.label(&cont);
                if let Some(p) = post {
                    self.stmt(p)?;
                }
                self.ins(format!("jmp {}", top));
                self.label(&end);
                Ok(())
            }
            Stmt::Range { key, value, x, body, .. } => self.range(key.as_ref(), value.as_ref(), x, body),
            Stmt::Switch { init, tag, clauses, .. } => self.switch(init.as_deref(), tag.as_ref(), clauses),
            Stmt::Return { results, .. } => {
                if results.len() == 1 && self.rets.len() > 1 {
                    let t = self.call(&results[0])?.unwrap();
                    let total: u32 = self.rets.iter().map(|r| r.size).sum();
                    let base = self.rets[0].clone();
                    self.copy(&base.resize(total), &t, total);
                } else if self.body.named_results && results.len() > 1 {
                    let mut tmps = vec![];
                    for r in results {
                        let o = self.val(r)?;
                        let t = self.temp(o.size);
                        self.copy(&t, &o, o.size);
                        tmps.push(t);
                    }
                    for (r, t) in self.rets.clone().iter().zip(tmps) {
                        self.copy(r, &t, r.size);
                    }
                } else {
                    for (r, e) in self.rets.clone().iter().zip(results) {
                        self.val_into(e, r)?;
                    }
                }
                self.ret();
                Ok(())
            }
            Stmt::Branch { kind, label, pos } => {
                let name = label.as_ref().map(|l| l.name.clone());
                match *kind {
                    "fallthrough" => match self.fallthrough.last().cloned().flatten() {
                        Some(l) => {
                            self.ins(format!("jmp {}", l));
                            Ok(())
                        }
                        None => err(*pos, "fallthrough statement out of place"),
                    },
                    "break" | "continue" => {
                        let target = self
                            .loops
                            .iter()
                            .rev()
                            .find(|l| (name.is_none() || l.label == name) && (*kind == "break" || l.cont.is_some()))
                            .map(|l| if *kind == "break" { l.brk.clone() } else { l.cont.clone().unwrap() });
                        match target {
                            Some(t) => {
                                self.ins(format!("jmp {}", t));
                                Ok(())
                            }
                            None => err(*pos, format!("{} is not in a loop, switch or labeled statement", kind)),
                        }
                    }
                    _ => err(*pos, "goto is not supported"),
                }
            }
            Stmt::Labeled { label, stmt } => {
                self.pending_label = Some(label.name.clone());
                let r = self.stmt(stmt);
                self.pending_label = None;
                r
            }
        }
    }

    /// go f(args): the function runs as a task of its own (rt_go in the
    /// runtime), switched by the timer interrupt.
    fn go_stmt(&mut self, call: &Expr, pos: Pos) -> Result<()> {
        let call = strip_paren(call);
        let ExprKind::Call { fun, args, .. } = &call.kind else { return err(pos, "go needs a function call") };
        match self.body.calls.get(&call.id).cloned() {
            Some(CallKind::Static(i)) => {
                self.static_call(call, i, None, args, true)?;
            }
            Some(CallKind::Method(i, mode)) => {
                let recv = self.receiver(call, fun, i, mode)?;
                self.static_call(call, i, Some(recv), args, true)?;
            }
            Some(CallKind::Dynamic) => {
                let ft = self.ty(fun);
                let Type::Func(sig) = self.g.p.types.under_type(ft).clone() else { unreachable!() };
                if !sig.params.is_empty() || !sig.results.is_empty() {
                    return err(pos, "go with a function value needs a func() without parameters and results");
                }
                let fv = self.val(fun)?;
                self.copy(&Opnd::mem("rt_jvec", 0, 2), &fv, 2);
                self.g.uses_go = true;
                self.ins("jsr rt_go");
            }
            _ => return err(pos, "go needs a call of a function or method"),
        }
        Ok(())
    }

    /// The value in memory that later evaluations do not change.
    fn val_stable(&mut self, e: &Expr) -> Result<Opnd> {
        let o = self.val(e)?;
        if o.kind == K::Mem && !o.sym.ends_with("__t") {
            let t = self.temp(o.size);
            self.copy(&t, &o, o.size);
            return Ok(t);
        }
        Ok(o)
    }

    fn incdec(&mut self, x: &Expr, inc: bool) -> Result<()> {
        let n = self.lsize(x);
        let a = self.addr(x)?;
        if a.is_static() && a.idx.is_none() && n <= 2 {
            let m = a.as_mem(n);
            if inc {
                self.ins(format!("inc {}", m.addr(0)));
                if n == 2 {
                    let l = self.new_label();
                    self.ins(format!("bne {}", l));
                    self.ins(format!("inc {}", m.addr(1)));
                    self.label(&l);
                }
            } else if n == 1 {
                self.ins(format!("dec {}", m.addr(0)));
            } else {
                let l = self.new_label();
                self.ins(format!("lda {}", m.addr(0)));
                self.ins(format!("bne {}", l));
                self.ins(format!("dec {}", m.addr(1)));
                self.label(&l);
                self.ins(format!("dec {}", m.addr(0)));
            }
            return Ok(());
        }
        let tmp = self.temp(n);
        self.load(&tmp, &a, n);
        if inc {
            self.add(&tmp, &tmp.clone(), &Opnd::imm(1, n), n);
        } else {
            self.sub(&tmp, &tmp.clone(), &Opnd::imm(1, n), n);
        }
        self.store(&a, &tmp, n);
        Ok(())
    }

    fn assign(&mut self, lhs: &[Expr], op: &str, rhs: &[Expr], pos: Pos) -> Result<()> {
        if op != "=" && op != ":=" {
            let bop = &op[..op.len() - 1];
            let x = &lhs[0];
            let t = self.ty(x);
            let n = self.lsize(x);
            let signed = self.signed(t);
            let a = self.addr(x)?;
            let (dst, dynamic) = if a.is_static() && a.idx.is_none() {
                (a.as_mem(n), false)
            } else {
                let tmp = self.temp(n);
                self.load(&tmp, &a, n);
                (tmp, true)
            };
            let y = &rhs[0];
            match bop {
                "<<" | ">>" => {
                    if let Some(k) = self.info(y).val.and_then(|v| v.int()) {
                        let src = self.temp(n);
                        self.copy(&src, &dst, n);
                        self.shift_const(&dst, &src, n, k.min(255) as u32, bop == "<<", signed);
                    } else {
                        let yo = self.val(y)?;
                        self.shift_var(&dst, &dst.clone(), &yo, n, bop == "<<", signed);
                    }
                }
                _ => {
                    let yo = self.val(y)?;
                    match bop {
                        "+" => self.add(&dst, &dst.clone(), &yo, n),
                        "-" => self.sub(&dst, &dst.clone(), &yo, n),
                        "&" | "|" | "^" => {
                            let mn = match bop {
                                "&" => "and",
                                "|" => "ora",
                                _ => "eor",
                            };
                            for i in 0..n {
                                self.ins(format!("lda {}", dst.b(i)));
                                self.ins(format!("{} {}", mn, yo.b(i)));
                                self.ins(format!("sta {}", dst.addr(i)));
                            }
                        }
                        "&^" => {
                            for i in 0..n {
                                self.ins(format!("lda {}", yo.b(i)));
                                self.ins("eor #$ff");
                                self.ins(format!("and {}", dst.b(i)));
                                self.ins(format!("sta {}", dst.addr(i)));
                            }
                        }
                        _ => {
                            let d2 = dst.clone();
                            self.muldiv(bop, &d2, &dst, &yo, n, signed, pos)?;
                        }
                    }
                }
            }
            if dynamic {
                self.store(&a, &dst, n);
            }
            return Ok(());
        }
        if lhs.len() > 1 && rhs.len() == 1 {
            let t = self.call(&rhs[0])?.unwrap();
            let tt = self.ty(&rhs[0]);
            for (k, l) in lhs.iter().enumerate() {
                if is_blank_expr(l) {
                    continue;
                }
                let off = self.g.p.types.tuple_offset(tt, k);
                let n = self.size(self.ty(l));
                let a = self.addr(l)?;
                self.store(&a, &t.shift(off, n), n);
            }
            return Ok(());
        }
        if lhs.len() == 1 {
            let l = &lhs[0];
            if is_blank_expr(l) {
                return self.discard(&rhs[0]);
            }
            let n = self.lsize(l);
            let a = self.addr(l)?;
            if a.is_static() && a.idx.is_none() {
                let dst = a.as_mem(n);
                return self.val_into(&rhs[0], &dst);
            }
            let o = self.val(&rhs[0])?;
            self.store(&a, &o, n);
            return Ok(());
        }
        // parallel assignment: evaluate everything first
        let mut vals = vec![];
        for r in rhs {
            vals.push(self.val_stable(r)?);
        }
        for (l, o) in lhs.iter().zip(vals) {
            if is_blank_expr(l) {
                continue;
            }
            let n = self.size(self.ty(l));
            let a = self.addr(l)?;
            self.store(&a, &o, n);
        }
        Ok(())
    }

    fn range(&mut self, key: Option<&Expr>, value: Option<&Expr>, x: &Expr, body: &Block) -> Result<()> {
        let label = self.pending_label.take();
        let xt = self.ty(x);
        let blank = |e: Option<&Expr>| e.is_none_or(is_blank_expr);
        let key = if blank(key) { None } else { key };
        let value = if blank(value) { None } else { value };
        let (top, cont, end) = (self.new_label(), self.new_label(), self.new_label());
        let under = self.g.p.types.under_type(xt).clone();
        if let Type::Basic(b) = under {
            if b.is_integer() {
                let n = self.size(xt);
                let count = self.val(x)?;
                let count = if count.kind == K::Mem {
                    let c = self.alloc(n);
                    self.copy(&c, &count, n);
                    c
                } else {
                    count
                };
                let i = self.alloc(n);
                self.zero(&i, n);
                self.label(&top);
                let (bl, _) = (self.new_label(), 0);
                let signed = self.signed(xt);
                self.lt_branch(&i, &count, n, signed, &bl, &end);
                self.label(&bl);
                if let Some(k) = key {
                    let a = self.addr(k)?;
                    self.store(&a, &i, n);
                }
                self.loops.push(Loop { label, brk: end.clone(), cont: Some(cont.clone()) });
                self.stmts(&body.stmts)?;
                self.loops.pop();
                self.label(&cont);
                self.add(&i, &i.clone(), &Opnd::imm(1, n), n);
                self.ins(format!("jmp {}", top));
                self.label(&end);
                return Ok(());
            }
        }
        // arrays, pointers to arrays, slices, strings
        let (base, len, es, et, limit) = match under {
            Type::Array(n, et) => {
                let a = self.place(x)?;
                let b = self.addr_value(&a);
                let b = if b.kind == K::Mem {
                    let s = self.alloc(2);
                    self.copy(&s, &b, 2);
                    s
                } else {
                    b
                };
                let es = self.size(et);
                (b, Opnd::imm(n as i128, 2), es, et, n as u32 * es)
            }
            Type::Pointer(p) => {
                let (n, et) = match self.g.p.types.under_type(p) {
                    Type::Array(n, et) => (*n, *et),
                    _ => unreachable!(),
                };
                let pv = self.val(x)?;
                let s = self.alloc(2);
                self.copy(&s, &pv, 2);
                let es = self.size(et);
                (s, Opnd::imm(n as i128, 2), es, et, n as u32 * es)
            }
            Type::Slice(et) => {
                let sv = self.val(x)?;
                let s = self.alloc(4);
                self.copy(&s, &sv, 4);
                let es = self.size(et);
                (s.shift(0, 2), s.shift(2, 2), es, et, 0)
            }
            _ => {
                let sv = self.val(x)?;
                let s = if sv.kind == K::Mem || sv.kind == K::Part && sv.parts.len() > 1 && !sv.is_const() {
                    let s = self.alloc(4);
                    self.copy(&s, &sv, 4);
                    s
                } else {
                    sv
                };
                let u8t = self.g.p.types.basic(Basic::Uint8);
                (norm_base(&s), s.shift(2, 2), 1, u8t, 0)
            }
        };
        let i = self.alloc(2);
        self.zero(&i, 2);
        self.label(&top);
        let bl = self.new_label();
        self.lt_branch(&i, &len, 2, false, &bl, &end);
        self.label(&bl);
        if let Some(k) = key {
            let a = self.addr(k)?;
            let n = self.size(self.ty(k));
            self.store(&a, &i, n);
        }
        if let Some(v) = value {
            let vt = self.ty(v);
            let vn = self.size(vt);
            let mut a = Amode::of_ptr(base.clone());
            a.idx = Some(i.clone());
            a.scale = es;
            a.limit = if base.is_const() { limit } else { 0 };
            let en = self.size(et);
            let tmp = self.temp(vn.max(en));
            self.load(&tmp, &a, en);
            if vn > en {
                self.extend(&tmp, vn, &tmp.resize(en), en, false);
            }
            let va = self.addr(v)?;
            self.store(&va, &tmp.resize(vn), vn);
        }
        self.loops.push(Loop { label, brk: end.clone(), cont: Some(cont.clone()) });
        self.stmts(&body.stmts)?;
        self.loops.pop();
        self.label(&cont);
        self.add(&i, &i.clone(), &Opnd::imm(1, 2), 2);
        self.ins(format!("jmp {}", top));
        self.label(&end);
        Ok(())
    }

    fn switch(&mut self, init: Option<&Stmt>, tag: Option<&Expr>, clauses: &[CaseClause]) -> Result<()> {
        let label = self.pending_label.take();
        if let Some(i) = init {
            self.stmt(i)?;
        }
        self.tmp = 0;
        let end = self.new_label();
        let tagv = match tag {
            Some(t) => {
                let tt = self.ty(t);
                let o = self.val(t)?;
                let o = if o.is_const() {
                    o
                } else {
                    let s = self.alloc(o.size);
                    self.copy(&s, &o, o.size);
                    s
                };
                Some((o, tt))
            }
            None => None,
        };
        let bodies: Vec<String> = clauses.iter().map(|_| self.new_label()).collect();
        let mut default = None;
        for (k, c) in clauses.iter().enumerate() {
            if c.default {
                default = Some(k);
                continue;
            }
            for ce in &c.exprs {
                self.tmp = 0;
                let next = self.new_label();
                match &tagv {
                    Some((tv, tt)) => {
                        let co = self.val(ce)?;
                        self.cmp_values("==", tv, &co, *tt, &bodies[k], &next);
                    }
                    None => self.cond(ce, &bodies[k], &next)?,
                }
                self.label(&next);
            }
        }
        match default {
            Some(d) => self.ins(format!("jmp {}", bodies[d])),
            None => self.ins(format!("jmp {}", end)),
        }
        for (k, c) in clauses.iter().enumerate() {
            self.label(&bodies[k]);
            self.fallthrough.push(bodies.get(k + 1).cloned());
            self.loops.push(Loop { label: label.clone(), brk: end.clone(), cont: None });
            let r = self.stmts(&c.body);
            self.loops.pop();
            self.fallthrough.pop();
            r?;
            self.ins(format!("jmp {}", end));
        }
        self.label(&end);
        Ok(())
    }
}


fn is_blank_expr(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Ident(n) if n == "_")
}

/// Whether e may read dst (conservative: calls, derefs and the same variable).
fn refers_to(e: &Expr, dst: &Opnd, f: &F) -> bool {
    match &e.kind {
        ExprKind::Ident(_) => match f.info(e).kind {
            Kind::Var(v) => match f.vars.get(&v).cloned().or_else(|| f.g.globals.get(&v).cloned()) {
                Some(o) => o.overlaps(dst),
                None => false,
            },
            _ => false,
        },
        ExprKind::Call { .. } | ExprKind::Star(_) => true,
        ExprKind::Index(x, i) => refers_to(x, dst, f) || i.iter().any(|i| refers_to(i, dst, f)) || true,
        ExprKind::Paren(x) | ExprKind::Unary(_, x) | ExprKind::Selector(x, _) => refers_to(x, dst, f),
        ExprKind::Binary(_, x, y) => refers_to(x, dst, f) || refers_to(y, dst, f),
        ExprKind::Composite { elts, .. } => elts.iter().any(|el| refers_to(&el.value, dst, f)),
        ExprKind::Slice { .. } => true,
        _ => false,
    }
}

/// Calls f for every expression that a statement assigns to (also ++, --
/// and the variables of a range clause), in nested statements too.
fn walk_lhs(stmts: &[Stmt], f: &mut dyn FnMut(&Expr)) {
    for s in stmts {
        match s {
            Stmt::Assign { lhs, .. } => {
                for e in lhs {
                    f(strip_paren(e));
                }
            }
            Stmt::IncDec { x, .. } => f(strip_paren(x)),
            Stmt::Block(b) => walk_lhs(&b.stmts, f),
            Stmt::If { init, then, els, .. } => {
                if let Some(i) = init {
                    walk_lhs(std::slice::from_ref(i), f);
                }
                walk_lhs(&then.stmts, f);
                if let Some(e) = els {
                    walk_lhs(std::slice::from_ref(e), f);
                }
            }
            Stmt::For { init, post, body, .. } => {
                for x in [init, post].into_iter().flatten() {
                    walk_lhs(std::slice::from_ref(x), f);
                }
                walk_lhs(&body.stmts, f);
            }
            Stmt::Range { key, value, body, .. } => {
                for e in key.iter().chain(value) {
                    f(strip_paren(e));
                }
                walk_lhs(&body.stmts, f);
            }
            Stmt::Switch { init, clauses, .. } => {
                if let Some(i) = init {
                    walk_lhs(std::slice::from_ref(i), f);
                }
                for c in clauses {
                    walk_lhs(&c.body, f);
                }
            }
            Stmt::Labeled { stmt, .. } => walk_lhs(std::slice::from_ref(stmt), f),
            _ => {}
        }
    }
}

/// Calls f for every expression in the statements, outermost first.
fn walk_stmts(stmts: &[Stmt], f: &mut dyn FnMut(&Expr)) {
    for s in stmts {
        walk_stmt(s, f);
    }
}

fn walk_stmt(s: &Stmt, f: &mut dyn FnMut(&Expr)) {
    match s {
        Stmt::Decl(Decl::Var(specs)) => {
            for sp in specs {
                for v in &sp.values {
                    walk_expr(v, f);
                }
            }
        }
        Stmt::Decl(_) | Stmt::Branch { .. } | Stmt::Unsupported { .. } | Stmt::Empty => {}
        Stmt::Expr(e) => walk_expr(e, f),
        Stmt::Go { call, .. } => walk_expr(call, f),
        Stmt::Assign { lhs, rhs, .. } => {
            for e in lhs.iter().chain(rhs) {
                walk_expr(e, f);
            }
        }
        Stmt::IncDec { x, .. } => walk_expr(x, f),
        Stmt::Block(b) => walk_stmts(&b.stmts, f),
        Stmt::If { init, cond, then, els, .. } => {
            if let Some(i) = init {
                walk_stmt(i, f);
            }
            walk_expr(cond, f);
            walk_stmts(&then.stmts, f);
            if let Some(e) = els {
                walk_stmt(e, f);
            }
        }
        Stmt::For { init, cond, post, body, .. } => {
            if let Some(i) = init {
                walk_stmt(i, f);
            }
            if let Some(c) = cond {
                walk_expr(c, f);
            }
            if let Some(p) = post {
                walk_stmt(p, f);
            }
            walk_stmts(&body.stmts, f);
        }
        Stmt::Range { key, value, x, body, .. } => {
            for e in key.iter().chain(value) {
                walk_expr(e, f);
            }
            walk_expr(x, f);
            walk_stmts(&body.stmts, f);
        }
        Stmt::Switch { init, tag, clauses, .. } => {
            if let Some(i) = init {
                walk_stmt(i, f);
            }
            if let Some(t) = tag {
                walk_expr(t, f);
            }
            for c in clauses {
                for e in &c.exprs {
                    walk_expr(e, f);
                }
                walk_stmts(&c.body, f);
            }
        }
        Stmt::Return { results, .. } => {
            for e in results {
                walk_expr(e, f);
            }
        }
        Stmt::Labeled { stmt, .. } => walk_stmt(stmt, f),
    }
}

fn walk_expr(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    match &e.kind {
        ExprKind::Composite { elts, .. } => {
            for el in elts {
                if let Some(k) = &el.key {
                    walk_expr(k, f);
                }
                walk_expr(&el.value, f);
            }
        }
        ExprKind::Paren(x) | ExprKind::Selector(x, _) | ExprKind::Star(x) | ExprKind::Unary(_, x) => walk_expr(x, f),
        ExprKind::TypeAssert(x, _) => walk_expr(x, f),
        ExprKind::Index(x, idx) => {
            walk_expr(x, f);
            for i in idx {
                walk_expr(i, f);
            }
        }
        ExprKind::Slice { x, lo, hi, max } => {
            walk_expr(x, f);
            for b in [lo, hi, max].into_iter().flatten() {
                walk_expr(b, f);
            }
        }
        ExprKind::Call { fun, args, .. } => {
            walk_expr(fun, f);
            for a in args {
                walk_expr(a, f);
            }
        }
        ExprKind::Binary(_, x, y) => {
            walk_expr(x, f);
            walk_expr(y, f);
        }
        _ => {}
    }
}
