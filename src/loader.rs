//! Finds and parses packages: the user's module on disk and the c64
//! library (embedded in the compiler, or from C64GO_ROOT).

use crate::check::{Package, Program};
use crate::diag::{Error, Pos, Result};
use crate::parser::parse_file;
use crate::types::PkgId;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub const LIB_MODULE: &str = "github.com/guidobonerz/c64_go";
const TAGS: &[&str] = &["c64", "c64_go"];

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/lib_files.rs"));
}

#[derive(Clone, Debug)]
pub enum Source {
    None,
    Disk(PathBuf),
    Embedded,
}

impl Source {
    /// Reads a file relative to the root.
    pub fn read(&self, rel: &str) -> Option<Vec<u8>> {
        match self {
            Source::None => None,
            Source::Disk(root) => std::fs::read(root.join(rel)).ok(),
            Source::Embedded => embedded::LIB.iter().find(|(p, _)| *p == rel).map(|(_, b)| b.to_vec()),
        }
    }

    fn list(&self, dir: &str) -> Vec<String> {
        match self {
            Source::None => vec![],
            Source::Disk(root) => {
                let mut v: Vec<String> = std::fs::read_dir(root.join(dir))
                    .map(|rd| {
                        rd.flatten()
                            .filter(|e| e.path().is_file())
                            .map(|e| e.file_name().to_string_lossy().to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                v.sort();
                v
            }
            Source::Embedded => {
                let prefix = format!("{}/", dir);
                let mut v: Vec<String> = embedded::LIB
                    .iter()
                    .filter_map(|(p, _)| p.strip_prefix(&prefix))
                    .filter(|r| !r.contains('/'))
                    .map(|r| r.to_string())
                    .collect();
                v.sort();
                v
            }
        }
    }

    pub fn display(&self, rel: &str) -> String {
        match self {
            Source::Disk(root) => root.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR)).to_string_lossy().to_string(),
            _ => format!("c64_go/{}", rel),
        }
    }
}

/// Finds the go.mod above dir: (module dir, module path).
pub fn find_module(dir: &Path) -> Result<(PathBuf, String)> {
    let mut d = std::fs::canonicalize(dir).map_err(|e| Error::new(Pos::NONE, format!("{}: {}", dir.display(), e)))?;
    loop {
        if let Ok(text) = std::fs::read_to_string(d.join("go.mod")) {
            for line in text.lines() {
                if let Some(rest) = line.trim().strip_prefix("module ") {
                    let root = PathBuf::from(d.to_string_lossy().trim_start_matches(r"\\?\").to_string());
                    return Ok((root, rest.trim().trim_matches('"').to_string()));
                }
            }
            return Err(Error::new(Pos::NONE, format!("{}/go.mod has no module line", d.display())));
        }
        if !d.pop() {
            return Err(Error::new(Pos::NONE, format!("no go.mod found above {}", dir.display())));
        }
    }
}

pub struct Loader<'a> {
    prog: &'a mut Program,
    roots: Vec<(String, Source)>,
    by_path: HashMap<String, PkgId>,
    loading: Vec<String>,
    pub order: Vec<PkgId>,
}

impl<'a> Loader<'a> {
    pub fn new(prog: &'a mut Program, roots: Vec<(String, Source)>) -> Loader<'a> {
        Loader { prog, roots, by_path: HashMap::new(), loading: vec![], order: vec![] }
    }

    fn resolve(&self, path: &str) -> Option<(Source, String)> {
        let mut best: Option<&(String, Source)> = None;
        for r in &self.roots {
            if path == r.0 || path.starts_with(&format!("{}/", r.0)) {
                if best.is_none_or(|b| r.0.len() > b.0.len()) {
                    best = Some(r);
                }
            }
        }
        let (prefix, src) = best?;
        let rel = path[prefix.len()..].trim_start_matches('/').to_string();
        Some((src.clone(), rel))
    }

    pub fn load(&mut self, path: &str, pos: Pos) -> Result<PkgId> {
        match path {
            "unsafe" => return Ok(self.prog.unsafe_pkg),
            "embed" => return Ok(self.prog.embed_pkg),
            _ => {}
        }
        if let Some(&p) = self.by_path.get(path) {
            return Ok(p);
        }
        if self.loading.iter().any(|l| l == path) {
            return Err(Error::new(pos, format!("import cycle through {}", path)));
        }
        let Some((src, rel)) = self.resolve(path) else {
            return Err(Error::new(
                pos,
                format!("package {:?} is not available (only the c64/... library, your own module and unsafe can be imported)", path),
            ));
        };
        self.loading.push(path.to_string());
        let mut files = vec![];
        let mut asm = vec![];
        let names = src.list(if rel.is_empty() { "." } else { &rel });
        for name in names {
            if name.starts_with('.') || name.starts_with('_') {
                continue;
            }
            let relf = if rel.is_empty() { name.clone() } else { format!("{}/{}", rel, name) };
            if name.ends_with(".go") && !name.ends_with("_test.go") {
                let text = src.read(&relf).unwrap_or_default();
                let display = src.display(&relf);
                let id = self.prog.files.add(display.clone());
                let f = parse_file(id, &display, &text, TAGS)?;
                if f.build_ok {
                    files.push(Rc::new(f));
                }
            } else if name.ends_with(".rat") {
                let text = String::from_utf8_lossy(&src.read(&relf).unwrap_or_default()).to_string();
                asm.push((src.display(&relf), text));
            }
        }
        if files.is_empty() {
            return Err(Error::new(pos, format!("package {}: no Go files for the c64 build", path)));
        }
        let name = files[0].package.name.clone();
        for f in &files {
            if f.package.name != name {
                return Err(Error::new(f.package.pos, format!("found packages {} and {} in one directory", name, f.package.name)));
            }
        }
        // imports first
        let mut file_imports = vec![];
        let mut imports = vec![];
        for f in &files {
            let mut m = HashMap::new();
            for imp in &f.imports {
                let pid = self.load(&imp.path, imp.pos)?;
                if !imports.contains(&pid) {
                    imports.push(pid);
                }
                let local = match imp.name.as_deref() {
                    Some("_") => continue,
                    Some(".") => return Err(Error::new(imp.pos, "dot imports are not supported")),
                    Some(n) => n.to_string(),
                    None => self.prog.pkgs[pid].name.clone(),
                };
                m.insert(local, pid);
            }
            file_imports.push(m);
        }
        let mut pkg = Package::new(path.to_string(), name, src.clone(), rel.clone());
        pkg.files = files;
        pkg.asm = asm;
        pkg.imports = imports;
        pkg.file_imports = file_imports;
        let id = self.prog.add_pkg(pkg);
        self.by_path.insert(path.to_string(), id);
        self.loading.pop();
        self.order.push(id);
        Ok(id)
    }
}
