//! Build script that compiles the translation catalogs into the binary.
//!
//! Each `locales/<code>/<area>.toml` file is flattened to dotted keys prefixed by the
//! file stem (`core.toml` with `[element_kind] entity = ".."` becomes
//! `core.element_kind.entity`) and emitted into `$OUT_DIR/catalog.rs` as two statics,
//! `CODES` and `TABLES`, which `src/lib.rs` includes. Every value must be a string;
//! anything else aborts the build. Languages missing keys that `en` has produce a
//! cargo warning, not an error, because lookups fall back to English at runtime.

// A build script that fails stops the build with its message, which is what a panic here does.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

fn flatten(prefix: &str, value: &toml::Value, out: &mut BTreeMap<String, String>, file: &Path) {
    match value {
        toml::Value::Table(table) => {
            for (k, v) in table {
                flatten(&format!("{prefix}.{k}"), v, out, file);
            }
        }
        toml::Value::String(text) => {
            out.insert(prefix.to_string(), text.clone());
        }
        other => panic!("{}: {prefix} is {other:?}, expected text", file.display()),
    }
}

fn main() {
    let dir = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("locales");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut langs: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for lang in std::fs::read_dir(&dir).expect("locales/") {
        let lang = lang.unwrap().path();
        if !lang.is_dir() {
            continue;
        }
        println!("cargo:rerun-if-changed={}", lang.display());
        let code = lang.file_name().unwrap().to_string_lossy().to_string();
        let table = langs.entry(code).or_default();
        let mut files: Vec<_> = std::fs::read_dir(&lang)
            .unwrap()
            .map(|f| f.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "toml"))
            .collect();
        files.sort();
        for file in files {
            println!("cargo:rerun-if-changed={}", file.display());
            let area = file.file_stem().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&file).unwrap();
            let value: toml::Value =
                toml::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            flatten(&area, &value, table, &file);
        }
    }
    if let Some(en) = langs.get("en") {
        for (code, table) in &langs {
            let missing = en.keys().filter(|k| !table.contains_key(*k)).count();
            if missing > 0 {
                println!("cargo:warning=i18n: {code} lacks {missing} key(s) present in en");
            }
        }
    }
    let mut src = String::new();
    // Index 0 must be English: `get` falls back to it.
    let mut order: Vec<&String> = langs.keys().collect();
    order.sort_by_key(|c| (c.as_str() != "en", c.as_str()));
    writeln!(src, "pub static CODES: &[&str] = &[").unwrap();
    for code in &order {
        writeln!(src, "    {code:?},").unwrap();
    }
    writeln!(src, "];").unwrap();
    writeln!(src, "pub static TABLES: &[&[(&str, &str)]] = &[").unwrap();
    for code in &order {
        writeln!(src, "    &[").unwrap();
        for (k, v) in &langs[*code] {
            writeln!(src, "        ({k:?}, {v:?}),").unwrap();
        }
        writeln!(src, "    ],").unwrap();
    }
    writeln!(src, "];").unwrap();
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("catalog.rs");
    std::fs::write(out, src).unwrap();
}
