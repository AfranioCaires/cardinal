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
    #[serde(default, alias = "legacy")]
    pub imported: bool,
    /// Diagram kind shown beside the entry. Settings written before it was stored as a kind held its name in the
    /// language of the time, read as unknown.
    #[serde(default, deserialize_with = "lenient_kind")]
    pub kind: Option<cardinal_core::DiagramKind>,
}

fn lenient_kind<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<cardinal_core::DiagramKind>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).ok())
}

/// Canvas background pattern.
///
/// Serialized in English; the old Portuguese spellings are accepted when reading
/// so existing settings files keep working.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Background {
    #[serde(rename = "dots", alias = "pontos")]
    Dots,
    #[default]
    #[serde(rename = "grid", alias = "quadriculado")]
    Grid,
    #[serde(rename = "plain", alias = "liso")]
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
    /// Icons only. Also read from the removed `auto` mode.
    #[default]
    #[serde(alias = "auto")]
    Compact,
    /// Icons with names and shortcuts, under group headings. Also read from the removed `library` mode.
    #[serde(alias = "library")]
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

/// User preferences, stored as JSON in the per-user data directory.
///
/// Every field has a serde default so files written by older versions still load,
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
    /// False until the first-run setup is finished or skipped. Settings files written before the setup existed read as done.
    #[serde(default = "done")]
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
}

/// Autosave interval used until the user picks another.
pub const DEFAULT_AUTOSAVE_SECS: u32 = 20;

fn done() -> bool {
    true
}

fn is_zero(n: &u32) -> bool {
    *n == 0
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
        let mut s: Self = store::read("settings.json")
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        // Saved under its Portuguese name before the English rename.
        if let Some(w) = s.side_widths.remove("painel") {
            s.side_widths
                .entry(crate::panels::side::WIDTH_KEY.into())
                .or_insert(w);
        }
        s
    }
    /// Writes `settings.json`. Failures are ignored: losing a preference must not interrupt work.
    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            store::write("settings.json", &s);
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
    open_bytes(bytes, &file, Some(path), next_id)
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
        .expect("the brModelo format takes every file");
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
        let tmp = path.with_extension(format!("{}.tmp", format::EXTENSION));
        std::fs::write(&tmp, text)
            .and_then(|_| std::fs::rename(&tmp, path))
            .map_err(|e| {
                anyhow!(
                    "{}",
                    tr!("files.write_failed", path = path.display(), error = e)
                )
            })?;
    }
    #[cfg(target_family = "wasm")]
    write_file(path, &text)?;
    doc.path = Some(path.to_path_buf());
    doc.dirty = false;
    clear_autosave(doc.id);
    Ok(())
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
    if let Ok(m) = serde_json::to_string(&meta) {
        store::write(&autosave_name(doc.id, "json"), &m);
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

/// Deletes the autosave files of document `id`, including those left by the previous file extension.
pub fn clear_autosave(id: u64) {
    store::remove(&autosave_name(id, format::EXTENSION));
    store::remove(&autosave_name(id, format::PREVIOUS_EXTENSION));
    store::remove(&autosave_name(id, "json"));
}

/// Lists the autosave base names (`autosave/<id>`) that have a document file, sorted and without duplicates.
pub fn recoverable() -> Vec<String> {
    let mut v: Vec<String> = store::list("autosave")
        .into_iter()
        .filter_map(|n| {
            let (base, ext) = n.rsplit_once('.')?;
            [format::EXTENSION, format::PREVIOUS_EXTENSION]
                .contains(&ext)
                .then(|| base.to_string())
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

fn autosaved_docs(base: &str) -> [String; 2] {
    [format::EXTENSION, format::PREVIOUS_EXTENSION].map(|ext| format!("{base}.{ext}"))
}

/// Rebuilds documents from the autosave area and empties it, marking each one dirty so the user is prompted to save.
///
/// Entries that cannot be parsed are discarded.
pub fn recover(next_id: &mut u64) -> Vec<Document> {
    let mut out = Vec::new();
    for base in recoverable() {
        let docs = autosaved_docs(&base);
        let meta_name = format!("{base}.json");
        let project = docs
            .iter()
            .find_map(|name| store::read(name).and_then(|t| format::read(&t).ok()));
        let meta: Option<AutosaveMeta> =
            store::read(&meta_name).and_then(|s| serde_json::from_str(&s).ok());
        docs.iter().for_each(|name| store::remove(name));
        store::remove(&meta_name);
        let Some(project) = project else { continue };
        *next_id += 1;
        let mut doc = Document::from_project(*next_id, project);
        if let Some(m) = meta {
            doc.path = m.path;
            doc.source = m.source;
        }
        doc.dirty = true;
        out.push(doc);
    }
    out
}

/// Deletes every autosave without opening it.
pub fn discard_recoverable() {
    for base in recoverable() {
        autosaved_docs(&base)
            .iter()
            .for_each(|name| store::remove(name));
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
    pub fn set_background(&mut self, b: Background) {
        self.background = b;
        self.show_grid = None;
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_accepts_old_portuguese_spelling() {
        let old: Settings = serde_json::from_str(r#"{"background":"quadriculado"}"#).unwrap();
        assert_eq!(old.background, Background::Grid);
        let plain: Settings = serde_json::from_str(r#"{"background":"liso"}"#).unwrap();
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
        let _ = std::fs::remove_file(&path);
        assert!(cardinal_excalidraw::looks_like_excalidraw(
            written.as_bytes()
        ));
        assert!(
            !format::looks_native(written.as_bytes()),
            "an exported scene must not pass for a Cardinal file"
        );
    }
}

/// Shows `path` selected in the system file manager. Does nothing on the web.
pub fn reveal(path: &Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer")
        .arg(format!("/select,{}", path.display()))
        .spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    if let Some(dir) = path.parent() {
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
    #[cfg(target_family = "wasm")]
    let _ = path;
}

/// Extension of draw.io files.
pub const DRAWIO_EXTENSION: &str = "drawio";

/// Extension of Excalidraw scenes.
pub const EXCALIDRAW_EXTENSION: &str = "excalidraw";

pub use crate::formats::{drawio_project, drawio_text, excalidraw_project};
