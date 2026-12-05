//! Workspaces: a folder with a manifest that holds the name, the recent files and the preferences of one body of work.
//!
//! The window entity is already called `Workspace`, so the on-disk workspace is a `Space`. A workspace folder holds:
//!
//! - `cardinal-space.json`, the [`SpaceManifest`];
//! - `projects/`, where projects moved or copied into the workspace go;
//! - `library.json` and `templates.json`, the workspace's shape library and own templates.
//!
//! Everything here is pure logic over a small [`SpaceFiles`] trait, so creating, reopening, moving and searching can be
//! tested without touching the disk.
use std::io;
use std::path::{Path, PathBuf};

use cardinal_i18n::tr;
use serde::{Deserialize, Serialize};

use crate::DiagramKind;

mod search;
pub use search::{find, index, Entry};

/// File name of the manifest inside a workspace folder.
pub const MANIFEST_FILE: &str = "cardinal-space.json";

/// Folder of a workspace where projects moved or copied into it are kept.
pub const PROJECTS_DIR: &str = "projects";

/// File of the shape library inside a workspace folder.
pub const LIBRARY_FILE: &str = "library.json";

/// File of the user's own templates inside a workspace folder.
pub const TEMPLATES_FILE: &str = "templates.json";

/// Folder inside Documents (or the app data folder) that holds every workspace Cardinal creates.
pub const FOLDER_NAME: &str = "Cardinal";

/// Workspaces the title bar menu lists, one for each of the shortcuts Ctrl+Alt+1 to Ctrl+Alt+9.
pub const MENU_LIMIT: usize = 9;

/// Recent files remembered per workspace.
pub const RECENT_LIMIT: usize = 12;

/// Entry of a workspace's recent-files list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub path: PathBuf,
    /// True when the file was imported from another tool, so the start screen can mark it.
    #[serde(default)]
    pub imported: bool,
    /// Diagram kind shown beside the entry; a kind this build does not know reads as unknown instead of dropping the
    /// list.
    #[serde(default, deserialize_with = "lenient_kind")]
    pub kind: Option<DiagramKind>,
}

fn lenient_kind<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<DiagramKind>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// The preferences a workspace keeps for itself. `None` means the default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpacePrefs {
    /// Forced dark or light mode; `None` follows the system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    /// Name of the SQL dialect new projects start with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sql_dialect: Option<String>,
    /// Language of the interface and of the text the app writes into new projects; `None` follows the system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

/// What a workspace folder remembers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpaceManifest {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub recent: Vec<Recent>,
    #[serde(default)]
    pub prefs: SpacePrefs,
}

/// Why a workspace could not be opened, created or changed. The messages are localized and name the folder.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SpaceError {
    #[error("{}", tr!("core.space.unreadable", path = .0.display()))]
    Unreadable(PathBuf),
    #[error("{}", tr!("core.space.not_writable", path = .0.display()))]
    NotWritable(PathBuf),
    #[error("{}", tr!("core.space.transfer_failed", path = .0.display()))]
    Transfer(PathBuf),
}

impl SpaceManifest {
    /// A manifest with `name`, no recent files and default preferences.
    pub fn new(name: &str) -> Self {
        SpaceManifest {
            name: name.to_string(),
            ..SpaceManifest::default()
        }
    }

    /// Reads a manifest from its JSON text.
    pub fn parse(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    /// The JSON text of the manifest.
    pub fn to_text(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Moves `recent` to the front of the list, keeping at most [`RECENT_LIMIT`] entries.
    pub fn remember(&mut self, recent: Recent) {
        self.recent.retain(|known| known.path != recent.path);
        self.recent.insert(0, recent);
        self.recent.truncate(RECENT_LIMIT);
    }

    /// Drops `path` from the recent files.
    pub fn forget(&mut self, path: &Path) {
        self.recent.retain(|known| known.path != path);
    }
}

/// The few file operations a workspace needs.
pub trait SpaceFiles {
    /// Reads a file; a missing file is an error of kind [`io::ErrorKind::NotFound`].
    fn read(&self, path: &Path) -> io::Result<String>;
    /// Writes a file, replacing it.
    fn write(&self, path: &Path, text: &str) -> io::Result<()>;
    /// Creates a folder and its parents.
    fn create_dir_all(&self, path: &Path) -> io::Result<()>;
    /// Whether a file or folder exists.
    fn exists(&self, path: &Path) -> bool;
    /// Copies a file.
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Deletes a file.
    fn remove(&self, path: &Path) -> io::Result<()>;
    /// What is directly inside a folder, each with whether it is a folder.
    fn entries(&self, dir: &Path) -> io::Result<Vec<(PathBuf, bool)>>;
}

/// Opens the workspace in `root`, or creates it named `name` when the folder has no manifest yet.
///
/// Returns the manifest and whether it was just created. Calling it again on the same folder reads what the first
/// call wrote and changes nothing.
pub fn open_or_create(
    files: &dyn SpaceFiles,
    root: &Path,
    name: &str,
) -> Result<(SpaceManifest, bool), SpaceError> {
    let manifest_path = root.join(MANIFEST_FILE);
    match files.read(&manifest_path) {
        Ok(text) => {
            let mut manifest = SpaceManifest::parse(&text)
                .map_err(|_| SpaceError::Unreadable(manifest_path.clone()))?;
            if manifest.name.trim().is_empty() {
                manifest.name = name.to_string();
            }
            Ok((manifest, false))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let manifest = SpaceManifest::new(name);
            save(files, root, &manifest)?;
            Ok((manifest, true))
        }
        Err(_) => Err(SpaceError::Unreadable(manifest_path)),
    }
}

/// Writes `manifest` into the workspace folder `root`, creating the folder when needed.
pub fn save(
    files: &dyn SpaceFiles,
    root: &Path,
    manifest: &SpaceManifest,
) -> Result<(), SpaceError> {
    let text = manifest
        .to_text()
        .map_err(|_| SpaceError::NotWritable(root.to_path_buf()))?;
    files
        .create_dir_all(root)
        .and_then(|()| files.write(&root.join(MANIFEST_FILE), &text))
        .map_err(|_| SpaceError::NotWritable(root.to_path_buf()))
}

/// Renames the workspace in `root`.
pub fn rename(files: &dyn SpaceFiles, root: &Path, name: &str) -> Result<(), SpaceError> {
    let (mut manifest, _) = open_or_create(files, root, name)?;
    manifest.name = name.trim().to_string();
    save(files, root, &manifest)
}

/// The folder that holds the workspaces Cardinal creates: `Cardinal` inside Documents, or inside the app data folder
/// when there is no Documents folder.
pub fn spaces_root(documents: Option<PathBuf>, data: &Path) -> PathBuf {
    match documents {
        Some(documents) => documents.join(FOLDER_NAME),
        None => data.join(FOLDER_NAME),
    }
}

/// Where the first workspace goes: a folder named after `name` inside [`spaces_root`].
pub fn default_root(documents: Option<PathBuf>, data: &Path, name: &str) -> PathBuf {
    spaces_root(documents, data).join(folder_name(name))
}

/// A folder name made from a workspace name: characters a file system refuses become `_`, and trailing dots and
/// spaces go. An empty result reads as `Workspace`.
pub fn folder_name(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || r#"\/:*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim_end_matches(['.', ' ']);
    if cleaned.is_empty() {
        "Workspace".to_string()
    } else {
        cleaned.to_string()
    }
}

/// The first of `base`, `base 2`, `base 3`… that `taken` does not claim.
pub fn unique_folder_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| base.to_string())
}

/// Adds `root` at the end of `spaces`, which keeps the order they were first opened in, unless it is already there.
pub fn register(spaces: &mut Vec<PathBuf>, root: &Path) {
    if !spaces.iter().any(|known| known == root) {
        spaces.push(root.to_path_buf());
    }
}

/// Takes `root` off `spaces`. A workspace always exists, so the last one stays and the answer is `false`.
pub fn unregister(spaces: &mut Vec<PathBuf>, root: &Path) -> bool {
    if spaces.len() < 2 || !spaces.iter().any(|known| known == root) {
        return false;
    }
    spaces.retain(|known| known != root);
    true
}

/// The diagram kinds of `recent`, the most frequent first and, among equals, the one opened last first; at most
/// `limit`. Entries with no known kind count for nothing.
pub fn used_kinds(recent: &[Recent], limit: usize) -> Vec<DiagramKind> {
    let mut counts: Vec<(DiagramKind, usize)> = Vec::new();
    for kind in recent.iter().filter_map(|r| r.kind) {
        match counts.iter_mut().find(|(known, _)| *known == kind) {
            Some((_, count)) => *count += 1,
            None => counts.push((kind, 1)),
        }
    }
    counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    counts
        .into_iter()
        .map(|(kind, _)| kind)
        .take(limit)
        .collect()
}

/// The workspaces the menu lists, in order.
pub fn menu_spaces(spaces: &[PathBuf]) -> &[PathBuf] {
    spaces.get(..MENU_LIMIT).unwrap_or(spaces)
}

/// The digit of the Ctrl+Alt shortcut that switches to the workspace at `index`, or `None` past the ninth.
pub fn shortcut_digit(index: usize) -> Option<u8> {
    u8::try_from(index + 1).ok().filter(|digit| *digit <= 9)
}

/// The workspace index a Ctrl+Alt digit switches to.
pub fn shortcut_index(digit: u8) -> Option<usize> {
    (1..=9).contains(&digit).then(|| usize::from(digit) - 1)
}

/// Whether a project is moved to the other workspace or copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transfer {
    Move,
    Copy,
}

/// Puts the project file `project` into the `projects` folder of the workspace in `target`, under a free name, and
/// removes the original when moving. Returns the new path.
pub fn transfer(
    files: &dyn SpaceFiles,
    project: &Path,
    target: &Path,
    how: Transfer,
) -> Result<PathBuf, SpaceError> {
    let failed = || SpaceError::Transfer(project.to_path_buf());
    let dir = target.join(PROJECTS_DIR);
    let stem = project
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .ok_or_else(failed)?;
    let extension = project
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    let name = unique_folder_name(&stem, |candidate| {
        files.exists(&dir.join(format!("{candidate}{extension}")))
    });
    let destination = dir.join(format!("{name}{extension}"));
    files.create_dir_all(&dir).map_err(|_| failed())?;
    files.copy(project, &destination).map_err(|_| failed())?;
    if how == Transfer::Move {
        files.remove(project).map_err(|_| failed())?;
    }
    Ok(destination)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// An in-memory disk. Folders exist as far as some file lives under them.
    #[derive(Default)]
    pub(super) struct Memory {
        pub(super) files: RefCell<HashMap<PathBuf, String>>,
        pub(super) read_only: bool,
    }

    impl SpaceFiles for Memory {
        fn read(&self, path: &Path) -> io::Result<String> {
            self.files
                .borrow()
                .get(path)
                .cloned()
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        }
        fn write(&self, path: &Path, text: &str) -> io::Result<()> {
            if self.read_only {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            self.files
                .borrow_mut()
                .insert(path.to_path_buf(), text.to_string());
            Ok(())
        }
        fn create_dir_all(&self, _: &Path) -> io::Result<()> {
            if self.read_only {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            Ok(())
        }
        fn exists(&self, path: &Path) -> bool {
            self.files.borrow().keys().any(|key| key.starts_with(path))
        }
        fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
            let text = self.read(from)?;
            self.write(to, &text)
        }
        fn remove(&self, path: &Path) -> io::Result<()> {
            self.files
                .borrow_mut()
                .remove(path)
                .map(|_| ())
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        }
        fn entries(&self, dir: &Path) -> io::Result<Vec<(PathBuf, bool)>> {
            let mut found: Vec<(PathBuf, bool)> = Vec::new();
            for key in self.files.borrow().keys() {
                let Ok(rest) = key.strip_prefix(dir) else {
                    continue;
                };
                let mut parts = rest.components();
                let Some(first) = parts.next() else { continue };
                let child = dir.join(first);
                let folder = parts.next().is_some();
                if !found.iter().any(|(known, _)| *known == child) {
                    found.push((child, folder));
                }
            }
            Ok(found)
        }
    }

    pub(super) fn recent(name: &str) -> Recent {
        Recent {
            path: PathBuf::from(name),
            imported: false,
            kind: Some(DiagramKind::Logical),
        }
    }

    #[test]
    fn used_kinds_come_most_frequent_first_then_most_recent() {
        let of = |kind| Recent {
            path: PathBuf::from("x.cardinal"),
            imported: false,
            kind,
        };
        let recent = [
            of(Some(DiagramKind::Flowchart)),
            of(Some(DiagramKind::Logical)),
            of(None),
            of(Some(DiagramKind::Logical)),
            of(Some(DiagramKind::Tree)),
        ];
        assert_eq!(
            used_kinds(&recent, 2),
            [DiagramKind::Logical, DiagramKind::Flowchart]
        );
        assert!(used_kinds(&[], 6).is_empty());
    }

    #[test]
    fn manifest_round_trips_through_json() {
        let mut manifest = SpaceManifest::new("Santa Helena");
        manifest.recent.push(recent("a.cardinal"));
        manifest.prefs.sql_dialect = Some("sqlite".into());
        let text = manifest.to_text().unwrap();
        assert_eq!(SpaceManifest::parse(&text).unwrap(), manifest);
    }

    #[test]
    fn unknown_recent_kind_reads_as_none() {
        let manifest = SpaceManifest::parse(
            r#"{"name":"x","recent":[{"path":"a.cardinal","kind":"hologram"}]}"#,
        )
        .unwrap();
        assert_eq!(manifest.recent[0].kind, None);
    }

    #[test]
    fn first_launch_creates_the_manifest_once() {
        let files = Memory::default();
        let root = Path::new("docs/Cardinal");
        let (first, created) = open_or_create(&files, root, "Meu workspace").unwrap();
        assert!(created);
        assert_eq!(first.name, "Meu workspace");
        let (second, created_again) = open_or_create(&files, root, "Other name").unwrap();
        assert!(!created_again);
        assert_eq!(second, first);
    }

    #[test]
    fn a_folder_that_cannot_be_written_reports_it() {
        let files = Memory {
            read_only: true,
            ..Memory::default()
        };
        let root = Path::new("docs/Cardinal");
        assert_eq!(
            open_or_create(&files, root, "x"),
            Err(SpaceError::NotWritable(root.to_path_buf()))
        );
    }

    #[test]
    fn a_broken_manifest_reports_it() {
        let files = Memory::default();
        let root = Path::new("docs/Cardinal");
        files.write(&root.join(MANIFEST_FILE), "{not json").unwrap();
        assert!(matches!(
            open_or_create(&files, root, "x"),
            Err(SpaceError::Unreadable(_))
        ));
    }

    #[test]
    fn the_first_workspace_goes_in_a_folder_of_its_name_inside_cardinal_in_documents() {
        let data = Path::new("data");
        assert_eq!(
            default_root(Some(PathBuf::from("docs")), data, "Meu workspace"),
            Path::new("docs").join("Cardinal").join("Meu workspace")
        );
        assert_eq!(
            default_root(None, data, "Meu workspace"),
            data.join("Cardinal").join("Meu workspace")
        );
        assert_eq!(
            spaces_root(Some(PathBuf::from("docs")), data),
            Path::new("docs").join("Cardinal")
        );
    }

    #[test]
    fn a_workspace_name_becomes_a_safe_folder_name() {
        assert_eq!(folder_name("  Trabalho: ERP/v2? "), "Trabalho_ ERP_v2_");
        assert_eq!(folder_name("Faculdade..."), "Faculdade");
        assert_eq!(folder_name(" . "), "Workspace");
    }

    #[test]
    fn folder_names_get_a_number_when_taken() {
        let taken = |name: &str| name == "Novo" || name == "Novo 2";
        assert_eq!(unique_folder_name("Outro", taken), "Outro");
        assert_eq!(unique_folder_name("Novo", taken), "Novo 3");
    }

    #[test]
    fn registering_keeps_order_and_ignores_repeats() {
        let mut spaces = Vec::new();
        register(&mut spaces, Path::new("b"));
        register(&mut spaces, Path::new("a"));
        register(&mut spaces, Path::new("b"));
        assert_eq!(spaces, [PathBuf::from("b"), PathBuf::from("a")]);
    }

    #[test]
    fn there_is_always_one_workspace() {
        let mut spaces = vec![PathBuf::from("a"), PathBuf::from("b")];
        assert!(unregister(&mut spaces, Path::new("a")));
        assert!(!unregister(&mut spaces, Path::new("b")));
        assert_eq!(spaces, [PathBuf::from("b")]);
        assert!(!unregister(&mut spaces, Path::new("zzz")));
    }

    #[test]
    fn the_menu_lists_nine_workspaces() {
        let spaces: Vec<PathBuf> = (0..12).map(|n| PathBuf::from(n.to_string())).collect();
        assert_eq!(menu_spaces(&spaces).len(), 9);
        assert_eq!(menu_spaces(&spaces[..2]).len(), 2);
    }

    #[test]
    fn shortcuts_map_digits_to_indexes_and_back() {
        assert_eq!(shortcut_digit(0), Some(1));
        assert_eq!(shortcut_digit(8), Some(9));
        assert_eq!(shortcut_digit(9), None);
        assert_eq!(shortcut_index(1), Some(0));
        assert_eq!(shortcut_index(9), Some(8));
        assert_eq!(shortcut_index(0), None);
        assert_eq!(shortcut_index(10), None);
    }

    #[test]
    fn renaming_keeps_the_rest_of_the_manifest() {
        let files = Memory::default();
        let root = Path::new("w");
        let (mut manifest, _) = open_or_create(&files, root, "Old").unwrap();
        manifest.remember(recent("a.cardinal"));
        manifest.prefs.accent = Some("teal".into());
        save(&files, root, &manifest).unwrap();
        rename(&files, root, "  New  ").unwrap();
        let (after, _) = open_or_create(&files, root, "x").unwrap();
        assert_eq!(after.name, "New");
        assert_eq!(after.recent, manifest.recent);
        assert_eq!(after.prefs.accent.as_deref(), Some("teal"));
    }

    #[test]
    fn each_workspace_keeps_its_own_recents_and_preferences() {
        let files = Memory::default();
        let (mut work, _) = open_or_create(&files, Path::new("work"), "Work").unwrap();
        let (mut home, _) = open_or_create(&files, Path::new("home"), "Home").unwrap();
        work.remember(recent("erp.cardinal"));
        work.prefs.sql_dialect = Some("postgresql".into());
        work.prefs.dark = Some(true);
        home.prefs.language = Some("pt-BR".into());
        save(&files, Path::new("work"), &work).unwrap();
        save(&files, Path::new("home"), &home).unwrap();
        let (work_again, _) = open_or_create(&files, Path::new("work"), "x").unwrap();
        let (home_again, _) = open_or_create(&files, Path::new("home"), "x").unwrap();
        assert_eq!(work_again.recent.len(), 1);
        assert!(home_again.recent.is_empty());
        assert_eq!(work_again.prefs.sql_dialect.as_deref(), Some("postgresql"));
        assert_eq!(work_again.prefs.dark, Some(true));
        assert_eq!(home_again.prefs.sql_dialect, None);
        assert_eq!(home_again.prefs.language.as_deref(), Some("pt-BR"));
    }

    #[test]
    fn recents_keep_the_newest_first_and_stop_at_the_limit() {
        let mut manifest = SpaceManifest::new("x");
        for n in 0..RECENT_LIMIT + 3 {
            manifest.remember(recent(&format!("{n}.cardinal")));
        }
        manifest.remember(recent("5.cardinal"));
        assert_eq!(manifest.recent.len(), RECENT_LIMIT);
        assert_eq!(manifest.recent[0].path, Path::new("5.cardinal"));
        manifest.forget(Path::new("5.cardinal"));
        assert!(manifest
            .recent
            .iter()
            .all(|r| r.path != Path::new("5.cardinal")));
    }

    #[test]
    fn copying_leaves_the_original_and_moving_takes_it() {
        let files = Memory::default();
        let project = Path::new("home/erp.cardinal");
        files.write(project, "{}").unwrap();
        let copy = transfer(&files, project, Path::new("work"), Transfer::Copy).unwrap();
        assert_eq!(
            copy,
            Path::new("work").join(PROJECTS_DIR).join("erp.cardinal")
        );
        assert!(files.exists(project));
        let moved = transfer(&files, project, Path::new("work"), Transfer::Move).unwrap();
        assert_eq!(
            moved,
            Path::new("work").join(PROJECTS_DIR).join("erp 2.cardinal")
        );
        assert!(!files.exists(project));
        assert_eq!(files.read(&moved).unwrap(), "{}");
    }

    #[test]
    fn transferring_a_missing_file_reports_it() {
        let files = Memory::default();
        assert!(matches!(
            transfer(
                &files,
                Path::new("nope.cardinal"),
                Path::new("w"),
                Transfer::Move
            ),
            Err(SpaceError::Transfer(_))
        ));
    }
}
