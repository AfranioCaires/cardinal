//! Per-user key-value storage for settings and autosaves.
//!
//! Keys are relative paths such as `settings.json` or `autosave/3.cardinal`. On
//! native targets they are files under the data directory: next to the executable
//! when a `portable` marker exists, otherwise the OS config directory. On the web they are
//! `localStorage` entries under a `cardinal/` prefix. All operations are
//! best effort: failures read as missing data and writes are dropped.

// Each `.ok()` in the two `imp` modules drops an error on purpose: the store is best effort, and settings or an
// autosave that fail to save are not worth interrupting the user for.
#[cfg(not(target_family = "wasm"))]
mod imp {
    use std::fs;
    use std::path::PathBuf;

    fn portable_dir() -> Option<PathBuf> {
        let exe = std::env::current_exe().ok()?;
        let dir = exe.parent()?;
        dir.join("portable").exists().then(|| dir.join("data"))
    }

    #[cfg(test)]
    thread_local! {
        static TEST_DIR: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
    }

    /// Points this thread's store at `dir`, so tests never touch the user's real settings and autosaves.
    #[cfg(test)]
    pub fn use_test_dir(dir: PathBuf) {
        TEST_DIR.with(|slot| *slot.borrow_mut() = Some(dir));
    }

    /// Whether this thread's store already points at a test directory.
    #[cfg(test)]
    pub fn in_test_dir() -> bool {
        TEST_DIR.with(|slot| slot.borrow().is_some())
    }

    /// Returns the data directory, creating it if needed.
    pub fn data_dir() -> PathBuf {
        #[cfg(test)]
        if let Some(dir) = TEST_DIR.with(|slot| slot.borrow().clone()) {
            fs::create_dir_all(&dir).ok();
            return dir;
        }
        #[cfg(feature = "perf")]
        if let Some(dir) = std::env::var_os("CARDINAL_DATA_DIR").map(PathBuf::from) {
            fs::create_dir_all(&dir).ok();
            return dir;
        }
        if let Some(dir) = portable_dir() {
            fs::create_dir_all(&dir).ok();
            return dir;
        }
        let base = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
        let path = base.join("Cardinal");
        fs::create_dir_all(&path).ok();
        path
    }

    /// The folder of files that can be made again, such as the template covers. It is under the data directory when
    /// that is not the user's own, so a portable copy or a test leaves nothing outside it.
    pub fn cache_dir() -> Option<PathBuf> {
        #[cfg(test)]
        if in_test_dir() {
            return Some(data_dir().join("cache"));
        }
        #[cfg(feature = "perf")]
        if std::env::var_os("CARDINAL_DATA_DIR").is_some() {
            return Some(data_dir().join("cache"));
        }
        if portable_dir().is_some() {
            return Some(data_dir().join("cache"));
        }
        Some(dirs::cache_dir()?.join("Cardinal"))
    }

    fn path(name: &str) -> PathBuf {
        let path = data_dir().join(name);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).ok();
        }
        path
    }

    /// Returns the stored text, or `None` if the key is missing or unreadable.
    pub fn read(name: &str) -> Option<String> {
        fs::read_to_string(path(name)).ok()
    }

    /// Stores `text` under `name`, creating parent folders. Errors are ignored.
    pub fn write(name: &str, text: &str) {
        cardinal_core::atomic::write_atomic(&path(name), text.as_bytes()).ok();
    }

    /// Stores `text` under `name` like [`write`], for data the user would lose: the error comes back.
    pub fn write_checked(name: &str, text: &str) -> anyhow::Result<()> {
        cardinal_core::atomic::write_atomic(&path(name), text.as_bytes())?;
        Ok(())
    }

    /// Deletes `name`; a missing key is not an error.
    pub fn remove(name: &str) {
        fs::remove_file(path(name)).ok();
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
    use std::cell::RefCell;

    const PREFIX: &str = "cardinal/";

    /// The one key the embedded editor keeps in memory: its sandbox has no `localStorage`, so the host page stores
    /// the preferences and the editor hands them over through `settings-changed`.
    const HOSTED_KEY: &str = "settings.json";

    thread_local! {
        static HOSTED_SETTINGS: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    fn in_memory(name: &str) -> bool {
        name == HOSTED_KEY && crate::web::bridge::hosted()
    }

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    /// The web has no folder for files that can be made again.
    pub fn cache_dir() -> Option<std::path::PathBuf> {
        None
    }

    /// Returns the stored text, or `None` if the key is missing or unreadable.
    pub fn read(name: &str) -> Option<String> {
        if in_memory(name) {
            return HOSTED_SETTINGS.with(|cell| cell.borrow().clone());
        }
        storage()?.get_item(&format!("{PREFIX}{name}")).ok()?
    }

    /// Stores `text` under `name`, creating parent folders. Errors are ignored.
    pub fn write(name: &str, text: &str) {
        if in_memory(name) {
            HOSTED_SETTINGS.with(|cell| *cell.borrow_mut() = Some(text.to_string()));
        } else if let Some(storage) = storage() {
            storage.set_item(&format!("{PREFIX}{name}"), text).ok();
        }
    }

    /// Stores `text` under `name` like [`write`], for data the user would lose: the error comes back, as when the
    /// browser's storage is full.
    pub fn write_checked(name: &str, text: &str) -> anyhow::Result<()> {
        let storage = storage().ok_or_else(|| anyhow::anyhow!("no localStorage"))?;
        storage
            .set_item(&format!("{PREFIX}{name}"), text)
            .map_err(|error| anyhow::anyhow!("{error:?}"))
    }

    /// Deletes `name`; a missing key is not an error.
    pub fn remove(name: &str) {
        if in_memory(name) {
            HOSTED_SETTINGS.with(|cell| *cell.borrow_mut() = None);
        } else if let Some(storage) = storage() {
            storage.remove_item(&format!("{PREFIX}{name}")).ok();
        }
    }

    /// Returns the keys directly under `dir` as `dir/<file>` strings, in no particular order.
    pub fn list(dir: &str) -> Vec<String> {
        let Some(storage) = storage() else {
            return Vec::new();
        };
        let want = format!("{PREFIX}{dir}/");
        (0..storage.length().unwrap_or(0))
            .filter_map(|i| storage.key(i).ok().flatten())
            .filter_map(|k| k.strip_prefix(PREFIX).map(str::to_string))
            .filter(|k| k.starts_with(&want[PREFIX.len()..]))
            .collect()
    }
}

pub use imp::*;

/// Reads `name` from the workspace folder `dir`, or from the store when `dir` is `None` (the web build).
// The folder is unused on the web, where the store holds everything.
#[cfg_attr(target_family = "wasm", allow(unused_variables))]
pub fn read_in(dir: Option<&std::path::Path>, name: &str) -> Option<String> {
    #[cfg(not(target_family = "wasm"))]
    if let Some(dir) = dir {
        return std::fs::read_to_string(dir.join(name)).ok();
    }
    read(name)
}

/// Writes `text` as `name` into the workspace folder `dir`, or into the store when `dir` is `None`.
///
/// # Errors
///
/// Returns the file error, naming the file, when the folder cannot be written.
// The folder is unused on the web, where the store holds everything.
#[cfg_attr(target_family = "wasm", allow(unused_variables))]
pub fn write_in(dir: Option<&std::path::Path>, name: &str, text: &str) -> anyhow::Result<()> {
    #[cfg(not(target_family = "wasm"))]
    if let Some(dir) = dir {
        let path = dir.join(name);
        std::fs::create_dir_all(dir)
            .and_then(|()| cardinal_core::atomic::write_atomic(&path, text.as_bytes()))
            .map_err(|error| anyhow::anyhow!("{}: {error}", path.display()))?;
        return Ok(());
    }
    write(name, text);
    Ok(())
}

/// Reads the JSON stored under `name` in `dir` (see [`read_in`]), or the default when it is missing.
///
/// Text that does not parse reads as the default too, but a copy is kept under `<name>.bad`: the next save would
/// otherwise overwrite what the user could still repair by hand.
pub fn read_json<T: serde::de::DeserializeOwned + Default>(
    dir: Option<&std::path::Path>,
    name: &str,
) -> T {
    let Some(text) = read_in(dir, name) else {
        return T::default();
    };
    serde_json::from_str(&text).unwrap_or_else(|_| {
        // The copy is a courtesy; when it cannot be written the default is still what the caller gets.
        write_in(dir, &format!("{name}.bad"), &text).ok();
        T::default()
    })
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    #[test]
    fn a_json_file_that_does_not_parse_is_kept_aside_instead_of_overwritten() {
        let dir = std::env::temp_dir().join(format!("cardinal-store-{}", std::process::id()));
        use_test_dir(dir.clone());
        write("library.json", "{ not json");
        let items: Vec<String> = read_json(None, "library.json");
        assert!(items.is_empty());
        assert_eq!(read("library.json.bad").as_deref(), Some("{ not json"));
        write("library.json", "[\"a\"]");
        assert_eq!(read_json::<Vec<String>>(None, "library.json"), ["a"]);
        std::fs::remove_dir_all(dir).ok();
    }
}
