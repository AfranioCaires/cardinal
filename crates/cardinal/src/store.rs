//! Per-user key-value storage for settings and autosaves.
//!
//! Keys are relative paths such as `settings.json` or `autosave/3.cardinal`. On
//! native targets they are files under the data directory: next to the executable
//! when a `portable` marker exists, otherwise the OS config directory. On the web they are
//! `localStorage` entries under a `cardinal/` prefix. Data left by the former
//! `brModelo4` name is migrated on first use in both cases. All operations are
//! best effort: failures read as missing data and writes are dropped.

#[cfg(not(target_family = "wasm"))]
mod imp {
    use std::fs;
    use std::path::PathBuf;

    fn portable_dir() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        let dir = exe.parent()?;
        dir.join("portable").exists().then(|| dir.join("data"))
    }

    /// Returns the data directory, creating it and migrating the old `brModelo4` folder if needed.
    pub fn data_dir() -> PathBuf {
        if let Some(d) = portable_dir() {
            let _ = fs::create_dir_all(&d);
            return d;
        }
        let base = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
        let d = base.join("Cardinal");
        if !d.exists() {
            copy_dir(&base.join("brModelo4"), &d);
        }
        let _ = fs::create_dir_all(&d);
        d
    }

    fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
        let Ok(rd) = fs::read_dir(from) else { return };
        let _ = fs::create_dir_all(to);
        for e in rd.flatten() {
            let (src, dst) = (e.path(), to.join(e.file_name()));
            if src.is_dir() {
                copy_dir(&src, &dst);
            } else {
                let _ = fs::copy(&src, &dst);
            }
        }
    }

    fn path(name: &str) -> PathBuf {
        let p = data_dir().join(name);
        if let Some(dir) = p.parent() {
            let _ = fs::create_dir_all(dir);
        }
        p
    }

    /// Returns the stored text, or `None` if the key is missing or unreadable.
    pub fn read(name: &str) -> Option<String> {
        fs::read_to_string(path(name)).ok()
    }

    /// Stores `text` under `name`, creating parent folders. Errors are ignored.
    pub fn write(name: &str, text: &str) {
        let _ = fs::write(path(name), text);
    }

    /// Deletes `name`; a missing key is not an error.
    pub fn remove(name: &str) {
        let _ = fs::remove_file(path(name));
    }

    /// Returns the keys directly under `dir` as `dir/<file>` strings, in no particular order.
    pub fn list(dir: &str) -> Vec<String> {
        let Ok(rd) = fs::read_dir(data_dir().join(dir)) else {
            return Vec::new();
        };
        rd.flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .map(|f| format!("{dir}/{f}"))
            .collect()
    }
}

#[cfg(target_family = "wasm")]
mod imp {
    const PREFIX: &str = "cardinal/";
    const LEGACY_PREFIX: &str = "brModelo4/";

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    /// Returns the stored text, or `None` if the key is missing or unreadable.
    pub fn read(name: &str) -> Option<String> {
        let s = storage()?;
        if let Some(v) = s.get_item(&format!("{PREFIX}{name}")).ok()? {
            return Some(v);
        }
        let legacy = s.get_item(&format!("{LEGACY_PREFIX}{name}")).ok()??;
        let _ = s.set_item(&format!("{PREFIX}{name}"), &legacy);
        let _ = s.remove_item(&format!("{LEGACY_PREFIX}{name}"));
        Some(legacy)
    }

    /// Stores `text` under `name`, creating parent folders. Errors are ignored.
    pub fn write(name: &str, text: &str) {
        if let Some(s) = storage() {
            let _ = s.set_item(&format!("{PREFIX}{name}"), text);
        }
    }

    /// Deletes `name`; a missing key is not an error.
    pub fn remove(name: &str) {
        if let Some(s) = storage() {
            let _ = s.remove_item(&format!("{PREFIX}{name}"));
        }
    }

    /// Returns the keys directly under `dir` as `dir/<file>` strings, in no particular order.
    pub fn list(dir: &str) -> Vec<String> {
        let Some(s) = storage() else {
            return Vec::new();
        };
        let legacy_keys: Vec<String> = (0..s.length().unwrap_or(0))
            .filter_map(|i| s.key(i).ok().flatten())
            .filter(|k| k.starts_with(LEGACY_PREFIX))
            .collect();
        for k in legacy_keys {
            if let Ok(Some(v)) = s.get_item(&k) {
                let _ = s.set_item(&format!("{PREFIX}{}", &k[LEGACY_PREFIX.len()..]), &v);
            }
            let _ = s.remove_item(&k);
        }
        let want = format!("{PREFIX}{dir}/");
        (0..s.length().unwrap_or(0))
            .filter_map(|i| s.key(i).ok().flatten())
            .filter_map(|k| k.strip_prefix(PREFIX).map(str::to_string))
            .filter(|k| k.starts_with(&want[PREFIX.len()..]))
            .collect()
    }
}

pub use imp::*;
