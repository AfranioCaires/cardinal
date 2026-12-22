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
#[cfg(not(target_family = "wasm"))]
use cardinal_core::atomic;
use cardinal_core::format;
use cardinal_core::model::Diagram;
use cardinal_core::project::Project;
use cardinal_core::space::{self, SpaceError, SpaceManifest, SpacePrefs};
#[cfg(not(target_family = "wasm"))]
use cardinal_core::space::{SpaceFiles, Transfer};
use serde::{Deserialize, Serialize};

use crate::doc::{Document, ImportOrigin};
use crate::formats::Origin;
use crate::store;

/// Writes `bytes` to `path`, or triggers a browser download named after the file on the web build. Errors carry a localized message with the path.
pub fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    #[cfg(not(target_family = "wasm"))]
    {
        atomic::write_atomic(path, bytes).map_err(|e| write_error(path, &e))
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

pub use cardinal_core::space::Recent;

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

/// How the project panel shows: hidden, open over the canvas, or pinned as a column beside the tool rail.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectPanel {
    #[default]
    Closed,
    Open,
    Pinned,
}

/// Which screen the presenter view opens on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PresenterScreen {
    /// The slides on the second screen, the presenter view on this one.
    #[default]
    Second,
    Same,
}

/// How a presentation moves from one slide to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Camera {
    /// The camera glides over 0.8 seconds.
    #[default]
    Smooth,
    Cut,
}

impl Camera {
    /// The transition of a slide that has none of its own.
    pub fn transition(self) -> cardinal_core::presentation::Transition {
        use cardinal_core::presentation::Transition;
        match self {
            Camera::Smooth => Transition::Smooth { ms: 800 },
            Camera::Cut => Transition::Cut,
        }
    }
}

/// How presentations are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresenterPrefs {
    #[serde(default)]
    pub screen: PresenterScreen,
    #[serde(default)]
    pub camera: Camera,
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
    /// Draws the focus ring in the text color instead of the accent, so it stays visible on the accent's own fills
    /// and on every surface.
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
    /// Recent files of the current workspace. They live in the workspace manifest, not in `settings.json`.
    #[serde(skip)]
    pub recent: Vec<Recent>,
    /// Name of the SQL dialect new projects start with; `None` is the generic one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sql_dialect: Option<String>,
    /// Folder of the current workspace; `None` on the web, where the one workspace is virtual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub space: Option<PathBuf>,
    /// Folders of the workspaces opened so far, in the order they were first opened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spaces: Vec<PathBuf>,
    /// Name of the current workspace, read from its manifest.
    #[serde(skip)]
    pub space_name: String,
    /// True once a workspace manifest holds the recent files and the preferences.
    #[serde(skip)]
    pub space_ready: bool,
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
    /// Whether the side area is hidden. Not saved: every start opens with it closed.
    #[serde(skip)]
    pub side_hidden: bool,
    /// True when the tools float in a bar at the bottom of the canvas instead of the rail on the left.
    #[serde(default)]
    pub floating_tools: bool,
    /// Whether the frame rate and memory show in a corner of the window.
    #[serde(default)]
    pub frame_meter: bool,
    /// How the tool rail shows the tools.
    #[serde(default)]
    pub tool_rail: RailMode,
    /// Whether the project panel is hidden, open over the canvas or pinned beside the rail.
    #[serde(default)]
    pub project_panel: ProjectPanel,
    #[serde(default)]
    pub hide_minimap: bool,
    #[serde(default)]
    pub hide_pins: bool,
    /// False until the first-run setup is finished or skipped.
    #[serde(default)]
    pub onboarded: bool,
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
    /// What the export dialog starts with.
    #[serde(default)]
    pub export: ExportPrefs,
    #[serde(default)]
    pub presenter: PresenterPrefs,
    /// Ids of the icons placed last, newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_icons: Vec<String>,
    /// The version whose release notes were last offered, and whether they were looked at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_seen: Option<Seen>,
}

/// Export choices kept from one opening of the dialog to the next, and between sessions.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ExportPrefs {
    pub png: bool,
    pub transparent: bool,
    /// PNG pixels per diagram unit: 1, 2 or 3.
    pub scale: u8,
    pub embed: bool,
}

impl Default for ExportPrefs {
    fn default() -> Self {
        Self {
            png: true,
            transparent: false,
            scale: 2,
            embed: true,
        }
    }
}

/// The release notes offered last: for which version, since when, and whether they were opened.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub version: String,
    /// Seconds since the Unix epoch when this version first ran.
    pub since: u64,
    pub opened: bool,
}

/// How many recent icons the icon browser keeps.
pub const RECENT_ICONS: usize = 8;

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
    /// Writes `settings.json` and the workspace manifest. Failures are ignored: losing a preference must not
    /// interrupt work.
    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            store::write("settings.json", &text);
        }
        if self.space_ready {
            self.save_space();
        }
    }

    /// The preferences the current workspace keeps for itself.
    pub fn prefs(&self) -> SpacePrefs {
        SpacePrefs {
            dark: self.dark,
            theme: self.theme.clone(),
            family: self.family.clone(),
            mode: self.mode.clone(),
            accent: self.accent.clone(),
            sql_dialect: self.sql_dialect.clone(),
            language: self.language.clone(),
        }
    }

    fn apply_prefs(&mut self, prefs: SpacePrefs) {
        self.dark = prefs.dark;
        self.theme = prefs.theme;
        self.family = prefs.family;
        self.mode = prefs.mode;
        self.accent = prefs.accent;
        self.sql_dialect = prefs.sql_dialect;
        self.language = prefs.language;
    }

    fn manifest(&self) -> SpaceManifest {
        SpaceManifest {
            name: self.space_name.clone(),
            recent: self.recent.clone(),
            prefs: self.prefs(),
        }
    }

    /// Makes `manifest` the current workspace in `root`. A workspace that was just created starts with the
    /// preferences in use now; an existing one brings its own.
    fn activate(&mut self, root: Option<PathBuf>, mut manifest: SpaceManifest, created: bool) {
        if created {
            manifest.prefs = self.prefs();
        }
        self.apply_prefs(manifest.prefs);
        self.recent = manifest.recent;
        self.space_name = manifest.name;
        if let Some(root) = &root {
            space::register(&mut self.spaces, root);
        }
        self.space = root;
        self.space_ready = true;
        self.save();
    }

    /// The folder that holds the current workspace's library and templates, or `None` where the store holds them.
    pub fn space_dir(&self) -> Option<&Path> {
        self.space.as_deref()
    }
    /// Moves the icon `id` to the front of the recent icons and saves.
    pub fn push_recent_icon(&mut self, id: &str) {
        self.recent_icons.retain(|recent| recent != id);
        self.recent_icons.insert(0, id.to_string());
        self.recent_icons.truncate(RECENT_ICONS);
        self.save();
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
        self.recent.truncate(space::RECENT_LIMIT);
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
    open_as(format, &bytes, &name, path, next_id)
}

/// Reads `bytes` as `format` into documents, assigning ids from `next_id`; `name` names untitled documents and `path`
/// is where they came from, as in [`open_bytes`].
pub fn open_as(
    format: &dyn crate::formats::Format,
    bytes: &[u8],
    name: &str,
    path: Option<&Path>,
    next_id: &mut u64,
) -> Result<Vec<Document>> {
    let name = name.to_string();
    let opened = format.read(bytes, &name).map_err(|e| anyhow!("{e}"))?;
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
#[cfg(any(target_family = "wasm", test))]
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

/// The file text of `project` for the extension `ext`: the writer of that format, or the native one.
fn encode(project: &Project, diagram: &Diagram, ext: &str) -> Result<Vec<u8>> {
    crate::formats::registry()
        .writer(ext)
        .and_then(|f| f.write(project, diagram))
        .unwrap_or_else(|| {
            format::write(project)
                .map(String::into_bytes)
                .map_err(|e| e.to_string())
        })
        .map_err(|e| anyhow!("{e}"))
}

fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn save_with(doc: &mut Document, path: &Path, guarded: bool) -> Result<bool> {
    let project = doc.project();
    let text = encode(&project, &doc.diagram, &extension_of(path))?;
    #[cfg(not(target_family = "wasm"))]
    {
        let guard = guarded.then_some(&doc.disk);
        let backups = backups_dir();
        let written = replace_file(path, &text, guard, backups.as_deref(), || {})
            .map_err(|e| write_error(path, &e))?;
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

/// A copy of a document taken on the UI thread, to be written to its file elsewhere with [`SaveJob::run`].
///
/// Cloning the project costs a few milliseconds on a big one; serializing it costs ten times that.
#[cfg(not(target_family = "wasm"))]
pub struct SaveJob {
    id: u64,
    rev: u64,
    path: PathBuf,
    guarded: bool,
    project: Project,
    active_model: cardinal_core::project::ModelId,
    /// The diagram to write when the project has no model for the active one.
    orphan: Option<Diagram>,
    guard: Option<cardinal_core::disk::DiskWatch>,
    /// Where to keep the version this write replaces, resolved on the UI thread where tests point the store.
    backups: Option<PathBuf>,
}

/// The outcome of a [`SaveJob`], to be applied to the document it came from.
#[cfg(not(target_family = "wasm"))]
pub struct Saved {
    pub id: u64,
    pub rev: u64,
    pub path: PathBuf,
    /// Whether it was the unattended write of edits to the document's own file ([`write_back`]).
    pub guarded: bool,
    project: Project,
    pub result: Result<Replaced>,
}

#[cfg(not(target_family = "wasm"))]
impl SaveJob {
    /// Snapshots `doc` to be written to `path`; `guarded` has the same meaning as for [`write_back`].
    pub fn new(doc: &Document, path: &Path, guarded: bool) -> Self {
        let project = doc.project();
        let orphan = project
            .model(&doc.active_model)
            .is_none()
            .then(|| doc.diagram.clone());
        Self {
            id: doc.id,
            rev: doc.rev,
            path: path.to_path_buf(),
            guarded,
            project,
            active_model: doc.active_model.clone(),
            orphan,
            guard: guarded.then(|| doc.disk.clone()),
            backups: backups_dir(),
        }
    }

    /// Serializes the snapshot and writes it, atomically. Meant for a background thread.
    pub fn run(self) -> Saved {
        let result = self.write();
        Saved {
            id: self.id,
            rev: self.rev,
            path: self.path,
            guarded: self.guarded,
            project: self.project,
            result,
        }
    }

    fn write(&self) -> Result<Replaced> {
        let diagram = self
            .project
            .model(&self.active_model)
            .map(|model| &model.diagram)
            .or(self.orphan.as_ref())
            .ok_or_else(|| anyhow!("{}", tr!("files.nothing_recoverable")))?;
        let text = encode(&self.project, diagram, &extension_of(&self.path))?;
        replace_file(
            &self.path,
            &text,
            self.guard.as_ref(),
            self.backups.as_deref(),
            || {},
        )
        .map_err(|e| write_error(&self.path, &e))
    }
}

#[cfg(not(target_family = "wasm"))]
impl Saved {
    /// Records the write in `doc`, which may have been edited since the snapshot: it stays dirty then. Returns
    /// whether the file was replaced.
    pub fn apply(self, doc: &mut Document) -> bool {
        let Ok(Replaced::Done(own_stamp)) = self.result else {
            return false;
        };
        doc.disk.synced(own_stamp);
        doc.path = Some(self.path);
        doc.set_base(self.project);
        if doc.rev == self.rev {
            doc.dirty = false;
            clear_autosave(doc.id);
        }
        true
    }
}

/// What [`replace_file`] did.
#[cfg(not(target_family = "wasm"))]
pub enum Replaced {
    /// The file was replaced; carries the stamp of the content the app wrote.
    Done(Option<cardinal_core::disk::Stamp>),
    /// The guard found a foreign change, so the file was left alone.
    Skipped,
}

/// Writes `bytes` to a synced temporary sibling of `path` and renames it over `path` ([`atomic`]).
///
/// Returns the stamp of the file the app itself wrote, taken from the temporary file before the rename so a change
/// by another program right after the rename is not mistaken for the app's own. With a `guard`, the rename is
/// skipped ([`Replaced::Skipped`]) when `path` no longer has the stamp the guard knows. `before_rename` runs between the write
/// and that check, which is where a foreign write can land. With `backups`, the version the first overwrite of this
/// session replaces is kept there ([`keep_previous_once`]).
#[cfg(not(target_family = "wasm"))]
fn replace_file(
    path: &Path,
    bytes: &[u8],
    guard: Option<&cardinal_core::disk::DiskWatch>,
    backups: Option<&Path>,
    before_rename: impl FnOnce(),
) -> std::io::Result<Replaced> {
    let tmp = atomic::temp_sibling(path);
    let discard = || {
        // Only garbage once the write is abandoned; a leftover temporary file is replaced by the next write.
        std::fs::remove_file(&tmp).ok();
    };
    if let Err(error) = atomic::write_synced(&tmp, bytes) {
        discard();
        return Err(error);
    }
    let written = stamp(&tmp);
    before_rename();
    if guard.is_some_and(|watch| !watch.knows(stamp(path))) {
        discard();
        return Ok(Replaced::Skipped);
    }
    if let Some(backups) = backups {
        keep_previous_once(path, backups);
    }
    if let Err(error) = atomic::rename_over(&tmp, path) {
        discard();
        return Err(error);
    }
    Ok(Replaced::Done(written.or_else(|| stamp(path))))
}

/// The files whose previous version this session already kept.
#[cfg(not(target_family = "wasm"))]
static KEPT: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Keeps the version of `path` on disk in `backups`, once per file and session: the copy is the file as it was
/// before this session's edits, not the write-back from a few seconds ago.
#[cfg(not(target_family = "wasm"))]
fn keep_previous_once(path: &Path, backups: &Path) {
    let Ok(mut kept) = KEPT.lock() else {
        return;
    };
    if kept.iter().any(|known| known == path) {
        return;
    }
    // A failed copy does not stop the save, which replaces the file atomically anyway; the next save tries again.
    // A file that did not exist yet has nothing to keep, and its first save is kept by the next one.
    if let Ok(Some(_)) = atomic::keep_previous(path, backups) {
        kept.push(path.to_path_buf());
    }
}

/// Where the previous versions of saved files are kept: `backups` in the data folder. Tests that did not point the
/// store at their own folder keep none, so they never write into the user's.
#[cfg(not(target_family = "wasm"))]
pub fn backups_dir() -> Option<PathBuf> {
    #[cfg(test)]
    if !store::in_test_dir() {
        return None;
    }
    Some(store::data_dir().join("backups"))
}

/// The error of a failed write, translated, and saying so when another program holds the file open.
#[cfg(not(target_family = "wasm"))]
fn write_error(path: &Path, error: &std::io::Error) -> anyhow::Error {
    if atomic::is_locked(error) {
        anyhow!("{}", tr!("files.write_locked", path = path.display()))
    } else {
        anyhow!(
            "{}",
            tr!("files.write_failed", path = path.display(), error = error)
        )
    }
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

/// A copy of a document taken on the UI thread, to be stored in the autosave area elsewhere with [`AutosaveJob::run`].
pub struct AutosaveJob {
    id: u64,
    project: Project,
    meta: AutosaveMeta,
}

impl AutosaveJob {
    pub fn new(doc: &Document) -> Self {
        Self {
            id: doc.id,
            project: doc.project(),
            meta: AutosaveMeta {
                path: doc.path.clone(),
                source: doc.source.clone(),
            },
        }
    }

    /// Stores the copy. Silently skipped when serialization or storage fails.
    pub fn run(self) {
        let Ok(text) = format::write(&self.project) else {
            return;
        };
        store::write(&autosave_name(self.id, format::EXTENSION), &text);
        if let Ok(text) = serde_json::to_string(&self.meta) {
            store::write(&autosave_name(self.id, "json"), &text);
        }
    }
}

/// Stores a copy of the document and its path in the autosave area. Silently skipped when serialization or storage fails.
pub fn autosave(doc: &Document) {
    AutosaveJob::new(doc).run();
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
///
/// An autosave whose content its own file already holds is not unsaved work: it is deleted here instead of listed.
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
    #[cfg(not(target_family = "wasm"))]
    v.retain(|base| {
        if !matches_its_file(base) {
            return true;
        }
        store::remove(&autosaved_doc(base));
        store::remove(&format!("{base}.json"));
        false
    });
    v
}

/// Whether the autosave `base` belongs to a file that holds the same content, read and normalized the way a save
/// writes it.
#[cfg(not(target_family = "wasm"))]
fn matches_its_file(base: &str) -> bool {
    let Some(path) = store::read(&format!("{base}.json"))
        .and_then(|text| serde_json::from_str::<AutosaveMeta>(&text).ok())
        .and_then(|meta| meta.path)
    else {
        return false;
    };
    let Some(recovered) = store::read(&autosaved_doc(base)).and_then(|t| format::read(&t).ok())
    else {
        return false;
    };
    let recovered = Document::from_project(0, recovered).project();
    let on_disk = read_project(&path).ok();
    !atomic::recovered_unsaved(&recovered, on_disk.as_ref())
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
    // The browser has no folder to reveal.
    #[cfg(target_family = "wasm")]
    let _ = path;
}

/// Extension of draw.io files.
pub const DRAWIO_EXTENSION: &str = "drawio";

/// Extension of Visio drawings.
pub const VISIO_EXTENSION: &str = "vsdx";

/// Extension of PowerPoint presentations.
pub const POWERPOINT_EXTENSION: &str = "pptx";

/// Extension of Excalidraw scenes.
pub const EXCALIDRAW_EXTENSION: &str = "excalidraw";

pub use crate::formats::{drawio_project, drawio_text, excalidraw_project};

/// Workspace folders on the real file system.
#[cfg(not(target_family = "wasm"))]
struct DiskFiles;

#[cfg(not(target_family = "wasm"))]
impl SpaceFiles for DiskFiles {
    fn read(&self, path: &Path) -> std::io::Result<String> {
        std::fs::read_to_string(path)
    }
    fn write(&self, path: &Path, text: &str) -> std::io::Result<()> {
        atomic::write_atomic(path, text.as_bytes())
    }
    fn create_dir_all(&self, path: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(path)
    }
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
    fn copy(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::copy(from, to).map(|_| ())
    }
    fn remove(&self, path: &Path) -> std::io::Result<()> {
        std::fs::remove_file(path)
    }
    fn entries(&self, dir: &Path) -> std::io::Result<Vec<(PathBuf, bool)>> {
        Ok(std::fs::read_dir(dir)?
            .flatten()
            .map(|entry| {
                let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
                (entry.path(), folder)
            })
            .collect())
    }
}

/// The folder that holds the workspaces Cardinal creates. Tests get a folder of their own so they never touch the
/// user's Documents.
#[cfg(not(target_family = "wasm"))]
fn spaces_parent() -> PathBuf {
    #[cfg(test)]
    return std::env::temp_dir().join(format!("cardinal-test-spaces-{}", std::process::id()));
    #[cfg(not(test))]
    space::spaces_root(dirs::document_dir(), &store::data_dir())
}

/// Where the first workspace, named `name`, goes.
#[cfg(not(target_family = "wasm"))]
fn default_space_root(name: &str) -> PathBuf {
    spaces_parent().join(space::folder_name(name))
}

#[cfg(not(target_family = "wasm"))]
impl Settings {
    /// Opens the last workspace, or creates the first one named `default_name`. Returns what went wrong when the
    /// last workspace could not be opened; the default workspace is then tried instead.
    pub fn open_space(&mut self, default_name: &str) -> Option<SpaceError> {
        let fallback = default_space_root(default_name);
        let mut failure = None;
        if let Some(root) = self.space.clone() {
            match self.enter_space(&root, default_name) {
                Ok(()) => return None,
                Err(error) => failure = Some(error),
            }
        }
        match self.enter_space(&fallback, default_name) {
            Ok(()) => failure,
            Err(error) => Some(failure.unwrap_or(error)),
        }
    }

    /// Makes the workspace in `root` the current one. A folder with no manifest becomes a workspace named `name`.
    pub fn enter_space(&mut self, root: &Path, name: &str) -> Result<(), SpaceError> {
        let (manifest, created) = space::open_or_create(&DiskFiles, root, name)?;
        if self.space_ready {
            self.save();
        }
        self.activate(Some(root.to_path_buf()), manifest, created);
        Ok(())
    }

    /// Creates a workspace called `name` in its own folder among the others and makes it the current one.
    pub fn create_space(&mut self, name: &str) -> Result<(), SpaceError> {
        let parent = spaces_parent();
        let folder = space::unique_folder_name(&space::folder_name(name), |candidate| {
            parent.join(candidate).exists()
        });
        self.enter_space(&parent.join(folder), name.trim())
    }

    /// Renames the current workspace.
    pub fn rename_space(&mut self, name: &str) -> Result<(), SpaceError> {
        let name = name.trim();
        if let Some(root) = self.space.clone() {
            space::rename(&DiskFiles, &root, name)?;
        }
        self.space_name = name.to_string();
        self.save();
        Ok(())
    }

    /// Takes the workspace in `root` off the list; its folder and projects stay where they are. The one workspace
    /// left cannot be removed. Removing the current workspace switches to the first of the others.
    pub fn remove_space(&mut self, root: &Path, default_name: &str) -> Result<bool, SpaceError> {
        if self.spaces.len() < 2 {
            return Ok(false);
        }
        if self.space.as_deref() == Some(root) {
            let next = self.spaces.iter().find(|known| *known != root).cloned();
            if let Some(next) = next {
                self.enter_space(&next, default_name)?;
            }
        }
        Ok(space::unregister(&mut self.spaces, root))
    }

    /// Moves or copies the project file `project` into the workspace in `target`, which then lists it among its
    /// recent files. Returns the new path.
    pub fn transfer_project(
        &mut self,
        project: &Path,
        target: &Path,
        how: Transfer,
    ) -> Result<PathBuf, SpaceError> {
        let placed = space::transfer(&DiskFiles, project, target, how)?;
        let kind = self
            .recent
            .iter()
            .find(|recent| recent.path == project)
            .and_then(|recent| recent.kind);
        if how == Transfer::Move {
            self.recent.retain(|recent| recent.path != project);
        }
        let label = self.space_label(target);
        let (mut manifest, _) = space::open_or_create(&DiskFiles, target, &label)?;
        manifest.remember(Recent {
            path: placed.clone(),
            imported: false,
            kind,
        });
        space::save(&DiskFiles, target, &manifest)?;
        self.save();
        Ok(placed)
    }

    fn save_space(&self) {
        let Some(root) = &self.space else { return };
        // Best effort like the rest of the settings: a manifest that fails to save is not worth an interruption.
        space::save(&DiskFiles, root, &self.manifest()).ok();
    }

    /// Name shown for the workspace in `root`, read from its manifest.
    pub fn space_label(&self, root: &Path) -> String {
        if self.space.as_deref() == Some(root) {
            return self.space_name.clone();
        }
        DiskFiles
            .read(&root.join(space::MANIFEST_FILE))
            .ok()
            .and_then(|text| SpaceManifest::parse(&text).ok())
            .map(|manifest| manifest.name)
            .filter(|name| !name.trim().is_empty())
            .or_else(|| root.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default()
    }

    /// The workspace folders the title bar menu lists, as `(folder, name)`.
    pub fn space_list(&self) -> Vec<(PathBuf, String)> {
        space::menu_spaces(&self.spaces)
            .iter()
            .map(|root| (root.clone(), self.space_label(root)))
            .collect()
    }

    /// The elements of every project in the current workspace, and in its recent files.
    pub fn space_index(&self) -> impl FnOnce() -> Vec<space::Entry> + Send + 'static {
        let root = self.space.clone();
        let extra: Vec<PathBuf> = self.recent.iter().map(|r| r.path.clone()).collect();
        move || {
            root.map(|root| space::index(&DiskFiles, &root, &extra))
                .unwrap_or_default()
        }
    }
}

/// The key of the one virtual workspace of the web build.
#[cfg(target_family = "wasm")]
const WEB_SPACE_KEY: &str = "space.json";

#[cfg(target_family = "wasm")]
impl Settings {
    /// Opens the virtual workspace of the web build, creating it named `default_name`.
    pub fn open_space(&mut self, default_name: &str) -> Option<SpaceError> {
        let stored = store::read(WEB_SPACE_KEY).and_then(|text| SpaceManifest::parse(&text).ok());
        let created = stored.is_none();
        let manifest = stored.unwrap_or_else(|| SpaceManifest::new(default_name));
        self.activate(None, manifest, created);
        None
    }

    /// Renames the one workspace.
    pub fn rename_space(&mut self, name: &str) -> Result<(), SpaceError> {
        self.space_name = name.trim().to_string();
        self.save();
        Ok(())
    }

    fn save_space(&self) {
        if let Ok(text) = self.manifest().to_text() {
            store::write(WEB_SPACE_KEY, &text);
        }
    }

    /// The one workspace of the web build, as `(folder, name)`; it has no folder.
    pub fn space_list(&self) -> Vec<(PathBuf, String)> {
        vec![(PathBuf::new(), self.space_name.clone())]
    }

    /// The web build has no folders to read, so there is nothing to search.
    pub fn space_index(&self) -> impl FnOnce() -> Vec<space::Entry> + Send + 'static {
        Vec::new
    }
}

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
    fn bench_document() -> Document {
        let diagram = cardinal_interop::dsl::parse(
            "model logical \"m\"
table t { id: INT pk; name: TEXT; }
table u { id: INT pk; t_id: INT; }
",
        )
        .unwrap()
        .diagram;
        Document::new(3, diagram)
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn a_background_save_writes_the_bytes_of_the_synchronous_save() {
        let dir = std::env::temp_dir().join(format!("cardinal-bgsave-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut doc = bench_document();
        doc.touch();
        let background = dir.join("background.cardinal");
        let saved = SaveJob::new(&doc, &background, false).run();
        assert!(saved.apply(&mut doc));
        let direct = dir.join("direct.cardinal");
        save(&mut doc, &direct).unwrap();
        assert_eq!(
            std::fs::read(&background).unwrap(),
            std::fs::read(&direct).unwrap()
        );
        assert_eq!(
            std::fs::read_to_string(&direct).unwrap(),
            format::write(&doc.project()).unwrap()
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn a_background_save_cleans_the_document_only_if_it_was_not_edited_meanwhile() {
        let dir = std::env::temp_dir().join(format!("cardinal-bgrev-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.cardinal");
        let mut doc = bench_document();
        doc.touch();
        let job = SaveJob::new(&doc, &path, false);
        doc.touch();
        assert!(job.run().apply(&mut doc));
        assert!(doc.dirty, "an edit made during the save is not saved yet");
        assert_eq!(doc.path.as_deref(), Some(path.as_path()));
        let job = SaveJob::new(&doc, &path, false);
        assert!(job.run().apply(&mut doc));
        assert!(!doc.dirty);
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn a_failed_background_save_leaves_the_document_dirty() {
        let path = std::env::temp_dir()
            .join("cardinal-no-such-dir")
            .join("a.cardinal");
        let mut doc = bench_document();
        doc.touch();
        let saved = SaveJob::new(&doc, &path, false).run();
        assert!(saved.result.is_err());
        assert!(!saved.apply(&mut doc));
        assert!(doc.dirty);
        assert!(doc.path.is_none());
    }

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

    #[cfg(not(target_family = "wasm"))]
    fn recovery_case(name: &str) -> (PathBuf, PathBuf, Document) {
        let dir = std::env::temp_dir().join(format!("cardinal-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        store::use_test_dir(dir.join("data"));
        let path = dir.join("Biblioteca.cardinal");
        let mut doc = Document::blank(21, cardinal_core::DiagramKind::Conceptual, 1);
        save(&mut doc, &path).unwrap();
        (dir, path, doc)
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn an_autosave_its_file_already_holds_is_not_recovered() {
        let (dir, _path, doc) = recovery_case("recover-same");
        autosave(&doc);
        assert!(recoverable().is_empty(), "the file holds that work already");
        assert!(!autosaved(doc.id), "the redundant autosave is deleted");
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn an_autosave_with_edits_its_file_lacks_is_recovered_unsaved() {
        let (dir, _path, mut doc) = recovery_case("recover-edited");
        doc.diagram.name = "Biblioteca 2".to_string();
        autosave(&doc);
        let mut next_id = 0;
        let docs = recover(&mut next_id);
        assert_eq!(docs.len(), 1);
        assert!(docs[0].dirty);
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn the_first_save_over_a_file_keeps_its_previous_version() {
        let (dir, path, mut doc) = recovery_case("backup");
        let before = std::fs::read(&path).unwrap();
        doc.diagram.name = "Biblioteca 2".to_string();
        save(&mut doc, &path).unwrap();
        let backups = backups_dir().unwrap();
        let kept = backups.join(atomic::backup_name(&path));
        assert_eq!(std::fs::read(&kept).unwrap(), before);
        doc.diagram.name = "Biblioteca 3".to_string();
        save(&mut doc, &path).unwrap();
        assert_eq!(
            std::fs::read(&kept).unwrap(),
            before,
            "the copy stays the file as it was before this session"
        );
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
        let outcome = replace_file(&path, b"the app's version", Some(&doc.disk), None, || {
            std::fs::write(&path, &foreign).unwrap();
        })
        .unwrap();
        let on_disk = std::fs::read(&path).unwrap();
        let tmp_left = atomic::temp_sibling(&path).exists();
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

    /// A settings store and a folder for workspaces that belong to one test.
    #[cfg(not(target_family = "wasm"))]
    fn space_sandbox(name: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("cardinal-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&base).ok();
        store::use_test_dir(base.join("data"));
        base
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn the_first_launch_creates_the_default_workspace_and_the_next_reopens_it() {
        let base = space_sandbox("first-use");
        std::fs::remove_dir_all(default_space_root("Meu workspace")).ok();
        let mut settings = Settings::load();
        assert!(settings.open_space("Meu workspace").is_none());
        assert_eq!(settings.space_name, "Meu workspace");
        let root = settings.space.clone().unwrap();
        assert_eq!(root, spaces_parent().join("Meu workspace"));
        assert!(root.join(space::MANIFEST_FILE).is_file());
        let mut again = Settings::load();
        assert!(again.open_space("Other").is_none());
        assert_eq!(again.space.as_deref(), Some(root.as_path()));
        assert_eq!(again.space_name, "Meu workspace");
        assert!(again.create_space("Faculdade").is_ok());
        assert_eq!(
            again.space.as_deref(),
            Some(spaces_parent().join("Faculdade").as_path())
        );
        std::fs::remove_dir_all(base).ok();
        std::fs::remove_dir_all(root).ok();
        std::fs::remove_dir_all(spaces_parent().join("Faculdade")).ok();
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn the_app_reopens_the_workspace_it_was_left_in() {
        let base = space_sandbox("reopen");
        let mut settings = Settings::load();
        settings.enter_space(&base.join("a"), "A").unwrap();
        settings.enter_space(&base.join("b"), "B").unwrap();
        let mut next = Settings::load();
        assert!(next.open_space("x").is_none());
        assert_eq!(next.space_name, "B");
        assert_eq!(next.spaces, [base.join("a"), base.join("b")]);
        std::fs::remove_dir_all(base).ok();
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn preferences_and_recents_follow_the_workspace() {
        let base = space_sandbox("prefs");
        let mut settings = Settings::default();
        settings.enter_space(&base.join("work"), "Work").unwrap();
        settings.sql_dialect = Some("postgresql".into());
        settings.accent = Some("teal".into());
        settings.push_recent(
            &base.join("erp.cardinal"),
            false,
            cardinal_core::DiagramKind::Logical,
        );
        settings.enter_space(&base.join("home"), "Home").unwrap();
        assert_eq!(
            settings.sql_dialect.as_deref(),
            Some("postgresql"),
            "a new one starts from the current"
        );
        assert!(settings.recent.is_empty());
        settings.sql_dialect = Some("sqlite".into());
        settings.accent = None;
        settings.save();
        settings.enter_space(&base.join("work"), "x").unwrap();
        assert_eq!(settings.sql_dialect.as_deref(), Some("postgresql"));
        assert_eq!(settings.accent.as_deref(), Some("teal"));
        assert_eq!(settings.recent.len(), 1);
        settings.enter_space(&base.join("home"), "x").unwrap();
        assert_eq!(settings.sql_dialect.as_deref(), Some("sqlite"));
        assert_eq!(settings.accent, None);
        std::fs::remove_dir_all(base).ok();
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn a_project_moves_or_copies_to_another_workspace_with_its_recent_entry() {
        let base = space_sandbox("transfer");
        let mut settings = Settings::default();
        settings.enter_space(&base.join("home"), "Home").unwrap();
        settings.enter_space(&base.join("work"), "Work").unwrap();
        settings.enter_space(&base.join("home"), "Home").unwrap();
        let project = base.join("erp.cardinal");
        std::fs::write(&project, "{}").unwrap();
        settings.push_recent(&project, false, cardinal_core::DiagramKind::Logical);
        let work = base.join("work");
        let copy = settings
            .transfer_project(&project, &work, space::Transfer::Copy)
            .unwrap();
        assert!(project.is_file() && copy.is_file());
        assert_eq!(
            settings.recent.len(),
            1,
            "the copy stays out of this workspace's list"
        );
        let moved = settings
            .transfer_project(&project, &work, space::Transfer::Move)
            .unwrap();
        assert!(!project.exists() && moved.is_file());
        assert!(settings.recent.is_empty());
        settings.enter_space(&work, "Work").unwrap();
        assert_eq!(settings.recent.len(), 2);
        assert_eq!(settings.recent[0].path, moved);
        assert_eq!(
            settings.recent[0].kind,
            Some(cardinal_core::DiagramKind::Logical)
        );
        std::fs::remove_dir_all(base).ok();
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn removing_a_workspace_keeps_its_folder_and_never_the_last_one() {
        let base = space_sandbox("remove");
        let mut settings = Settings::default();
        settings.enter_space(&base.join("a"), "A").unwrap();
        settings.enter_space(&base.join("b"), "B").unwrap();
        assert!(settings.remove_space(&base.join("b"), "x").unwrap());
        assert_eq!(
            settings.space_name, "A",
            "removing the current one moves to another"
        );
        assert!(base.join("b").join(space::MANIFEST_FILE).is_file());
        assert!(!settings.remove_space(&base.join("a"), "x").unwrap());
        assert_eq!(settings.spaces, [base.join("a")]);
        settings.rename_space("  Casa ").unwrap();
        assert_eq!(settings.space_label(&base.join("a")), "Casa");
        std::fs::remove_dir_all(base).ok();
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn each_workspace_keeps_its_own_library_and_templates() {
        let base = space_sandbox("library");
        let mut settings = Settings::default();
        settings.enter_space(&base.join("a"), "A").unwrap();
        settings.enter_space(&base.join("b"), "B").unwrap();
        crate::templates::mine::save(
            settings.space_dir(),
            &[crate::templates::mine::Mine {
                name: "x".into(),
                diagram: crate::templates::Template::ALL[0].build(),
            }],
        )
        .unwrap();
        assert_eq!(crate::templates::mine::load(settings.space_dir()).len(), 1);
        assert!(crate::templates::mine::load(Some(&base.join("a"))).is_empty());
        assert!(base.join("b").join(space::TEMPLATES_FILE).is_file());
        std::fs::remove_dir_all(base).ok();
    }
}
