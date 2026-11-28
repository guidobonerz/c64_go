//! Syntax tree of the Go subset.

use crate::diag::Pos;

pub type ExprId = u32;

#[derive(Clone, Debug)]
pub struct Ident {
    pub name: String,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct File {
    pub path: String,
    pub file: u32,
    pub package: Ident,
    pub build_ok: bool,
    pub imports: Vec<Import>,
    pub decls: Vec<Decl>,
}

#[derive(Clone, Debug)]
pub struct Import {
    pub name: Option<String>,
    pub path: String,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
pub enum Decl {
    Func(FuncDecl),
    Var(Vec<ValueSpec>),
    Const(Vec<ValueSpec>),
    Type(Vec<TypeSpec>),
}

#[derive(Clone, Debug)]
pub struct ValueSpec {
    pub names: Vec<Ident>,
    pub typ: Option<Expr>,
    pub values: Vec<Expr>,
    pub iota: i64,
    pub doc: Vec<String>,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct TypeSpec {
    pub name: Ident,
    pub tparams: Vec<Field>,
    pub alias: bool,
    pub typ: Expr,
    pub doc: Vec<String>,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct FuncDecl {
    pub name: Ident,
    pub recv: Option<Field>,
    pub tparams: Vec<Field>,
    pub sig: FuncType,
    pub body: Option<Block>,
    pub doc: Vec<String>,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
pub struct Field {
    pub names: Vec<Ident>,
    pub typ: Expr,
    pub embedded: bool,
}

#[derive(Clone, Debug)]
pub struct FuncType {
    pub params: Vec<Field>,
    pub results: Vec<Field>,
    pub variadic: bool,
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub id: ExprId,
    pub pos: Pos,
    pub kind: ExprKind,
}

#[derive(Clone, Debug)]
pub struct Element {
    pub key: Option<Expr>,
    pub value: Expr,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub enum ExprKind {
    Ident(String),
    Int(i128),
    Float(String),
    Char(i128),
    Str(Vec<u8>),
    Composite { typ: Option<Box<Expr>>, elts: Vec<Element> },
    FuncLit,
    Paren(Box<Expr>),
    Selector(Box<Expr>, Ident),
    Index(Box<Expr>, Vec<Expr>),
    Slice { x: Box<Expr>, lo: Option<Box<Expr>>, hi: Option<Box<Expr>>, max: Option<Box<Expr>> },
    TypeAssert(Box<Expr>, Option<Box<Expr>>),
    Call { fun: Box<Expr>, args: Vec<Expr>, ellipsis: bool },
    Star(Box<Expr>),
    Unary(&'static str, Box<Expr>),
    Binary(&'static str, Box<Expr>, Box<Expr>),
    // types
    ArrayType { len: Option<Box<Expr>>, elem: Box<Expr> }, // len None: slice
    Ellipsis,                                             // [...]T length
    StructType(Vec<Field>),
    FuncType(Box<FuncType>),
    InterfaceType(Vec<Expr>), // constraint terms (unions are Binary "|")
    Tilde(Box<Expr>),
    MapType,
    ChanType,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct CaseClause {
    pub exprs: Vec<Expr>, // empty: default
    pub default: bool,
    pub body: Vec<Stmt>,
    pub pos: Pos,
}

#[derive(Clone, Debug)]
pub enum Stmt {
    Decl(Decl),
    Expr(Expr),
    Assign { lhs: Vec<Expr>, op: &'static str, rhs: Vec<Expr>, pos: Pos },
    IncDec { x: Expr, inc: bool, pos: Pos },
    Block(Block),
    If { init: Option<Box<Stmt>>, cond: Expr, then: Block, els: Option<Box<Stmt>>, pos: Pos },
    For { init: Option<Box<Stmt>>, cond: Option<Expr>, post: Option<Box<Stmt>>, body: Block, pos: Pos },
    Range { key: Option<Expr>, value: Option<Expr>, define: bool, x: Expr, body: Block, pos: Pos },
    Switch { init: Option<Box<Stmt>>, tag: Option<Expr>, clauses: Vec<CaseClause>, pos: Pos },
    Return { results: Vec<Expr>, pos: Pos },
    Branch { kind: &'static str, label: Option<Ident>, pos: Pos }, // break continue goto fallthrough
    Labeled { label: Ident, stmt: Box<Stmt> },
    Go { call: Expr, pos: Pos },
    Unsupported { what: &'static str, pos: Pos },
    Empty,
}

impl Stmt {
    pub fn pos(&self) -> Pos {
        match self {
            Stmt::Decl(Decl::Func(f)) => f.pos,
            Stmt::Decl(Decl::Var(v)) | Stmt::Decl(Decl::Const(v)) => v.first().map(|s| s.pos).unwrap_or(Pos::NONE),
            Stmt::Decl(Decl::Type(t)) => t.first().map(|s| s.name.pos).unwrap_or(Pos::NONE),
            Stmt::Expr(e) => e.pos,
            Stmt::Assign { pos, .. }
            | Stmt::IncDec { pos, .. }
            | Stmt::If { pos, .. }
            | Stmt::For { pos, .. }
            | Stmt::Range { pos, .. }
            | Stmt::Switch { pos, .. }
            | Stmt::Return { pos, .. }
            | Stmt::Branch { pos, .. }
            | Stmt::Go { pos, .. }
            | Stmt::Unsupported { pos, .. } => *pos,
            Stmt::Block(b) => b.pos,
            Stmt::Labeled { label, .. } => label.pos,
            Stmt::Empty => Pos::NONE,
        }
    }
}
