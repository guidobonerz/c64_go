//! Go lexer with automatic semicolon insertion.

use crate::diag::{Error, Pos};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Int(i128),
    Float(String),
    Char(i128),
    Str(Vec<u8>),
    // keywords
    Break,
    Case,
    Chan,
    Const,
    Continue,
    Default,
    Defer,
    Else,
    Fallthrough,
    For,
    Func,
    Go,
    Goto,
    If,
    Import,
    Interface,
    Map,
    Package,
    Range,
    Return,
    Select,
    Struct,
    Switch,
    Type,
    Var,
    // operators
    Op(&'static str),
    Semi, // ';' or automatic
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub pos: Pos,
}

/// A comment with the line it ends on (for doc comments and directives).
#[derive(Clone, Debug)]
pub struct Comment {
    pub text: String,
    pub pos: Pos,
    pub end_line: u32,
}

const OPS: &[&str] = &[
    "<<=", ">>=", "&^=", "...", "&&", "||", "<-", "++", "--", "==", "!=", "<=", ">=", ":=", "+=",
    "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<", ">>", "&^", "+", "-", "*", "/", "%", "&", "|",
    "^", "<", ">", "=", "!", "(", ")", "[", "]", "{", "}", ",", ";", ".", ":", "~",
];

pub struct Lexed {
    pub tokens: Vec<Token>,
    pub comments: Vec<Comment>,
}

pub fn lex(file: u32, src: &[u8]) -> Result<Lexed, Error> {
    let mut l = Lexer { file, src, i: 0, line: 1, col: 1, toks: vec![], comments: vec![] };
    l.run()?;
    Ok(Lexed { tokens: l.toks, comments: l.comments })
}

struct Lexer<'a> {
    file: u32,
    src: &'a [u8],
    i: usize,
    line: u32,
    col: u32,
    toks: Vec<Token>,
    comments: Vec<Comment>,
}

fn keyword(s: &str) -> Option<Tok> {
    Some(match s {
        "break" => Tok::Break,
        "case" => Tok::Case,
        "chan" => Tok::Chan,
        "const" => Tok::Const,
        "continue" => Tok::Continue,
        "default" => Tok::Default,
        "defer" => Tok::Defer,
        "else" => Tok::Else,
        "fallthrough" => Tok::Fallthrough,
        "for" => Tok::For,
        "func" => Tok::Func,
        "go" => Tok::Go,
        "goto" => Tok::Goto,
        "if" => Tok::If,
        "import" => Tok::Import,
        "interface" => Tok::Interface,
        "map" => Tok::Map,
        "package" => Tok::Package,
        "range" => Tok::Range,
        "return" => Tok::Return,
        "select" => Tok::Select,
        "struct" => Tok::Struct,
        "switch" => Tok::Switch,
        "type" => Tok::Type,
        "var" => Tok::Var,
        _ => return None,
    })
}

impl<'a> Lexer<'a> {
    fn pos(&self) -> Pos {
        Pos { file: self.file, line: self.line, col: self.col }
    }

    fn peek(&self, k: usize) -> u8 {
        *self.src.get(self.i + k).unwrap_or(&0)
    }

    fn bump(&mut self) -> u8 {
        let c = self.peek(0);
        self.i += 1;
        if c == b'\n' {
            self.line += 1;
            self.col = 1;
        } else if c & 0xc0 != 0x80 {
            self.col += 1;
        }
        c
    }

    fn err(&self, pos: Pos, msg: impl Into<String>) -> Error {
        Error::new(pos, msg)
    }

    /// Whether a newline after the last token inserts a semicolon.
    fn needs_semi(&self) -> bool {
        match self.toks.last().map(|t| &t.tok) {
            Some(Tok::Ident(_)) | Some(Tok::Int(_)) | Some(Tok::Float(_)) | Some(Tok::Char(_))
            | Some(Tok::Str(_)) | Some(Tok::Break) | Some(Tok::Continue)
            | Some(Tok::Fallthrough) | Some(Tok::Return) => true,
            Some(Tok::Op(o)) => matches!(*o, "++" | "--" | ")" | "]" | "}"),
            _ => false,
        }
    }

    fn push(&mut self, tok: Tok, pos: Pos) {
        self.toks.push(Token { tok, pos });
    }

    fn run(&mut self) -> Result<(), Error> {
        loop {
            let c = self.peek(0);
            if c == 0 && self.i >= self.src.len() {
                if self.needs_semi() {
                    let p = self.pos();
                    self.push(Tok::Semi, p);
                }
                let p = self.pos();
                self.push(Tok::Eof, p);
                return Ok(());
            }
            match c {
                b'\n' => {
                    let p = self.pos();
                    if self.needs_semi() {
                        self.push(Tok::Semi, p);
                    }
                    self.bump();
                }
                b' ' | b'\t' | b'\r' => {
                    self.bump();
                }
                b'/' if self.peek(1) == b'/' => {
                    let p = self.pos();
                    let start = self.i;
                    while self.i < self.src.len() && self.peek(0) != b'\n' {
                        self.bump();
                    }
                    let text = String::from_utf8_lossy(&self.src[start..self.i]).trim_end().to_string();
                    self.comments.push(Comment { text, pos: p, end_line: p.line });
                }
                b'/' if self.peek(1) == b'*' => {
                    let p = self.pos();
                    let start = self.i;
                    self.bump();
                    self.bump();
                    let mut had_nl = false;
                    loop {
                        if self.i >= self.src.len() {
                            return Err(self.err(p, "comment not terminated"));
                        }
                        if self.peek(0) == b'*' && self.peek(1) == b'/' {
                            self.bump();
                            self.bump();
                            break;
                        }
                        if self.bump() == b'\n' {
                            had_nl = true;
                        }
                    }
                    let text = String::from_utf8_lossy(&self.src[start..self.i]).to_string();
                    self.comments.push(Comment { text, pos: p, end_line: self.line });
                    if had_nl && self.needs_semi() {
                        self.push(Tok::Semi, p);
                    }
                }
                b'a'..=b'z' | b'A'..=b'Z' | b'_' | 0x80..=0xff => {
                    let p = self.pos();
                    let start = self.i;
                    while matches!(self.peek(0), b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'0'..=b'9' | 0x80..=0xff) {
                        self.bump();
                    }
                    let s = String::from_utf8_lossy(&self.src[start..self.i]).to_string();
                    let t = keyword(&s).unwrap_or(Tok::Ident(s));
                    self.push(t, p);
                }
                b'0'..=b'9' => self.number()?,
                b'.' if self.peek(1).is_ascii_digit() => self.number()?,
                b'"' => self.string()?,
                b'`' => {
                    let p = self.pos();
                    self.bump();
                    let start = self.i;
                    while self.peek(0) != b'`' {
                        if self.i >= self.src.len() {
                            return Err(self.err(p, "raw string not terminated"));
                        }
                        self.bump();
                    }
                    let v: Vec<u8> = self.src[start..self.i].iter().copied().filter(|&c| c != b'\r').collect();
                    self.bump();
                    self.push(Tok::Str(v), p);
                }
                b'\'' => {
                    let p = self.pos();
                    self.bump();
                    let v = if self.peek(0) == b'\\' {
                        let mut buf = vec![];
                        self.escape(&mut buf, b'\'', p)?
                    } else {
                        self.utf8_char(p)?
                    };
                    if self.peek(0) != b'\'' {
                        return Err(self.err(p, "rune literal not terminated"));
                    }
                    self.bump();
                    self.push(Tok::Char(v), p);
                }
                _ => {
                    let p = self.pos();
                    let rest = &self.src[self.i..];
                    let op = OPS.iter().find(|o| rest.starts_with(o.as_bytes()));
                    match op {
                        Some(o) => {
                            for _ in 0..o.len() {
                                self.bump();
                            }
                            if *o == ";" {
                                self.push(Tok::Semi, p);
                            } else {
                                self.push(Tok::Op(o), p);
                            }
                        }
                        None => return Err(self.err(p, format!("unexpected character {:?}", c as char))),
                    }
                }
            }
        }
    }

    fn utf8_char(&mut self, p: Pos) -> Result<i128, Error> {
        let rest = &self.src[self.i..];
        let n = match rest.first() {
            Some(c) if *c < 0x80 => 1,
            Some(c) if *c >= 0xf0 => 4,
            Some(c) if *c >= 0xe0 => 3,
            Some(_) => 2,
            None => return Err(self.err(p, "rune literal not terminated")),
        };
        let s = std::str::from_utf8(&rest[..n.min(rest.len())]).map_err(|_| self.err(p, "invalid UTF-8"))?;
        let ch = s.chars().next().unwrap();
        for _ in 0..n {
            self.bump();
        }
        Ok(ch as i128)
    }

    /// Reads an escape after the backslash. Returns the value; for \x and
    /// octal escapes in strings, the raw byte; for \u the code point.
    fn escape(&mut self, buf: &mut Vec<u8>, quote: u8, p: Pos) -> Result<i128, Error> {
        self.bump(); // backslash
        let c = self.bump();
        let hex = |l: &mut Self, n: usize| -> Result<i128, Error> {
            let mut v: i128 = 0;
            for _ in 0..n {
                let d = l.bump();
                let x = (d as char).to_digit(16).ok_or_else(|| l.err(p, "invalid escape"))?;
                v = v * 16 + x as i128;
            }
            Ok(v)
        };
        let v = match c {
            b'a' => 7,
            b'b' => 8,
            b'f' => 12,
            b'n' => 10,
            b'r' => 13,
            b't' => 9,
            b'v' => 11,
            b'\\' => b'\\' as i128,
            b'\'' if quote == b'\'' => b'\'' as i128,
            b'"' if quote == b'"' => b'"' as i128,
            b'x' => {
                let v = hex(self, 2)?;
                buf.push(v as u8);
                return Ok(v);
            }
            b'u' => {
                let v = hex(self, 4)?;
                push_utf8(buf, v);
                return Ok(v);
            }
            b'U' => {
                let v = hex(self, 8)?;
                push_utf8(buf, v);
                return Ok(v);
            }
            b'0'..=b'7' => {
                let mut v = (c - b'0') as i128;
                for _ in 0..2 {
                    let d = self.bump();
                    if !(b'0'..=b'7').contains(&d) {
                        return Err(self.err(p, "invalid octal escape"));
                    }
                    v = v * 8 + (d - b'0') as i128;
                }
                buf.push(v as u8);
                return Ok(v);
            }
            _ => return Err(self.err(p, "unknown escape sequence")),
        };
        buf.push(v as u8);
        Ok(v)
    }

    fn string(&mut self) -> Result<(), Error> {
        let p = self.pos();
        self.bump();
        let mut buf = vec![];
        loop {
            match self.peek(0) {
                b'"' => {
                    self.bump();
                    break;
                }
                b'\\' => {
                    self.escape(&mut buf, b'"', p)?;
                }
                b'\n' | 0 if self.peek(0) == b'\n' || self.i >= self.src.len() => {
                    return Err(self.err(p, "string literal not terminated"))
                }
                _ => {
                    let c = self.bump();
                    buf.push(c);
                }
            }
        }
        self.push(Tok::Str(buf), p);
        Ok(())
    }

    fn number(&mut self) -> Result<(), Error> {
        let p = self.pos();
        let start = self.i;
        let mut is_float = false;
        if self.peek(0) == b'0' && matches!(self.peek(1), b'x' | b'X' | b'b' | b'B' | b'o' | b'O') {
            self.bump();
            self.bump();
            while self.peek(0).is_ascii_hexdigit() || self.peek(0) == b'_' {
                self.bump();
            }
        } else {
            while self.peek(0).is_ascii_digit() || self.peek(0) == b'_' {
                self.bump();
            }
            if self.peek(0) == b'.' {
                is_float = true;
                self.bump();
                while self.peek(0).is_ascii_digit() || self.peek(0) == b'_' {
                    self.bump();
                }
            }
            if matches!(self.peek(0), b'e' | b'E') {
                is_float = true;
                self.bump();
                if matches!(self.peek(0), b'+' | b'-') {
                    self.bump();
                }
                while self.peek(0).is_ascii_digit() {
                    self.bump();
                }
            }
        }
        let text: String = String::from_utf8_lossy(&self.src[start..self.i]).replace('_', "");
        if is_float {
            self.push(Tok::Float(text), p);
            return Ok(());
        }
        let (digits, radix) = if let Some(r) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
            (r.to_string(), 16)
        } else if let Some(r) = text.strip_prefix("0b").or_else(|| text.strip_prefix("0B")) {
            (r.to_string(), 2)
        } else if let Some(r) = text.strip_prefix("0o").or_else(|| text.strip_prefix("0O")) {
            (r.to_string(), 8)
        } else if text.len() > 1 && text.starts_with('0') {
            (text[1..].to_string(), 8)
        } else {
            (text.clone(), 10)
        };
        let v = i128::from_str_radix(&digits, radix).map_err(|_| self.err(p, format!("invalid number {}", text)))?;
        self.push(Tok::Int(v), p);
        Ok(())
    }
}

fn push_utf8(buf: &mut Vec<u8>, v: i128) {
    if let Some(c) = char::from_u32(v as u32) {
        let mut b = [0u8; 4];
        buf.extend_from_slice(c.encode_utf8(&mut b).as_bytes());
    }
}
