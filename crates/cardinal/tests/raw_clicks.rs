//! Fails when a bare `div()` handles a click. A `div` does not take focus, answer Enter or Space, or tell a screen
//! reader it is a control; use the kit's `Button` (`ui::plain_button`, `ui::face_button`) instead.

use std::fs;
use std::path::{Path, PathBuf};

/// Source files that may keep a click on a bare `div()`: the tabs of the title bar, which are dragged, and the
/// project ones tear off into other windows.
const ALLOWED: [(&str, &str); 2] = [
    ("shell/titlebar.rs", "\"tab-{}\""),
    ("shell/titlebar.rs", "\"tab-home-{home}\""),
];

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The line that starts the builder chain `.on_click(` at line `at` belongs to.
fn chain_root(lines: &[&str], at: usize) -> Option<usize> {
    let line = lines.get(at)?;
    if !line.trim_start().starts_with('.') {
        return Some(at);
    }
    let click = indent(line);
    (0..at).rev().take(120).find(|&i| {
        let line = lines[i].trim();
        !line.is_empty() && indent(lines[i]) <= click && !line.starts_with(['.', ')', '}', ']'])
    })
}

#[test]
fn no_bare_div_handles_a_click() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    let mut offenders = Vec::new();
    for path in files {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let name = path
            .strip_prefix(&src)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let lines: Vec<&str> = text
            .lines()
            .take_while(|line| !line.starts_with("#[cfg(test)]"))
            .collect();
        for (at, line) in lines.iter().enumerate() {
            if !line.contains(".on_click(") {
                continue;
            }
            let Some(root) = chain_root(&lines, at) else {
                continue;
            };
            let head = lines[root].trim();
            if !(head == "div()" || head.ends_with("= div()")) {
                continue;
            }
            let next = lines.get(root + 1).copied().unwrap_or("");
            if ALLOWED
                .iter()
                .any(|(file, marker)| *file == name && next.contains(marker))
            {
                continue;
            }
            offenders.push(format!("{name}:{}", at + 1));
        }
    }
    assert!(
        offenders.is_empty(),
        "bare div() with on_click, use a kit Button: {offenders:?}"
    );
}
