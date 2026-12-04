use std::path::Path;

fn sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() && name != "target" && name != "node_modules" {
            sources(&path, out);
        }
        if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

fn keys_in(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (mac, plural) in [("tr!(\"", false), ("tr_n!(\"", true)] {
        let parts: Vec<&str> = text.split(mac).collect();
        for (before, part) in parts.iter().zip(parts.iter().skip(1)) {
            let in_other_name = before
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
            if in_other_name {
                continue;
            }
            let Some((key, _)) = part.split_once('"') else {
                continue;
            };
            if plural {
                out.push(format!("{key}.one"));
                out.push(format!("{key}.other"));
                continue;
            }
            out.push(key.to_string());
        }
    }
    out
}

#[test]
fn every_used_key_exists() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    sources(&crates, &mut files);
    let mut missing = Vec::new();
    let mut used = 0;
    for file in files {
        if file.ends_with("cardinal-i18n/src/lib.rs")
            || file.ends_with("cardinal-i18n/tests/keys.rs")
        {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        for key in keys_in(&text) {
            used += 1;
            if !cardinal_i18n::has(&key) {
                missing.push(format!("{}: {key}", file.display()));
            }
        }
    }
    assert!(used > 0, "no tr! calls found under {}", crates.display());
    assert!(
        missing.is_empty(),
        "keys missing from locales/en:\n{}",
        missing.join("\n")
    );
}
