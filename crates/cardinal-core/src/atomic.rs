//! Writing user files whole: a crash or a failed write leaves the old file or the new one, never a truncated mix.
//!
//! Every write goes to a temporary sibling, is flushed to the disk, and is then renamed over the target. Before the
//! first overwrite of a file, [`keep_previous`] can keep the version it replaces. The web build never calls these:
//! it has no file system.

use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::format;
use crate::project::Project;

/// How many times a rename that another program blocks is tried before the error reaches the user.
const RENAME_TRIES: u32 = 8;

/// The pause between two tries of a blocked rename.
const RENAME_PAUSE: Duration = Duration::from_millis(25);

/// Writes `bytes` to `path` through a temporary sibling that is flushed to the disk and renamed over `path`.
///
/// # Errors
///
/// The write's or the rename's error. `path` is then untouched and the temporary file is gone.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic_with(path, bytes, |_| Ok(()))
}

/// [`write_atomic`] with `before_rename` run once the temporary file is complete and synced. Its error aborts the
/// write the same way a failed rename does.
///
/// # Errors
///
/// The write's, `before_rename`'s or the rename's error, with `path` untouched.
pub fn write_atomic_with(
    path: &Path,
    bytes: &[u8],
    before_rename: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let tmp = temp_sibling(path);
    let result = write_synced(&tmp, bytes)
        .and_then(|()| before_rename(&tmp))
        .and_then(|()| rename_over(&tmp, path));
    if result.is_err() {
        // The temporary file is only garbage once the write failed; a leftover one is replaced by the next write.
        std::fs::remove_file(&tmp).ok();
    }
    result
}

/// The temporary file a write of `path` goes through: `path` with `.tmp` appended, in the same folder, so the rename
/// stays on one volume.
pub fn temp_sibling(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Creates `path` with `bytes` and waits until they are on the disk.
///
/// # Errors
///
/// The error of creating, writing or syncing the file.
pub fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Renames `from` over `to`, replacing it, and retries for a moment while another program holds `to` open.
///
/// # Errors
///
/// The rename's error once the tries run out, or at once when it is not a lock.
pub fn rename_over(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 1;
    loop {
        match std::fs::rename(from, to) {
            // Windows search indexing and antivirus scanners open a file that was just written for a few
            // milliseconds, and the rename fails while they hold it.
            Err(error) if is_locked(&error) && tries < RENAME_TRIES => {
                tries += 1;
                std::thread::sleep(RENAME_PAUSE);
            }
            Err(error) => return Err(error),
            Ok(()) => {
                sync_folder(to);
                return Ok(());
            }
        }
    }
}

/// Whether `error` says another program holds the file open, so the user can close it and try again.
pub fn is_locked(error: &io::Error) -> bool {
    // ERROR_SHARING_VIOLATION (32) and ERROR_LOCK_VIOLATION (33), from the Win32 system error codes.
    let windows_lock = cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33));
    windows_lock || error.kind() == io::ErrorKind::PermissionDenied
}

/// Flushes the folder entry of a rename on Unix, where the rename itself may otherwise be lost in a power cut.
fn sync_folder(path: &Path) {
    #[cfg(unix)]
    if let Some(folder) = path.parent().and_then(|dir| File::open(dir).ok()) {
        // The file's own bytes are already synced; losing only the folder entry's flush is not worth failing a save.
        folder.sync_all().ok();
    }
    #[cfg(not(unix))]
    let _ = path; // NTFS journals the rename itself.
}

/// The name the previous version of `target` is kept under in a backups folder: its stem, a hash of its full path
/// so two files with one name in different folders don't share a copy, and its extension.
pub fn backup_name(target: &Path) -> String {
    let stem = target
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let hash = fnv1a(target.to_string_lossy().as_bytes());
    match target.extension() {
        Some(ext) => format!("{stem}-{hash:016x}.{}", ext.to_string_lossy()),
        None => format!("{stem}-{hash:016x}"),
    }
}

/// Copies the file at `target` into `backups` as its previous version, replacing the copy kept before.
///
/// Returns the copy's path, or `None` when `target` does not exist yet and there is nothing to keep.
///
/// # Errors
///
/// The error of reading `target` or writing the copy.
pub fn keep_previous(target: &Path, backups: &Path) -> io::Result<Option<PathBuf>> {
    if !target.is_file() {
        return Ok(None);
    }
    let bytes = std::fs::read(target)?;
    std::fs::create_dir_all(backups)?;
    let copy = backups.join(backup_name(target));
    write_atomic(&copy, &bytes)?;
    Ok(Some(copy))
}

/// Whether a project recovered after a crash holds work its file does not: always when it never had a file
/// (`on_disk` is `None`) or the file could not be read, otherwise when the two differ.
pub fn recovered_unsaved(recovered: &Project, on_disk: Option<&Project>) -> bool {
    let Some(on_disk) = on_disk else {
        return true;
    };
    match (format::write(recovered), format::write(on_disk)) {
        (Ok(recovered), Ok(on_disk)) => recovered != on_disk,
        _ => true,
    }
}

/// 64-bit FNV-1a, a hash that stays the same across Rust versions, so a backup keeps its name between builds.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Diagram, DiagramKind};

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("cardinal-atomic-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_write_replaces_the_file_and_leaves_no_temporary_file() {
        let dir = folder("replace");
        let path = dir.join("model.cardinal");
        std::fs::write(&path, "old").unwrap();
        write_atomic(&path, b"new").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert!(!temp_sibling(&path).exists());
    }

    #[test]
    fn a_write_interrupted_before_the_rename_leaves_the_original_intact() {
        let dir = folder("interrupted");
        let path = dir.join("model.cardinal");
        std::fs::write(&path, "the original").unwrap();
        let result = write_atomic_with(&path, b"half of the new", |_| {
            Err(io::Error::other("the power went out"))
        });
        assert!(result.is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "the original");
        assert!(!temp_sibling(&path).exists());
    }

    #[test]
    fn a_write_creates_a_file_that_did_not_exist() {
        let dir = folder("create");
        let path = dir.join("settings.json");
        write_atomic(&path, b"{}").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
    }

    #[test]
    fn the_previous_version_is_kept_once_per_file_and_replaced_by_the_next() {
        let dir = folder("backup");
        let backups = dir.join("backups");
        let path = dir.join("model.cardinal");
        assert_eq!(keep_previous(&path, &backups).unwrap(), None);
        std::fs::write(&path, "first").unwrap();
        let copy = keep_previous(&path, &backups).unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "first");
        std::fs::write(&path, "second").unwrap();
        assert_eq!(keep_previous(&path, &backups).unwrap(), Some(copy.clone()));
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "second");
        assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 1);
    }

    #[test]
    fn files_with_one_name_in_two_folders_get_different_backups() {
        let one = backup_name(Path::new("/a/model.cardinal"));
        let other = backup_name(Path::new("/b/model.cardinal"));
        assert_ne!(one, other);
        assert!(one.starts_with("model-") && one.ends_with(".cardinal"));
        assert_eq!(one, backup_name(Path::new("/a/model.cardinal")));
    }

    fn project(name: &str) -> Project {
        Project::single(Diagram::new(DiagramKind::Conceptual, name))
    }

    #[test]
    fn a_recovered_project_equal_to_its_file_is_not_unsaved() {
        assert!(!recovered_unsaved(&project("Loja"), Some(&project("Loja"))));
    }

    #[test]
    fn a_recovered_project_that_differs_from_its_file_is_unsaved() {
        assert!(recovered_unsaved(
            &project("Loja"),
            Some(&project("Loja 2"))
        ));
    }

    #[test]
    fn a_recovered_project_without_a_file_is_unsaved() {
        assert!(recovered_unsaved(&project("Loja"), None));
    }
}
