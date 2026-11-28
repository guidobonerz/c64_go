//! Type checker for the Go subset. It resolves names, computes the type
//! and constant value of every expression, converts untyped constants,
//! instantiates generic functions and records what the code generator needs.

use crate::ast::*;
use crate::diag::{Error, Files, Pos, Result};
use crate::types::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Builtin {
    Len,
    Cap,
    Copy,
    Clear,
    Min,
    Max,
    Print,
    Println,
    Panic,
    New,
    Make,
    Append,
    Recover,
    Sizeof,
    Alignof,
    Offsetof,
    USlice,
    UString,
    UAdd,
    UStringData,
    USliceData,
    Unsupported(&'static str),
}

#[derive(Clone, Debug)]
pub enum Obj {
    Var(VarId),
    Const(TypeId, ConstVal),
    Type(TypeId),
    Func(FuncId),
    Pkg(PkgId),
    Builtin(Builtin),
    Nil,
    Iota,
}

#[derive(Clone, Debug)]
pub enum DeclRef {
    Const { file: usize, decl: usize, spec: usize, name: usize },
    Var { file: usize, decl: usize, spec: usize },
    Type { file: usize, decl: usize, spec: usize },
}

#[derive(Clone, Debug)]
enum Sym {
    Unresolved(DeclRef),
    Resolving,
    Obj(Obj),
}

#[derive(Clone, Debug, Default)]
pub struct Directives {
    pub at: Option<u32>,
    pub zp: bool,
    pub align: u32,
    pub embed: Option<String>,
    pub sid: Option<String>,
}

#[derive(Clone, Debug)]
pub struct VarInfo {
    pub name: String,
    pub ty: TypeId,
    pub pkg: PkgId,
    pub global: bool,
    pub dirs: Directives,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
pub struct FuncInfo {
    pub name: String,
    pub pkg: PkgId,
    pub file: usize,
    pub decl: usize,
    pub recv: Option<TypeId>,
    pub recv_named: Option<TypeId>,
    pub tparams: Vec<TypeId>,
    pub sig: Option<Sig>,
    pub has_body: bool,
    pub pos: Pos,
    pub is_init: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub enum Kind {
    Value,
    Var(VarId),
    Type,
    Func(InstId),
    Builtin(Builtin),
    Pkg(PkgId),
    Nil,
    NoValue,
}

#[derive(Clone, Debug)]
pub struct Info {
    pub ty: TypeId,
    pub val: Option<ConstVal>,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RecvMode {
    Value,
    AddrOf,
    Deref,
}

#[derive(Clone, Debug)]
pub enum CallKind {
    Conversion,
    Builtin(Builtin),
    Static(InstId),
    Method(InstId, RecvMode),
    Dynamic,
}

#[derive(Clone, Debug)]
pub struct FieldStep {
    pub deref: bool,
    pub index: usize,
    pub strukt: TypeId,
}

#[derive(Clone, Debug)]
pub enum Sel {
    Field(Vec<FieldStep>),
    Method(InstId, RecvMode),
    Qualified,
}

#[derive(Clone, Debug, Default)]
pub struct Body {
    pub info: HashMap<ExprId, Info>,
    pub calls: HashMap<ExprId, CallKind>,
    pub sels: HashMap<ExprId, Sel>,
    pub decl_vars: HashMap<Pos, VarId>,
    pub params: Vec<VarId>,
    pub results: Vec<VarId>,
    pub named_results: bool,
    pub locals: Vec<VarId>,
}

#[derive(Clone, Debug)]
pub struct Inst {
    pub func: FuncId,
    pub targs: Vec<TypeId>,
    pub sig: Sig,
    pub body: Option<Rc<Body>>,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct GlobalInit {
    pub vars: Vec<Option<VarId>>,
    pub values: Vec<Expr>,
    pub pos: Pos,
}

pub struct Package {
    pub path: String,
    pub name: String,
    pub files: Vec<Rc<File>>,
    pub asm: Vec<(String, String)>,
    pub imports: Vec<PkgId>,
    pub file_imports: Vec<HashMap<String, PkgId>>,
    scope: HashMap<String, Sym>,
    pub globals: Vec<VarId>,
    pub inits: Vec<GlobalInit>,
    pub init_funcs: Vec<InstId>,
    pub init_body: Rc<Body>,
    pub funcs: Vec<FuncId>,
    pub source: crate::loader::Source,
    pub dir: String,
}

impl Package {
    pub fn new(path: String, name: String, source: crate::loader::Source, dir: String) -> Package {
        Package {
            path,
            name,
            files: vec![],
            asm: vec![],
            imports: vec![],
            file_imports: vec![],
            scope: HashMap::new(),
            globals: vec![],
            inits: vec![],
            init_funcs: vec![],
            init_body: Rc::new(Body::default()),
            funcs: vec![],
            source,
            dir,
        }
    }
}

pub struct Program {
    pub files: Files,
    pub types: Types,
    pub pkgs: Vec<Package>,
    pub vars: Vec<VarInfo>,
    pub funcs: Vec<FuncInfo>,
    pub insts: Vec<Inst>,
    inst_map: HashMap<(FuncId, Vec<TypeId>), InstId>,
    pub unsafe_pkg: PkgId,
    pub embed_pkg: PkgId,
}

impl Program {
    pub fn new(files: Files) -> Program {
        let mut p = Program {
            files,
            types: Types::new(),
            pkgs: vec![],
            vars: vec![],
            funcs: vec![],
            insts: vec![],
            inst_map: HashMap::new(),
            unsafe_pkg: 0,
            embed_pkg: 0,
        };
        p.unsafe_pkg = p.add_pkg(Package::new("unsafe".into(), "unsafe".into(), crate::loader::Source::None, String::new()));
        p.embed_pkg = p.add_pkg(Package::new("embed".into(), "embed".into(), crate::loader::Source::None, String::new()));
        p
    }

    pub fn add_pkg(&mut self, pkg: Package) -> PkgId {
        self.types.pkg_names.push(pkg.name.clone());
        self.pkgs.push(pkg);
        self.pkgs.len() - 1
    }

    pub fn size(&self, t: TypeId) -> u32 {
        self.types.size(t).unwrap_or(0)
    }

    pub fn func_decl(&self, f: FuncId) -> &FuncDecl {
        let fi = &self.funcs[f];
        match &self.pkgs[fi.pkg].files[fi.file].decls[fi.decl] {
            Decl::Func(d) => d,
            _ => unreachable!(),
        }
    }
}

// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
enum Mode {
    Invalid,
    NoValue,
    Value,
    Var,
    Const,
    Type,
    Builtin(Builtin),
    Func(FuncId, Option<InstId>),
    Pkg(PkgId),
    Nil,
}

#[derive(Clone, Debug)]
struct Op {
    mode: Mode,
    ty: TypeId,
    val: Option<ConstVal>,
}

#[allow(dead_code)]
struct Ctx {
    pkg: PkgId,
    file: usize,
    scopes: Vec<HashMap<String, Obj>>,
    body: Body,
    results: Vec<TypeId>,
    iota: Option<i64>,
    in_func: bool,
}

pub struct Checker<'a> {
    pub p: &'a mut Program,
    universe: HashMap<String, Obj>,
    cx: Vec<Ctx>,
    pending: Vec<InstId>,
}

fn err<T>(pos: Pos, msg: impl Into<String>) -> Result<T> {
    Err(Error::new(pos, msg))
}

fn is_exported(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_uppercase())
}

fn parse_number(s: &str) -> Option<u32> {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('$') {
        return u32::from_str_radix(h, 16).ok();
    }
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        return u32::from_str_radix(h, 16).ok();
    }
    s.parse().ok()
}

pub fn parse_directives(doc: &[String], pos: Pos) -> Result<Directives> {
    let mut d = Directives::default();
    for line in doc {
        if let Some(f) = line.strip_prefix("//go:embed ") {
            let f = f.trim();
            if f.contains(' ') || f.contains('*') {
                return err(pos, "//go:embed supports exactly one file");
            }
            d.embed = Some(f.to_string());
            continue;
        }
        let Some(rest) = line.strip_prefix("//c64:") else { continue };
        let (name, arg) = rest.split_once(' ').unwrap_or((rest, ""));
        match name {
            "at" => match parse_number(arg) {
                Some(v) if v <= 0xffff => d.at = Some(v),
                _ => return err(pos, format!("//c64:at needs an address 0..$ffff, got {:?}", arg)),
            },
            "zp" => d.zp = true,
            "align" => match parse_number(arg) {
                Some(v) if v.is_power_of_two() => d.align = v,
                _ => return err(pos, format!("//c64:align needs a power of two, got {:?}", arg)),
            },
            "sid" => d.sid = Some(arg.trim().trim_matches('"').to_string()),
            _ => return err(pos, format!("unknown directive //c64:{}", name)),
        }
    }
    Ok(d)
}

impl<'a> Checker<'a> {
    pub fn new(p: &'a mut Program) -> Checker<'a> {
        let mut u = HashMap::new();
        let t = &p.types;
        for (name, b) in [
            ("bool", Basic::Bool),
            ("int8", Basic::Int8),
            ("int16", Basic::Int16),
            ("int32", Basic::Int32),
            ("int64", Basic::Int64),
            ("uint8", Basic::Uint8),
            ("uint16", Basic::Uint16),
            ("uint32", Basic::Uint32),
            ("uint64", Basic::Uint64),
            ("int", Basic::Int),
            ("uint", Basic::Uint),
            ("uintptr", Basic::Uintptr),
            ("string", Basic::String),
            ("byte", Basic::Uint8),
            ("rune", Basic::Int32),
            ("float32", Basic::Float32),
            ("float64", Basic::Float64),
        ] {
            u.insert(name.to_string(), Obj::Type(t.basic(b)));
        }
        let any = p.types.intern(Type::Constraint(vec![]));
        u.insert("any".into(), Obj::Type(any));
        u.insert("comparable".into(), Obj::Type(any));
        u.insert("true".into(), Obj::Const(p.types.basic(Basic::UntypedBool), ConstVal::Bool(true)));
        u.insert("false".into(), Obj::Const(p.types.basic(Basic::UntypedBool), ConstVal::Bool(false)));
        u.insert("nil".into(), Obj::Nil);
        u.insert("iota".into(), Obj::Iota);
        for (name, b) in [
            ("len", Builtin::Len),
            ("cap", Builtin::Cap),
            ("copy", Builtin::Copy),
            ("clear", Builtin::Clear),
            ("min", Builtin::Min),
            ("max", Builtin::Max),
            ("print", Builtin::Print),
            ("println", Builtin::Println),
            ("panic", Builtin::Panic),
            ("new", Builtin::New),
            ("make", Builtin::Make),
            ("append", Builtin::Append),
            ("recover", Builtin::Recover),
            ("complex", Builtin::Unsupported("complex")),
            ("real", Builtin::Unsupported("real")),
            ("imag", Builtin::Unsupported("imag")),
            ("close", Builtin::Unsupported("close")),
            ("delete", Builtin::Unsupported("delete")),
        ] {
            u.insert(name.to_string(), Obj::Builtin(b));
        }
        for (name, b) in [
            ("Sizeof", Builtin::Sizeof),
            ("Alignof", Builtin::Alignof),
            ("Offsetof", Builtin::Offsetof),
            ("Slice", Builtin::USlice),
            ("String", Builtin::UString),
            ("Add", Builtin::UAdd),
            ("StringData", Builtin::UStringData),
            ("SliceData", Builtin::USliceData),
        ] {
            let up = p.unsafe_pkg;
            p.pkgs[up].scope.insert(name.to_string(), Sym::Obj(Obj::Builtin(b)));
        }
        let up = p.unsafe_pkg;
        let ptr = p.types.basic(Basic::UnsafePointer);
        p.pkgs[up].scope.insert("Pointer".into(), Sym::Obj(Obj::Type(ptr)));
        Checker { p, universe: u, cx: vec![], pending: vec![] }
    }

    fn t(&self, b: Basic) -> TypeId {
        self.p.types.basic(b)
    }

    fn cx(&mut self) -> &mut Ctx {
        self.cx.last_mut().unwrap()
    }

    fn tn(&self, t: TypeId) -> String {
        self.p.types.name(t)
    }

    fn push_ctx(&mut self, pkg: PkgId, file: usize, in_func: bool) {
        self.cx.push(Ctx { pkg, file, scopes: vec![HashMap::new()], body: Body::default(), results: vec![], iota: None, in_func });
    }

    // ---- packages ----

    /// Checks all packages (in dependency order) and the generic instances
    /// they need.
    pub fn check_all(&mut self, order: &[PkgId]) -> Result<()> {
        for &pid in order {
            self.collect(pid)?;
        }
        for &pid in order {
            self.check_package(pid)?;
        }
        while let Some(i) = self.pending.pop() {
            self.check_inst(i)?;
        }
        Ok(())
    }

    fn collect(&mut self, pid: PkgId) -> Result<()> {
        let files = self.p.pkgs[pid].files.clone();
        for (fi, f) in files.iter().enumerate() {
            for (di, d) in f.decls.iter().enumerate() {
                match d {
                    Decl::Const(specs) => {
                        for (si, s) in specs.iter().enumerate() {
                            for (ni, n) in s.names.iter().enumerate() {
                                if n.name != "_" {
                                    self.declare(pid, n, Sym::Unresolved(DeclRef::Const { file: fi, decl: di, spec: si, name: ni }))?;
                                }
                            }
                        }
                    }
                    Decl::Var(specs) => {
                        for (si, s) in specs.iter().enumerate() {
                            for n in &s.names {
                                if n.name != "_" {
                                    self.declare(pid, n, Sym::Unresolved(DeclRef::Var { file: fi, decl: di, spec: si }))?;
                                }
                            }
                        }
                    }
                    Decl::Type(specs) => {
                        for (si, s) in specs.iter().enumerate() {
                            if !s.tparams.is_empty() {
                                return err(s.name.pos, "generic types are not supported (generic functions are)");
                            }
                            self.declare(pid, &s.name, Sym::Unresolved(DeclRef::Type { file: fi, decl: di, spec: si }))?;
                        }
                    }
                    Decl::Func(fd) => {
                        let is_init = fd.name.name == "init" && fd.recv.is_none();
                        let id = self.p.funcs.len();
                        self.p.funcs.push(FuncInfo {
                            name: fd.name.name.clone(),
                            pkg: pid,
                            file: fi,
                            decl: di,
                            recv: None,
                            recv_named: None,
                            tparams: vec![],
                            sig: None,
                            has_body: fd.body.is_some(),
                            pos: fd.name.pos,
                            is_init,
                        });
                        self.p.pkgs[pid].funcs.push(id);
                        if fd.recv.is_none() && !is_init && fd.name.name != "_" {
                            self.declare(pid, &fd.name, Sym::Obj(Obj::Func(id)))?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn declare(&mut self, pid: PkgId, n: &Ident, s: Sym) -> Result<()> {
        if self.p.pkgs[pid].scope.contains_key(&n.name) {
            return err(n.pos, format!("{} redeclared in this package", n.name));
        }
        self.p.pkgs[pid].scope.insert(n.name.clone(), s);
        Ok(())
    }

    fn check_package(&mut self, pid: PkgId) -> Result<()> {
        self.push_ctx(pid, 0, false);
        // signatures and methods
        let funcs = self.p.pkgs[pid].funcs.clone();
        for &f in &funcs {
            self.func_sig(f)?;
        }
        // all package-level names
        let names: Vec<String> = {
            let mut v: Vec<(Pos, String)> = vec![];
            for (fi, file) in self.p.pkgs[pid].files.iter().enumerate() {
                for d in &file.decls {
                    match d {
                        Decl::Const(s) | Decl::Var(s) => {
                            for spec in s {
                                for n in &spec.names {
                                    v.push((Pos { file: fi as u32, ..n.pos }, n.name.clone()));
                                }
                            }
                        }
                        Decl::Type(s) => {
                            for spec in s {
                                v.push((spec.name.pos, spec.name.name.clone()));
                            }
                        }
                        _ => {}
                    }
                }
            }
            v.into_iter().map(|x| x.1).collect()
        };
        for n in names {
            if n != "_" {
                self.resolve(pid, &n, Pos::NONE)?;
            }
        }
        // blank globals: var _ = x
        let files = self.p.pkgs[pid].files.clone();
        for (fi, f) in files.iter().enumerate() {
            for (di, d) in f.decls.iter().enumerate() {
                if let Decl::Var(specs) = d {
                    for (si, s) in specs.iter().enumerate() {
                        if s.names.iter().all(|n| n.name == "_") {
                            self.global_var(pid, DeclRef::Var { file: fi, decl: di, spec: si })?;
                        }
                    }
                }
            }
        }
        let cx = self.cx.pop().unwrap();
        let mut body = cx.body;
        // keep the info gathered while resolving globals
        let old = std::mem::take(&mut self.p.pkgs[pid].init_body);
        let mut merged = Rc::try_unwrap(old).unwrap_or_default();
        merged.info.extend(body.info.drain());
        merged.calls.extend(body.calls.drain());
        merged.sels.extend(body.sels.drain());
        merged.decl_vars.extend(body.decl_vars.drain());
        self.p.pkgs[pid].init_body = Rc::new(merged);
        // function bodies
        for &f in &funcs {
            if self.p.funcs[f].tparams.is_empty() {
                let inst = self.instantiate(f, vec![], self.p.funcs[f].pos)?;
                if self.p.funcs[f].is_init {
                    self.p.pkgs[pid].init_funcs.push(inst);
                }
            }
        }
        while let Some(i) = self.pending.pop() {
            self.check_inst(i)?;
        }
        Ok(())
    }

    /// Resolves a package-level name.
    fn resolve(&mut self, pid: PkgId, name: &str, pos: Pos) -> Result<Option<Obj>> {
        let sym = match self.p.pkgs[pid].scope.get(name) {
            None => return Ok(None),
            Some(s) => s.clone(),
        };
        match sym {
            Sym::Obj(o) => Ok(Some(o)),
            Sym::Resolving => err(pos, format!("initialization cycle or invalid recursive type: {}", name)),
            Sym::Unresolved(d) => {
                self.p.pkgs[pid].scope.insert(name.to_string(), Sym::Resolving);
                // resolve in the package's context
                let file = match &d {
                    DeclRef::Const { file, .. } | DeclRef::Var { file, .. } | DeclRef::Type { file, .. } => *file,
                };
                self.push_ctx(pid, file, false);
                let r = match d.clone() {
                    DeclRef::Const { file, decl, spec, name: ni } => self.global_const(pid, file, decl, spec, ni),
                    DeclRef::Type { file, decl, spec } => self.global_type(pid, file, decl, spec, name),
                    DeclRef::Var { .. } => self.global_var(pid, d.clone()).map(|vars| {
                        let spec_names = self.spec(pid, &d).names.clone();
                        let idx = spec_names.iter().position(|n| n.name == name).unwrap();
                        Obj::Var(vars[idx].unwrap())
                    }),
                };
                let cx = self.cx.pop().unwrap();
                self.merge_init_info(pid, cx.body);
                let obj = r?;
                self.p.pkgs[pid].scope.insert(name.to_string(), Sym::Obj(obj.clone()));
                Ok(Some(obj))
            }
        }
    }

    fn merge_init_info(&mut self, pid: PkgId, mut body: Body) {
        let old = std::mem::take(&mut self.p.pkgs[pid].init_body);
        let mut merged = Rc::try_unwrap(old).unwrap_or_default();
        merged.info.extend(body.info.drain());
        merged.calls.extend(body.calls.drain());
        merged.sels.extend(body.sels.drain());
        merged.decl_vars.extend(body.decl_vars.drain());
        self.p.pkgs[pid].init_body = Rc::new(merged);
    }

    fn spec(&self, pid: PkgId, d: &DeclRef) -> ValueSpec {
        let (file, decl, spec) = match d {
            DeclRef::Const { file, decl, spec, .. } | DeclRef::Var { file, decl, spec } => (*file, *decl, *spec),
            DeclRef::Type { .. } => unreachable!(),
        };
        match &self.p.pkgs[pid].files[file].decls[decl] {
            Decl::Const(s) | Decl::Var(s) => s[spec].clone(),
            _ => unreachable!(),
        }
    }

    fn global_const(&mut self, pid: PkgId, file: usize, decl: usize, spec: usize, ni: usize) -> Result<Obj> {
        let s = self.spec(pid, &DeclRef::Const { file, decl, spec, name: ni });
        self.cx().iota = Some(s.iota);
        let r = self.const_spec_value(&s, ni);
        self.cx().iota = None;
        r
    }

    fn const_spec_value(&mut self, s: &ValueSpec, ni: usize) -> Result<Obj> {
        let Some(e) = s.values.get(ni) else {
            return err(s.names[ni].pos, "missing constant value");
        };
        let mut op = self.expr(e, None)?;
        if op.mode != Mode::Const {
            return err(e.pos, format!("{} is not constant", describe_expr(e)));
        }
        if let Some(te) = &s.typ {
            let t = self.typ(te)?;
            op = self.convert_untyped(e, op, t)?;
            if !self.assignable(&op, t) {
                return err(e.pos, format!("cannot use {} as {} value in constant declaration", self.tn(op.ty), self.tn(t)));
            }
            op.ty = t;
            self.record(e, &op, Kind::Value);
        }
        Ok(Obj::Const(op.ty, op.val.unwrap()))
    }

    fn global_type(&mut self, pid: PkgId, file: usize, decl: usize, spec: usize, name: &str) -> Result<Obj> {
        let s = match &self.p.pkgs[pid].files[file].decls[decl] {
            Decl::Type(s) => s[spec].clone(),
            _ => unreachable!(),
        };
        self.type_spec(pid, &s, name, true)
    }

    fn type_spec(&mut self, pid: PkgId, s: &TypeSpec, name: &str, global: bool) -> Result<Obj> {
        if s.alias {
            let t = self.typ(&s.typ)?;
            return Ok(Obj::Type(t));
        }
        let named = self.p.types.new_named(name.to_string(), pid);
        if global {
            self.p.pkgs[pid].scope.insert(name.to_string(), Sym::Obj(Obj::Type(named)));
        } else {
            self.cx().scopes.last_mut().unwrap().insert(name.to_string(), Obj::Type(named));
        }
        let rhs = self.typ(&s.typ)?;
        let under = self.p.types.under(rhs);
        if under == named {
            return err(s.name.pos, format!("invalid recursive type {}", name));
        }
        if let Type::Named(n) = self.p.types.get(named).clone() {
            self.p.types.named[n].underlying = Some(under);
        }
        Ok(Obj::Type(named))
    }

    /// Checks the initializer of a global var spec (once) and returns its
    /// variables.
    fn global_var(&mut self, pid: PkgId, d: DeclRef) -> Result<Vec<Option<VarId>>> {
        let s = self.spec(pid, &d);
        // other names of the same spec may have been resolved already
        let mut existing = vec![];
        for n in &s.names {
            match self.p.pkgs[pid].scope.get(&n.name) {
                Some(Sym::Obj(Obj::Var(v))) => existing.push(Some(*v)),
                _ => existing.push(None),
            }
        }
        if existing.iter().any(|v| v.is_some()) {
            return Ok(existing);
        }
        let dirs = parse_directives(&s.doc, s.pos)?;
        let declared = match &s.typ {
            Some(t) => Some(self.typ(t)?),
            None => None,
        };
        let mut types = vec![];
        if s.values.is_empty() {
            let Some(t) = declared else { return err(s.pos, "missing type or initializer") };
            types = vec![t; s.names.len()];
        } else if s.values.len() == 1 && s.names.len() > 1 {
            let op = self.expr(&s.values[0], None)?;
            let ts = self.tuple_types(&op, s.names.len(), s.values[0].pos)?;
            for t in ts {
                let t = declared.unwrap_or(t);
                types.push(t);
            }
        } else if s.values.len() == s.names.len() {
            for e in &s.values {
                let op = self.expr(e, declared)?;
                let t = match declared {
                    Some(t) => {
                        self.assign(e, op, t, "variable declaration")?;
                        t
                    }
                    None => self.default_value(e, op)?,
                };
                types.push(t);
            }
        } else {
            return err(s.pos, "assignment mismatch");
        }
        let mut vars = vec![];
        for (i, n) in s.names.iter().enumerate() {
            if n.name == "_" {
                vars.push(None);
                continue;
            }
            if let Err(e) = self.p.types.size(types[i]) {
                return err(n.pos, format!("variable {}: {}", n.name, e));
            }
            let v = self.p.vars.len();
            self.p.vars.push(VarInfo { name: n.name.clone(), ty: types[i], pkg: pid, global: true, dirs: dirs.clone(), pos: n.pos });
            self.p.pkgs[pid].globals.push(v);
            vars.push(Some(v));
            self.p.pkgs[pid].scope.insert(n.name.clone(), Sym::Obj(Obj::Var(v)));
        }
        if !s.values.is_empty() {
            self.p.pkgs[pid].inits.push(GlobalInit { vars: vars.clone(), values: s.values.clone(), pos: s.pos });
        }
        Ok(vars)
    }

    fn tuple_types(&mut self, op: &Op, n: usize, pos: Pos) -> Result<Vec<TypeId>> {
        match self.p.types.get(op.ty).clone() {
            Type::Tuple(ts) if ts.len() == n && op.mode == Mode::Value => Ok(ts),
            _ => err(pos, format!("assignment mismatch: {} variables but 1 value", n)),
        }
    }

    // ---- functions ----

    fn func_sig(&mut self, f: FuncId) -> Result<()> {
        let fi = self.p.funcs[f].clone();
        let decl = self.p.func_decl(f).clone();
        self.cx().file = fi.file;
        self.cx().scopes.push(HashMap::new());
        let mut tparams = vec![];
        for tp in &decl.tparams {
            for n in &tp.names {
                let t = self.p.types.new_tparam(n.name.clone(), 0);
                self.cx().scopes.last_mut().unwrap().insert(n.name.clone(), Obj::Type(t));
                tparams.push(t);
            }
        }
        let mut k = 0;
        for tp in &decl.tparams {
            let c = self.constraint(&tp.typ)?;
            for _ in &tp.names {
                if let Type::TypeParam(i) = self.p.types.get(tparams[k]).clone() {
                    self.p.types.tparams[i].constraint = c;
                }
                k += 1;
            }
        }
        let sig = self.signature(&decl.sig)?;
        if sig.variadic {
            self.cx().scopes.pop();
            return err(decl.pos, "variadic functions are not supported");
        }
        if let Some(r) = &decl.recv {
            let rt = self.typ(&r.typ)?;
            let base = self.p.types.pointer_elem(rt).filter(|_| matches!(self.p.types.get(rt), Type::Pointer(_))).unwrap_or(rt);
            let Type::Named(n) = self.p.types.get(base).clone() else {
                self.cx().scopes.pop();
                return err(decl.pos, "method receiver must be a named type or a pointer to one");
            };
            if self.p.types.named[n].methods.iter().any(|(m, _)| *m == decl.name.name) {
                self.cx().scopes.pop();
                return err(decl.name.pos, format!("method {} redeclared", decl.name.name));
            }
            self.p.types.named[n].methods.push((decl.name.name.clone(), f));
            self.p.funcs[f].recv = Some(rt);
            self.p.funcs[f].recv_named = Some(base);
            if !tparams.is_empty() {
                self.cx().scopes.pop();
                return err(decl.pos, "methods cannot have type parameters");
            }
        }
        if fi.is_init && (!sig.params.is_empty() || !sig.results.is_empty()) {
            self.cx().scopes.pop();
            return err(decl.pos, "func init must have no arguments and no return values");
        }
        self.cx().scopes.pop();
        self.p.funcs[f].tparams = tparams;
        self.p.funcs[f].sig = Some(sig);
        Ok(())
    }

    fn signature(&mut self, ft: &FuncType) -> Result<Sig> {
        let mut params = vec![];
        for f in &ft.params {
            let t = self.typ(&f.typ)?;
            for _ in 0..f.names.len().max(1) {
                params.push(t);
            }
        }
        if ft.variadic {
            if let Some(last) = params.last_mut() {
                *last = self.p.types.slice(*last);
            }
        }
        let mut results = vec![];
        for f in &ft.results {
            let t = self.typ(&f.typ)?;
            for _ in 0..f.names.len().max(1) {
                results.push(t);
            }
        }
        Ok(Sig { params, results, variadic: ft.variadic })
    }

    fn constraint(&mut self, e: &Expr) -> Result<TypeId> {
        let mut terms = vec![];
        self.constraint_terms(e, &mut terms)?;
        if terms.len() == 1 {
            if let Type::Constraint(_) = self.p.types.get(terms[0].1) {
                return Ok(terms[0].1);
            }
        }
        Ok(self.p.types.intern(Type::Constraint(terms)))
    }

    fn constraint_terms(&mut self, e: &Expr, out: &mut Vec<(bool, TypeId)>) -> Result<()> {
        match &e.kind {
            ExprKind::Binary("|", a, b) => {
                self.constraint_terms(a, out)?;
                self.constraint_terms(b, out)
            }
            ExprKind::Tilde(t) => {
                let t = self.typ(t)?;
                out.push((true, t));
                Ok(())
            }
            ExprKind::InterfaceType(ts) => {
                if ts.is_empty() {
                    let any = self.p.types.intern(Type::Constraint(vec![]));
                    out.push((false, any));
                    return Ok(());
                }
                for t in ts {
                    self.constraint_terms(t, out)?;
                }
                Ok(())
            }
            _ => {
                let t = self.typ(e)?;
                out.push((false, t));
                Ok(())
            }
        }
    }

    fn satisfies(&self, t: TypeId, c: TypeId) -> bool {
        match self.p.types.get(c) {
            Type::Constraint(terms) => {
                terms.is_empty()
                    || terms.iter().any(|(tilde, u)| {
                        matches!(self.p.types.get(*u), Type::Constraint(v) if v.is_empty())
                            || *u == t
                            || (*tilde && self.p.types.under(t) == self.p.types.under(*u))
                            || matches!(self.p.types.get(*u), Type::Constraint(_)) && self.satisfies(t, *u)
                    })
            }
            _ => t == c,
        }
    }

    fn subst(&mut self, t: TypeId, m: &HashMap<TypeId, TypeId>) -> TypeId {
        if let Some(&r) = m.get(&t) {
            return r;
        }
        match self.p.types.get(t).clone() {
            Type::Pointer(e) => {
                let e = self.subst(e, m);
                self.p.types.pointer(e)
            }
            Type::Slice(e) => {
                let e = self.subst(e, m);
                self.p.types.slice(e)
            }
            Type::Array(n, e) => {
                let e = self.subst(e, m);
                self.p.types.array(n, e)
            }
            Type::Struct(fs) => {
                let fs = fs.into_iter().map(|f| StructField { ty: self.subst(f.ty, m), ..f }).collect();
                self.p.types.intern(Type::Struct(fs))
            }
            Type::Func(s) => {
                let s = self.subst_sig(&s, m);
                self.p.types.intern(Type::Func(s))
            }
            Type::Tuple(ts) => {
                let ts = ts.into_iter().map(|t| self.subst(t, m)).collect();
                self.p.types.tuple(ts)
            }
            _ => t,
        }
    }

    fn subst_sig(&mut self, s: &Sig, m: &HashMap<TypeId, TypeId>) -> Sig {
        Sig {
            params: s.params.iter().map(|t| self.subst(*t, m)).collect(),
            results: s.results.iter().map(|t| self.subst(*t, m)).collect(),
            variadic: s.variadic,
        }
    }

    fn instantiate(&mut self, f: FuncId, targs: Vec<TypeId>, pos: Pos) -> Result<InstId> {
        if let Some(&i) = self.p.inst_map.get(&(f, targs.clone())) {
            return Ok(i);
        }
        let fi = self.p.funcs[f].clone();
        if fi.tparams.len() != targs.len() {
            return err(pos, format!("{} needs {} type arguments, got {}", fi.name, fi.tparams.len(), targs.len()));
        }
        let mut m = HashMap::new();
        for (tp, ta) in fi.tparams.iter().zip(&targs) {
            let c = match self.p.types.get(*tp) {
                Type::TypeParam(i) => self.p.types.tparams[*i].constraint,
                _ => unreachable!(),
            };
            if !self.satisfies(*ta, c) {
                return err(pos, format!("{} does not satisfy {}", self.tn(*ta), self.tn(c)));
            }
            m.insert(*tp, *ta);
        }
        let sig = self.subst_sig(fi.sig.as_ref().unwrap(), &m);
        let id = self.p.insts.len();
        self.p.insts.push(Inst { func: f, targs: targs.clone(), sig, body: None });
        self.p.inst_map.insert((f, targs), id);
        self.pending.push(id);
        Ok(id)
    }

    fn check_inst(&mut self, i: InstId) -> Result<()> {
        if self.p.insts[i].body.is_some() {
            return Ok(());
        }
        let inst = self.p.insts[i].clone();
        let f = inst.func;
        let fi = self.p.funcs[f].clone();
        let decl = self.p.func_decl(f).clone();
        self.push_ctx(fi.pkg, fi.file, true);
        for (tp, ta) in fi.tparams.iter().zip(&inst.targs) {
            let name = match self.p.types.get(*tp) {
                Type::TypeParam(k) => self.p.types.tparams[*k].name.clone(),
                _ => unreachable!(),
            };
            self.cx().scopes[0].insert(name, Obj::Type(*ta));
        }
        self.cx().results = inst.sig.results.clone();
        // receiver and parameters
        let mut params = vec![];
        if let Some(r) = &decl.recv {
            let rt = fi.recv.unwrap();
            let name = r.names.first().map(|n| n.name.clone()).unwrap_or("_".into());
            params.push(self.new_local(&name, rt, r.typ.pos));
        }
        let mut k = 0;
        for p in &decl.sig.params {
            let t = inst.sig.params[k];
            if p.names.is_empty() {
                params.push(self.new_local("_", t, p.typ.pos));
                k += 1;
            }
            for n in &p.names {
                params.push(self.new_local(&n.name, inst.sig.params[k], n.pos));
                k += 1;
            }
        }
        let mut results = vec![];
        let mut named = false;
        let mut k = 0;
        for r in &decl.sig.results {
            if r.names.is_empty() {
                results.push(self.new_local("_", inst.sig.results[k], r.typ.pos));
                k += 1;
            }
            for n in &r.names {
                named = true;
                results.push(self.new_local(&n.name, inst.sig.results[k], n.pos));
                k += 1;
            }
        }
        self.cx().body.params = params;
        self.cx().body.results = results;
        self.cx().body.named_results = named;
        if let Some(b) = &decl.body {
            self.cx().scopes.push(HashMap::new());
            let r = self.stmts(&b.stmts);
            self.cx().scopes.pop();
            if let Err(e) = r {
                self.cx.pop();
                return Err(e);
            }
            if !inst.sig.results.is_empty() && !terminates_list(&b.stmts) {
                self.cx.pop();
                return err(decl.pos, "missing return");
            }
        }
        let cx = self.cx.pop().unwrap();
        self.p.insts[i].body = Some(Rc::new(cx.body));
        Ok(())
    }

    fn new_local(&mut self, name: &str, ty: TypeId, pos: Pos) -> VarId {
        let v = self.p.vars.len();
        let pkg = self.cx.last().unwrap().pkg;
        self.p.vars.push(VarInfo { name: name.to_string(), ty, pkg, global: false, dirs: Directives::default(), pos });
        self.cx().body.locals.push(v);
        if name != "_" {
            self.cx().scopes.last_mut().unwrap().insert(name.to_string(), Obj::Var(v));
        }
        v
    }

    // ---- names and types ----

    fn lookup(&mut self, name: &str, pos: Pos) -> Result<Obj> {
        let cx = self.cx.last().unwrap();
        for s in cx.scopes.iter().rev() {
            if let Some(o) = s.get(name) {
                return Ok(o.clone());
            }
        }
        let pid = cx.pkg;
        let file = cx.file;
        if let Some(pk) = self.p.pkgs[pid].file_imports.get(file).and_then(|m| m.get(name)) {
            return Ok(Obj::Pkg(*pk));
        }
        if let Some(o) = self.resolve(pid, name, pos)? {
            return Ok(o);
        }
        if let Some(o) = self.universe.get(name) {
            return Ok(o.clone());
        }
        err(pos, format!("undefined: {}", name))
    }

    fn typ(&mut self, e: &Expr) -> Result<TypeId> {
        let t = self.typ_inner(e)?;
        self.cx().body.info.insert(e.id, Info { ty: t, val: None, kind: Kind::Type });
        Ok(t)
    }

    fn typ_inner(&mut self, e: &Expr) -> Result<TypeId> {
        match &e.kind {
            ExprKind::Ident(n) => match self.lookup(n, e.pos)? {
                Obj::Type(t) => Ok(t),
                _ => err(e.pos, format!("{} is not a type", n)),
            },
            ExprKind::Selector(x, sel) => {
                if let ExprKind::Ident(pn) = &x.kind {
                    if let Obj::Pkg(pk) = self.lookup(pn, x.pos)? {
                        return match self.qualified(pk, &sel.name, sel.pos)? {
                            Obj::Type(t) => Ok(t),
                            _ => err(e.pos, format!("{}.{} is not a type", pn, sel.name)),
                        };
                    }
                }
                err(e.pos, format!("{} is not a type", describe_expr(e)))
            }
            ExprKind::Paren(x) => self.typ(x),
            ExprKind::Star(x) => {
                let t = self.typ(x)?;
                Ok(self.p.types.pointer(t))
            }
            ExprKind::ArrayType { len, elem } => {
                let el = self.typ(elem)?;
                match len {
                    None => Ok(self.p.types.slice(el)),
                    Some(l) => {
                        if let ExprKind::Ellipsis = l.kind {
                            return err(l.pos, "[...] array is only allowed in composite literals");
                        }
                        let n = self.const_int(l)?;
                        if n < 0 {
                            return err(l.pos, "negative array length");
                        }
                        Ok(self.p.types.array(n as u64, el))
                    }
                }
            }
            ExprKind::StructType(fields) => {
                let mut fs = vec![];
                let mut seen = HashSet::new();
                for f in fields {
                    let t = self.typ(&f.typ)?;
                    if f.embedded {
                        let name = match &f.typ.kind {
                            ExprKind::Ident(n) => n.clone(),
                            ExprKind::Selector(_, s) => s.name.clone(),
                            ExprKind::Star(x) => match &x.kind {
                                ExprKind::Ident(n) => n.clone(),
                                _ => "?".into(),
                            },
                            _ => "?".into(),
                        };
                        fs.push(StructField { name, ty: t, embedded: true });
                    }
                    for n in &f.names {
                        if n.name != "_" && !seen.insert(n.name.clone()) {
                            return err(n.pos, format!("duplicate field {}", n.name));
                        }
                        fs.push(StructField { name: n.name.clone(), ty: t, embedded: false });
                    }
                }
                Ok(self.p.types.intern(Type::Struct(fs)))
            }
            ExprKind::FuncType(ft) => {
                let s = self.signature(ft)?;
                Ok(self.p.types.intern(Type::Func(s)))
            }
            ExprKind::InterfaceType(_) | ExprKind::Binary("|", ..) | ExprKind::Tilde(_) => self.constraint(e),
            ExprKind::MapType => err(e.pos, "maps are not supported"),
            ExprKind::ChanType => err(e.pos, "channels are not supported"),
            ExprKind::Index(..) => err(e.pos, "generic types are not supported"),
            _ => err(e.pos, format!("{} is not a type", describe_expr(e))),
        }
    }

    fn qualified(&mut self, pk: PkgId, name: &str, pos: Pos) -> Result<Obj> {
        if !is_exported(name) && pk != self.p.unsafe_pkg {
            return err(pos, format!("{} is not exported by package {}", name, self.p.pkgs[pk].name));
        }
        match self.resolve(pk, name, pos)? {
            Some(o) => Ok(o),
            None => err(pos, format!("undefined: {}.{}", self.p.pkgs[pk].name, name)),
        }
    }

    fn const_int(&mut self, e: &Expr) -> Result<i128> {
        let op = self.expr(e, None)?;
        match (&op.mode, &op.val) {
            (Mode::Const, Some(ConstVal::Int(v))) => Ok(*v),
            _ => err(e.pos, format!("{} is not an integer constant", describe_expr(e))),
        }
    }

    // ---- recording ----

    fn record(&mut self, e: &Expr, op: &Op, kind: Kind) {
        let val = if op.mode == Mode::Const { op.val.clone() } else { None };
        self.cx().body.info.insert(e.id, Info { ty: op.ty, val, kind });
    }

    fn record_ty(&mut self, e: &Expr, ty: TypeId) {
        if let Some(i) = self.cx().body.info.get_mut(&e.id) {
            i.ty = ty;
        }
    }

    /// Gives an untyped non-constant expression (shift, comparison) its
    /// final type.
    fn update_untyped(&mut self, e: &Expr, t: TypeId) {
        let Some(info) = self.cx().body.info.get(&e.id).cloned() else { return };
        if !self.p.types.is_untyped(info.ty) {
            return;
        }
        self.record_ty(e, t);
        if info.val.is_some() {
            return;
        }
        match &e.kind {
            ExprKind::Paren(x) => self.update_untyped(x, t),
            ExprKind::Unary(op, x) if *op != "&" && *op != "!" => self.update_untyped(x, t),
            ExprKind::Unary("!", x) => self.update_untyped(x, t),
            ExprKind::Binary(op, x, y) => {
                if matches!(*op, "<<" | ">>") {
                    self.update_untyped(x, t);
                } else if matches!(*op, "&&" | "||") {
                    self.update_untyped(x, t);
                    self.update_untyped(y, t);
                } else if !is_comparison(op) {
                    self.update_untyped(x, t);
                    self.update_untyped(y, t);
                }
            }
            _ => {}
        }
    }

    // ---- conversions and assignability ----

    fn convert_untyped(&mut self, e: &Expr, op: Op, target: TypeId) -> Result<Op> {
        if !self.p.types.is_untyped(op.ty) || op.mode == Mode::Nil {
            if op.mode == Mode::Nil {
                let ok = matches!(self.p.types.under_type(target), Type::Pointer(_) | Type::Slice(_) | Type::Func(_))
                    || self.p.types.basic_of(target) == Some(Basic::UnsafePointer);
                if !ok {
                    return err(e.pos, format!("cannot use nil as {} value", self.tn(target)));
                }
                let r = Op { mode: Mode::Value, ty: target, val: None };
                self.record(e, &r, Kind::Nil);
                return Ok(r);
            }
            return Ok(op);
        }
        if matches!(self.p.types.get(target), Type::Constraint(_)) || self.p.types.is_untyped(target) {
            return Ok(op);
        }
        let tb = self.p.types.basic_of(target);
        let ob = self.p.types.basic_of(op.ty).unwrap();
        let ok = match tb {
            Some(b) if b.is_bool() => ob.is_bool(),
            Some(b) if b.is_string() => ob.is_string(),
            Some(b) if b.is_integer() => matches!(ob, Basic::UntypedInt | Basic::UntypedRune | Basic::UntypedFloat),
            Some(Basic::UnsafePointer) => false,
            Some(b) if b.is_float() => return err(e.pos, "floating point is not supported on the C64"),
            _ => false,
        };
        if !ok {
            return err(e.pos, format!("cannot use {} ({}) as {} value", describe_expr(e), self.tn(op.ty), self.tn(target)));
        }
        if op.mode == Mode::Const {
            let v = op.val.clone().unwrap();
            if !self.p.types.representable(&v, target) {
                return err(
                    e.pos,
                    format!("cannot use {} (untyped constant {}) as {} value (overflows)", describe_expr(e), show_val(&v), self.tn(target)),
                );
            }
            let r = Op { mode: Mode::Const, ty: target, val: Some(v) };
            self.record(e, &r, Kind::Value);
            return Ok(r);
        }
        self.update_untyped(e, target);
        Ok(Op { ty: target, ..op })
    }

    fn assignable(&self, op: &Op, t: TypeId) -> bool {
        let ty = &self.p.types;
        if op.ty == t {
            return true;
        }
        if op.mode == Mode::Nil {
            return matches!(ty.under_type(t), Type::Pointer(_) | Type::Slice(_) | Type::Func(_))
                || ty.basic_of(t) == Some(Basic::UnsafePointer);
        }
        let vn = matches!(ty.get(op.ty), Type::Named(_));
        let tn = matches!(ty.get(t), Type::Named(_));
        if ty.under(op.ty) == ty.under(t) && (!vn || !tn) && !matches!(ty.get(ty.under(t)), Type::Basic(_)) {
            return true;
        }
        false
    }

    /// Checks that op can be assigned to t (converting untyped values) and
    /// records the final type.
    fn assign(&mut self, e: &Expr, op: Op, t: TypeId, context: &str) -> Result<Op> {
        if matches!(op.mode, Mode::NoValue) {
            return err(e.pos, format!("{} is used as a value", describe_expr(e)));
        }
        if let Type::Tuple(_) = self.p.types.get(op.ty) {
            return err(e.pos, "multiple-value expression in single-value context");
        }
        let op = self.convert_untyped(e, op, t)?;
        if !self.assignable(&op, t) {
            return err(e.pos, format!("cannot use {} ({}) as {} value in {}", describe_expr(e), self.tn(op.ty), self.tn(t), context));
        }
        Ok(op)
    }

    /// The type a value gets when it is assigned without a declared type.
    fn default_value(&mut self, e: &Expr, op: Op) -> Result<TypeId> {
        match op.mode {
            Mode::NoValue => return err(e.pos, format!("{} is used as a value", describe_expr(e))),
            Mode::Nil => return err(e.pos, "use of untyped nil in assignment"),
            Mode::Type => return err(e.pos, format!("{} is a type, not a value", describe_expr(e))),
            Mode::Builtin(_) => return err(e.pos, "builtin must be called"),
            _ => {}
        }
        if let Type::Tuple(_) = self.p.types.get(op.ty) {
            return err(e.pos, "multiple-value expression in single-value context");
        }
        let d = self.p.types.default_type(op.ty);
        if self.p.types.is_float(d) {
            return err(e.pos, "floating point is not supported on the C64");
        }
        if d != op.ty {
            self.convert_untyped(e, op, d)?;
        }
        Ok(d)
    }

    fn convertible(&self, from: TypeId, to: TypeId) -> bool {
        let ty = &self.p.types;
        let (fu, tu) = (ty.under(from), ty.under(to));
        if fu == tu {
            return true;
        }
        if ty.is_integer(from) && ty.is_integer(to) {
            return true;
        }
        let fb = ty.basic_of(from);
        let tb = ty.basic_of(to);
        if tb == Some(Basic::UnsafePointer) && (ty.is_pointer(from) || fb == Some(Basic::Uintptr)) {
            return true;
        }
        if fb == Some(Basic::UnsafePointer) && (ty.is_pointer(to) || tb == Some(Basic::Uintptr)) {
            return true;
        }
        if let (Type::Pointer(a), Type::Pointer(b)) = (ty.get(fu), ty.get(tu)) {
            return ty.under(*a) == ty.under(*b);
        }
        if ty.is_string(to) {
            if let Type::Slice(e) = ty.get(fu) {
                return ty.basic_of(*e) == Some(Basic::Uint8);
            }
        }
        false
    }

    // ---- expressions ----

    fn expr(&mut self, e: &Expr, hint: Option<TypeId>) -> Result<Op> {
        let op = self.expr_inner(e, hint)?;
        if !matches!(op.mode, Mode::Type | Mode::Pkg(_) | Mode::Builtin(_)) {
            let kind = match (&e.kind, &op.mode) {
                (_, Mode::Nil) => Kind::Nil,
                (_, Mode::NoValue) => Kind::NoValue,
                _ => self.cx().body.info.get(&e.id).map(|i| i.kind.clone()).unwrap_or(Kind::Value),
            };
            self.record(e, &op, kind);
        }
        Ok(op)
    }

    fn value(&mut self, e: &Expr, hint: Option<TypeId>) -> Result<Op> {
        let op = self.expr(e, hint)?;
        match op.mode {
            Mode::Type => err(e.pos, format!("{} is a type, not a value", describe_expr(e))),
            Mode::Builtin(_) => err(e.pos, "builtin must be called"),
            Mode::Pkg(_) => err(e.pos, "use of package without selector"),
            Mode::NoValue => err(e.pos, format!("{} is used as a value", describe_expr(e))),
            Mode::Func(f, None) if !self.p.funcs[f].tparams.is_empty() => {
                err(e.pos, "cannot use a generic function without instantiation")
            }
            _ => {
                if let Type::Tuple(_) = self.p.types.get(op.ty) {
                    return err(e.pos, "multiple-value expression in single-value context");
                }
                Ok(op)
            }
        }
    }

    fn obj_op(&mut self, e: &Expr, o: Obj) -> Result<Op> {
        Ok(match o {
            Obj::Var(v) => {
                let vt = self.p.vars[v].ty;
                self.cx().body.info.insert(e.id, Info { ty: vt, val: None, kind: Kind::Var(v) });
                Op { mode: Mode::Var, ty: self.p.vars[v].ty, val: None }
            }
            Obj::Const(t, v) => Op { mode: Mode::Const, ty: t, val: Some(v) },
            Obj::Type(t) => {
                self.cx().body.info.insert(e.id, Info { ty: t, val: None, kind: Kind::Type });
                Op { mode: Mode::Type, ty: t, val: None }
            }
            Obj::Func(f) => {
                if self.p.funcs[f].sig.is_none() {
                    let save = self.cx.last().unwrap().file;
                    self.func_sig(f)?;
                    self.cx().file = save;
                }
                if self.p.funcs[f].tparams.is_empty() {
                    let inst = self.instantiate(f, vec![], e.pos)?;
                    let sig = self.p.insts[inst].sig.clone();
                    let ft = self.p.types.intern(Type::Func(sig));
                    self.cx().body.info.insert(e.id, Info { ty: ft, val: None, kind: Kind::Func(inst) });
                    Op { mode: Mode::Func(f, Some(inst)), ty: ft, val: None }
                } else {
                    Op { mode: Mode::Func(f, None), ty: self.t(Basic::Invalid), val: None }
                }
            }
            Obj::Pkg(p) => Op { mode: Mode::Pkg(p), ty: self.t(Basic::Invalid), val: None },
            Obj::Builtin(b) => Op { mode: Mode::Builtin(b), ty: self.t(Basic::Invalid), val: None },
            Obj::Nil => Op { mode: Mode::Nil, ty: self.t(Basic::UntypedNil), val: None },
            Obj::Iota => match self.cx.last().unwrap().iota {
                Some(i) => Op { mode: Mode::Const, ty: self.t(Basic::UntypedInt), val: Some(ConstVal::Int(i as i128)) },
                None => return err(e.pos, "cannot use iota outside constant declaration"),
            },
        })
    }

    fn expr_inner(&mut self, e: &Expr, hint: Option<TypeId>) -> Result<Op> {
        match &e.kind {
            ExprKind::Ident(n) => {
                if n == "_" {
                    return err(e.pos, "cannot use _ as value");
                }
                let o = self.lookup(n, e.pos)?;
                self.obj_op(e, o)
            }
            ExprKind::Int(v) => Ok(Op { mode: Mode::Const, ty: self.t(Basic::UntypedInt), val: Some(ConstVal::Int(*v)) }),
            ExprKind::Char(v) => Ok(Op { mode: Mode::Const, ty: self.t(Basic::UntypedRune), val: Some(ConstVal::Int(*v)) }),
            ExprKind::Str(s) => Ok(Op { mode: Mode::Const, ty: self.t(Basic::UntypedString), val: Some(ConstVal::Str(s.clone())) }),
            ExprKind::Float(s) => {
                let f: f64 = s.parse().map_err(|_| Error::new(e.pos, "invalid number"))?;
                if f.fract() != 0.0 || f.abs() > 1e30 {
                    return err(e.pos, "floating point is not supported on the C64");
                }
                Ok(Op { mode: Mode::Const, ty: self.t(Basic::UntypedFloat), val: Some(ConstVal::Int(f as i128)) })
            }
            ExprKind::Paren(x) => {
                let op = self.expr(x, hint)?;
                Ok(op)
            }
            ExprKind::FuncLit => err(e.pos, "function literals (closures) are not supported"),
            ExprKind::Composite { typ, elts } => self.composite(e, typ.as_deref(), elts, hint),
            ExprKind::Selector(x, sel) => self.selector(e, x, sel),
            ExprKind::Index(x, idx) => self.index(e, x, idx),
            ExprKind::Slice { x, lo, hi, max } => self.slice_expr(e, x, lo.as_deref(), hi.as_deref(), max.as_deref()),
            ExprKind::TypeAssert(..) => err(e.pos, "interfaces and type assertions are not supported"),
            ExprKind::Call { fun, args, ellipsis } => {
                if *ellipsis {
                    return err(e.pos, "variadic calls with ... are not supported");
                }
                self.call(e, fun, args, hint)
            }
            ExprKind::Star(x) => {
                let op = self.expr(x, None)?;
                if op.mode == Mode::Type {
                    let t = self.p.types.pointer(op.ty);
                    self.cx().body.info.insert(e.id, Info { ty: t, val: None, kind: Kind::Type });
                    return Ok(Op { mode: Mode::Type, ty: t, val: None });
                }
                if op.mode == Mode::Nil {
                    return err(e.pos, "invalid indirect of nil");
                }
                match self.p.types.under_type(op.ty).clone() {
                    Type::Pointer(el) => Ok(Op { mode: Mode::Var, ty: el, val: None }),
                    _ => err(e.pos, format!("invalid indirect of {} ({})", describe_expr(x), self.tn(op.ty))),
                }
            }
            ExprKind::Unary(op, x) => self.unary(e, op, x, hint),
            ExprKind::Binary(op, x, y) => self.binary(e, op, x, y, hint),
            ExprKind::ArrayType { .. }
            | ExprKind::StructType(_)
            | ExprKind::FuncType(_)
            | ExprKind::InterfaceType(_)
            | ExprKind::MapType
            | ExprKind::ChanType => {
                let t = self.typ(e)?;
                Ok(Op { mode: Mode::Type, ty: t, val: None })
            }
            ExprKind::Ellipsis | ExprKind::Tilde(_) => err(e.pos, "unexpected expression"),
        }
    }

    fn composite(&mut self, e: &Expr, typ: Option<&Expr>, elts: &[Element], hint: Option<TypeId>) -> Result<Op> {
        let t = match typ {
            Some(te) => {
                if let ExprKind::ArrayType { len: Some(l), elem } = &te.kind {
                    if let ExprKind::Ellipsis = l.kind {
                        let el = self.typ(elem)?;
                        // length from the elements
                        let mut n: i128 = 0;
                        let mut next: i128 = 0;
                        for el in elts {
                            if let Some(k) = &el.key {
                                next = self.const_int(k)?;
                            }
                            next += 1;
                            n = n.max(next);
                        }
                        let at = self.p.types.array(n as u64, el);
                        self.cx().body.info.insert(te.id, Info { ty: at, val: None, kind: Kind::Type });
                        at
                    } else {
                        self.typ(te)?
                    }
                } else {
                    self.typ(te)?
                }
            }
            None => match hint {
                Some(h) => h,
                None => return err(e.pos, "missing type in composite literal"),
            },
        };
        if let Type::Pointer(_) = self.p.types.under_type(t) {
            return err(e.pos, "elided &T{} in composite literals is not supported; write &T{...}");
        }
        match self.p.types.under_type(t).clone() {
            Type::Struct(fields) => {
                if elts.iter().any(|el| el.key.is_some()) {
                    for el in elts {
                        let Some(k) = &el.key else { return err(el.value.pos, "mixture of field:value and value elements") };
                        let ExprKind::Ident(name) = &k.kind else { return err(k.pos, "invalid field name") };
                        let Some(idx) = fields.iter().position(|f| &f.name == name) else {
                            return err(k.pos, format!("unknown field {} in struct literal", name));
                        };
                        self.cx().body.sels.insert(k.id, Sel::Field(vec![FieldStep { deref: false, index: idx, strukt: t }]));
                        let ft = fields[idx].ty;
                        let op = self.expr(&el.value, Some(ft))?;
                        self.assign(&el.value, op, ft, "struct literal")?;
                    }
                } else if !elts.is_empty() {
                    if elts.len() != fields.len() {
                        return err(e.pos, "too few or too many values in struct literal");
                    }
                    for (el, f) in elts.iter().zip(&fields) {
                        let op = self.expr(&el.value, Some(f.ty))?;
                        self.assign(&el.value, op, f.ty, "struct literal")?;
                    }
                }
            }
            ut @ (Type::Array(..) | Type::Slice(_)) => {
                let (n, et, is_array) = match ut {
                    Type::Array(n, et) => (n, et, true),
                    Type::Slice(et) => (u64::MAX, et, false),
                    _ => unreachable!(),
                };
                let mut next: i128 = 0;
                for el in elts {
                    if let Some(k) = &el.key {
                        next = self.const_int(k)?;
                        let it = self.t(Basic::Int);
                        let kop = Op { mode: Mode::Const, ty: it, val: Some(ConstVal::Int(next)) };
                        self.record(k, &kop, Kind::Value);
                    }
                    if is_array && (next < 0 || next as u64 >= n) {
                        return err(el.value.pos, format!("index {} out of bounds [0:{}]", next, n));
                    }
                    next += 1;
                    let op = self.expr(&el.value, Some(et))?;
                    self.assign(&el.value, op, et, "array or slice literal")?;
                }
                let _ = n;
            }
            _ => return err(e.pos, format!("invalid composite literal type {}", self.tn(t))),
        }
        Ok(Op { mode: Mode::Value, ty: t, val: None })
    }

    fn find_field(&self, t: TypeId, name: &str) -> Option<Vec<FieldStep>> {
        let (st, deref) = match self.p.types.under_type(t) {
            Type::Pointer(e) => (*e, true),
            _ => (t, false),
        };
        if let Type::Struct(fs) = self.p.types.under_type(st) {
            if let Some(i) = fs.iter().position(|f| f.name == name) {
                return Some(vec![FieldStep { deref, index: i, strukt: st }]);
            }
            // one level of embedding
            for (i, f) in fs.iter().enumerate() {
                if f.embedded {
                    if let Some(mut rest) = self.find_field(f.ty, name) {
                        let mut v = vec![FieldStep { deref, index: i, strukt: st }];
                        v.append(&mut rest);
                        return Some(v);
                    }
                }
            }
        }
        None
    }

    fn find_method(&self, t: TypeId, name: &str) -> Option<(FuncId, bool, bool)> {
        // returns (func, x is pointer, receiver is pointer)
        let (base, is_ptr) = match self.p.types.get(t) {
            Type::Pointer(e) => (*e, true),
            _ => (t, false),
        };
        if let Type::Named(n) = self.p.types.get(base) {
            for (m, f) in &self.p.types.named[*n].methods {
                if m == name {
                    let rp = matches!(self.p.funcs[*f].recv.map(|r| self.p.types.get(r).clone()), Some(Type::Pointer(_)));
                    return Some((*f, is_ptr, rp));
                }
            }
        }
        None
    }

    fn selector(&mut self, e: &Expr, x: &Expr, sel: &Ident) -> Result<Op> {
        if let ExprKind::Ident(pn) = &x.kind {
            if let Ok(Obj::Pkg(pk)) = self.lookup(pn, x.pos) {
                let o = self.qualified(pk, &sel.name, sel.pos)?;
                self.cx().body.sels.insert(e.id, Sel::Qualified);
                return self.obj_op(e, o);
            }
        }
        let xo = self.expr(x, None)?;
        if xo.mode == Mode::Type {
            return err(e.pos, "method expressions are not supported");
        }
        if let Some(steps) = self.find_field(xo.ty, &sel.name) {
            let last = steps.last().unwrap();
            let ft = match self.p.types.under_type(last.strukt) {
                Type::Struct(fs) => fs[last.index].ty,
                _ => unreachable!(),
            };
            let addressable = xo.mode == Mode::Var || steps.iter().any(|s| s.deref);
            self.cx().body.sels.insert(e.id, Sel::Field(steps));
            return Ok(Op { mode: if addressable { Mode::Var } else { Mode::Value }, ty: ft, val: None });
        }
        if let Some((f, x_ptr, r_ptr)) = self.find_method(xo.ty, &sel.name) {
            if self.p.funcs[f].sig.is_none() {
                self.func_sig(f)?;
            }
            let mode = match (x_ptr, r_ptr) {
                (false, false) | (true, true) => RecvMode::Value,
                (true, false) => RecvMode::Deref,
                (false, true) => {
                    if xo.mode != Mode::Var {
                        return err(e.pos, format!("cannot call pointer method {} on {}", sel.name, self.tn(xo.ty)));
                    }
                    RecvMode::AddrOf
                }
            };
            let inst = self.instantiate(f, vec![], e.pos)?;
            self.cx().body.sels.insert(e.id, Sel::Method(inst, mode));
            let sig = self.p.insts[inst].sig.clone();
            let ft = self.p.types.intern(Type::Func(sig));
            return Ok(Op { mode: Mode::Func(f, Some(inst)), ty: ft, val: None });
        }
        err(sel.pos, format!("{}.{} undefined (type {} has no field or method {})", describe_expr(x), sel.name, self.tn(xo.ty), sel.name))
    }

    fn index_value(&mut self, i: &Expr) -> Result<Op> {
        let op = self.value(i, None)?;
        if !self.p.types.is_integer(op.ty) {
            return err(i.pos, format!("invalid index {} (must be an integer)", describe_expr(i)));
        }
        if self.p.types.is_untyped(op.ty) {
            let it = self.t(Basic::Int);
            return self.convert_untyped(i, op, it);
        }
        if let Some(ConstVal::Int(v)) = op.val {
            if v < 0 {
                return err(i.pos, "index must not be negative");
            }
        }
        Ok(op)
    }

    fn index(&mut self, e: &Expr, x: &Expr, idx: &[Expr]) -> Result<Op> {
        let xo = self.expr(x, None)?;
        if let Mode::Func(f, None) = xo.mode {
            let mut targs = vec![];
            for t in idx {
                targs.push(self.typ(t)?);
            }
            let inst = self.instantiate(f, targs, e.pos)?;
            let sig = self.p.insts[inst].sig.clone();
            let ft = self.p.types.intern(Type::Func(sig));
            self.cx().body.info.insert(e.id, Info { ty: ft, val: None, kind: Kind::Func(inst) });
            return Ok(Op { mode: Mode::Func(f, Some(inst)), ty: ft, val: None });
        }
        if idx.len() != 1 {
            return err(e.pos, "unexpected comma in index");
        }
        let i = &idx[0];
        let io = self.index_value(i)?;
        match self.p.types.under_type(xo.ty).clone() {
            Type::Array(n, el) => {
                if let Some(ConstVal::Int(v)) = &io.val {
                    if *v as u64 >= n {
                        return err(i.pos, format!("index {} out of bounds [0:{}]", v, n));
                    }
                }
                Ok(Op { mode: if xo.mode == Mode::Var { Mode::Var } else { Mode::Value }, ty: el, val: None })
            }
            Type::Pointer(p) => match self.p.types.under_type(p).clone() {
                Type::Array(_, el) => Ok(Op { mode: Mode::Var, ty: el, val: None }),
                _ => err(e.pos, format!("cannot index {}", self.tn(xo.ty))),
            },
            Type::Slice(el) => Ok(Op { mode: Mode::Var, ty: el, val: None }),
            Type::Basic(b) if b.is_string() => {
                if let (Some(ConstVal::Str(s)), Some(ConstVal::Int(k))) = (&xo.val, &io.val) {
                    if (*k as usize) < s.len() {
                        let bt = self.t(Basic::Uint8);
                        let _ = bt;
                    }
                }
                if self.p.types.is_untyped(xo.ty) {
                    let st = self.t(Basic::String);
                    self.convert_untyped(x, xo, st)?;
                }
                Ok(Op { mode: Mode::Value, ty: self.t(Basic::Uint8), val: None })
            }
            _ => err(e.pos, format!("cannot index {} ({})", describe_expr(x), self.tn(xo.ty))),
        }
    }

    fn slice_expr(&mut self, e: &Expr, x: &Expr, lo: Option<&Expr>, hi: Option<&Expr>, max: Option<&Expr>) -> Result<Op> {
        let xo = self.value(x, None)?;
        for b in [lo, hi, max].into_iter().flatten() {
            self.index_value(b)?;
        }
        let t = match self.p.types.under_type(xo.ty).clone() {
            Type::Basic(b) if b.is_string() => {
                if max.is_some() {
                    return err(e.pos, "3-index slice of string");
                }
                if self.p.types.is_untyped(xo.ty) {
                    let st = self.t(Basic::String);
                    self.convert_untyped(x, xo.clone(), st)?;
                    st
                } else {
                    xo.ty
                }
            }
            Type::Array(_, el) => {
                if xo.mode != Mode::Var {
                    return err(e.pos, "cannot slice an unaddressable array");
                }
                self.p.types.slice(el)
            }
            Type::Pointer(p) => match self.p.types.under_type(p).clone() {
                Type::Array(_, el) => self.p.types.slice(el),
                _ => return err(e.pos, format!("cannot slice {}", self.tn(xo.ty))),
            },
            Type::Slice(_) => xo.ty,
            _ => return err(e.pos, format!("cannot slice {} ({})", describe_expr(x), self.tn(xo.ty))),
        };
        Ok(Op { mode: Mode::Value, ty: t, val: None })
    }

    fn unary(&mut self, e: &Expr, op: &str, x: &Expr, hint: Option<TypeId>) -> Result<Op> {
        if op == "&" {
            let inner = strip_paren(x);
            if let ExprKind::Composite { .. } = inner.kind {
                let h = hint.and_then(|h| self.p.types.pointer_elem(h));
                let xo = self.expr(x, h)?;
                let t = self.p.types.pointer(xo.ty);
                return Ok(Op { mode: Mode::Value, ty: t, val: None });
            }
            let xo = self.expr(x, None)?;
            if xo.mode != Mode::Var {
                return err(e.pos, format!("cannot take the address of {}", describe_expr(x)));
            }
            let t = self.p.types.pointer(xo.ty);
            return Ok(Op { mode: Mode::Value, ty: t, val: None });
        }
        let xo = self.value(x, hint)?;
        let ty = &self.p.types;
        match op {
            "!" => {
                if !ty.is_bool(xo.ty) {
                    return err(e.pos, format!("operator ! not defined on {}", describe_expr(x)));
                }
                if let Some(ConstVal::Bool(b)) = xo.val {
                    return Ok(Op { mode: Mode::Const, ty: xo.ty, val: Some(ConstVal::Bool(!b)) });
                }
                Ok(Op { mode: Mode::Value, ty: xo.ty, val: None })
            }
            "-" | "+" | "^" => {
                if !ty.is_integer(xo.ty) {
                    if ty.is_float(xo.ty) {
                        return err(e.pos, "floating point is not supported on the C64");
                    }
                    return err(e.pos, format!("operator {} not defined on {} ({})", op, describe_expr(x), self.tn(xo.ty)));
                }
                if let Some(ConstVal::Int(v)) = xo.val {
                    let r = match op {
                        "-" => -v,
                        "+" => v,
                        _ => {
                            if ty.is_unsigned(xo.ty) {
                                let size = ty.size(xo.ty).unwrap_or(2);
                                v ^ ((1i128 << (size * 8)) - 1)
                            } else {
                                -v - 1
                            }
                        }
                    };
                    let rv = ConstVal::Int(r);
                    if !ty.is_untyped(xo.ty) && !ty.representable(&rv, xo.ty) {
                        return err(e.pos, format!("constant {} overflows {}", r, self.tn(xo.ty)));
                    }
                    return Ok(Op { mode: Mode::Const, ty: xo.ty, val: Some(rv) });
                }
                Ok(Op { mode: Mode::Value, ty: xo.ty, val: None })
            }
            "<-" => err(e.pos, "channels are not supported"),
            _ => err(e.pos, format!("unknown operator {}", op)),
        }
    }

    fn binary(&mut self, e: &Expr, op: &'static str, x: &Expr, y: &Expr, hint: Option<TypeId>) -> Result<Op> {
        if op == "<<" || op == ">>" {
            return self.shift(e, op, x, y, hint);
        }
        let mut xo = self.value(x, None)?;
        let mut yo = self.value(y, None)?;
        if op == "&&" || op == "||" {
            if !self.p.types.is_bool(xo.ty) || !self.p.types.is_bool(yo.ty) {
                return err(e.pos, format!("operator {} needs boolean operands", op));
            }
            // unify untyped
            let t = if self.p.types.is_untyped(xo.ty) { yo.ty } else { xo.ty };
            if !self.p.types.is_untyped(t) {
                xo = self.convert_untyped(x, xo, t)?;
                yo = self.convert_untyped(y, yo, t)?;
            }
            if let (Some(ConstVal::Bool(a)), Some(ConstVal::Bool(b))) = (&xo.val, &yo.val) {
                let v = if op == "&&" { *a && *b } else { *a || *b };
                return Ok(Op { mode: Mode::Const, ty: t, val: Some(ConstVal::Bool(v)) });
            }
            return Ok(Op { mode: Mode::Value, ty: t, val: None });
        }
        // bring both operands to one type
        let xu = self.p.types.is_untyped(xo.ty) || xo.mode == Mode::Nil;
        let yu = self.p.types.is_untyped(yo.ty) || yo.mode == Mode::Nil;
        if xu && !yu {
            xo = self.convert_untyped(x, xo, yo.ty)?;
        } else if yu && !xu {
            yo = self.convert_untyped(y, yo, xo.ty)?;
        } else if xu && yu {
            if xo.mode == Mode::Nil || yo.mode == Mode::Nil {
                if xo.mode == Mode::Nil && yo.mode == Mode::Nil && is_comparison(op) {
                    return err(e.pos, "invalid operation: nil == nil");
                }
            } else if xo.mode != Mode::Const || yo.mode != Mode::Const {
                // untyped non-constant (shift or comparison): default type
                let t = self.p.types.default_type(if rank(&self.p.types, xo.ty) >= rank(&self.p.types, yo.ty) { xo.ty } else { yo.ty });
                xo = self.convert_untyped(x, xo, t)?;
                yo = self.convert_untyped(y, yo, t)?;
            } else {
                // both untyped constants: the "larger" kind
                let t = if rank(&self.p.types, xo.ty) >= rank(&self.p.types, yo.ty) { xo.ty } else { yo.ty };
                xo.ty = t;
                yo.ty = t;
            }
        }
        if is_comparison(op) {
            return self.comparison(e, op, x, &xo, &yo);
        }
        if xo.ty != yo.ty {
            return err(e.pos, format!("invalid operation: mismatched types {} and {}", self.tn(xo.ty), self.tn(yo.ty)));
        }
        let t = xo.ty;
        let ty = &self.p.types;
        let ok = match op {
            "+" => ty.is_integer(t) || ty.is_string(t),
            "-" | "*" | "/" | "%" | "&" | "|" | "^" | "&^" => ty.is_integer(t),
            _ => false,
        };
        if !ok {
            if ty.is_float(t) {
                return err(e.pos, "floating point is not supported on the C64");
            }
            return err(e.pos, format!("operator {} not defined on {} ({})", op, describe_expr(x), self.tn(t)));
        }
        if let (Some(a), Some(b)) = (&xo.val, &yo.val) {
            let v = match (a, b) {
                (ConstVal::Str(a), ConstVal::Str(b)) => {
                    let mut s = a.clone();
                    s.extend_from_slice(b);
                    ConstVal::Str(s)
                }
                (ConstVal::Int(a), ConstVal::Int(b)) => {
                    let (a, b) = (*a, *b);
                    let r = match op {
                        "+" => a + b,
                        "-" => a - b,
                        "*" => a.checked_mul(b).ok_or_else(|| Error::new(e.pos, "constant overflow"))?,
                        "/" | "%" => {
                            if b == 0 {
                                return err(e.pos, "division by zero");
                            }
                            if op == "/" {
                                a / b
                            } else {
                                a % b
                            }
                        }
                        "&" => a & b,
                        "|" => a | b,
                        "^" => a ^ b,
                        _ => a & !b,
                    };
                    ConstVal::Int(r)
                }
                _ => return err(e.pos, "invalid constant operation"),
            };
            if !ty.is_untyped(t) && !ty.representable(&v, t) {
                return err(e.pos, format!("constant {} overflows {}", show_val(&v), self.tn(t)));
            }
            return Ok(Op { mode: Mode::Const, ty: t, val: Some(v) });
        }
        if ty.is_string(t) {
            return err(e.pos, "string concatenation needs a heap; not supported");
        }
        if (op == "/" || op == "%") && matches!(yo.val, Some(ConstVal::Int(0))) {
            return err(e.pos, "division by zero");
        }
        let _ = hint;
        Ok(Op { mode: Mode::Value, ty: t, val: None })
    }

    fn comparison(&mut self, e: &Expr, op: &str, x: &Expr, xo: &Op, yo: &Op) -> Result<Op> {
        let ub = self.t(Basic::UntypedBool);
        let ty = &self.p.types;
        let t = if xo.mode == Mode::Nil { yo.ty } else { xo.ty };
        if xo.mode != Mode::Nil && yo.mode != Mode::Nil && xo.ty != yo.ty {
            return err(e.pos, format!("invalid operation: mismatched types {} and {}", self.tn(xo.ty), self.tn(yo.ty)));
        }
        let ordered = ty.is_integer(t) || ty.is_string(t);
        let comparable = match ty.under_type(t) {
            Type::Basic(b) => !b.is_float(),
            Type::Pointer(_) | Type::Array(..) | Type::Struct(_) => true,
            Type::Slice(_) | Type::Func(_) => xo.mode == Mode::Nil || yo.mode == Mode::Nil,
            _ => false,
        };
        if matches!(op, "<" | "<=" | ">" | ">=") && !ordered {
            return err(e.pos, format!("operator {} not defined on {} ({})", op, describe_expr(x), self.tn(t)));
        }
        if !comparable {
            return err(e.pos, format!("{} cannot be compared", self.tn(t)));
        }
        if ty.is_string(t) && matches!(op, "<" | "<=" | ">" | ">=") && (xo.val.is_none() || yo.val.is_none()) {
            return err(e.pos, "only == and != are supported on strings");
        }
        if let (Some(a), Some(b)) = (&xo.val, &yo.val) {
            let r = match (a, b) {
                (ConstVal::Int(a), ConstVal::Int(b)) => cmp(op, a.cmp(b)),
                (ConstVal::Str(a), ConstVal::Str(b)) => cmp(op, a.cmp(b)),
                (ConstVal::Bool(a), ConstVal::Bool(b)) => match op {
                    "==" => a == b,
                    "!=" => a != b,
                    _ => return err(e.pos, "invalid comparison"),
                },
                _ => return err(e.pos, "invalid comparison"),
            };
            return Ok(Op { mode: Mode::Const, ty: ub, val: Some(ConstVal::Bool(r)) });
        }
        Ok(Op { mode: Mode::Value, ty: ub, val: None })
    }

    fn shift(&mut self, e: &Expr, op: &str, x: &Expr, y: &Expr, hint: Option<TypeId>) -> Result<Op> {
        let xo = self.value(x, None)?;
        let mut yo = self.value(y, None)?;
        if !self.p.types.is_integer(yo.ty) {
            return err(y.pos, format!("invalid shift count {}", describe_expr(y)));
        }
        if self.p.types.is_untyped(yo.ty) {
            let ut = self.t(Basic::Uint);
            if let Some(ConstVal::Int(v)) = yo.val {
                if v < 0 {
                    return err(y.pos, "negative shift count");
                }
            }
            if yo.mode != Mode::Const {
                yo = self.convert_untyped(y, yo, ut)?;
            } else {
                let r = Op { ty: ut, ..yo.clone() };
                self.record(y, &r, Kind::Value);
            }
        }
        if !self.p.types.is_integer(xo.ty) && !(self.p.types.is_untyped(xo.ty) && xo.val.is_some()) {
            return err(x.pos, format!("invalid operation: shift of {} ({})", describe_expr(x), self.tn(xo.ty)));
        }
        if let (Some(ConstVal::Int(a)), Some(ConstVal::Int(b))) = (&xo.val, &yo.val) {
            if *b > 127 {
                return err(y.pos, "shift count too large");
            }
            let r = if op == "<<" { a << b } else { a >> b };
            let v = ConstVal::Int(r);
            if !self.p.types.is_untyped(xo.ty) && !self.p.types.representable(&v, xo.ty) {
                return err(e.pos, format!("constant {} overflows {}", r, self.tn(xo.ty)));
            }
            return Ok(Op { mode: Mode::Const, ty: xo.ty, val: Some(v) });
        }
        if self.p.types.is_untyped(xo.ty) {
            // "1 << s": the constant takes its type from the context
            if let Some(h) = hint.filter(|h| self.p.types.is_integer(*h) && !self.p.types.is_untyped(*h)) {
                let xo = self.convert_untyped(x, xo, h)?;
                return Ok(Op { mode: Mode::Value, ty: xo.ty, val: None });
            }
            let it = self.t(Basic::UntypedInt);
            return Ok(Op { mode: Mode::Value, ty: it, val: None });
        }
        Ok(Op { mode: Mode::Value, ty: xo.ty, val: None })
    }

    // ---- calls ----

    fn call(&mut self, e: &Expr, fun: &Expr, args: &[Expr], hint: Option<TypeId>) -> Result<Op> {
        let fo = self.expr(fun, None)?;
        match fo.mode.clone() {
            Mode::Type => {
                if args.len() != 1 {
                    return err(e.pos, format!("conversion to {} needs one argument", self.tn(fo.ty)));
                }
                self.cx().body.calls.insert(e.id, CallKind::Conversion);
                self.conversion(e, fo.ty, &args[0])
            }
            Mode::Builtin(b) => {
                self.cx().body.calls.insert(e.id, CallKind::Builtin(b));
                self.builtin(e, b, args, hint)
            }
            Mode::Func(f, inst) => {
                let inst = match inst {
                    Some(i) => i,
                    None => self.infer(e, f, args)?,
                };
                let kind = match self.cx().body.sels.get(&fun.id) {
                    Some(Sel::Method(i, m)) => CallKind::Method(*i, *m),
                    _ => CallKind::Static(inst),
                };
                // record the instance on the function expression
                let sig = self.p.insts[inst].sig.clone();
                let ft = self.p.types.intern(Type::Func(sig.clone()));
                if !matches!(kind, CallKind::Method(..)) {
                    self.cx().body.info.insert(fun.id, Info { ty: ft, val: None, kind: Kind::Func(inst) });
                }
                self.cx().body.calls.insert(e.id, kind);
                self.call_args(e, &sig, args)?;
                Ok(self.call_result(&sig))
            }
            Mode::Value | Mode::Var => {
                let Type::Func(sig) = self.p.types.under_type(fo.ty).clone() else {
                    return err(e.pos, format!("cannot call non-function {} ({})", describe_expr(fun), self.tn(fo.ty)));
                };
                self.cx().body.calls.insert(e.id, CallKind::Dynamic);
                self.call_args(e, &sig, args)?;
                Ok(self.call_result(&sig))
            }
            _ => err(e.pos, format!("cannot call {}", describe_expr(fun))),
        }
    }

    fn call_result(&mut self, sig: &Sig) -> Op {
        match sig.results.len() {
            0 => Op { mode: Mode::NoValue, ty: self.t(Basic::Invalid), val: None },
            1 => Op { mode: Mode::Value, ty: sig.results[0], val: None },
            _ => {
                let t = self.p.types.tuple(sig.results.clone());
                Op { mode: Mode::Value, ty: t, val: None }
            }
        }
    }

    fn call_args(&mut self, e: &Expr, sig: &Sig, args: &[Expr]) -> Result<()> {
        if args.len() == 1 && sig.params.len() > 1 {
            let op = self.expr(&args[0], None)?;
            if let Type::Tuple(ts) = self.p.types.get(op.ty).clone() {
                if ts.len() != sig.params.len() {
                    return err(e.pos, "wrong number of arguments");
                }
                for (t, p) in ts.iter().zip(&sig.params) {
                    if !self.assignable(&Op { mode: Mode::Value, ty: *t, val: None }, *p) {
                        return err(e.pos, format!("cannot use {} as {} in argument", self.tn(*t), self.tn(*p)));
                    }
                }
                return Ok(());
            }
            return err(e.pos, format!("not enough arguments in call (have 1, want {})", sig.params.len()));
        }
        if args.len() != sig.params.len() {
            return err(e.pos, format!("wrong number of arguments in call (have {}, want {})", args.len(), sig.params.len()));
        }
        for (a, p) in args.iter().zip(&sig.params) {
            let op = self.expr(a, Some(*p))?;
            self.assign(a, op, *p, "argument")?;
        }
        Ok(())
    }

    fn unify(&self, p: TypeId, a: TypeId, m: &mut HashMap<TypeId, TypeId>) -> bool {
        match (self.p.types.get(p).clone(), self.p.types.get(a).clone()) {
            (Type::TypeParam(_), _) => match m.get(&p) {
                Some(&b) => b == a,
                None => {
                    m.insert(p, a);
                    true
                }
            },
            (Type::Pointer(x), Type::Pointer(y)) | (Type::Slice(x), Type::Slice(y)) => self.unify(x, y, m),
            (Type::Array(n, x), Type::Array(k, y)) => n == k && self.unify(x, y, m),
            _ => true,
        }
    }

    fn infer(&mut self, e: &Expr, f: FuncId, args: &[Expr]) -> Result<InstId> {
        let fi = self.p.funcs[f].clone();
        let sig = fi.sig.clone().unwrap();
        if args.len() != sig.params.len() {
            return err(e.pos, "wrong number of arguments");
        }
        let mut m = HashMap::new();
        let mut untyped = vec![];
        for (a, p) in args.iter().zip(&sig.params) {
            let op = self.value(a, None)?;
            if self.p.types.is_untyped(op.ty) {
                untyped.push((*p, op.ty));
                continue;
            }
            if !self.unify(*p, op.ty, &mut m) {
                return err(a.pos, format!("type {} of {} does not match the other arguments", self.tn(op.ty), describe_expr(a)));
            }
        }
        for (p, t) in untyped {
            if matches!(self.p.types.get(p), Type::TypeParam(_)) && !m.contains_key(&p) {
                let d = self.p.types.default_type(t);
                m.insert(p, d);
            }
        }
        let mut targs = vec![];
        for tp in &fi.tparams {
            match m.get(tp) {
                Some(t) => targs.push(*t),
                None => return err(e.pos, format!("cannot infer type arguments of {}", fi.name)),
            }
        }
        self.instantiate(f, targs, e.pos)
    }

    fn conversion(&mut self, e: &Expr, t: TypeId, a: &Expr) -> Result<Op> {
        let op = self.value(a, Some(t))?;
        if op.mode == Mode::Nil {
            return self.convert_untyped(a, op, t).map(|o| Op { mode: Mode::Value, ..o });
        }
        if self.p.types.is_float(t) {
            return err(e.pos, "floating point is not supported on the C64");
        }
        if op.mode == Mode::Const && self.p.types.is_untyped(op.ty) {
            let v = op.val.clone().unwrap();
            if self.p.types.is_integer(t) || self.p.types.is_string(t) || self.p.types.is_bool(t) {
                if self.p.types.is_string(t) && matches!(v, ConstVal::Int(_)) {
                    return err(e.pos, "conversion from integer to string is not supported");
                }
                if !self.p.types.representable(&v, t) {
                    return err(e.pos, format!("cannot convert {} (untyped constant {}) to {} (overflows)", describe_expr(a), show_val(&v), self.tn(t)));
                }
                let r = Op { mode: Mode::Const, ty: t, val: Some(v) };
                self.record(a, &r, Kind::Value);
                return Ok(r);
            }
            if matches!(self.p.types.basic_of(t), Some(Basic::UnsafePointer)) || self.p.types.is_pointer(t) {
                let ut = self.t(Basic::Uintptr);
                self.convert_untyped(a, op.clone(), ut)?;
                return Ok(Op { mode: Mode::Value, ty: t, val: None });
            }
        }
        let op = if self.p.types.is_untyped(op.ty) {
            let d = self.p.types.default_type(op.ty);
            self.convert_untyped(a, op, d)?
        } else {
            op
        };
        if !self.convertible(op.ty, t) {
            if self.p.types.is_string(op.ty) {
                return err(e.pos, format!("conversion from string to {} needs a heap; not supported", self.tn(t)));
            }
            if self.p.types.is_string(t) && self.p.types.is_integer(op.ty) {
                return err(e.pos, "conversion from integer to string is not supported");
            }
            return err(e.pos, format!("cannot convert {} ({}) to {}", describe_expr(a), self.tn(op.ty), self.tn(t)));
        }
        if let (Some(ConstVal::Int(v)), true) = (&op.val, self.p.types.is_integer(t)) {
            let cv = ConstVal::Int(*v);
            if !self.p.types.representable(&cv, t) {
                return err(e.pos, format!("cannot convert {} (constant {}) to {} (overflows)", describe_expr(a), v, self.tn(t)));
            }
            return Ok(Op { mode: Mode::Const, ty: t, val: Some(cv) });
        }
        if let (Some(v @ (ConstVal::Str(_) | ConstVal::Bool(_))), true) = (&op.val, self.p.types.basic_of(t).is_some()) {
            return Ok(Op { mode: Mode::Const, ty: t, val: Some(v.clone()) });
        }
        Ok(Op { mode: Mode::Value, ty: t, val: None })
    }

    fn builtin(&mut self, e: &Expr, b: Builtin, args: &[Expr], hint: Option<TypeId>) -> Result<Op> {
        let int = self.t(Basic::Int);
        let nargs = |n: usize| -> Result<()> {
            if args.len() != n {
                return err(e.pos, format!("wrong number of arguments (want {})", n));
            }
            Ok(())
        };
        match b {
            Builtin::Len | Builtin::Cap => {
                nargs(1)?;
                let op = self.value(&args[0], None)?;
                let t = self.p.types.under_type(op.ty).clone();
                let n = match t {
                    Type::Array(n, _) => Some(n as i128),
                    Type::Pointer(p) => match self.p.types.under_type(p) {
                        Type::Array(n, _) => Some(*n as i128),
                        _ => return err(e.pos, format!("invalid argument for {:?}", b)),
                    },
                    Type::Slice(_) => None,
                    Type::Basic(bb) if bb.is_string() && b == Builtin::Len => {
                        if let Some(ConstVal::Str(s)) = &op.val {
                            Some(crate::petscii::petscii_len(s) as i128)
                        } else {
                            None
                        }
                    }
                    _ => return err(e.pos, format!("invalid argument {} for len/cap", self.tn(op.ty))),
                };
                if self.p.types.is_untyped(op.ty) {
                    let st = self.t(Basic::String);
                    self.convert_untyped(&args[0], op, st)?;
                }
                match n {
                    Some(n) => Ok(Op { mode: Mode::Const, ty: int, val: Some(ConstVal::Int(n)) }),
                    None => Ok(Op { mode: Mode::Value, ty: int, val: None }),
                }
            }
            Builtin::Copy => {
                nargs(2)?;
                let d = self.value(&args[0], None)?;
                let s = self.value(&args[1], None)?;
                let Type::Slice(de) = self.p.types.under_type(d.ty).clone() else {
                    return err(e.pos, "copy expects slice arguments");
                };
                let ok = match self.p.types.under_type(s.ty).clone() {
                    Type::Slice(se) => se == de,
                    Type::Basic(bb) if bb.is_string() => self.p.types.basic_of(de) == Some(Basic::Uint8),
                    _ => false,
                };
                if !ok {
                    return err(e.pos, "arguments to copy have different element types");
                }
                if self.p.types.is_untyped(s.ty) {
                    let st = self.t(Basic::String);
                    self.convert_untyped(&args[1], s, st)?;
                }
                Ok(Op { mode: Mode::Value, ty: int, val: None })
            }
            Builtin::Clear => {
                nargs(1)?;
                let op = self.value(&args[0], None)?;
                if !matches!(self.p.types.under_type(op.ty), Type::Slice(_)) {
                    return err(e.pos, "clear needs a slice");
                }
                Ok(Op { mode: Mode::NoValue, ty: self.t(Basic::Invalid), val: None })
            }
            Builtin::Min | Builtin::Max => {
                if args.is_empty() {
                    return err(e.pos, "not enough arguments");
                }
                let mut ops = vec![];
                for a in args {
                    ops.push(self.value(a, hint)?);
                }
                let typed = ops.iter().find(|o| !self.p.types.is_untyped(o.ty)).map(|o| o.ty);
                let t = match typed {
                    Some(t) => t,
                    None => ops.iter().map(|o| o.ty).max_by_key(|t| rank(&self.p.types, *t)).unwrap(),
                };
                if !self.p.types.is_integer(t) && !self.p.types.is_string(t) {
                    return err(e.pos, format!("invalid argument for {:?}", b));
                }
                let mut conv = vec![];
                for (a, o) in args.iter().zip(ops) {
                    let o = self.convert_untyped(a, o, t)?;
                    if o.ty != t {
                        return err(a.pos, format!("mismatched types {} and {}", self.tn(o.ty), self.tn(t)));
                    }
                    conv.push(o);
                }
                if conv.iter().all(|o| o.mode == Mode::Const) {
                    let mut best = conv[0].val.clone().unwrap();
                    for o in &conv[1..] {
                        let v = o.val.clone().unwrap();
                        let less = match (&v, &best) {
                            (ConstVal::Int(a), ConstVal::Int(b)) => a < b,
                            (ConstVal::Str(a), ConstVal::Str(b)) => a < b,
                            _ => false,
                        };
                        if (b == Builtin::Min) == less && v != best {
                            best = v;
                        }
                    }
                    return Ok(Op { mode: Mode::Const, ty: t, val: Some(best) });
                }
                Ok(Op { mode: Mode::Value, ty: t, val: None })
            }
            Builtin::Print | Builtin::Println => {
                for a in args {
                    let op = self.value(a, None)?;
                    if op.mode == Mode::Nil {
                        return err(a.pos, "use of untyped nil");
                    }
                    if self.p.types.is_untyped(op.ty) {
                        self.default_value(a, op)?;
                    }
                }
                Ok(Op { mode: Mode::NoValue, ty: self.t(Basic::Invalid), val: None })
            }
            Builtin::Panic => {
                nargs(1)?;
                let op = self.value(&args[0], None)?;
                if self.p.types.is_untyped(op.ty) && op.mode != Mode::Nil {
                    self.default_value(&args[0], op)?;
                }
                Ok(Op { mode: Mode::NoValue, ty: self.t(Basic::Invalid), val: None })
            }
            Builtin::New => {
                nargs(1)?;
                let t = self.typ(&args[0])?;
                let pt = self.p.types.pointer(t);
                Ok(Op { mode: Mode::Value, ty: pt, val: None })
            }
            Builtin::Make => {
                if args.len() < 2 || args.len() > 3 {
                    return err(e.pos, "make needs a slice type and a length");
                }
                let t = self.typ(&args[0])?;
                match self.p.types.under_type(t) {
                    Type::Slice(_) => {}
                    _ => return err(e.pos, "make is only supported for slices"),
                }
                let mut vals = vec![];
                for a in &args[1..] {
                    let op = self.index_value(a)?;
                    match op.val {
                        Some(ConstVal::Int(v)) => vals.push(v),
                        _ => return err(a.pos, "make with a non-constant size needs a heap; not supported"),
                    }
                }
                if vals.len() == 2 && vals[1] < vals[0] {
                    return err(e.pos, "len larger than cap in make");
                }
                Ok(Op { mode: Mode::Value, ty: t, val: None })
            }
            Builtin::Append => err(e.pos, "append needs a heap; not supported (use arrays or slices of fixed capacity)"),
            Builtin::Recover => err(e.pos, "recover is not supported"),
            Builtin::Unsupported(n) => err(e.pos, format!("builtin {} is not supported", n)),
            Builtin::Sizeof | Builtin::Alignof => {
                nargs(1)?;
                let op = self.value(&args[0], None)?;
                let t = self.p.types.default_type(op.ty);
                let n = if b == Builtin::Alignof { 1 } else { self.p.types.size(t).map_err(|m| Error::new(e.pos, m))? };
                let ut = self.t(Basic::Uintptr);
                Ok(Op { mode: Mode::Const, ty: ut, val: Some(ConstVal::Int(n as i128)) })
            }
            Builtin::Offsetof => {
                nargs(1)?;
                self.value(&args[0], None)?;
                let Some(Sel::Field(steps)) = self.cx().body.sels.get(&strip_paren(&args[0]).id).cloned() else {
                    return err(e.pos, "invalid argument to unsafe.Offsetof");
                };
                let s = steps.last().unwrap();
                let off = self.p.types.field_offset(s.strukt, s.index);
                let ut = self.t(Basic::Uintptr);
                Ok(Op { mode: Mode::Const, ty: ut, val: Some(ConstVal::Int(off as i128)) })
            }
            Builtin::USlice | Builtin::UString => {
                nargs(2)?;
                let p = self.value(&args[0], None)?;
                let Some(el) = self.p.types.pointer_elem(p.ty) else {
                    return err(args[0].pos, "first argument must be a pointer");
                };
                let n = self.index_value(&args[1])?;
                let _ = n;
                if b == Builtin::UString {
                    if self.p.types.basic_of(el) != Some(Basic::Uint8) {
                        return err(args[0].pos, "unsafe.String needs a *byte");
                    }
                    return Ok(Op { mode: Mode::Value, ty: self.t(Basic::String), val: None });
                }
                let st = self.p.types.slice(el);
                Ok(Op { mode: Mode::Value, ty: st, val: None })
            }
            Builtin::UAdd => {
                nargs(2)?;
                let up = self.t(Basic::UnsafePointer);
                let p = self.value(&args[0], None)?;
                self.assign(&args[0], p, up, "argument")?;
                self.index_value(&args[1])?;
                Ok(Op { mode: Mode::Value, ty: up, val: None })
            }
            Builtin::UStringData | Builtin::USliceData => {
                nargs(1)?;
                let op = self.value(&args[0], None)?;
                let el = if b == Builtin::UStringData {
                    if self.p.types.is_untyped(op.ty) {
                        let st = self.t(Basic::String);
                        self.convert_untyped(&args[0], op, st)?;
                    }
                    self.t(Basic::Uint8)
                } else {
                    match self.p.types.under_type(op.ty) {
                        Type::Slice(e) => *e,
                        _ => return err(args[0].pos, "unsafe.SliceData needs a slice"),
                    }
                };
                let pt = self.p.types.pointer(el);
                Ok(Op { mode: Mode::Value, ty: pt, val: None })
            }
        }
    }

    // ---- statements ----

    fn stmts(&mut self, list: &[Stmt]) -> Result<()> {
        for s in list {
            self.stmt(s)?;
        }
        Ok(())
    }

    fn block(&mut self, b: &Block) -> Result<()> {
        self.cx().scopes.push(HashMap::new());
        let r = self.stmts(&b.stmts);
        self.cx().scopes.pop();
        r
    }

    fn addressable(&mut self, e: &Expr) -> Result<Op> {
        if let ExprKind::Ident(n) = &e.kind {
            if n == "_" {
                return Ok(Op { mode: Mode::Var, ty: self.t(Basic::Invalid), val: None });
            }
        }
        let op = self.expr(e, None)?;
        if op.mode != Mode::Var {
            return err(e.pos, format!("cannot assign to {}", describe_expr(e)));
        }
        Ok(op)
    }

    fn stmt(&mut self, s: &Stmt) -> Result<()> {
        match s {
            Stmt::Empty => Ok(()),
            Stmt::Unsupported { what, pos } => err(*pos, format!("{} not supported", what)),
            Stmt::Go { call, .. } => {
                self.expr(call, None)?;
                Ok(())
            }
            Stmt::Block(b) => self.block(b),
            Stmt::Expr(e) => {
                let op = self.expr(e, None)?;
                match &strip_paren(e).kind {
                    ExprKind::Call { .. } => {
                        if let Some(CallKind::Conversion) = self.cx().body.calls.get(&strip_paren(e).id) {
                            return err(e.pos, format!("{} is not used", describe_expr(e)));
                        }
                        let _ = op;
                        Ok(())
                    }
                    _ => err(e.pos, format!("{} is not used", describe_expr(e))),
                }
            }
            Stmt::Decl(d) => self.local_decl(d),
            Stmt::IncDec { x, pos, .. } => {
                let op = self.addressable(x)?;
                if !self.p.types.is_integer(op.ty) {
                    return err(*pos, format!("invalid operation: {} (non-numeric type {})", describe_expr(x), self.tn(op.ty)));
                }
                Ok(())
            }
            Stmt::Assign { lhs, op, rhs, pos } => self.assign_stmt(lhs, op, rhs, *pos),
            Stmt::If { init, cond, then, els, .. } => {
                self.cx().scopes.push(HashMap::new());
                let r = (|| -> Result<()> {
                    if let Some(i) = init {
                        self.stmt(i)?;
                    }
                    self.condition(cond)?;
                    self.block(then)?;
                    if let Some(e) = els {
                        self.stmt(e)?;
                    }
                    Ok(())
                })();
                self.cx().scopes.pop();
                r
            }
            Stmt::For { init, cond, post, body, .. } => {
                self.cx().scopes.push(HashMap::new());
                let r = (|| -> Result<()> {
                    if let Some(i) = init {
                        self.stmt(i)?;
                    }
                    if let Some(c) = cond {
                        self.condition(c)?;
                    }
                    if let Some(p) = post {
                        self.stmt(p)?;
                    }
                    self.block(body)
                })();
                self.cx().scopes.pop();
                r
            }
            Stmt::Range { key, value, define, x, body, pos } => self.range_stmt(key.as_ref(), value.as_ref(), *define, x, body, *pos),
            Stmt::Switch { init, tag, clauses, .. } => {
                self.cx().scopes.push(HashMap::new());
                let r = (|| -> Result<()> {
                    if let Some(i) = init {
                        self.stmt(i)?;
                    }
                    let tt = match tag {
                        Some(t) => {
                            let op = self.value(t, None)?;
                            Some(self.default_value(t, op)?)
                        }
                        None => None,
                    };
                    let mut defaults = 0;
                    for c in clauses {
                        if c.default {
                            defaults += 1;
                        }
                        for ce in &c.exprs {
                            match tt {
                                Some(t) => {
                                    let op = self.value(ce, Some(t))?;
                                    let op = self.convert_untyped(ce, op, t)?;
                                    if op.ty != t {
                                        return err(ce.pos, format!("invalid case {} (mismatched types {} and {})", describe_expr(ce), self.tn(op.ty), self.tn(t)));
                                    }
                                }
                                None => self.condition(ce)?,
                            }
                        }
                        self.cx().scopes.push(HashMap::new());
                        let r = self.stmts(&c.body);
                        self.cx().scopes.pop();
                        r?;
                    }
                    if defaults > 1 {
                        return err(s.pos(), "multiple defaults in switch");
                    }
                    Ok(())
                })();
                self.cx().scopes.pop();
                r
            }
            Stmt::Return { results, pos } => {
                let want = self.cx.last().unwrap().results.clone();
                if results.is_empty() {
                    if !want.is_empty() && !self.cx.last().unwrap().body.named_results {
                        return err(*pos, "not enough return values");
                    }
                    return Ok(());
                }
                if results.len() == 1 && want.len() > 1 {
                    let op = self.expr(&results[0], None)?;
                    let ts = self.tuple_types(&op, want.len(), *pos)?;
                    for (t, w) in ts.iter().zip(&want) {
                        if !self.assignable(&Op { mode: Mode::Value, ty: *t, val: None }, *w) {
                            return err(*pos, format!("cannot use {} as {} in return", self.tn(*t), self.tn(*w)));
                        }
                    }
                    return Ok(());
                }
                if results.len() != want.len() {
                    return err(*pos, format!("wrong number of return values (have {}, want {})", results.len(), want.len()));
                }
                for (r, w) in results.iter().zip(&want) {
                    let op = self.expr(r, Some(*w))?;
                    self.assign(r, op, *w, "return statement")?;
                }
                Ok(())
            }
            Stmt::Branch { kind, pos, .. } => {
                if *kind == "goto" {
                    return err(*pos, "goto is not supported");
                }
                Ok(())
            }
            Stmt::Labeled { stmt, .. } => self.stmt(stmt),
        }
    }

    fn condition(&mut self, e: &Expr) -> Result<()> {
        let op = self.value(e, None)?;
        if !self.p.types.is_bool(op.ty) {
            return err(e.pos, format!("non-boolean condition {}", describe_expr(e)));
        }
        if self.p.types.is_untyped(op.ty) {
            let bt = self.t(Basic::Bool);
            self.convert_untyped(e, op, bt)?;
        }
        Ok(())
    }

    fn local_decl(&mut self, d: &Decl) -> Result<()> {
        match d {
            Decl::Var(specs) => {
                for s in specs {
                    let declared = match &s.typ {
                        Some(t) => Some(self.typ(t)?),
                        None => None,
                    };
                    let mut types = vec![];
                    if s.values.is_empty() {
                        types = vec![declared.unwrap(); s.names.len()];
                    } else if s.values.len() == 1 && s.names.len() > 1 {
                        let op = self.expr(&s.values[0], None)?;
                        let ts = self.tuple_types(&op, s.names.len(), s.pos)?;
                        for t in ts {
                            types.push(declared.unwrap_or(t));
                        }
                    } else if s.values.len() == s.names.len() {
                        for e in &s.values {
                            let op = self.expr(e, declared)?;
                            types.push(match declared {
                                Some(t) => {
                                    self.assign(e, op, t, "variable declaration")?;
                                    t
                                }
                                None => self.default_value(e, op)?,
                            });
                        }
                    } else {
                        return err(s.pos, "assignment mismatch");
                    }
                    for (n, t) in s.names.iter().zip(types) {
                        if let Err(m) = self.p.types.size(t) {
                            return err(n.pos, m);
                        }
                        let v = self.new_local(&n.name, t, n.pos);
                        self.cx().body.decl_vars.insert(n.pos, v);
                    }
                }
                Ok(())
            }
            Decl::Const(specs) => {
                for s in specs {
                    self.cx().iota = Some(s.iota);
                    for (i, n) in s.names.iter().enumerate() {
                        let o = self.const_spec_value(s, i)?;
                        if n.name != "_" {
                            self.cx().scopes.last_mut().unwrap().insert(n.name.clone(), o);
                        }
                    }
                    self.cx().iota = None;
                }
                Ok(())
            }
            Decl::Type(specs) => {
                for s in specs {
                    let pid = self.cx.last().unwrap().pkg;
                    self.type_spec(pid, s, &s.name.name, false)?;
                }
                Ok(())
            }
            Decl::Func(f) => err(f.pos, "nested functions are not supported"),
        }
    }

    fn assign_stmt(&mut self, lhs: &[Expr], op: &str, rhs: &[Expr], pos: Pos) -> Result<()> {
        if op == ":=" {
            return self.define(lhs, rhs, pos);
        }
        if op != "=" {
            // x op= y
            let bop: &'static str = match op {
                "+=" => "+",
                "-=" => "-",
                "*=" => "*",
                "/=" => "/",
                "%=" => "%",
                "&=" => "&",
                "|=" => "|",
                "^=" => "^",
                "<<=" => "<<",
                ">>=" => ">>",
                _ => "&^",
            };
            if lhs.len() != 1 || rhs.len() != 1 {
                return err(pos, format!("assignment operation {} requires single-valued expressions", op));
            }
            let xo = self.addressable(&lhs[0])?;
            if bop == "<<" || bop == ">>" {
                let yo = self.value(&rhs[0], None)?;
                if !self.p.types.is_integer(yo.ty) || !self.p.types.is_integer(xo.ty) {
                    return err(pos, "invalid shift");
                }
                if self.p.types.is_untyped(yo.ty) {
                    let ut = self.t(Basic::Uint);
                    self.convert_untyped(&rhs[0], yo, ut)?;
                }
                return Ok(());
            }
            let yo = self.value(&rhs[0], Some(xo.ty))?;
            let yo = self.convert_untyped(&rhs[0], yo, xo.ty)?;
            if yo.ty != xo.ty {
                return err(pos, format!("invalid operation: mismatched types {} and {}", self.tn(xo.ty), self.tn(yo.ty)));
            }
            let t = xo.ty;
            let ok = if bop == "+" { self.p.types.is_integer(t) } else { self.p.types.is_integer(t) };
            if !ok {
                if self.p.types.is_string(t) {
                    return err(pos, "string concatenation needs a heap; not supported");
                }
                return err(pos, format!("operator {} not defined on {}", bop, self.tn(t)));
            }
            return Ok(());
        }
        if lhs.len() > 1 && rhs.len() == 1 {
            let rop = self.expr(&rhs[0], None)?;
            let ts = self.tuple_types(&rop, lhs.len(), pos)?;
            for (l, t) in lhs.iter().zip(ts) {
                let lo = self.addressable(l)?;
                if !is_blank(l) && !self.assignable(&Op { mode: Mode::Value, ty: t, val: None }, lo.ty) {
                    return err(l.pos, format!("cannot assign {} to {}", self.tn(t), self.tn(lo.ty)));
                }
            }
            return Ok(());
        }
        if lhs.len() != rhs.len() {
            return err(pos, format!("assignment mismatch: {} variables but {} values", lhs.len(), rhs.len()));
        }
        for (l, r) in lhs.iter().zip(rhs) {
            let lo = self.addressable(l)?;
            if is_blank(l) {
                let ro = self.value(r, None)?;
                self.default_value(r, ro)?;
                continue;
            }
            let ro = self.expr(r, Some(lo.ty))?;
            self.assign(r, ro, lo.ty, "assignment")?;
        }
        Ok(())
    }

    fn define(&mut self, lhs: &[Expr], rhs: &[Expr], pos: Pos) -> Result<()> {
        let mut types: Vec<TypeId> = vec![];
        if lhs.len() > 1 && rhs.len() == 1 {
            let rop = self.expr(&rhs[0], None)?;
            types = self.tuple_types(&rop, lhs.len(), pos)?;
        } else if lhs.len() == rhs.len() {
            for (i, r) in rhs.iter().enumerate() {
                // existing variables keep their type
                let existing = match &lhs[i].kind {
                    ExprKind::Ident(n) => self.cx.last().unwrap().scopes.last().unwrap().get(n).cloned(),
                    _ => None,
                };
                if let Some(Obj::Var(v)) = existing {
                    let t = self.p.vars[v].ty;
                    let op = self.expr(r, Some(t))?;
                    self.assign(r, op, t, "assignment")?;
                    types.push(t);
                } else {
                    let op = self.expr(r, None)?;
                    types.push(self.default_value(r, op)?);
                }
            }
        } else {
            return err(pos, format!("assignment mismatch: {} variables but {} values", lhs.len(), rhs.len()));
        }
        let mut any_new = false;
        for (l, t) in lhs.iter().zip(types) {
            let ExprKind::Ident(n) = &l.kind else { return err(l.pos, "non-name on left side of :=") };
            if n == "_" {
                continue;
            }
            let existing = self.cx.last().unwrap().scopes.last().unwrap().get(n).cloned();
            let v = match existing {
                Some(Obj::Var(v)) => {
                    if self.p.vars[v].ty != t && !self.assignable(&Op { mode: Mode::Value, ty: t, val: None }, self.p.vars[v].ty) {
                        return err(l.pos, format!("cannot assign {} to {}", self.tn(t), n));
                    }
                    v
                }
                _ => {
                    if let Err(m) = self.p.types.size(t) {
                        return err(l.pos, m);
                    }
                    any_new = true;
                    self.new_local(n, t, l.pos)
                }
            };
            let vt = self.p.vars[v].ty;
            self.cx().body.info.insert(l.id, Info { ty: vt, val: None, kind: Kind::Var(v) });
        }
        if !any_new && lhs.iter().any(|l| !is_blank(l)) {
            return err(pos, "no new variables on left side of :=");
        }
        Ok(())
    }

    fn range_stmt(&mut self, key: Option<&Expr>, value: Option<&Expr>, define: bool, x: &Expr, body: &Block, pos: Pos) -> Result<()> {
        let xo = self.value(x, None)?;
        let int = self.t(Basic::Int);
        let (kt, vt) = match self.p.types.under_type(xo.ty).clone() {
            Type::Basic(b) if b.is_integer() => {
                let t = if self.p.types.is_untyped(xo.ty) {
                    self.convert_untyped(x, xo.clone(), int)?;
                    int
                } else {
                    xo.ty
                };
                if value.is_some() {
                    return err(pos, "range over an integer permits only one iteration variable");
                }
                (t, None)
            }
            Type::Basic(b) if b.is_string() => {
                if self.p.types.is_untyped(xo.ty) {
                    let st = self.t(Basic::String);
                    self.convert_untyped(x, xo.clone(), st)?;
                }
                (int, Some(self.t(Basic::Int32)))
            }
            Type::Array(_, e) | Type::Slice(e) => (int, Some(e)),
            Type::Pointer(p) => match self.p.types.under_type(p).clone() {
                Type::Array(_, e) => (int, Some(e)),
                _ => return err(x.pos, format!("cannot range over {}", self.tn(xo.ty))),
            },
            _ => return err(x.pos, format!("cannot range over {} ({})", describe_expr(x), self.tn(xo.ty))),
        };
        self.cx().scopes.push(HashMap::new());
        let r = (|| -> Result<()> {
            for (e, t) in [(key, Some(kt)), (value, vt)] {
                let Some(e) = e else { continue };
                let Some(t) = t else { continue };
                if is_blank(e) {
                    continue;
                }
                if define {
                    let ExprKind::Ident(n) = &e.kind else { return err(e.pos, "non-name in range :=") };
                    let v = self.new_local(n, t, e.pos);
                    self.cx().body.info.insert(e.id, Info { ty: t, val: None, kind: Kind::Var(v) });
                } else {
                    let lo = self.addressable(e)?;
                    if !self.assignable(&Op { mode: Mode::Value, ty: t, val: None }, lo.ty) {
                        return err(e.pos, format!("cannot assign {} to {}", self.tn(t), self.tn(lo.ty)));
                    }
                }
            }
            self.block(body)
        })();
        self.cx().scopes.pop();
        r
    }
}

fn is_blank(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Ident(n) if n == "_")
}

pub fn strip_paren(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::Paren(x) => strip_paren(x),
        _ => e,
    }
}

pub fn is_comparison(op: &str) -> bool {
    matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=")
}

fn cmp(op: &str, o: std::cmp::Ordering) -> bool {
    use std::cmp::Ordering::*;
    match op {
        "==" => o == Equal,
        "!=" => o != Equal,
        "<" => o == Less,
        "<=" => o != Greater,
        ">" => o == Greater,
        _ => o != Less,
    }
}

fn rank(t: &Types, ty: TypeId) -> u8 {
    match t.basic_of(ty) {
        Some(Basic::UntypedInt) => 1,
        Some(Basic::UntypedRune) => 2,
        Some(Basic::UntypedFloat) => 3,
        _ => 0,
    }
}

fn show_val(v: &ConstVal) -> String {
    match v {
        ConstVal::Int(i) => i.to_string(),
        ConstVal::Bool(b) => b.to_string(),
        ConstVal::Str(s) => format!("{:?}", String::from_utf8_lossy(s)),
    }
}

pub fn describe_expr(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Ident(n) => n.clone(),
        ExprKind::Int(v) | ExprKind::Char(v) => v.to_string(),
        ExprKind::Str(s) => format!("{:?}", String::from_utf8_lossy(s)),
        ExprKind::Selector(x, s) => format!("{}.{}", describe_expr(x), s.name),
        ExprKind::Paren(x) => format!("({})", describe_expr(x)),
        ExprKind::Call { fun, .. } => format!("{}(...)", describe_expr(fun)),
        ExprKind::Index(x, _) => format!("{}[...]", describe_expr(x)),
        ExprKind::Star(x) => format!("*{}", describe_expr(x)),
        ExprKind::Unary(op, x) => format!("{}{}", op, describe_expr(x)),
        ExprKind::Binary(op, x, y) => format!("{} {} {}", describe_expr(x), op, describe_expr(y)),
        _ => "expression".into(),
    }
}

/// Whether a statement list ends in a terminating statement.
fn terminates_list(l: &[Stmt]) -> bool {
    l.last().is_some_and(terminates)
}

fn terminates(s: &Stmt) -> bool {
    match s {
        Stmt::Return { .. } => true,
        Stmt::Branch { kind: "goto", .. } => true,
        Stmt::Expr(e) => matches!(&strip_paren(e).kind, ExprKind::Call { fun, .. } if matches!(&fun.kind, ExprKind::Ident(n) if n == "panic")),
        Stmt::Block(b) => terminates_list(&b.stmts),
        Stmt::If { then, els: Some(e), .. } => terminates_list(&then.stmts) && terminates(e),
        Stmt::For { cond: None, body, .. } => !has_break(&body.stmts),
        Stmt::Switch { clauses, .. } => {
            clauses.iter().any(|c| c.default)
                && clauses.iter().all(|c| {
                    (terminates_list(&c.body) || matches!(c.body.last(), Some(Stmt::Branch { kind: "fallthrough", .. })))
                        && !has_break(&c.body)
                })
        }
        Stmt::Labeled { stmt, .. } => terminates(stmt),
        _ => false,
    }
}

fn has_break(l: &[Stmt]) -> bool {
    l.iter().any(|s| match s {
        Stmt::Branch { kind: "break", label: None, .. } => true,
        Stmt::Block(b) => has_break(&b.stmts),
        Stmt::If { then, els, .. } => has_break(&then.stmts) || els.as_ref().is_some_and(|e| has_break(std::slice::from_ref(e))),
        Stmt::Labeled { stmt, .. } => has_break(std::slice::from_ref(stmt)),
        _ => false,
    })
}
