//! User preferences and the types they are made of.
//!
//! [`Settings`] persists through [`store`] as `settings.json`; what belongs to the current workspace is written to its
//! manifest too (see [`crate::io`]).

use std::path::{Path, PathBuf};

use cardinal_core::space::{self, Recent, SpacePrefs};
use cardinal_i18n::tr;
use serde::{Deserialize, Serialize};

use crate::store;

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
    /// How many times larger the whole interface is drawn than the system's scale; `None` is the system's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface_zoom: Option<f32>,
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

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn background_is_saved_in_english() {
        let plain: Settings = serde_json::from_str(r#"{"background":"plain"}"#).unwrap();
        assert_eq!(plain.background, Background::Plain);
        let json = serde_json::to_string(&Background::Dots).unwrap();
        assert_eq!(json, "\"dots\"");
    }
}
