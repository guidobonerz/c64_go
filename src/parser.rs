//! Recursive descent parser for Go source files.

use crate::ast::*;
use crate::diag::{Error, Pos, Result};
use crate::lexer::{lex, Comment, Tok, Token};
use std::cell::Cell;

thread_local! {
    static NEXT_ID: Cell<ExprId> = const { Cell::new(1) };
}

fn next_id() -> ExprId {
    NEXT_ID.with(|c| {
        let v = c.get();
        c.set(v + 1);
        v
    })
}

pub fn mk(pos: Pos, kind: ExprKind) -> Expr {
    Expr { id: next_id(), pos, kind }
}

/// Parses a file. `tags` decides //go:build lines.
pub fn parse_file(file: u32, path: &str, src: &[u8], tags: &[&str]) -> Result<File> {
    let lexed = lex(file, src)?;
    let mut p = Parser { toks: lexed.tokens, i: 0, comments: lexed.comments, expr_lev: 0 };
    p.file(path.to_string(), file, tags)
}

struct Parser {
    toks: Vec<Token>,
    i: usize,
    comments: Vec<Comment>,
    expr_lev: i32,
}

fn eval_build(expr: &str, tags: &[&str]) -> bool {
    // Tiny evaluator for //go:build expressions: ident ! && || ( )
    let toks: Vec<String> = {
        let mut v = vec![];
        let b = expr.as_bytes();
        let mut i = 0;
        while i < b.len() {
            let c = b[i];
            if c.is_ascii_whitespace() {
                i += 1;
            } else if c == b'&' || c == b'|' {
                v.push(String::from_utf8_lossy(&b[i..i + 2]).to_string());
                i += 2;
            } else if c == b'!' || c == b'(' || c == b')' {
                v.push((c as char).to_string());
                i += 1;
            } else {
                let s = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'.') {
                    i += 1;
                }
                if s == i {
                    i += 1;
                    continue;
                }
                v.push(String::from_utf8_lossy(&b[s..i]).to_string());
            }
        }
        v
    };
    fn or(t: &[String], i: &mut usize, tags: &[&str]) -> bool {
        let mut v = and(t, i, tags);
        while *i < t.len() && t[*i] == "||" {
            *i += 1;
            let r = and(t, i, tags);
            v = v || r;
        }
        v
    }
    fn and(t: &[String], i: &mut usize, tags: &[&str]) -> bool {
        let mut v = not(t, i, tags);
        while *i < t.len() && t[*i] == "&&" {
            *i += 1;
            let r = not(t, i, tags);
            v = v && r;
        }
        v
    }
    fn not(t: &[String], i: &mut usize, tags: &[&str]) -> bool {
        if *i < t.len() && t[*i] == "!" {
            *i += 1;
            return !not(t, i, tags);
        }
        if *i < t.len() && t[*i] == "(" {
            *i += 1;
            let v = or(t, i, tags);
            *i += 1;
            return v;
        }
        let v = *i < t.len() && tags.contains(&t[*i].as_str());
        *i += 1;
        v
    }
    let mut i = 0;
    or(&toks, &mut i, tags)
}

impl Parser {
    fn tok(&self) -> &Tok {
        &self.toks[self.i].tok
    }
    fn pos(&self) -> Pos {
        self.toks[self.i].pos
    }
    fn peek_tok(&self, k: usize) -> &Tok {
        &self.toks[(self.i + k).min(self.toks.len() - 1)].tok
    }
    fn next(&mut self) -> Token {
        let t = self.toks[self.i].clone();
        if self.i < self.toks.len() - 1 {
            self.i += 1;
        }
        t
    }
    fn is_op(&self, op: &str) -> bool {
        matches!(self.tok(), Tok::Op(o) if *o == op)
    }
    fn got_op(&mut self, op: &str) -> bool {
        if self.is_op(op) {
            self.next();
            true
        } else {
            false
        }
    }
    fn err<T>(&self, msg: impl Into<String>) -> Result<T> {
        Err(Error::new(self.pos(), msg))
    }
    fn expect_op(&mut self, op: &str) -> Result<Pos> {
        if self.is_op(op) {
            Ok(self.next().pos)
        } else {
            self.err(format!("expected {}, found {}", op, describe(self.tok())))
        }
    }
    fn expect_semi(&mut self) -> Result<()> {
        if matches!(self.tok(), Tok::Semi) {
            self.next();
            return Ok(());
        }
        if self.is_op(")") || self.is_op("}") || matches!(self.tok(), Tok::Eof) {
            return Ok(());
        }
        self.err(format!("expected ;, found {}", describe(self.tok())))
    }
    fn ident(&mut self) -> Result<Ident> {
        match self.tok().clone() {
            Tok::Ident(name) => {
                let pos = self.next().pos;
                Ok(Ident { name, pos })
            }
            t => self.err(format!("expected identifier, found {}", describe(&t))),
        }
    }

    /// Comment lines directly above a line.
    fn doc(&self, line: u32, file: u32) -> Vec<String> {
        let mut out = vec![];
        let mut want = line.saturating_sub(1);
        for c in self.comments.iter().rev() {
            if c.pos.file != file || c.end_line > want {
                continue;
            }
            if c.end_line == want {
                out.push(c.text.clone());
                want = c.pos.line.saturating_sub(1);
            } else {
                break;
            }
        }
        out.reverse();
        out
    }

    fn file(&mut self, path: String, file: u32, tags: &[&str]) -> Result<File> {
        let pkg_pos = self.pos();
        let mut build_ok = true;
        for c in &self.comments {
            if c.pos.line >= pkg_pos.line {
                break;
            }
            if let Some(e) = c.text.strip_prefix("//go:build ") {
                build_ok = eval_build(e, tags);
            }
        }
        if !matches!(self.tok(), Tok::Package) {
            return self.err("expected package clause");
        }
        self.next();
        let package = self.ident()?;
        self.expect_semi()?;
        let mut imports = vec![];
        while matches!(self.tok(), Tok::Import) {
            self.next();
            if self.got_op("(") {
                while !self.is_op(")") {
                    imports.push(self.import_spec()?);
                    self.expect_semi()?;
                }
                self.next();
            } else {
                imports.push(self.import_spec()?);
            }
            self.expect_semi()?;
        }
        let mut decls = vec![];
        while !matches!(self.tok(), Tok::Eof) {
            decls.push(self.top_decl()?);
            self.expect_semi()?;
        }
        Ok(File { path, file, package, build_ok, imports, decls })
    }

    fn import_spec(&mut self) -> Result<Import> {
        let pos = self.pos();
        let name = match self.tok().clone() {
            Tok::Ident(n) => {
                self.next();
                Some(n)
            }
            Tok::Op(".") => {
                self.next();
                Some(".".into())
            }
            _ => None,
        };
        match self.tok().clone() {
            Tok::Str(s) => {
                self.next();
                Ok(Import { name, path: String::from_utf8_lossy(&s).to_string(), pos })
            }
            t => self.err(format!("expected import path, found {}", describe(&t))),
        }
    }

    fn top_decl(&mut self) -> Result<Decl> {
        match self.tok() {
            Tok::Func => self.func_decl(),
            Tok::Var | Tok::Const | Tok::Type => self.gen_decl(),
            t => self.err(format!("expected declaration, found {}", describe(t))),
        }
    }

    fn gen_decl(&mut self) -> Result<Decl> {
        let kw = self.next();
        let decl_doc = self.doc(kw.pos.line, kw.pos.file);
        let grouped = self.is_op("(");
        let mut values = vec![];
        let mut types = vec![];
        let mut iota = 0;
        let mut last: Option<(Option<Expr>, Vec<Expr>)> = None;
        let mut one = |p: &mut Parser, doc: Vec<String>| -> Result<()> {
            match kw.tok {
                Tok::Type => {
                    let name = p.ident()?;
                    let mut tparams = vec![];
                    if p.is_op("[") && p.looks_like_tparams() {
                        tparams = p.type_params()?;
                    }
                    let alias = p.got_op("=");
                    let typ = p.parse_type()?;
                    types.push(TypeSpec { name, tparams, alias, typ, doc });
                }
                _ => {
                    let pos = p.pos();
                    let mut names = vec![p.ident()?];
                    while p.got_op(",") {
                        names.push(p.ident()?);
                    }
                    let mut typ = None;
                    if !p.is_op("=") && !matches!(p.tok(), Tok::Semi) && !p.is_op(")") {
                        typ = Some(p.parse_type()?);
                    }
                    let mut vals = vec![];
                    if p.got_op("=") {
                        vals = p.expr_list()?;
                    }
                    if matches!(kw.tok, Tok::Const) {
                        if vals.is_empty() && typ.is_none() {
                            // repeat the previous expression list
                            if let Some((t, v)) = &last {
                                typ = t.clone();
                                vals = v.iter().map(clone_fresh).collect();
                            }
                        } else {
                            last = Some((typ.clone(), vals.clone()));
                        }
                    }
                    values.push(ValueSpec { names, typ, values: vals, iota, doc, pos });
                    iota += 1;
                }
            }
            Ok(())
        };
        if grouped {
            self.next();
            while !self.is_op(")") {
                let d = self.doc(self.pos().line, self.pos().file);
                one(self, d)?;
                self.expect_semi()?;
            }
            self.next();
        } else {
            one(self, decl_doc)?;
        }
        Ok(match kw.tok {
            Tok::Var => Decl::Var(values),
            Tok::Const => Decl::Const(values),
            _ => Decl::Type(types),
        })
    }

    fn looks_like_tparams(&self) -> bool {
        // type A[T any] vs type A [N]int
        matches!(self.peek_tok(1), Tok::Ident(_))
            && match self.peek_tok(2) {
                Tok::Ident(_) | Tok::Interface => true,
                Tok::Op(o) => matches!(*o, "," | "~" | "*" | "["),
                _ => false,
            }
    }

    fn type_params(&mut self) -> Result<Vec<Field>> {
        self.expect_op("[")?;
        let mut out = vec![];
        while !self.is_op("]") {
            let mut names = vec![self.ident()?];
            while self.got_op(",") {
                names.push(self.ident()?);
            }
            let typ = self.constraint()?;
            out.push(Field { names, typ, embedded: false });
            if !self.got_op(",") {
                break;
            }
        }
        self.expect_op("]")?;
        Ok(out)
    }

    fn constraint(&mut self) -> Result<Expr> {
        let mut x = self.constraint_term()?;
        while self.is_op("|") {
            let pos = self.next().pos;
            let y = self.constraint_term()?;
            x = mk(pos, ExprKind::Binary("|", Box::new(x), Box::new(y)));
        }
        Ok(x)
    }

    fn constraint_term(&mut self) -> Result<Expr> {
        if self.is_op("~") {
            let pos = self.next().pos;
            let t = self.parse_type()?;
            return Ok(mk(pos, ExprKind::Tilde(Box::new(t))));
        }
        self.parse_type()
    }

    fn func_decl(&mut self) -> Result<Decl> {
        let kw = self.next();
        let doc = self.doc(kw.pos.line, kw.pos.file);
        let mut recv = None;
        if self.is_op("(") {
            let mut fs = self.params()?.0;
            if fs.len() != 1 {
                return self.err("method needs exactly one receiver");
            }
            recv = fs.pop();
        }
        let name = self.ident()?;
        let mut tparams = vec![];
        if self.is_op("[") {
            tparams = self.type_params()?;
        }
        let sig = self.signature()?;
        let body = if self.is_op("{") { Some(self.block()?) } else { None };
        Ok(Decl::Func(FuncDecl { name, recv, tparams, sig, body, doc, pos: kw.pos }))
    }

    fn signature(&mut self) -> Result<FuncType> {
        let (params, variadic) = self.params()?;
        let mut results = vec![];
        if self.is_op("(") {
            results = self.params()?.0;
        } else if self.starts_type() {
            let t = self.parse_type()?;
            results.push(Field { names: vec![], typ: t, embedded: false });
        }
        Ok(FuncType { params, results, variadic })
    }

    fn starts_type(&self) -> bool {
        match self.tok() {
            Tok::Ident(_) | Tok::Func | Tok::Struct | Tok::Map | Tok::Chan | Tok::Interface => true,
            Tok::Op(o) => matches!(*o, "*" | "[" | "("),
            _ => false,
        }
    }

    /// Parameter list "(a, b int, c string)" or "(int, string)".
    fn params(&mut self) -> Result<(Vec<Field>, bool)> {
        self.expect_op("(")?;
        struct Item {
            name: Option<Ident>,
            typ: Option<Expr>,
        }
        let mut items: Vec<Item> = vec![];
        let mut variadic = false;
        while !self.is_op(")") {
            if self.got_op("...") {
                variadic = true;
                let t = self.parse_type()?;
                items.push(Item { name: None, typ: Some(t) });
            } else if let Tok::Ident(_) = self.tok() {
                // ident: either a name followed by a type, or a type
                let save = self.i;
                let id = self.ident()?;
                if self.is_op(",") || self.is_op(")") {
                    items.push(Item { name: Some(id), typ: None });
                } else if self.is_op(".") {
                    self.i = save;
                    let t = self.parse_type()?;
                    items.push(Item { name: None, typ: Some(t) });
                } else {
                    if self.got_op("...") {
                        variadic = true;
                    }
                    let t = self.parse_type()?;
                    items.push(Item { name: Some(id), typ: Some(t) });
                }
            } else {
                let t = self.parse_type()?;
                items.push(Item { name: None, typ: Some(t) });
            }
            if !self.got_op(",") {
                break;
            }
        }
        self.expect_op(")")?;
        let named = items.iter().any(|it| it.name.is_some() && it.typ.is_some());
        let mut fields = vec![];
        if named {
            let mut pending: Vec<Ident> = vec![];
            for it in items {
                match (it.name, it.typ) {
                    (Some(n), None) => pending.push(n),
                    (Some(n), Some(t)) => {
                        pending.push(n);
                        fields.push(Field { names: std::mem::take(&mut pending), typ: t, embedded: false });
                    }
                    (None, Some(_)) => return self.err("mixed named and unnamed parameters"),
                    (None, None) => {}
                }
            }
            if !pending.is_empty() {
                return self.err("missing parameter type");
            }
        } else {
            for it in items {
                let t = match (it.name, it.typ) {
                    (Some(n), None) => mk(n.pos, ExprKind::Ident(n.name)),
                    (_, Some(t)) => t,
                    _ => continue,
                };
                fields.push(Field { names: vec![], typ: t, embedded: false });
            }
        }
        Ok((fields, variadic))
    }

    // ---- types ----

    pub fn parse_type(&mut self) -> Result<Expr> {
        let pos = self.pos();
        match self.tok().clone() {
            Tok::Ident(_) => {
                let id = self.ident()?;
                let mut x = mk(id.pos, ExprKind::Ident(id.name));
                if self.is_op(".") {
                    self.next();
                    let sel = self.ident()?;
                    x = mk(pos, ExprKind::Selector(Box::new(x), sel));
                }
                if self.is_op("[") && !matches!(self.peek_tok(1), Tok::Op("]")) {
                    // generic instantiation T[int]
                    self.next();
                    let mut args = vec![self.parse_type()?];
                    while self.got_op(",") {
                        args.push(self.parse_type()?);
                    }
                    self.expect_op("]")?;
                    x = mk(pos, ExprKind::Index(Box::new(x), args));
                }
                Ok(x)
            }
            Tok::Op("*") => {
                self.next();
                let t = self.parse_type()?;
                Ok(mk(pos, ExprKind::Star(Box::new(t))))
            }
            Tok::Op("(") => {
                self.next();
                let t = self.parse_type()?;
                self.expect_op(")")?;
                Ok(t)
            }
            Tok::Op("[") => {
                self.next();
                if self.got_op("]") {
                    let elem = self.parse_type()?;
                    return Ok(mk(pos, ExprKind::ArrayType { len: None, elem: Box::new(elem) }));
                }
                let len = if self.is_op("...") {
                    let p = self.next().pos;
                    mk(p, ExprKind::Ellipsis)
                } else {
                    let lev = self.expr_lev;
                    self.expr_lev += 1;
                    let e = self.expr()?;
                    self.expr_lev = lev;
                    e
                };
                self.expect_op("]")?;
                let elem = self.parse_type()?;
                Ok(mk(pos, ExprKind::ArrayType { len: Some(Box::new(len)), elem: Box::new(elem) }))
            }
            Tok::Struct => {
                self.next();
                self.expect_op("{")?;
                let mut fields = vec![];
                while !self.is_op("}") {
                    if self.is_op("*") {
                        let t = self.parse_type()?;
                        fields.push(Field { names: vec![], typ: t, embedded: true });
                    } else {
                        let first = self.ident()?;
                        if matches!(self.tok(), Tok::Semi) || self.is_op("}") || self.is_op(".") {
                            let mut t = mk(first.pos, ExprKind::Ident(first.name));
                            if self.got_op(".") {
                                let s = self.ident()?;
                                t = mk(pos, ExprKind::Selector(Box::new(t), s));
                            }
                            fields.push(Field { names: vec![], typ: t, embedded: true });
                        } else {
                            let mut names = vec![first];
                            while self.got_op(",") {
                                names.push(self.ident()?);
                            }
                            let t = self.parse_type()?;
                            fields.push(Field { names, typ: t, embedded: false });
                        }
                    }
                    if let Tok::Str(_) = self.tok() {
                        self.next(); // tag
                    }
                    self.expect_semi()?;
                }
                self.next();
                Ok(mk(pos, ExprKind::StructType(fields)))
            }
            Tok::Func => {
                self.next();
                let sig = self.signature()?;
                Ok(mk(pos, ExprKind::FuncType(Box::new(sig))))
            }
            Tok::Interface => {
                self.next();
                self.expect_op("{")?;
                let mut terms = vec![];
                while !self.is_op("}") {
                    if matches!(self.tok(), Tok::Ident(_)) && self.peek_tok(1) == &Tok::Op("(") {
                        return self.err("interfaces with methods are not supported");
                    }
                    terms.push(self.constraint()?);
                    self.expect_semi()?;
                }
                self.next();
                Ok(mk(pos, ExprKind::InterfaceType(terms)))
            }
            Tok::Map => {
                self.next();
                self.expect_op("[")?;
                self.parse_type()?;
                self.expect_op("]")?;
                self.parse_type()?;
                Ok(mk(pos, ExprKind::MapType))
            }
            Tok::Chan => {
                self.next();
                self.parse_type()?;
                Ok(mk(pos, ExprKind::ChanType))
            }
            t => self.err(format!("expected type, found {}", describe(&t))),
        }
    }

    // ---- statements ----

    fn block(&mut self) -> Result<Block> {
        let pos = self.expect_op("{")?;
        let lev = self.expr_lev;
        self.expr_lev = 0;
        let stmts = self.stmt_list()?;
        self.expr_lev = lev;
        self.expect_op("}")?;
        Ok(Block { stmts, pos })
    }

    fn stmt_list(&mut self) -> Result<Vec<Stmt>> {
        let mut out = vec![];
        while !self.is_op("}") && !matches!(self.tok(), Tok::Case | Tok::Default | Tok::Eof) {
            let s = self.stmt()?;
            if !matches!(s, Stmt::Empty) {
                out.push(s);
            }
            if !self.is_op("}") && !matches!(self.tok(), Tok::Case | Tok::Default) {
                self.expect_semi()?;
            }
        }
        Ok(out)
    }

    fn stmt(&mut self) -> Result<Stmt> {
        let pos = self.pos();
        match self.tok().clone() {
            Tok::Var | Tok::Const | Tok::Type => Ok(Stmt::Decl(self.gen_decl()?)),
            Tok::Op("{") => Ok(Stmt::Block(self.block()?)),
            Tok::If => self.if_stmt(),
            Tok::For => self.for_stmt(),
            Tok::Switch => self.switch_stmt(),
            Tok::Return => {
                self.next();
                let mut results = vec![];
                if !matches!(self.tok(), Tok::Semi) && !self.is_op("}") {
                    results = self.expr_list()?;
                }
                Ok(Stmt::Return { results, pos })
            }
            Tok::Break | Tok::Continue | Tok::Goto | Tok::Fallthrough => {
                let kind = match self.next().tok {
                    Tok::Break => "break",
                    Tok::Continue => "continue",
                    Tok::Goto => "goto",
                    _ => "fallthrough",
                };
                let label = if let Tok::Ident(_) = self.tok() { Some(self.ident()?) } else { None };
                Ok(Stmt::Branch { kind, label, pos })
            }
            Tok::Go => {
                self.next();
                match self.simple_stmt(false)?.0 {
                    Stmt::Expr(call) if matches!(strip(&call).kind, ExprKind::Call { .. }) => Ok(Stmt::Go { call, pos }),
                    _ => Err(Error::new(pos, "go needs a function call")),
                }
            }
            Tok::Defer | Tok::Select => {
                let what = match self.tok() {
                    Tok::Defer => "defer is",
                    _ => "select is",
                };
                // skip the statement
                self.next();
                let mut depth = 0;
                loop {
                    match self.tok() {
                        Tok::Op("{") | Tok::Op("(") => depth += 1,
                        Tok::Op("}") | Tok::Op(")") if depth > 0 => depth -= 1,
                        Tok::Semi if depth == 0 => break,
                        Tok::Op("}") if depth == 0 => break,
                        Tok::Eof => break,
                        _ => {}
                    }
                    self.next();
                }
                Ok(Stmt::Unsupported { what, pos })
            }
            Tok::Semi => Ok(Stmt::Empty),
            _ => self.simple_stmt(false).map(|(s, _)| s),
        }
    }

    /// Simple statement; with `range_ok`, "k, v := range x" is accepted and
    /// returned as Stmt::Range with an empty body.
    fn simple_stmt(&mut self, range_ok: bool) -> Result<(Stmt, bool)> {
        let pos = self.pos();
        if range_ok && matches!(self.tok(), Tok::Range) {
            self.next();
            let x = self.expr()?;
            return Ok((Stmt::Range { key: None, value: None, define: false, x, body: Block { stmts: vec![], pos }, pos }, true));
        }
        let lhs = self.expr_list()?;
        match self.tok().clone() {
            Tok::Op(op @ (":=" | "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>=" | "&^=")) => {
                self.next();
                if range_ok && matches!(self.tok(), Tok::Range) && (op == "=" || op == ":=") {
                    self.next();
                    let x = self.expr()?;
                    let mut it = lhs.into_iter();
                    let key = it.next();
                    let value = it.next();
                    return Ok((Stmt::Range { key, value, define: op == ":=", x, body: Block { stmts: vec![], pos }, pos }, true));
                }
                let rhs = self.expr_list()?;
                Ok((Stmt::Assign { lhs, op, rhs, pos }, false))
            }
            Tok::Op(op @ ("++" | "--")) => {
                self.next();
                let x = lhs.into_iter().next().unwrap();
                Ok((Stmt::IncDec { x, inc: op == "++", pos }, false))
            }
            Tok::Op(":") if lhs.len() == 1 && matches!(lhs[0].kind, ExprKind::Ident(_)) && !range_ok => {
                self.next();
                let name = match &lhs[0].kind {
                    ExprKind::Ident(n) => n.clone(),
                    _ => unreachable!(),
                };
                let label = Ident { name, pos: lhs[0].pos };
                if self.is_op("}") {
                    return Ok((Stmt::Labeled { label, stmt: Box::new(Stmt::Empty) }, false));
                }
                let stmt = self.stmt()?;
                Ok((Stmt::Labeled { label, stmt: Box::new(stmt) }, false))
            }
            Tok::Op("<-") => self.err("channels are not supported"),
            _ => {
                if lhs.len() != 1 {
                    return self.err("expected assignment");
                }
                Ok((Stmt::Expr(lhs.into_iter().next().unwrap()), false))
            }
        }
    }

    fn if_stmt(&mut self) -> Result<Stmt> {
        let pos = self.next().pos;
        let lev = self.expr_lev;
        self.expr_lev = -1;
        let mut init = None;
        let cond;
        let (s, _) = self.simple_stmt(false)?;
        if matches!(self.tok(), Tok::Semi) {
            self.next();
            init = Some(Box::new(s));
            let (c, _) = self.simple_stmt(false)?;
            cond = c;
        } else {
            cond = s;
        }
        self.expr_lev = lev;
        let cond = match cond {
            Stmt::Expr(e) => e,
            _ => return self.err("expected condition in if"),
        };
        let then = self.block()?;
        let mut els = None;
        if matches!(self.tok(), Tok::Else) {
            self.next();
            els = Some(Box::new(match self.tok() {
                Tok::If => self.if_stmt()?,
                _ => Stmt::Block(self.block()?),
            }));
        }
        Ok(Stmt::If { init, cond, then, els, pos })
    }

    fn for_stmt(&mut self) -> Result<Stmt> {
        let pos = self.next().pos;
        let lev = self.expr_lev;
        self.expr_lev = -1;
        let mut init = None;
        let mut cond = None;
        let mut post = None;
        if !self.is_op("{") {
            let first = if matches!(self.tok(), Tok::Semi) { None } else { Some(self.simple_stmt(true)?) };
            if let Some((Stmt::Range { key, value, define, x, .. }, true)) = first {
                self.expr_lev = lev;
                let body = self.block()?;
                return Ok(Stmt::Range { key, value, define, x, body, pos });
            }
            if matches!(self.tok(), Tok::Semi) {
                self.next();
                init = first.map(|f| Box::new(f.0));
                if !matches!(self.tok(), Tok::Semi) {
                    match self.simple_stmt(false)?.0 {
                        Stmt::Expr(e) => cond = Some(e),
                        _ => return self.err("expected for condition"),
                    }
                }
                self.expect_semi_strict()?;
                if !self.is_op("{") {
                    post = Some(Box::new(self.simple_stmt(false)?.0));
                }
            } else {
                match first.map(|f| f.0) {
                    Some(Stmt::Expr(e)) => cond = Some(e),
                    _ => return self.err("expected for condition"),
                }
            }
        }
        self.expr_lev = lev;
        let body = self.block()?;
        Ok(Stmt::For { init, cond, post, body, pos })
    }

    fn expect_semi_strict(&mut self) -> Result<()> {
        if matches!(self.tok(), Tok::Semi) {
            self.next();
            Ok(())
        } else {
            self.err("expected ;")
        }
    }

    fn switch_stmt(&mut self) -> Result<Stmt> {
        let pos = self.next().pos;
        let lev = self.expr_lev;
        self.expr_lev = -1;
        let mut init = None;
        let mut tag = None;
        if !self.is_op("{") {
            let s1 = if matches!(self.tok(), Tok::Semi) { None } else { Some(self.simple_stmt(false)?.0) };
            if matches!(self.tok(), Tok::Semi) {
                self.next();
                init = s1.map(Box::new);
                if !self.is_op("{") {
                    tag = Some(self.simple_stmt(false)?.0);
                }
            } else {
                tag = s1;
            }
        }
        self.expr_lev = lev;
        let tag = match tag {
            None => None,
            Some(Stmt::Expr(e)) => {
                if let ExprKind::TypeAssert(_, None) = e.kind {
                    return self.err("type switches are not supported");
                }
                Some(e)
            }
            Some(Stmt::Assign { rhs, .. }) if rhs.iter().any(|r| matches!(r.kind, ExprKind::TypeAssert(_, None))) => {
                return self.err("type switches are not supported")
            }
            _ => return self.err("expected switch expression"),
        };
        self.expect_op("{")?;
        let mut clauses = vec![];
        while !self.is_op("}") {
            let cpos = self.pos();
            let (exprs, default) = match self.tok() {
                Tok::Case => {
                    self.next();
                    (self.expr_list()?, false)
                }
                Tok::Default => {
                    self.next();
                    (vec![], true)
                }
                t => return self.err(format!("expected case, found {}", describe(t))),
            };
            self.expect_op(":")?;
            let body = self.stmt_list()?;
            clauses.push(CaseClause { exprs, default, body, pos: cpos });
        }
        self.next();
        Ok(Stmt::Switch { init, tag, clauses, pos })
    }

    // ---- expressions ----

    fn expr_list(&mut self) -> Result<Vec<Expr>> {
        let mut v = vec![self.expr()?];
        while self.got_op(",") {
            v.push(self.expr()?);
        }
        Ok(v)
    }

    pub fn expr(&mut self) -> Result<Expr> {
        self.binary(1)
    }

    fn binary(&mut self, prec: u8) -> Result<Expr> {
        let mut x = self.unary()?;
        loop {
            let (op, p) = match self.tok() {
                Tok::Op(o) => match prec_of(o) {
                    Some(p) if p >= prec => (*o, p),
                    _ => return Ok(x),
                },
                _ => return Ok(x),
            };
            let pos = self.next().pos;
            let y = self.binary(p + 1)?;
            x = mk(pos, ExprKind::Binary(op, Box::new(x), Box::new(y)));
        }
    }

    fn unary(&mut self) -> Result<Expr> {
        let pos = self.pos();
        match self.tok().clone() {
            Tok::Op(op @ ("+" | "-" | "!" | "^" | "&")) => {
                self.next();
                let x = self.unary()?;
                Ok(mk(pos, ExprKind::Unary(op, Box::new(x))))
            }
            Tok::Op("<-") => self.err("channels are not supported"),
            Tok::Op("*") => {
                self.next();
                let x = self.unary()?;
                Ok(mk(pos, ExprKind::Star(Box::new(x))))
            }
            _ => self.primary(),
        }
    }

    fn operand(&mut self) -> Result<Expr> {
        let pos = self.pos();
        match self.tok().clone() {
            Tok::Ident(name) => {
                self.next();
                Ok(mk(pos, ExprKind::Ident(name)))
            }
            Tok::Int(v) => {
                self.next();
                Ok(mk(pos, ExprKind::Int(v)))
            }
            Tok::Float(s) => {
                self.next();
                Ok(mk(pos, ExprKind::Float(s)))
            }
            Tok::Char(v) => {
                self.next();
                Ok(mk(pos, ExprKind::Char(v)))
            }
            Tok::Str(s) => {
                self.next();
                Ok(mk(pos, ExprKind::Str(s)))
            }
            Tok::Op("(") => {
                self.next();
                let lev = self.expr_lev;
                self.expr_lev += 1;
                let x = self.expr_or_type()?;
                self.expr_lev = lev;
                self.expect_op(")")?;
                Ok(mk(pos, ExprKind::Paren(Box::new(x))))
            }
            Tok::Func => {
                self.next();
                let sig = self.signature()?;
                if self.is_op("{") {
                    let lev = self.expr_lev;
                    self.expr_lev += 1;
                    self.block()?;
                    self.expr_lev = lev;
                    return Ok(mk(pos, ExprKind::FuncLit));
                }
                Ok(mk(pos, ExprKind::FuncType(Box::new(sig))))
            }
            Tok::Op("[") | Tok::Struct | Tok::Map | Tok::Chan | Tok::Interface => self.parse_type(),
            t => self.err(format!("expected expression, found {}", describe(&t))),
        }
    }

    fn expr_or_type(&mut self) -> Result<Expr> {
        self.expr()
    }

    fn primary(&mut self) -> Result<Expr> {
        let mut x = self.operand()?;
        loop {
            let pos = self.pos();
            match self.tok() {
                Tok::Op(".") => {
                    self.next();
                    if self.got_op("(") {
                        if matches!(self.tok(), Tok::Type) {
                            self.next();
                            self.expect_op(")")?;
                            x = mk(pos, ExprKind::TypeAssert(Box::new(x), None));
                        } else {
                            let t = self.parse_type()?;
                            self.expect_op(")")?;
                            x = mk(pos, ExprKind::TypeAssert(Box::new(x), Some(Box::new(t))));
                        }
                    } else {
                        let sel = self.ident()?;
                        x = mk(pos, ExprKind::Selector(Box::new(x), sel));
                    }
                }
                Tok::Op("[") => {
                    self.next();
                    let lev = self.expr_lev;
                    self.expr_lev += 1;
                    let mut lo = None;
                    if !self.is_op(":") {
                        lo = Some(self.expr_or_type()?);
                    }
                    if self.got_op(":") {
                        let mut hi = None;
                        let mut max = None;
                        if !self.is_op("]") && !self.is_op(":") {
                            hi = Some(Box::new(self.expr()?));
                        }
                        if self.got_op(":") {
                            max = Some(Box::new(self.expr()?));
                        }
                        self.expr_lev = lev;
                        self.expect_op("]")?;
                        x = mk(pos, ExprKind::Slice { x: Box::new(x), lo: lo.map(Box::new), hi, max });
                    } else {
                        let mut idx = vec![lo.unwrap()];
                        while self.got_op(",") {
                            if self.is_op("]") {
                                break;
                            }
                            idx.push(self.expr_or_type()?);
                        }
                        self.expr_lev = lev;
                        self.expect_op("]")?;
                        x = mk(pos, ExprKind::Index(Box::new(x), idx));
                    }
                }
                Tok::Op("(") => {
                    self.next();
                    let lev = self.expr_lev;
                    self.expr_lev += 1;
                    let mut args = vec![];
                    let mut ellipsis = false;
                    while !self.is_op(")") {
                        args.push(self.expr_or_type()?);
                        if self.got_op("...") {
                            ellipsis = true;
                        }
                        if !self.got_op(",") {
                            break;
                        }
                    }
                    self.expr_lev = lev;
                    self.expect_op(")")?;
                    x = mk(pos, ExprKind::Call { fun: Box::new(x), args, ellipsis });
                }
                Tok::Op("{") => {
                    if !is_literal_type(&x) || (self.expr_lev < 0 && is_type_name(&x)) {
                        return Ok(x);
                    }
                    x = self.composite(Some(x))?;
                }
                _ => return Ok(x),
            }
        }
    }

    fn composite(&mut self, typ: Option<Expr>) -> Result<Expr> {
        let pos = self.expect_op("{")?;
        let lev = self.expr_lev;
        self.expr_lev = 0;
        let mut elts = vec![];
        while !self.is_op("}") {
            let v1 = self.element()?;
            if self.got_op(":") {
                let v2 = self.element()?;
                elts.push(Element { key: Some(v1), value: v2 });
            } else {
                elts.push(Element { key: None, value: v1 });
            }
            if !self.got_op(",") {
                break;
            }
        }
        self.expr_lev = lev;
        if matches!(self.tok(), Tok::Semi) {
            self.next(); // trailing newline before }
        }
        self.expect_op("}")?;
        let pos = typ.as_ref().map(|t| t.pos).unwrap_or(pos);
        Ok(mk(pos, ExprKind::Composite { typ: typ.map(Box::new), elts }))
    }

    fn element(&mut self) -> Result<Expr> {
        if self.is_op("{") {
            return self.composite(None);
        }
        self.expr()
    }
}

fn is_type_name(x: &Expr) -> bool {
    match &x.kind {
        ExprKind::Ident(_) => true,
        ExprKind::Selector(b, _) => matches!(b.kind, ExprKind::Ident(_)),
        // a[i] { in a control clause is an index, not a generic type's literal
        ExprKind::Index(b, _) => is_type_name(b),
        _ => false,
    }
}

fn is_literal_type(x: &Expr) -> bool {
    match &x.kind {
        ExprKind::Ident(_) | ExprKind::ArrayType { .. } | ExprKind::StructType(_) | ExprKind::MapType => true,
        ExprKind::Selector(b, _) => matches!(b.kind, ExprKind::Ident(_)),
        ExprKind::Index(b, _) => is_type_name(b),
        _ => false,
    }
}

fn prec_of(op: &str) -> Option<u8> {
    Some(match op {
        "||" => 1,
        "&&" => 2,
        "==" | "!=" | "<" | "<=" | ">" | ">=" => 3,
        "+" | "-" | "|" | "^" => 4,
        "*" | "/" | "%" | "<<" | ">>" | "&" | "&^" => 5,
        _ => return None,
    })
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(s) => format!("identifier {}", s),
        Tok::Int(v) => format!("number {}", v),
        Tok::Str(_) => "string".into(),
        Tok::Semi => "newline".into(),
        Tok::Eof => "end of file".into(),
        Tok::Op(o) => o.to_string(),
        other => format!("{:?}", other).to_lowercase(),
    }
}

/// Deep copy of an expression with fresh ids (for repeated const specs).
pub fn clone_fresh(e: &Expr) -> Expr {
    let mut c = e.clone();
    renumber(&mut c);
    c
}

fn renumber(e: &mut Expr) {
    e.id = next_id();
    match &mut e.kind {
        ExprKind::Composite { typ, elts } => {
            if let Some(t) = typ {
                renumber(t);
            }
            for el in elts {
                if let Some(k) = &mut el.key {
                    renumber(k);
                }
                renumber(&mut el.value);
            }
        }
        ExprKind::Paren(x) | ExprKind::Star(x) | ExprKind::Unary(_, x) | ExprKind::Tilde(x) => renumber(x),
        ExprKind::Selector(x, _) => renumber(x),
        ExprKind::Index(x, ix) => {
            renumber(x);
            for i in ix {
                renumber(i);
            }
        }
        ExprKind::Slice { x, lo, hi, max } => {
            renumber(x);
            for y in [lo, hi, max].into_iter().flatten() {
                renumber(y);
            }
        }
        ExprKind::Call { fun, args, .. } => {
            renumber(fun);
            for a in args {
                renumber(a);
            }
        }
        ExprKind::Binary(_, x, y) => {
            renumber(x);
            renumber(y);
        }
        ExprKind::ArrayType { len, elem } => {
            if let Some(l) = len {
                renumber(l);
            }
            renumber(elem);
        }
        _ => {}
    }
}

fn strip(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::Paren(x) => strip(x),
        _ => e,
    }
}
