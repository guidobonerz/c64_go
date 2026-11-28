//! End-to-end tests: compile the programs in tests/programs, assemble them
//! with rat and run them in mimic's headless C64. Each program turns the
//! border green when its checks pass and red when one fails.
//!
//! Tools: C64GO_RAT, C64GO_MIMIC_HEADLESS and C64GO_ROM_DIR, or the release
//! builds of ../rat and ../mimic next to this repository and ~/.mimic/roms.
//! Tests are skipped when a tool is missing.

use std::path::{Path, PathBuf};
use std::process::Command;

fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{}.exe", name)
    } else {
        name.to_string()
    }
}

fn tool(env: &str, repo: &str, name: &str) -> Option<String> {
    if let Ok(v) = std::env::var(env) {
        return Some(v);
    }
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(repo).join("target").join("release").join(exe(name));
    p.exists().then(|| p.to_string_lossy().to_string())
}

fn rom_dir() -> Option<String> {
    if let Ok(v) = std::env::var("C64GO_ROM_DIR") {
        return Some(v);
    }
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).ok()?;
    let d = Path::new(&home).join(".mimic").join("roms");
    d.exists().then(|| d.to_string_lossy().to_string())
}

fn tmpdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("c64_go_test_{}_{}", name, std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Builds a program; returns the output path, or None if rat is missing.
fn build(dir: &str, out: &Path) -> Option<PathBuf> {
    let rat = tool("C64GO_RAT", "rat", "rat")?;
    let asm = out.with_extension("rat");
    let st = Command::new(env!("CARGO_BIN_EXE_c64_go"))
        .args(["build", "-rat", &rat, "-asm"])
        .arg(&asm)
        .arg("-o")
        .arg(out)
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(dir))
        .output()
        .unwrap();
    assert!(st.status.success(), "build of {} failed:\n{}{}", dir, String::from_utf8_lossy(&st.stdout), String::from_utf8_lossy(&st.stderr));
    Some(out.to_path_buf())
}

/// Runs mimic and returns the RGB of the top left border pixel.
fn border(args: &[&str], frames: u32, snap: &Path) -> Option<(u8, u8, u8)> {
    let mimic = tool("C64GO_MIMIC_HEADLESS", "mimic", "mimic-headless")?;
    let roms = rom_dir()?;
    let out = Command::new(mimic)
        .args(["--machine", "c64", "--rom-dir", &roms, "--frames", &frames.to_string(), "--snapshot"])
        .arg(snap)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "mimic: {}", String::from_utf8_lossy(&out.stderr));
    let dec = png::Decoder::new(std::fs::File::open(snap).unwrap());
    let mut r = dec.read_info().unwrap();
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).unwrap();
    let ch = info.color_type.samples();
    let px = &buf[(4 * info.width as usize + 4) * ch..];
    Some((px[0], px[1], px[2]))
}

fn expect_green(name: &str, c: Option<(u8, u8, u8)>, asm: &Path) {
    let Some((r, g, b)) = c else {
        eprintln!("{}: skipped (mimic or ROMs missing)", name);
        return;
    };
    assert!(g as u32 > r as u32 + 40 && g as u32 > b as u32 + 40, "{}: border is not green (rgb {},{},{}): a check failed; assembly in {}", name, r, g, b, asm.display());
}

/// Options for mimic that a test needs (an emulated device): one per line
/// in `mimic.args` next to the program; `{dir}` is the program's directory.
fn mimic_args(dir: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(dir.join("mimic.args")) else { return vec![] };
    let here = dir.to_string_lossy().to_string();
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| l.replace("{dir}", &here)).collect()
}

fn run_prg(path: &str) {
    let name = path.replace('/', "_");
    let d = tmpdir(&name);
    // dos works on a disk in drive 8: the program is on a D64 and starts from it
    let disk = path == "dos";
    let out = d.join(format!("{}.{}", name, if disk { "d64" } else { "prg" }));
    let rel = format!("tests/programs/{}", path);
    let Some(prg) = build(&rel, &out) else {
        eprintln!("{}: skipped (rat missing)", name);
        return;
    };
    let file = prg.to_string_lossy().to_string();
    let mut args: Vec<String> = if disk { vec!["--disk".into(), file, "--autostart".into()] } else { vec!["--prg".into(), file] };
    args.extend(mimic_args(&Path::new(env!("CARGO_MANIFEST_DIR")).join(&rel)));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let c = border(&args, if disk { 2500 } else { 800 }, &d.join("snap.png"));
    expect_green(&name, c, &out.with_extension("rat"));
}

macro_rules! programs {
    ($($name:ident: $path:expr),* $(,)?) => {
        $(#[test]
        fn $name() {
            run_prg($path);
        })*

        /// Every program in tests/programs (a directory with a main.go) has a test.
        #[test]
        fn all_programs_are_tested() {
            let known = [$($path),*];
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs");
            let mut dirs = vec![root.clone()];
            while let Some(d) = dirs.pop() {
                for e in std::fs::read_dir(&d).unwrap().flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        dirs.push(p);
                    } else if p.file_name().is_some_and(|n| n == "main.go") {
                        let rel = d.strip_prefix(&root).unwrap().to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/");
                        assert!(known.contains(&rel.as_str()), "tests/programs/{} is not in tests/e2e.rs", rel);
                    }
                }
            }
        }
    };
}

// core: the language; gor: goroutines; libs, libs2: the library; the others
// one package each (sd2iec, uci and wic64 against mimic's devices).
programs!(
    core: "core",
    dos: "dos",
    g3d: "g3d",
    g3d_fast: "g3d/fast",
    g3d_mc: "g3d/mc",
    gfx: "gfx",
    gfx_chars: "gfx/chars",
    gfx_unclipped: "gfx/unclipped",
    gor: "gor",
    libs: "libs",
    libs2: "libs2",
    sd2iec: "sd2iec",
    uaudio: "uaudio",
    uci: "uci",
    ui: "ui",
    wic64: "wic64",
);

#[test]
fn examples() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let d = tmpdir("examples");
    for e in std::fs::read_dir(root).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if build(&format!("examples/{}", name), &d.join(format!("{}.prg", name))).is_none() {
            return;
        }
    }
}

/// Programs that must be rejected, with the expected message.
#[test]
fn errors() {
    let cases = [
        ("var x byte = 300", "overflows"),
        ("var a []byte; func g() { a = append(a, 1) }", "append needs a heap"),
        ("func f(n byte) byte { if n == 0 { return 0 }; return f(n - 1) }; func g() { f(3) }", "recursion is not supported"),
        ("var m map[int]int", "maps are not supported"),
        ("func g() { x := 1.5; _ = x }", "floating point"),
        ("func g() { defer g() }", "defer is not supported"),
        ("func g() { go println(1) }", "go needs a call of a function or method"),
        ("func g() { var b byte; var w uint16; _ = b + w }", "mismatched types"),
    ];
    let d = tmpdir("errors");
    std::fs::write(d.join("go.mod"), "module bad\n\ngo 1.22\n").unwrap();
    for (i, (src, want)) in cases.iter().enumerate() {
        let p = d.join(format!("c{}", i));
        std::fs::create_dir_all(&p).unwrap();
        let main = if src.contains("func g()") && (src.contains("f(3)") || src.contains("go println")) {
            format!("package main\n\n{}\n\nfunc main() {{ g() }}\n", src)
        } else {
            format!("package main\n\n{}\n\nfunc main() {{}}\n", src)
        };
        std::fs::write(p.join("main.go"), main).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_c64_go")).arg("asm").arg(&p).output().unwrap();
        let msg = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{:?} compiled", src);
        assert!(msg.contains(want), "{:?}: expected {:?} in {}", src, want, msg);
    }
}
