//! Positions and errors.

use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pos {
    pub file: u32,
    pub line: u32,
    pub col: u32,
}

impl Pos {
    pub const NONE: Pos = Pos { file: u32::MAX, line: 0, col: 0 };
}

#[derive(Clone, Debug)]
pub struct Error {
    pub pos: Pos,
    pub msg: String,
}

impl Error {
    pub fn new(pos: Pos, msg: impl Into<String>) -> Error {
        Error { pos, msg: msg.into() }
    }
}

/// Names of the source files, indexed by Pos::file.
#[derive(Default)]
pub struct Files {
    pub names: Vec<String>,
}

impl Files {
    pub fn add(&mut self, name: String) -> u32 {
        self.names.push(name);
        (self.names.len() - 1) as u32
    }

    pub fn describe(&self, e: &Error) -> String {
        if e.pos.file == u32::MAX || e.pos.file as usize >= self.names.len() {
            return e.msg.clone();
        }
        format!("{}:{}:{}: {}", self.names[e.pos.file as usize], e.pos.line, e.pos.col, e.msg)
    }

    pub fn pos(&self, p: Pos) -> String {
        if p.file as usize >= self.names.len() {
            return "?".into();
        }
        let name = &self.names[p.file as usize];
        let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
        format!("{}:{}", base, p.line)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.msg)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
