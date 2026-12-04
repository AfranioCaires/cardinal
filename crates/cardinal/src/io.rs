//! Reading and writing documents and user settings.
//!
//! [`open_bytes`] reads the content with the first format of [`crate::formats::registry`]
//! that recognizes it. Imports keep their origin in [`Document::imported`] and are never
//! saved back over the original.
//!
//! [`Settings`] persists through [`store`] as `settings.json`. Autosave also goes
//! through [`store`], one file per document id, and [`recover`] restores whatever
//! was left behind by a crash.

use cardinal_i18n::tr;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use cardinal_core::format;
use serde::{Deserialize, Serialize};

use crate::doc::{Document, ImportOrigin};
use crate::formats::Origin;
use crate::store;

/// Writes `bytes` to `path`, or triggers a browser download named after the file on the web build. Errors carry a localized message with the path.
pub fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    #[cfg(not(target_family = "wasm"))]
    {
        std::fs::write(path, bytes).map_err(|e| {
            anyhow!(
                "{}",
                tr!("files.write_failed", path = path.display(), error = e)
            )
        })
    }
    #[cfg(target_family = "wasm")]
    {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr!("files.default_file_name").into());
        crate::web::download(&name, bytes).map_err(|e| anyhow!("{e}"))
    }
}

/// Entry of the recent-files list.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recent {
    pub path: PathBuf,
    /// True when the file was imported from another tool, so the start screen can mark it.
    #[serde(default)]
    pub imported: bool,
    /// Diagram kind shown beside the entry; a kind this build does not know reads as unknown instead of dropping the
    /// settings.
    #[serde(default, deserialize_with = "lenient_kind")]
    pub kind: Option<cardinal_core::DiagramKind>,
}

fn lenient_kind<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<cardinal_core::DiagramKind>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// Canvas background pattern.
///
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Background {
    #[default]
    #[serde(rename = "dots")]
    Dots,
    #[serde(rename = "grid")]
    Grid,
    #[serde(rename = "plain")]
    Plain,
}

impl Background {
    /// Every variant, in the order they are offered in menus.
    pub const ALL: [Background; 3] = [Background::Dots, Background::Grid, Background::Plain];

    /// Full localized name of the pattern.
    pub fn label(self) -> &'static str {
        match self {
            Background::Dots => tr!("files.bg.dots"),
            Background::Grid => tr!("files.bg.grid"),
            Background::Plain => tr!("files.bg.plain"),
        }
    }
}

/// How the tool rail on the left shows the tools.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RailMode {
    /// Icons only.
    #[default]
    Compact,
    /// Icons with names and shortcuts, under group headings.
    Wide,
}

impl RailMode {
    /// Every mode, in the order they are offered.
    pub const ALL: [RailMode; 2] = [RailMode::Compact, RailMode::Wide];

    /// Localized name of the mode.
    pub fn label(self) -> &'static str {
        match self {
            RailMode::Compact => tr!("files.rail.compact"),
            RailMode::Wide => tr!("files.rail.wide"),
        }
    }
}

/// When the interface may animate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MotionPreference {
    /// Animate unless the operating system asks for less motion.
    #[default]
    System,
    /// Never animate.
    Reduce,
    /// Always animate.
    Full,
}

impl MotionPreference {
    /// Every choice, in the order they are offered.
    pub const ALL: [MotionPreference; 3] = [
        MotionPreference::System,
        MotionPreference::Reduce,
        MotionPreference::Full,
    ];

    /// Localized name of the choice.
    pub fn label(self) -> &'static str {
        match self {
            MotionPreference::System => tr!("settings.a11y.motion_follow"),
            MotionPreference::Reduce => tr!("settings.a11y.motion_always"),
            MotionPreference::Full => tr!("settings.a11y.motion_never"),
        }
    }
}

/// Settings that make the interface easier to see and use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Accessibility {
    /// Remaps status, selection and diagram colours to a set that stays apart for this colour vision.
    #[serde(default)]
    pub color_vision: cardinal_core::palette::ColorVision,
    /// Raises the contrast of text, borders and status colours.
    #[serde(default)]
    pub high_contrast: bool,
    /// Reduces motion; see [`Accessibility::reduces_motion`].
    #[serde(default)]
    pub motion: MotionPreference,
    /// Draws diagram lines thicker on screen. Exports keep their normal thickness.
    #[serde(default)]
    pub thick_lines: bool,
    /// Shows the focus ring when a control is focused with the mouse too, not only with the keyboard.
    #[serde(default)]
    pub focus_ring: bool,
}

impl Accessibility {
    /// Whether animations should be skipped.
    pub fn reduces_motion(&self) -> bool {
        match self.motion {
            MotionPreference::Reduce => true,
            MotionPreference::Full => false,
            MotionPreference::System => system_reduces_motion(),
        }
    }

    /// Multiplier of the width of diagram lines on screen.
    pub fn stroke_scale(&self) -> f32 {
        if self.thick_lines {
            THICK_STROKE_SCALE
        } else {
            1.0
        }
    }
}

/// How much thicker diagram lines are drawn when [`Accessibility::thick_lines`] is on.
pub const THICK_STROKE_SCALE: f32 = 2.0;

#[cfg(windows)]
#[allow(unsafe_code)]
fn system_reduces_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };
    let mut animations: i32 = 1;
    // SAFETY: for this action `pvParam` points to a BOOL, which `animations` is, and `uiParam` is unused.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            std::ptr::addr_of_mut!(animations).cast(),
            0,
        )
    };
    read != 0 && animations == 0
}

#[cfg(target_family = "wasm")]
fn system_reduces_motion() -> bool {
    web_sys::window()
        .and_then(|window| {
            window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|query| query.matches())
}

#[cfg(not(any(windows, target_family = "wasm")))]
fn system_reduces_motion() -> bool {
    false
}

/// User preferences, stored as JSON in the per-user data directory.
///
/// Every field has a serde default so a file missing some of them still loads,
/// and optional fields are omitted when unset to keep the file small.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    /// Forced dark or light mode; `None` follows the system.
    #[serde(default)]
    pub dark: Option<bool>,
    /// Id of the chosen theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// Id of the theme family; see [`crate::themes`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    /// Color mode name within the theme family.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Accent color id; `None` uses the theme's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(default)]
    pub recent: Vec<Recent>,
    /// Obsolete grid toggle. `Some(false)` is read as [`Background::Plain`]; use [`Settings::background`] instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_grid: Option<bool>,
    #[serde(default)]
    pub background: Background,
    /// Last database connection used by the SQL panels, without a password.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<SavedConnection>,
    /// Name written into new documents and comments.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default)]
    pub side_hidden: bool,
    #[serde(default)]
    pub hide_minimap: bool,
    #[serde(default)]
    pub hide_pins: bool,
    /// False until the first-run setup is finished or skipped.
    #[serde(default)]
    pub onboarded: bool,
    /// How the tool rail shows the tools.
    #[serde(default)]
    pub tool_rail: RailMode,
    #[serde(default)]
    pub snap_off: bool,
    /// Width in pixels of each resizable side panel, keyed by panel name.
    #[serde(default)]
    pub side_widths: std::collections::BTreeMap<String, f32>,
    /// Interface language code; `None` follows the system language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// True when the user turned autosave off.
    #[serde(default)]
    pub autosave_off: bool,
    /// Seconds between autosaves; 0 uses [`DEFAULT_AUTOSAVE_SECS`].
    #[serde(default, skip_serializing_if = "is_zero")]
    pub autosave_secs: u32,
    /// True when the user turned off writing edits to `.cardinal` files by themselves.
    #[serde(default)]
    pub write_back_off: bool,
    #[serde(default)]
    pub accessibility: Accessibility,
}

/// Autosave interval used until the user picks another.
pub const DEFAULT_AUTOSAVE_SECS: u32 = 20;

fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// Database connection parameters remembered between sessions. The password is deliberately not stored.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SavedConnection {
    pub mysql: bool,
    pub host: String,
    pub port: String,
    pub database: String,
    pub user: String,
    pub schema: String,
}

impl Settings {
    /// Reads `settings.json`, falling back to defaults when it is missing or malformed.
    pub fn load() -> Self {
        store::read("settings.json")
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    /// Writes `settings.json`. Failures are ignored: losing a preference must not interrupt work.
    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            store::write("settings.json", &text);
        }
    }
    /// Moves `path` to the front of the recent list (at most 12 entries) and saves. Does nothing on the web, where there are no paths to reopen.
    pub fn push_recent(&mut self, path: &Path, imported: bool, kind: cardinal_core::DiagramKind) {
        if cfg!(target_family = "wasm") {
            return;
        }
        self.recent.retain(|r| r.path != path);
        self.recent.insert(
            0,
            Recent {
                path: path.to_path_buf(),
                imported,
                kind: Some(kind),
            },
        );
        self.recent.truncate(12);
        self.save();
    }
}

/// Reads and imports the file at `path` into one or more documents; see [`open_bytes`] for the formats.
#[cfg(not(target_family = "wasm"))]
pub fn open(path: &Path, next_id: &mut u64) -> Result<Vec<Document>> {
    // An unpacked Astah project is a folder holding the model stream.
    let store = path.join("EntityStore");
    let read_from = if path.is_dir() && store.is_file() {
        store.as_path()
    } else {
        path
    };
    let stamp = stamp(read_from);
    let bytes = std::fs::read(read_from).map_err(|e| {
        anyhow!(
            "{}",
            tr!("files.read_failed", path = path.display(), error = e)
        )
    })?;
    let file = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut docs = open_bytes(bytes, &file, Some(path), next_id)?;
    for doc in docs.iter_mut().filter(|d| d.path.is_some()) {
        doc.disk.synced(stamp);
    }
    Ok(docs)
}

/// Size and modification time of the file at `path`, or `None` when it cannot be read.
#[cfg(not(target_family = "wasm"))]
pub fn stamp(path: &Path) -> Option<cardinal_core::disk::Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    let modified_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos());
    Some(cardinal_core::disk::Stamp {
        len: meta.len(),
        modified_ns,
    })
}

/// Reads the native file at `path` into the project of a single document, for reloading an open tab.
///
/// Fails when the file cannot be read, is not a native diagram (a half-written file, say), or holds several documents.
#[cfg(not(target_family = "wasm"))]
pub fn read_project(path: &Path) -> Result<cardinal_core::project::Project> {
    let bytes = std::fs::read(path).map_err(|e| {
        anyhow!(
            "{}",
            tr!("files.read_failed", path = path.display(), error = e)
        )
    })?;
    let file = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut next_id = 0;
    let mut docs = open_bytes(bytes, &file, Some(path), &mut next_id)?;
    match (docs.pop(), docs.is_empty()) {
        (Some(doc), true) if doc.path.is_some() => Ok(doc.project()),
        _ => Err(anyhow!("{}", tr!("files.nothing_recoverable"))),
    }
}

/// Imports file content into documents, assigning ids from `next_id`.
///
/// Returns more than one document for `.chc` autosave bundles and `.brmt` template
/// packs. `file` helps tell the format by its extension and names untitled documents; `path`, when
/// given, becomes `Document::path` for native files and `Document::source` for imported ones.
/// Fails with the reading format's error.
pub fn open_bytes(
    bytes: Vec<u8>,
    file: &str,
    path: Option<&Path>,
    next_id: &mut u64,
) -> Result<Vec<Document>> {
    let named = Path::new(file);
    let name = named
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = named
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let registry = crate::formats::registry();
    let format = registry
        .detect(&bytes, &ext)
        .ok_or_else(|| anyhow!("{}", tr!("files.nothing_recoverable")))?;
    let opened = format.read(&bytes, &name).map_err(|e| anyhow!("{e}"))?;
    Ok(opened
        .into_iter()
        .map(|o| {
            *next_id += 1;
            let mut doc = Document::from_project(*next_id, o.project);
            match o.origin {
                Origin::Own => {
                    doc.path = path.map(Path::to_path_buf);
                    if path.is_none() && doc.diagram.name.trim().is_empty() {
                        doc.diagram.name = name.clone();
                    }
                }
                // Saving asks for a file instead of writing the diagram over the picture.
                Origin::Picture => {}
                Origin::Imported {
                    label,
                    warnings,
                    unsaved,
                } => {
                    doc.source = path.filter(|_| !unsaved).map(Path::to_path_buf);
                    doc.imported = Some(ImportOrigin { label, warnings });
                    doc.dirty = unsaved;
                }
            }
            doc
        })
        .collect())
}

/// Saves the document's whole project to `path` and marks it clean.
///
/// The file is written to a temporary sibling and renamed, so a crash cannot leave a
/// truncated file. Also deletes the document's autosave.
pub fn save(doc: &mut Document, path: &Path) -> Result<()> {
    save_with(doc, path, false).map(|_| ())
}

/// The unattended write of a document's edits to its own file.
///
/// Unlike [`save`], it checks right before the rename that the file is still the one the app last wrote or read, and
/// gives up with `Ok(false)` when another program replaced it meanwhile: the poll merges that change instead of the
/// app overwriting it.
#[cfg(not(target_family = "wasm"))]
pub fn write_back(doc: &mut Document, path: &Path) -> Result<bool> {
    save_with(doc, path, true)
}

fn save_with(doc: &mut Document, path: &Path, guarded: bool) -> Result<bool> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let project = doc.project();
    let text = crate::formats::registry()
        .writer(&ext)
        .and_then(|f| f.write(&project, &doc.diagram))
        .unwrap_or_else(|| {
            format::write(&project)
                .map(String::into_bytes)
                .map_err(|e| e.to_string())
        })
        .map_err(|e| anyhow!("{e}"))?;
    #[cfg(not(target_family = "wasm"))]
    {
        let guard = guarded.then_some(&doc.disk);
        let written = replace_file(path, &text, guard, || {}).map_err(|e| {
            anyhow!(
                "{}",
                tr!("files.write_failed", path = path.display(), error = e)
            )
        })?;
        let Replaced::Done(own_stamp) = written else {
            return Ok(false);
        };
        doc.disk.synced(own_stamp);
    }
    #[cfg(target_family = "wasm")]
    {
        // A download has no file on disk to conflict with.
        let _ = guarded;
        write_file(path, &text)?;
    }
    doc.path = Some(path.to_path_buf());
    doc.dirty = false;
    doc.set_base(project);
    clear_autosave(doc.id);
    Ok(true)
}

/// What [`replace_file`] did.
#[cfg(not(target_family = "wasm"))]
enum Replaced {
    /// The file was replaced; carries the stamp of the content the app wrote.
    Done(Option<cardinal_core::disk::Stamp>),
    /// The guard found a foreign change, so the file was left alone.
    Skipped,
}

/// Writes `bytes` to a temporary sibling of `path` and renames it over `path`.
///
/// Returns the stamp of the file the app itself wrote, taken from the temporary file before the rename so a change
/// by another program right after the rename is not mistaken for the app's own. With a `guard`, the rename is
/// skipped ([`Replaced::Skipped`]) when `path` no longer has the stamp the guard knows. `before_rename` runs between the write
/// and that check, which is where a foreign write can land.
#[cfg(not(target_family = "wasm"))]
fn replace_file(
    path: &Path,
    bytes: &[u8],
    guard: Option<&cardinal_core::disk::DiskWatch>,
    before_rename: impl FnOnce(),
) -> std::io::Result<Replaced> {
    let tmp = path.with_extension(format!("{}.tmp", format::EXTENSION));
    std::fs::write(&tmp, bytes)?;
    let written = stamp(&tmp);
    before_rename();
    if guard.is_some_and(|watch| !watch.knows(stamp(path))) {
        // A leftover temporary file is overwritten by the next write.
        std::fs::remove_file(&tmp).ok();
        return Ok(Replaced::Skipped);
    }
    std::fs::rename(&tmp, path)?;
    Ok(Replaced::Done(written.or_else(|| stamp(path))))
}

/// Default save location: the document's folder (or the documents directory) plus its title with filesystem-reserved characters replaced by `_`.
pub fn suggested_path(doc: &Document) -> PathBuf {
    let dir = doc
        .path
        .as_ref()
        .or(doc.source.as_ref())
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .or_else(dirs::document_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let stem: String = doc
        .title()
        .chars()
        .map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c })
        .collect();
    dir.join(format!("{stem}.{}", format::EXTENSION))
}

fn autosave_name(id: u64, ext: &str) -> String {
    format!("autosave/{id}.{ext}")
}

#[derive(Serialize, Deserialize)]
struct AutosaveMeta {
    path: Option<PathBuf>,
    source: Option<PathBuf>,
}

/// Stores a copy of the document and its path in the autosave area. Silently skipped when serialization or storage fails.
pub fn autosave(doc: &Document) {
    let Ok(text) = format::write(&doc.project()) else {
        return;
    };
    store::write(&autosave_name(doc.id, format::EXTENSION), &text);
    let meta = AutosaveMeta {
        path: doc.path.clone(),
        source: doc.source.clone(),
    };
    if let Ok(text) = serde_json::to_string(&meta) {
        store::write(&autosave_name(doc.id, "json"), &text);
    }
}

/// The autosaved copy of document `id`, if there is one.
pub fn autosaved_text(id: u64) -> Option<String> {
    store::read(&autosave_name(id, format::EXTENSION))
}

/// Whether document `id` has an autosaved copy.
pub fn autosaved(id: u64) -> bool {
    autosaved_text(id).is_some()
}

/// Deletes the autosave files of document `id`.
pub fn clear_autosave(id: u64) {
    store::remove(&autosave_name(id, format::EXTENSION));
    store::remove(&autosave_name(id, "json"));
}

/// Lists the autosave base names (`autosave/<id>`) that have a document file, sorted and without duplicates.
pub fn recoverable() -> Vec<String> {
    let mut v: Vec<String> = store::list("autosave")
        .into_iter()
        .filter_map(|n| {
            let (base, ext) = n.rsplit_once('.')?;
            (ext == format::EXTENSION).then(|| base.to_string())
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

fn autosaved_doc(base: &str) -> String {
    format!("{base}.{}", format::EXTENSION)
}

/// Rebuilds documents from the autosave area, marking each one dirty so the user is prompted to save.
///
/// A recovered document keeps its autosave id, and its files stay until it is saved ([`clear_autosave`]), so a crash
/// right after recovery loses nothing. An id already taken in this session moves the files to a fresh id instead.
/// Entries that cannot be parsed are discarded.
pub fn recover(next_id: &mut u64) -> Vec<Document> {
    let bases = recoverable();
    let taken = *next_id;
    let saved_ids = bases
        .iter()
        .filter_map(|base| base.strip_prefix("autosave/")?.parse::<u64>().ok());
    *next_id = saved_ids.fold(taken, u64::max);
    let mut out = Vec::new();
    for base in bases {
        let doc_name = autosaved_doc(&base);
        let meta_name = format!("{base}.json");
        let project = store::read(&doc_name).and_then(|t| format::read(&t).ok());
        let meta: Option<AutosaveMeta> =
            store::read(&meta_name).and_then(|s| serde_json::from_str(&s).ok());
        let Some(project) = project else {
            store::remove(&doc_name);
            store::remove(&meta_name);
            continue;
        };
        let saved_id = base
            .strip_prefix("autosave/")
            .and_then(|id| id.parse::<u64>().ok())
            .filter(|id| *id > taken);
        let id = saved_id.unwrap_or_else(|| {
            *next_id += 1;
            *next_id
        });
        let mut doc = Document::from_project(id, project);
        if let Some(autosave_meta) = meta {
            doc.path = autosave_meta.path;
            doc.source = autosave_meta.source;
        }
        doc.dirty = true;
        if saved_id.is_none() {
            autosave(&doc);
            store::remove(&doc_name);
            store::remove(&meta_name);
        }
        out.push(doc);
    }
    out
}

/// Deletes every autosave without opening it.
pub fn discard_recoverable() {
    for base in recoverable() {
        store::remove(&autosaved_doc(&base));
        store::remove(&format!("{base}.json"));
    }
}

impl Settings {
    /// Time between autosaves.
    pub fn autosave_interval(&self) -> u32 {
        match self.autosave_secs {
            0 => DEFAULT_AUTOSAVE_SECS,
            n => n,
        }
    }

    /// The effective background, honoring the obsolete `show_grid = false` as a plain canvas.
    pub fn background(&self) -> Background {
        if self.show_grid == Some(false) {
            Background::Plain
        } else {
            self.background
        }
    }

    /// Sets the background, clears the obsolete `show_grid` override and saves.
    pub fn set_background(&mut self, background: Background) {
        self.background = background;
        self.show_grid = None;
        self.save();
    }
}

/// Shows `path` selected in the system file manager. Does nothing on the web.
pub fn reveal(path: &Path) {
    // Revealing is a convenience: without a file manager to start there is nothing else to do.
    #[cfg(target_os = "windows")]
    std::process::Command::new("explorer")
        .arg(format!("/select,{}", path.display()))
        .spawn()
        .ok();
    #[cfg(target_os = "macos")]
    std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn()
        .ok();
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(dir) = path.parent() {
        std::process::Command::new("xdg-open").arg(dir).spawn().ok();
    }
    #[cfg(target_family = "wasm")]
    let _ = path;
}

/// Extension of draw.io files.
pub const DRAWIO_EXTENSION: &str = "drawio";

/// Extension of Excalidraw scenes.
pub const EXCALIDRAW_EXTENSION: &str = "excalidraw";

pub use crate::formats::{drawio_project, drawio_text, excalidraw_project};

#[cfg(test)]
mod tests {
    #[test]
    fn settings_without_accessibility_load_with_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"snap_off": true}"#).unwrap();
        assert_eq!(settings.accessibility, Accessibility::default());
        let saved = Settings {
            accessibility: Accessibility {
                color_vision: cardinal_core::palette::ColorVision::Tritanopia,
                thick_lines: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let back: Settings = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(back.accessibility, saved.accessibility);
        assert_eq!(back.accessibility.stroke_scale(), THICK_STROKE_SCALE);
    }

    use super::*;

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn recovered_autosaves_stay_until_the_document_is_saved() {
        let dir = std::env::temp_dir().join(format!("cardinal-recover-{}", std::process::id()));
        store::use_test_dir(dir.clone());
        let diagram = cardinal_interop::dsl::parse(
            "model logical \"m\"
table t { id: INT pk; }
",
        )
        .unwrap()
        .diagram;
        autosave(&Document::new(7, diagram));
        let mut next_id = 0;
        let docs = recover(&mut next_id);
        assert_eq!(docs.len(), 1);
        assert!(
            autosaved(docs[0].id),
            "a crash right after recovery would lose the work"
        );
        assert_eq!(recoverable().len(), 1);
        clear_autosave(docs[0].id);
        assert!(recoverable().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn background_is_saved_in_english() {
        let plain: Settings = serde_json::from_str(r#"{"background":"plain"}"#).unwrap();
        assert_eq!(plain.background, Background::Plain);
        let json = serde_json::to_string(&Background::Dots).unwrap();
        assert_eq!(json, "\"dots\"");
    }

    #[test]
    fn staruml_projects_open_as_imports() {
        let mdj = r#"{"_type":"Project","_id":"p","name":"P","ownedElements":[
            {"_type":"UMLModel","_id":"m","ownedElements":[
              {"_type":"UMLClassDiagram","_id":"d","name":"Main","ownedViews":[
                {"_type":"UMLClassView","_id":"v","model":{"$ref":"c"},"left":0,"top":0,"width":100,"height":60}]},
              {"_type":"UMLClass","_id":"c","name":"Pedido"}]}]}"#;
        let mut next = 0;
        let docs = open_bytes(mdj.as_bytes().to_vec(), "loja.mdj", None, &mut next).unwrap();
        assert_eq!(docs.len(), 1);
        assert!(docs[0].path.is_none());
        assert!(docs[0].imported.is_some());
        assert!(docs[0].diagram.elements[0].text.starts_with("Pedido"));
    }

    #[test]
    fn plantuml_text_opens_as_an_import() {
        let src =
            "@startuml\nclass Pedido\nclass Cliente\nCliente \"1\" -- \"*\" Pedido\n@enduml\n";
        let mut next = 0;
        let docs = open_bytes(src.as_bytes().to_vec(), "loja.puml", None, &mut next).unwrap();
        assert_eq!(docs.len(), 1);
        assert!(docs[0].imported.is_some());
        assert_eq!(docs[0].diagram.kind, cardinal_core::DiagramKind::Class);
    }

    #[test]
    fn excalidraw_scenes_open_and_save_as_excalidraw() {
        let scene = r#"{"type": "excalidraw", "elements": [
            {"id": "a", "type": "rectangle", "x": 0, "y": 0, "width": 80, "height": 40, "roughness": 1},
            {"id": "t", "type": "text", "x": 5, "y": 5, "width": 60, "height": 20, "text": "Web",
             "fontSize": 20, "fontFamily": 5, "containerId": "a"}]}"#;
        let mut next = 0;
        let mut docs =
            open_bytes(scene.as_bytes().to_vec(), "web.excalidraw", None, &mut next).unwrap();
        let doc = &mut docs[0];
        assert_eq!(doc.diagram.elements.len(), 1);
        assert_eq!(doc.diagram.elements[0].text, "Web");
        let path =
            std::env::temp_dir().join(format!("cardinal-test-{}.excalidraw", std::process::id()));
        save(doc, &path).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(cardinal_excalidraw::looks_like_excalidraw(
            written.as_bytes()
        ));
        assert!(
            !format::looks_native(written.as_bytes()),
            "an exported scene must not pass for a Cardinal file"
        );
    }

    #[cfg(not(target_family = "wasm"))]
    fn scratch_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("cardinal-{name}-{}.cardinal", std::process::id()))
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn a_write_records_the_stamp_of_the_file_it_wrote() {
        let path = scratch_path("own-stamp");
        let mut doc = Document::blank(1, cardinal_core::DiagramKind::Class, 1);
        save(&mut doc, &path).unwrap();
        let known = doc.disk.knows(stamp(&path));
        std::fs::remove_file(&path).unwrap();
        assert!(known, "the next poll must see the app's own write as known");
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn a_foreign_write_before_the_rename_is_not_overwritten() {
        let path = scratch_path("race");
        let mut doc = Document::blank(1, cardinal_core::DiagramKind::Class, 1);
        save(&mut doc, &path).unwrap();
        let foreign = b"changed by another program".to_vec();
        let outcome = replace_file(&path, b"the app's version", Some(&doc.disk), || {
            std::fs::write(&path, &foreign).unwrap();
        })
        .unwrap();
        let on_disk = std::fs::read(&path).unwrap();
        let tmp_left = path
            .with_extension(format!("{}.tmp", format::EXTENSION))
            .exists();
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(outcome, Replaced::Skipped));
        assert_eq!(on_disk, foreign);
        assert!(!tmp_left);
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn an_unattended_write_replaces_a_file_nobody_touched() {
        let path = scratch_path("quiet");
        let mut doc = Document::blank(1, cardinal_core::DiagramKind::Class, 1);
        save(&mut doc, &path).unwrap();
        let written = write_back(&mut doc, &path).unwrap();
        let known = doc.disk.knows(stamp(&path));
        std::fs::remove_file(&path).unwrap();
        assert!(written);
        assert!(known);
    }
}
