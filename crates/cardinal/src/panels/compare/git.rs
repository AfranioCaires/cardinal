use std::path::Path;

use crate::update::github::quiet;

/// How many recent commits of the file are offered.
const COMMITS: usize = 12;

/// Unit separator, which commit subjects never contain.
const SEP: char = '\u{1f}';

/// Recent commits touching `path`, newest first, as `(abbreviated hash, subject)`; empty outside a repository.
pub(super) fn commits(path: &Path) -> Vec<(String, String)> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Vec::new();
    };
    let out = quiet("git")
        .arg("-C")
        .arg(dir)
        .args(["log", &format!("-n{COMMITS}"), "--format=%h%x1f%s", "--"])
        .arg(name)
        .output();
    let Some(out) = out.ok().filter(|o| o.status.success()) else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let (hash, subject) = l.split_once(SEP)?;
            Some((hash.to_string(), subject.to_string()))
        })
        .collect()
}

/// The contents of `path` as of commit `hash`.
pub(super) fn show(path: &Path, hash: &str) -> Result<Vec<u8>, String> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(String::new());
    };
    let spec = format!("{hash}:./{}", name.to_string_lossy());
    let out = quiet("git")
        .arg("-C")
        .arg(dir)
        .args(["show", &spec])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(out.stdout)
}
