//! Operands (where the bytes of a value are) and addressing modes.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum K {
    Imm,
    Sym,
    Mem,
    Part,
}

#[derive(Clone, Debug)]
pub struct Opnd {
    pub kind: K,
    pub imm: Vec<u8>,
    pub neg: bool,
    pub sym: String,
    pub off: i32,
    pub sb: u32,
    pub size: u32,
    pub parts: Vec<Opnd>,
}

pub fn sym_expr(sym: &str, off: i32) -> String {
    match off {
        0 => sym.to_string(),
        o if o > 0 => format!("{}+{}", sym, o),
        o => format!("{}-{}", sym, -o),
    }
}

fn paren(s: &str) -> String {
    if s.contains('+') || s.contains('-') {
        format!("({})", s)
    } else {
        s.to_string()
    }
}

impl Opnd {
    pub fn imm(v: i128, size: u32) -> Opnd {
        let b = (0..size).map(|i| ((v >> (8 * i)) & 0xff) as u8).collect();
        Opnd { kind: K::Imm, imm: b, neg: false, sym: String::new(), off: 0, sb: 0, size, parts: vec![] }
    }
    pub fn mem(sym: &str, off: i32, size: u32) -> Opnd {
        Opnd { kind: K::Mem, imm: vec![], neg: false, sym: sym.to_string(), off, sb: 0, size, parts: vec![] }
    }
    pub fn sym(sym: &str, off: i32) -> Opnd {
        Opnd { kind: K::Sym, imm: vec![], neg: false, sym: sym.to_string(), off, sb: 0, size: 2, parts: vec![] }
    }
    pub fn parts(ps: Vec<Opnd>) -> Opnd {
        let size = ps.iter().map(|p| p.size).sum();
        Opnd { kind: K::Part, imm: vec![], neg: false, sym: String::new(), off: 0, sb: 0, size, parts: ps }
    }

    fn part(&self, i: u32) -> Option<(&Opnd, u32)> {
        let mut i = i;
        for p in &self.parts {
            if i < p.size {
                return Some((p, i));
            }
            i -= p.size;
        }
        None
    }

    pub fn imm_byte(&self, i: u32) -> Option<u8> {
        match self.kind {
            K::Part => match self.part(i) {
                Some((p, j)) => p.imm_byte(j),
                None => Some(0),
            },
            K::Imm => Some(if (i as usize) < self.imm.len() {
                self.imm[i as usize]
            } else if self.neg {
                0xff
            } else {
                0
            }),
            K::Sym => {
                if self.sb + i >= 2 {
                    Some(0)
                } else {
                    None
                }
            }
            K::Mem => None,
        }
    }

    /// 6502 operand text for byte i.
    pub fn b(&self, i: u32) -> String {
        match self.kind {
            K::Part => match self.part(i) {
                Some((p, j)) => p.b(j),
                None => "#$00".into(),
            },
            K::Imm => format!("#${:02x}", self.imm_byte(i).unwrap()),
            K::Sym => match self.sb + i {
                0 => format!("#<{}", paren(&sym_expr(&self.sym, self.off))),
                1 => format!("#>{}", paren(&sym_expr(&self.sym, self.off))),
                _ => "#$00".into(),
            },
            K::Mem => {
                if i >= self.size && self.size > 0 {
                    "#$00".into() // zero extension
                } else {
                    sym_expr(&self.sym, self.off + i as i32)
                }
            }
        }
    }

    /// Absolute address of byte i (memory operands only).
    pub fn addr(&self, i: u32) -> String {
        assert!(self.kind == K::Mem, "store to a constant operand");
        sym_expr(&self.sym, self.off + i as i32)
    }

    /// Byte i as a data expression.
    pub fn data(&self, i: u32) -> String {
        match self.kind {
            K::Part => match self.part(i) {
                Some((p, j)) => p.data(j),
                None => "0".into(),
            },
            K::Imm => format!("${:02x}", self.imm_byte(i).unwrap()),
            K::Sym => match self.sb + i {
                0 => format!("<{}", paren(&sym_expr(&self.sym, self.off))),
                1 => format!(">{}", paren(&sym_expr(&self.sym, self.off))),
                _ => "0".into(),
            },
            K::Mem => panic!("data of a memory operand"),
        }
    }

    pub fn shift(&self, k: u32, size: u32) -> Opnd {
        let mut n = self.clone();
        n.size = size;
        match self.kind {
            K::Imm => {
                n.imm = if (k as usize) < self.imm.len() { self.imm[k as usize..].to_vec() } else { vec![] };
            }
            K::Sym => n.sb = self.sb + k,
            K::Mem => n.off = self.off + k as i32,
            K::Part => {
                let mut ps = vec![];
                let mut skip = k;
                for p in &self.parts {
                    if skip >= p.size {
                        skip -= p.size;
                        continue;
                    }
                    ps.push(p.shift(skip, p.size - skip));
                    skip = 0;
                }
                n.parts = ps;
            }
        }
        n
    }

    pub fn resize(&self, size: u32) -> Opnd {
        self.shift(0, size)
    }

    pub fn is_const(&self) -> bool {
        self.kind != K::Mem
    }

    pub fn is_zero(&self) -> bool {
        (0..self.size).all(|i| self.imm_byte(i) == Some(0))
    }

    pub fn same(&self, o: &Opnd) -> bool {
        self.kind == K::Mem && o.kind == K::Mem && self.sym == o.sym && self.off == o.off
    }

    pub fn overlaps(&self, o: &Opnd) -> bool {
        self.kind == K::Mem
            && o.kind == K::Mem
            && self.sym == o.sym
            && self.off < o.off + o.size as i32
            && o.off < self.off + self.size as i32
    }

    /// The address of a memory operand as a constant.
    pub fn address(&self) -> Opnd {
        Opnd::sym(&self.sym, self.off)
    }
}

/// An address: base (+ off) (+ idx*scale). The base is a constant address
/// (Sym/Imm) or a pointer value in memory.
#[derive(Clone, Debug)]
pub struct Amode {
    pub base: Opnd,
    pub off: i32,
    pub idx: Option<Opnd>,
    pub idx_signed: bool,
    pub scale: u32,
    /// >0: idx*scale stays below this (indexing an array)
    pub limit: u32,
}

impl Amode {
    pub fn of_ptr(p: Opnd) -> Amode {
        Amode { base: norm_base(&p), off: 0, idx: None, idx_signed: false, scale: 1, limit: 0 }
    }

    pub fn is_static(&self) -> bool {
        self.base.kind == K::Imm || (self.base.kind == K::Sym && self.base.sb == 0)
    }

    fn base_value(&self) -> Option<i64> {
        if self.base.kind == K::Imm {
            Some(self.base.imm_byte(0).unwrap() as i64 | (self.base.imm_byte(1).unwrap() as i64) << 8)
        } else {
            None
        }
    }

    pub fn abs(&self, i: u32) -> String {
        if let Some(v) = self.base_value() {
            return format!("${:04x}", (v + self.off as i64 + i as i64) & 0xffff);
        }
        sym_expr(&self.base.sym, self.base.off + self.off + i as i32)
    }

    pub fn const_addr(&self) -> Opnd {
        if let Some(v) = self.base_value() {
            return Opnd::imm(((v + self.off as i64) & 0xffff) as i128, 2);
        }
        Opnd::sym(&self.base.sym, self.base.off + self.off)
    }

    /// The memory at a static address without index, as an operand.
    pub fn as_mem(&self, size: u32) -> Opnd {
        if let Some(v) = self.base_value() {
            return Opnd::mem(&format!("${:04x}", (v + self.off as i64) & 0xffff), 0, size);
        }
        Opnd::mem(&self.base.sym, self.base.off + self.off, size)
    }
}

/// The first two bytes of an operand as an address base.
pub fn norm_base(o: &Opnd) -> Opnd {
    let o = o.shift(0, 2);
    if o.kind == K::Part && !o.parts.is_empty() && o.parts[0].size >= 2 {
        return o.parts[0].shift(0, 2);
    }
    if o.kind == K::Imm && o.imm.len() < 2 {
        let mut b = o.imm.clone();
        b.resize(2, 0);
        let mut n = o.clone();
        n.imm = b;
        return n;
    }
    o
}
