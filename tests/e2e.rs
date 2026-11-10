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

fn run_prg(name: &str) {
    let d = tmpdir(name);
    let out = d.join(format!("{}.prg", name));
    let Some(prg) = build(&format!("tests/programs/{}", name), &out) else {
        eprintln!("{}: skipped (rat missing)", name);
        return;
    };
    let c = border(&["--prg", prg.to_str().unwrap()], 450, &d.join("snap.png"));
    expect_green(name, c, &out.with_extension("rat"));
}

#[test]
fn core() {
    run_prg("core");
}

#[test]
fn libs() {
    run_prg("libs");
}

#[test]
fn dos() {
    let d = tmpdir("dos");
    let out = d.join("dostest.d64");
    let Some(img) = build("tests/programs/dos", &out) else { return };
    let c = border(&["--disk", img.to_str().unwrap(), "--autostart"], 2500, &d.join("snap.png"));
    expect_green("dos", c, &out.with_extension("rat"));
}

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
        ("func g() { go g() }", "goroutines"),
        ("func g() { var b byte; var w uint16; _ = b + w }", "mismatched types"),
    ];
    let d = tmpdir("errors");
    std::fs::write(d.join("go.mod"), "module bad\n\ngo 1.22\n").unwrap();
    for (i, (src, want)) in cases.iter().enumerate() {
        let p = d.join(format!("c{}", i));
        std::fs::create_dir_all(&p).unwrap();
        let main = if src.contains("func g()") && src.contains("f(3)") {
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
