//! With the `builtin-rules` feature, every rule file under rules/ is compiled in (see src/builtin.rs).

use std::path::{Path, PathBuf};

fn walk(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() { walk(&p, base, out); }
        else if p.extension().map_or(false, |e| e == "toml") {
            let name = p.strip_prefix(base).unwrap().with_extension("").to_string_lossy().replace('\\', "/");
            out.push((name, p));
        }
    }
}

fn main() {
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("builtin_rules.rs");
    let mut code = String::from("&[\n");
    if std::env::var_os("CARGO_FEATURE_BUILTIN_RULES").is_some() {
        let rules = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../rules").canonicalize().expect("rules folder");
        println!("cargo:rerun-if-changed={}", rules.display());
        let mut files = vec![];
        walk(&rules, &rules, &mut files);
        for (name, path) in files {
            println!("cargo:rerun-if-changed={}", path.display());
            code.push_str(&format!("    ({name:?}, include_str!({:?})),\n", path.display().to_string()));
        }
    }
    code.push(']');
    std::fs::write(out, code).unwrap();
    println!("cargo:rerun-if-changed=build.rs");
}
