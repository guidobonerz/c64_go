// Embeds the C64 library (c64/...) into the compiler.
use std::fs;
use std::path::Path;

fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let mut entries: Vec<_> = fs::read_dir(dir).unwrap().flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        if p.is_dir() {
            walk(&p, root, out);
        } else if matches!(p.extension().and_then(|x| x.to_str()), Some("go") | Some("rat")) {
            let sep = std::path::MAIN_SEPARATOR;
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace(sep, "/");
            let abs = p.canonicalize().unwrap().to_string_lossy().replace(sep, "/");
            let abs = abs.trim_start_matches("//?/").to_string();
            out.push(format!("    ({:?}, include_bytes!({:?})),\n", rel, abs));
        }
    }
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut items = vec![];
    walk(&root.join("c64"), root, &mut items);
    let code = format!("pub static LIB: &[(&str, &[u8])] = &[\n{}];\n", items.concat());
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("lib_files.rs");
    fs::write(out, code).unwrap();
    println!("cargo:rerun-if-changed=c64");
}
