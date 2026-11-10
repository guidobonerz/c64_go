//! Types, constant values and the C64 layout (no alignment, 16-bit int).

use std::collections::HashMap;

pub type TypeId = usize;
pub type PkgId = usize;
pub type VarId = usize;
pub type FuncId = usize;
pub type InstId = usize;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Basic {
    Bool,
    Int8,
    Int16,
    Int32,
    Int64,
    Uint8,
    Uint16,
    Uint32,
    Uint64,
    Int,
    Uint,
    Uintptr,
    String,
    UnsafePointer,
    Float32,
    Float64,
    UntypedBool,
    UntypedInt,
    UntypedRune,
    UntypedFloat,
    UntypedString,
    UntypedNil,
    Invalid,
}

impl Basic {
    pub fn is_untyped(self) -> bool {
        matches!(
            self,
            Basic::UntypedBool | Basic::UntypedInt | Basic::UntypedRune | Basic::UntypedFloat | Basic::UntypedString | Basic::UntypedNil
        )
    }
    pub fn is_integer(self) -> bool {
        matches!(
            self,
            Basic::Int8
                | Basic::Int16
                | Basic::Int32
                | Basic::Int64
                | Basic::Uint8
                | Basic::Uint16
                | Basic::Uint32
                | Basic::Uint64
                | Basic::Int
                | Basic::Uint
                | Basic::Uintptr
                | Basic::UntypedInt
                | Basic::UntypedRune
        )
    }
    pub fn is_unsigned(self) -> bool {
        matches!(self, Basic::Uint8 | Basic::Uint16 | Basic::Uint32 | Basic::Uint64 | Basic::Uint | Basic::Uintptr)
    }
    pub fn is_float(self) -> bool {
        matches!(self, Basic::Float32 | Basic::Float64 | Basic::UntypedFloat)
    }
    pub fn is_string(self) -> bool {
        matches!(self, Basic::String | Basic::UntypedString)
    }
    pub fn is_bool(self) -> bool {
        matches!(self, Basic::Bool | Basic::UntypedBool)
    }
    pub fn name(self) -> &'static str {
        match self {
            Basic::Bool => "bool",
            Basic::Int8 => "int8",
            Basic::Int16 => "int16",
            Basic::Int32 => "int32",
            Basic::Int64 => "int64",
            Basic::Uint8 => "uint8",
            Basic::Uint16 => "uint16",
            Basic::Uint32 => "uint32",
            Basic::Uint64 => "uint64",
            Basic::Int => "int",
            Basic::Uint => "uint",
            Basic::Uintptr => "uintptr",
            Basic::String => "string",
            Basic::UnsafePointer => "unsafe.Pointer",
            Basic::Float32 => "float32",
            Basic::Float64 => "float64",
            Basic::UntypedBool => "untyped bool",
            Basic::UntypedInt => "untyped int",
            Basic::UntypedRune => "untyped rune",
            Basic::UntypedFloat => "untyped float",
            Basic::UntypedString => "untyped string",
            Basic::UntypedNil => "untyped nil",
            Basic::Invalid => "invalid type",
        }
    }
    /// Value range of an integer type.
    pub fn range(self) -> Option<(i128, i128)> {
        Some(match self {
            Basic::Int8 => (-128, 127),
            Basic::Int16 | Basic::Int => (-32768, 32767),
            Basic::Int32 => (i32::MIN as i128, i32::MAX as i128),
            Basic::Int64 => (i64::MIN as i128, i64::MAX as i128),
            Basic::Uint8 => (0, 255),
            Basic::Uint16 | Basic::Uint | Basic::Uintptr => (0, 65535),
            Basic::Uint32 => (0, u32::MAX as i128),
            Basic::Uint64 => (0, u64::MAX as i128),
            _ => return None,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct StructField {
    pub name: String,
    pub ty: TypeId,
    pub embedded: bool,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Sig {
    pub params: Vec<TypeId>,
    pub results: Vec<TypeId>,
    pub variadic: bool,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Type {
    Basic(Basic),
    Pointer(TypeId),
    Slice(TypeId),
    Array(u64, TypeId),
    Struct(Vec<StructField>),
    Func(Sig),
    Tuple(Vec<TypeId>),
    Named(usize),
    TypeParam(usize),
    /// Constraint: union of (tilde, type); empty means any.
    Constraint(Vec<(bool, TypeId)>),
}

#[derive(Clone, Debug)]
pub struct Named {
    pub name: String,
    pub pkg: PkgId,
    pub underlying: Option<TypeId>,
    pub methods: Vec<(String, FuncId)>,
}

#[derive(Clone, Debug)]
pub struct TypeParamInfo {
    pub name: String,
    pub constraint: TypeId,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConstVal {
    Int(i128),
    Bool(bool),
    Str(Vec<u8>),
}

impl ConstVal {
    pub fn int(&self) -> Option<i128> {
        match self {
            ConstVal::Int(v) => Some(*v),
            _ => None,
        }
    }
}

pub struct Types {
    pub list: Vec<Type>,
    map: HashMap<Type, TypeId>,
    pub named: Vec<Named>,
    pub tparams: Vec<TypeParamInfo>,
    pub pkg_names: Vec<String>,
}

const BASICS: [Basic; 23] = [
    Basic::Bool,
    Basic::Int8,
    Basic::Int16,
    Basic::Int32,
    Basic::Int64,
    Basic::Uint8,
    Basic::Uint16,
    Basic::Uint32,
    Basic::Uint64,
    Basic::Int,
    Basic::Uint,
    Basic::Uintptr,
    Basic::String,
    Basic::UnsafePointer,
    Basic::Float32,
    Basic::Float64,
    Basic::UntypedBool,
    Basic::UntypedInt,
    Basic::UntypedRune,
    Basic::UntypedFloat,
    Basic::UntypedString,
    Basic::UntypedNil,
    Basic::Invalid,
];

impl Types {
    pub fn new() -> Types {
        let mut t = Types { list: vec![], map: HashMap::new(), named: vec![], tparams: vec![], pkg_names: vec![] };
        for b in BASICS {
            t.intern(Type::Basic(b));
        }
        t
    }

    pub fn intern(&mut self, ty: Type) -> TypeId {
        if let Some(&id) = self.map.get(&ty) {
            return id;
        }
        let id = self.list.len();
        self.list.push(ty.clone());
        self.map.insert(ty, id);
        id
    }

    pub fn basic(&self, b: Basic) -> TypeId {
        BASICS.iter().position(|x| *x == b).unwrap()
    }

    pub fn get(&self, t: TypeId) -> &Type {
        &self.list[t]
    }

    pub fn new_named(&mut self, name: String, pkg: PkgId) -> TypeId {
        self.named.push(Named { name, pkg, underlying: None, methods: vec![] });
        let n = self.named.len() - 1;
        self.intern(Type::Named(n))
    }

    pub fn new_tparam(&mut self, name: String, constraint: TypeId) -> TypeId {
        self.tparams.push(TypeParamInfo { name, constraint });
        let n = self.tparams.len() - 1;
        self.intern(Type::TypeParam(n))
    }

    pub fn pointer(&mut self, t: TypeId) -> TypeId {
        self.intern(Type::Pointer(t))
    }
    pub fn slice(&mut self, t: TypeId) -> TypeId {
        self.intern(Type::Slice(t))
    }
    pub fn array(&mut self, n: u64, t: TypeId) -> TypeId {
        self.intern(Type::Array(n, t))
    }
    pub fn tuple(&mut self, ts: Vec<TypeId>) -> TypeId {
        self.intern(Type::Tuple(ts))
    }

    /// The underlying type (Named resolved).
    pub fn under(&self, t: TypeId) -> TypeId {
        let mut t = t;
        for _ in 0..100 {
            match &self.list[t] {
                Type::Named(n) => match self.named[*n].underlying {
                    Some(u) => t = u,
                    None => return t,
                },
                _ => return t,
            }
        }
        t
    }

    pub fn under_type(&self, t: TypeId) -> &Type {
        &self.list[self.under(t)]
    }

    pub fn basic_of(&self, t: TypeId) -> Option<Basic> {
        match self.under_type(t) {
            Type::Basic(b) => Some(*b),
            _ => None,
        }
    }

    pub fn is_untyped(&self, t: TypeId) -> bool {
        matches!(self.list[t], Type::Basic(b) if b.is_untyped())
    }
    pub fn is_integer(&self, t: TypeId) -> bool {
        self.basic_of(t).is_some_and(|b| b.is_integer())
    }
    pub fn is_unsigned(&self, t: TypeId) -> bool {
        self.basic_of(t).is_some_and(|b| b.is_unsigned())
    }
    pub fn is_signed(&self, t: TypeId) -> bool {
        self.is_integer(t) && !self.is_unsigned(t)
    }
    pub fn is_string(&self, t: TypeId) -> bool {
        self.basic_of(t).is_some_and(|b| b.is_string())
    }
    pub fn is_bool(&self, t: TypeId) -> bool {
        self.basic_of(t).is_some_and(|b| b.is_bool())
    }
    pub fn is_float(&self, t: TypeId) -> bool {
        self.basic_of(t).is_some_and(|b| b.is_float())
    }
    pub fn is_pointer(&self, t: TypeId) -> bool {
        matches!(self.under_type(t), Type::Pointer(_)) || self.basic_of(t) == Some(Basic::UnsafePointer)
    }

    pub fn pointer_elem(&self, t: TypeId) -> Option<TypeId> {
        match self.under_type(t) {
            Type::Pointer(e) => Some(*e),
            _ => None,
        }
    }

    /// Element of an array, pointer to array, slice or string.
    pub fn elem(&self, t: TypeId) -> Option<TypeId> {
        match self.under_type(t) {
            Type::Array(_, e) | Type::Slice(e) => Some(*e),
            Type::Pointer(p) => match self.under_type(*p) {
                Type::Array(_, e) => Some(*e),
                _ => None,
            },
            Type::Basic(b) if b.is_string() => Some(self.basic(Basic::Uint8)),
            _ => None,
        }
    }

    /// Size in bytes on the C64.
    pub fn size(&self, t: TypeId) -> Result<u32, String> {
        Ok(match self.under_type(t) {
            Type::Basic(b) => match b {
                Basic::Bool | Basic::Int8 | Basic::Uint8 | Basic::UntypedBool => 1,
                Basic::Int16 | Basic::Uint16 | Basic::Int | Basic::Uint | Basic::Uintptr | Basic::UnsafePointer
                | Basic::UntypedInt | Basic::UntypedNil => 2,
                Basic::Int32 | Basic::Uint32 | Basic::UntypedRune => 4,
                Basic::Int64 | Basic::Uint64 => 8,
                Basic::String | Basic::UntypedString => 4,
                Basic::Invalid => 0,
                Basic::Float32 | Basic::Float64 | Basic::UntypedFloat => {
                    return Err("floating point is not supported on the C64".into())
                }
            },
            Type::Pointer(_) | Type::Func(_) => 2,
            Type::Slice(_) => 6,
            Type::Array(n, e) => {
                let es = self.size(*e)? as u64;
                let total = es * n;
                if total > 0xffff {
                    return Err(format!("array of {} bytes does not fit in memory", total));
                }
                total as u32
            }
            Type::Struct(fs) => {
                let mut n = 0;
                for f in fs {
                    n += self.size(f.ty)?;
                }
                n
            }
            Type::Tuple(ts) => {
                let mut n = 0;
                for t in ts {
                    n += self.size(*t)?;
                }
                n
            }
            Type::Named(_) => return Err("type is not complete".into()),
            Type::TypeParam(_) | Type::Constraint(_) => return Err("type parameter has no size".into()),
        })
    }

    pub fn field_offset(&self, st: TypeId, index: usize) -> u32 {
        match self.under_type(st) {
            Type::Struct(fs) => fs[..index].iter().map(|f| self.size(f.ty).unwrap_or(0)).sum(),
            _ => 0,
        }
    }

    pub fn tuple_offset(&self, t: TypeId, index: usize) -> u32 {
        match &self.list[t] {
            Type::Tuple(ts) => ts[..index].iter().map(|t| self.size(*t).unwrap_or(0)).sum(),
            _ => 0,
        }
    }


    /// Default type of an untyped constant.
    pub fn default_type(&self, t: TypeId) -> TypeId {
        match self.list[t] {
            Type::Basic(Basic::UntypedBool) => self.basic(Basic::Bool),
            Type::Basic(Basic::UntypedInt) => self.basic(Basic::Int),
            Type::Basic(Basic::UntypedRune) => self.basic(Basic::Int32),
            Type::Basic(Basic::UntypedFloat) => self.basic(Basic::Float64),
            Type::Basic(Basic::UntypedString) => self.basic(Basic::String),
            _ => t,
        }
    }

    pub fn name(&self, t: TypeId) -> String {
        match &self.list[t] {
            Type::Basic(b) => b.name().to_string(),
            Type::Pointer(e) => format!("*{}", self.name(*e)),
            Type::Slice(e) => format!("[]{}", self.name(*e)),
            Type::Array(n, e) => format!("[{}]{}", n, self.name(*e)),
            Type::Struct(fs) => {
                let f: Vec<String> = fs.iter().map(|f| format!("{} {}", f.name, self.name(f.ty))).collect();
                format!("struct{{{}}}", f.join("; "))
            }
            Type::Func(s) => {
                let p: Vec<String> = s.params.iter().map(|t| self.name(*t)).collect();
                let r: Vec<String> = s.results.iter().map(|t| self.name(*t)).collect();
                match r.len() {
                    0 => format!("func({})", p.join(", ")),
                    1 => format!("func({}) {}", p.join(", "), r[0]),
                    _ => format!("func({}) ({})", p.join(", "), r.join(", ")),
                }
            }
            Type::Tuple(ts) => {
                let r: Vec<String> = ts.iter().map(|t| self.name(*t)).collect();
                format!("({})", r.join(", "))
            }
            Type::Named(n) => {
                let nm = &self.named[*n];
                let pkg = self.pkg_names.get(nm.pkg).cloned().unwrap_or_default();
                if pkg.is_empty() || pkg == "main" {
                    nm.name.clone()
                } else {
                    format!("{}.{}", pkg, nm.name)
                }
            }
            Type::TypeParam(i) => self.tparams[*i].name.clone(),
            Type::Constraint(ts) => {
                let r: Vec<String> =
                    ts.iter().map(|(tilde, t)| format!("{}{}", if *tilde { "~" } else { "" }, self.name(*t))).collect();
                if r.is_empty() {
                    "any".into()
                } else {
                    r.join(" | ")
                }
            }
        }
    }

    /// Short name for labels of generic instances.
    pub fn label_name(&self, t: TypeId) -> String {
        self.name(t).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()
    }

    /// Whether v fits in t (for constants).
    pub fn representable(&self, v: &ConstVal, t: TypeId) -> bool {
        let b = match self.basic_of(t) {
            Some(b) => b,
            None => return false,
        };
        match v {
            ConstVal::Bool(_) => b.is_bool(),
            ConstVal::Str(_) => b.is_string(),
            ConstVal::Int(x) => {
                if matches!(b, Basic::UntypedInt | Basic::UntypedRune | Basic::UntypedFloat) {
                    return true;
                }
                if b == Basic::UnsafePointer {
                    return (0..=0xffff).contains(x);
                }
                match b.range() {
                    Some((lo, hi)) => *x >= lo && *x <= hi,
                    None => false,
                }
            }
        }
    }
}
