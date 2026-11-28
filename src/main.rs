//! c64_go compiles Go programs for the Commodore 64.
//!
//!   c64_go build [-o out.prg|out.d64] [-asm out.rat] [-charset upper|mixed] [dir]
//!   c64_go run   [flags] [dir]     build and start in mimic
//!   c64_go asm   [flags] [dir]     print the generated assembly

mod ast;
mod check;
mod codegen;
mod diag;
mod lexer;
mod loader;
mod opnd;
mod opt;
mod parser;
mod petscii;
mod sid;
mod types;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub struct Options {
    pub dir: PathBuf,
    pub output: PathBuf,
    pub asm_out: Option<PathBuf>,
    pub rat: Option<String>,
    pub mimic: Option<String>,
    pub charset: petscii::Charset,
}

/// Compiles the main package in opts.dir to rat assembly.
pub fn compile(opts: &Options) -> Result<(String, Vec<String>), String> {
    let mut prog = check::Program::new(diag::Files::default());
    let (mod_dir, mod_path) = loader::find_module(&opts.dir).map_err(|e| e.msg)?;
    let abs = std::fs::canonicalize(&opts.dir).map_err(|e| format!("{}: {}", opts.dir.display(), e))?;
    let abs = PathBuf::from(abs.to_string_lossy().trim_start_matches(r"\\?\").to_string());
    let rel = abs.strip_prefix(&mod_dir).map_err(|e| e.to_string())?.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
    let import = if rel.is_empty() { mod_path.clone() } else { format!("{}/{}", mod_path, rel) };
    let mut roots = vec![(mod_path.clone(), loader::Source::Disk(mod_dir.clone()))];
    if mod_path != loader::LIB_MODULE {
        let lib = match std::env::var("C64GO_ROOT") {
            Ok(r) if !r.is_empty() => loader::Source::Disk(PathBuf::from(r)),
            _ => loader::Source::Embedded,
        };
        roots.push((loader::LIB_MODULE.to_string(), lib));
    }
    let (main_pkg, order) = {
        let mut l = loader::Loader::new(&mut prog, roots);
        match l.load(&import, diag::Pos::NONE) {
            Ok(p) => (p, l.order.clone()),
            Err(e) => {
                drop(l);
                return Err(prog.files.describe(&e));
            }
        }
    };
    if prog.pkgs[main_pkg].name != "main" {
        return Err(format!("{} is package {}, not main", import, prog.pkgs[main_pkg].name));
    }
    {
        let mut c = check::Checker::new(&mut prog);
        if let Err(e) = c.check_all(&order) {
            return Err(prog.files.describe(&e));
        }
    }
    let mut g = codegen::Gen::new(&prog, opts.charset);
    match g.program(main_pkg, &order) {
        Ok(asm) => Ok((asm, g.warnings.clone())),
        Err(e) => Err(prog.files.describe(&e)),
    }
}

fn find_tool(explicit: &Option<String>, env: &str, name: &str) -> String {
    if let Some(e) = explicit {
        return e.clone();
    }
    if let Ok(v) = std::env::var(env) {
        if !v.is_empty() {
            return v;
        }
    }
    name.to_string()
}

/// Compiles and assembles with rat.
pub fn build(opts: &Options) -> Result<Vec<String>, String> {
    let (asm, warnings) = compile(opts)?;
    let tmp;
    let asm_path = match &opts.asm_out {
        Some(p) => p.clone(),
        None => {
            tmp = std::env::temp_dir().join(format!("c64_go-{}.rat", std::process::id()));
            tmp.clone()
        }
    };
    std::fs::write(&asm_path, &asm).map_err(|e| format!("{}: {}", asm_path.display(), e))?;
    let ext = opts.output.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let format = if ext == "d64" { "d64" } else { "prg" };
    let rat = find_tool(&opts.rat, "C64GO_RAT", "rat");
    let out = Command::new(&rat)
        .arg("build")
        .arg(&asm_path)
        .arg("-o")
        .arg(&opts.output)
        .arg("-f")
        .arg(format)
        .output()
        .map_err(|e| format!("cannot run rat ({}): {}; put it on PATH or set C64GO_RAT", rat, e))?;
    if opts.asm_out.is_none() {
        let _ = std::fs::remove_file(&asm_path);
    }
    if !out.status.success() {
        return Err(format!("rat failed:\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)));
    }
    Ok(warnings)
}

fn usage() -> ExitCode {
    eprintln!(
        "usage:
  c64_go build [flags] [dir]   compile the main package in dir (default .)
  c64_go run   [flags] [dir]   build, then start it in mimic
  c64_go asm   [flags] [dir]   print the generated rat assembly

flags:
  -o file              output .prg (default) or .d64
  -asm file            also write the generated assembly
  -charset upper|mixed conversion of string literals to PETSCII (default upper)
  -rat path            rat executable (default: $C64GO_RAT or rat on PATH)
  -mimic path          mimic executable for run (default: $C64GO_MIMIC or mimic)

environment:
  C64GO_ROOT           use the c64 library from this checkout instead of the embedded one"
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().cloned() else { return usage() };
    if !matches!(cmd.as_str(), "build" | "run" | "asm") {
        return usage();
    }
    let mut opts = Options {
        dir: PathBuf::from("."),
        output: PathBuf::new(),
        asm_out: None,
        rat: None,
        mimic: None,
        charset: petscii::Charset::Upper,
    };
    let mut i = 1;
    let mut dir_set = false;
    while i < args.len() {
        let a = args[i].trim_start_matches('-');
        let takes = matches!(a, "o" | "asm" | "charset" | "rat" | "mimic");
        if args[i].starts_with('-') && takes {
            let Some(v) = args.get(i + 1).cloned() else { return usage() };
            match a {
                "o" => opts.output = PathBuf::from(v),
                "asm" => opts.asm_out = Some(PathBuf::from(v)),
                "rat" => opts.rat = Some(v),
                "mimic" => opts.mimic = Some(v),
                _ => {
                    opts.charset = match v.as_str() {
                        "upper" => petscii::Charset::Upper,
                        "mixed" => petscii::Charset::Mixed,
                        _ => {
                            eprintln!("c64_go: unknown charset {:?}", v);
                            return ExitCode::from(2);
                        }
                    }
                }
            }
            i += 2;
            continue;
        }
        if args[i].starts_with('-') || dir_set {
            return usage();
        }
        opts.dir = PathBuf::from(&args[i]);
        dir_set = true;
        i += 1;
    }
    if opts.output.as_os_str().is_empty() {
        let abs = std::fs::canonicalize(&opts.dir).unwrap_or(opts.dir.clone());
        let name = abs.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or("out".into());
        opts.output = PathBuf::from(format!("{}.prg", name));
    }
    let print_warnings = |w: &[String]| {
        for w in w {
            eprintln!("warning: {}", w);
        }
    };
    match cmd.as_str() {
        "asm" => match compile(&opts) {
            Ok((asm, w)) => {
                print_warnings(&w);
                print!("{}", asm);
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("c64_go: {}", e);
                ExitCode::FAILURE
            }
        },
        _ => match build(&opts) {
            Ok(w) => {
                print_warnings(&w);
                println!("wrote {}", opts.output.display());
                if cmd == "run" {
                    let mimic = find_tool(&opts.mimic, "C64GO_MIMIC", "mimic");
                    let mut c = Command::new(mimic);
                    c.arg("--machine").arg("c64");
                    if opts.output.extension().is_some_and(|e| e.eq_ignore_ascii_case("d64")) {
                        c.arg("--disk").arg(&opts.output).arg("--autostart");
                    } else {
                        c.arg("--prg").arg(&opts.output);
                    }
                    if let Err(e) = c.spawn() {
                        eprintln!("c64_go: cannot start mimic: {}", e);
                        return ExitCode::FAILURE;
                    }
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("c64_go: {}", e);
                ExitCode::FAILURE
            }
        },
    }
}

#[allow(dead_code)]
fn _unused(_: &Path) {}
