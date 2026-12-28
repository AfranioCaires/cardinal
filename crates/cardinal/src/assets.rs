//! Embedded resources served to GPUI through [`AppAssets`].
//!
//! The interface icons are Kubai Icons (line style) from `assets/ui-icons`, served at the
//! `icons/<name>.svg` paths that `gpui_kit_assets::IconName` and `gpui_component` request.
//! Database brand logos in `assets/brands` are embedded here directly.
//! An icon missing from the `ui_icons!` table fails to load at run time without an error.
//!
//! Every icon is served optically normalized (see [`Optics`]): scaled and recentred inside its own view box so that
//! it looks as large as the rest of its set. The same icon under [`RAW`] is served as drawn, for the helpers in
//! `ui` that apply the optics themselves in whole pixels.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

#[cfg(test)]
mod measure;
mod optics;

/// The prefix of an icon's path that serves it as drawn, without its [`Optics`].
pub const RAW: &str = "raw/";

/// How to draw one icon so it looks as large as the rest of its set: a scale for its size and the shift, in
/// fractions of its size, that puts the centre of its ink on the centre of its box. `assets::measure` derives
/// them from the ink of each icon and writes them to `assets/optics.rs`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Optics {
    pub scale: f32,
    pub dx: f32,
    pub dy: f32,
}

/// An icon placed in its slot: the side to draw it at and the shift from the slot's centre, in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fitted {
    pub side: f32,
    pub dx: f32,
    pub dy: f32,
}

impl Optics {
    /// Draws the icon as drawn.
    pub const NONE: Optics = Optics {
        scale: 1.0,
        dx: 0.0,
        dy: 0.0,
    };

    /// The icon in a square slot of `slot` pixels. The side keeps the slot's parity, so the icon centres on whole
    /// pixels.
    pub fn fit(self, slot: f32) -> Fitted {
        let side = slot + 2.0 * ((slot * self.scale - slot) / 2.0).round();
        Fitted {
            side,
            dx: (self.dx * side).round(),
            dy: (self.dy * side).round(),
        }
    }
}

/// The optics of the icon at `key`: an asset path such as `icons/x.svg`, `services/<id>` for a service icon or
/// `tools/<name>` for a rail glyph. An unmeasured key draws as drawn.
pub fn optics(key: &str) -> Optics {
    optics::TABLE
        .binary_search_by(|(k, ..)| (*k).cmp(key))
        .ok()
        .and_then(|i| optics::TABLE.get(i))
        .map_or(Optics::NONE, |&(_, scale, dx, dy)| Optics { scale, dx, dy })
}

/// The path that serves the icon at `path` as drawn.
pub fn raw_path(path: &str) -> SharedString {
    SharedString::from(format!("{RAW}{path}"))
}

/// `svg` with its content scaled by `optics` around the centre of its view box and shifted by its offset, or `None`
/// when it has no view box to scale in.
fn optical_svg(svg: &[u8], optics: Optics) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(svg).ok()?;
    let start = text.find("<svg")?;
    let open_end = start + text.get(start..)?.find('>')? + 1;
    let close = text.rfind("</svg>")?;
    let tag = text.get(start..open_end)?;
    let view = tag.split("viewBox=\"").nth(1)?.split('"').next()?;
    let numbers: Vec<f32> = view
        .split([' ', ','])
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect();
    let &[x, y, w, h] = numbers.as_slice() else {
        return None;
    };
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (ink_x, ink_y) = (cx - optics.dx * w, cy - optics.dy * h);
    let transform = format!(
        "translate({cx} {cy}) scale({}) translate({} {})",
        optics.scale, -ink_x, -ink_y
    );
    let mut out = String::with_capacity(text.len() + 64);
    out.push_str(text.get(..open_end)?);
    out.push_str(&format!("<g transform=\"{transform}\">"));
    out.push_str(text.get(open_end..close)?);
    out.push_str("</g>");
    out.push_str(text.get(close..)?);
    Some(out.into_bytes())
}

macro_rules! ui_icons {
    ($($path:literal => $file:literal),* $(,)?) => {
        const ICONS: &[(&str, &[u8])] = &[
            $((
                concat!("icons/", $path, ".svg"),
                include_bytes!(concat!("../assets/ui-icons/", $file, ".svg")),
            )),*
        ];
    };
}

ui_icons! {
    "a-arrow-down" => "a-arrow-down",
    "a-arrow-up" => "a-arrow-up",
    "a-large-small" => "text-size",
    "accessibility" => "accessibility",
    "app-window" => "app-window",
    "arrow-down" => "arrow-down",
    "arrow-down-left" => "arrow-down-left",
    "arrow-down-right" => "arrow-down-right",
    "arrow-left" => "arrow-left",
    "arrow-right" => "arrow-right",
    "arrow-up" => "arrow-up",
    "arrow-up-left" => "arrow-up-left",
    "arrow-up-right" => "arrow-up-right",
    "asterisk" => "asterisk",
    "ban" => "ban",
    "baseline" => "baseline",
    "battery" => "battery",
    "battery-charging" => "battery-charging",
    "battery-full" => "battery",
    "battery-low" => "battery-low",
    "battery-medium" => "battery-medium",
    "battery-warning" => "battery-low",
    "bell" => "bell",
    "bold" => "bold",
    "book-open" => "book-open",
    "bookmark-plus" => "bookmark-plus",
    "bot" => "bot",
    "boxes" => "blocks",
    "brush" => "paintbrush",
    "building-2" => "building",
    "calendar" => "calendar",
    "case-sensitive" => "case-sensitive",
    "chart-pie" => "chart-pie",
    "check" => "check",
    "chevron-down" => "chevron-down",
    "chevron-left" => "chevron-left",
    "chevron-right" => "chevron-right",
    "chevron-up" => "chevron-up",
    "chevrons-up-down" => "chevrons-up-down",
    "circle-alert" => "circle-alert",
    "circle-check" => "circle-check",
    "circle-user" => "user-round",
    "circle-x" => "circle-x",
    "clock" => "clock",
    "close" => "x",
    "code" => "square-code",
    "contrast" => "contrast",
    "copy" => "copy",
    "cpu" => "cpu",
    "cylinder" => "cylinder",
    "dash" => "minus",
    "database" => "database",
    "delete" => "delete",
    "download" => "download",
    "ellipsis" => "more-horizontal",
    "ellipsis-vertical" => "more-vertical",
    "external-link" => "external-link",
    "eye" => "eye",
    "eye-off" => "eye-off",
    "file" => "file",
    "file-code" => "file-code",
    "file-text" => "file-text",
    "files" => "files",
    "folder" => "folder",
    "folder-closed" => "folder",
    "folder-open" => "folder-open",
    "frame" => "frame",
    "gallery-vertical-end" => "gallery-vertical-end",
    "git-fork" => "git-fork",
    "github" => "git-branch",
    "globe" => "globe",
    "grid-3x3" => "grid-3x3",
    "hard-drive" => "hard-drive",
    "heading-1" => "heading-1",
    "heading-2" => "heading-2",
    "heading-3" => "heading-3",
    "heart" => "heart",
    "heart-off" => "heart",
    "highlighter" => "highlighter",
    "house" => "home",
    "image" => "image",
    "image-plus" => "image-plus",
    "inbox" => "inbox",
    "info" => "info",
    "inspector" => "inspect",
    "italic" => "italic",
    "kanban" => "kanban",
    "keyboard" => "keyboard",
    "languages" => "languages",
    "layers" => "layers",
    "layout-dashboard" => "layout-dashboard",
    "layout-grid" => "layout-grid",
    "list" => "list",
    "list-ordered" => "list-ordered",
    "loader" => "loader",
    "loader-circle" => "loader-circle",
    "lock" => "lock",
    "lock-open" => "lock-open",
    "magnet" => "magnet",
    "map" => "map",
    "maximize" => "maximize",
    "memory-stick" => "memory-stick",
    "menu" => "menu",
    "message-square" => "message-square",
    "mic" => "mic",
    "minimize" => "minimize",
    "minus" => "minus",
    "moon" => "moon",
    "network" => "network",
    "palette" => "palette",
    "panel-bottom" => "panel-bottom",
    "panel-bottom-open" => "panel-bottom-open",
    "panel-left" => "sidebar",
    "panel-left-close" => "panel-left-close",
    "panel-left-open" => "panel-left-open",
    "panel-right" => "panel-right",
    "panel-right-close" => "panel-right-close",
    "panel-right-open" => "panel-right-open",
    "pause" => "pause",
    "pencil" => "pencil",
    "pin" => "pin",
    "play" => "play",
    "plus" => "plus",
    "redo" => "redo",
    "redo-2" => "redo-2",
    "refresh-cw" => "sync",
    "remove-formatting" => "remove-formatting",
    "replace" => "replace",
    "resize-corner" => "move-diagonal",
    "rotate-cw" => "rotate-cw",
    "scan-eye" => "scan-eye",
    "search" => "search",
    "separator-horizontal" => "separator-horizontal",
    "server" => "server",
    "settings" => "settings",
    "settings-2" => "sliders",
    "shapes" => "shapes",
    "share" => "share",
    "shield-check" => "shield-check",
    "sliders-horizontal" => "sliders",
    "sort-ascending" => "arrow-down-a-z",
    "sort-descending" => "arrow-down-z-a",
    "square" => "square",
    "square-code" => "square-code",
    "square-split-vertical" => "square-split-vertical",
    "square-terminal" => "square-terminal",
    "star" => "star",
    "star-fill" => "star-fill",
    "star-off" => "star-off",
    "strikethrough" => "strikethrough",
    "sun" => "sun",
    "table" => "table",
    "table-of-contents" => "table-of-contents",
    "text-align-center" => "align-center",
    "text-align-end" => "align-right",
    "text-align-justify" => "align-justify",
    "text-align-start" => "align-left",
    "text-quote" => "text-quote",
    "text-wrap" => "wrap-text",
    "thumbs-down" => "thumbs-down",
    "thumbs-up" => "thumbs-up",
    "trash" => "trash",
    "triangle-alert" => "triangle-alert",
    "underline" => "underline",
    "undo" => "undo",
    "undo-2" => "undo-2",
    "upload" => "upload",
    "user" => "user",
    "window-close" => "x",
    "window-maximize" => "square",
    "window-minimize" => "minus",
    "window-restore" => "copy",
    "workflow" => "workflow",
    "x" => "x",
}

const BRANDS: &[(&str, &[u8])] = &[
    (
        "brands/postgresql.svg",
        include_bytes!("../assets/brands/postgresql.svg"),
    ),
    (
        "brands/mysql.svg",
        include_bytes!("../assets/brands/mysql.svg"),
    ),
    (
        "brands/sqlite.svg",
        include_bytes!("../assets/brands/sqlite.svg"),
    ),
    (
        "brands/prisma.svg",
        include_bytes!("../assets/brands/prisma.svg"),
    ),
];

// Lucide icons, from the kit, that the code names and Kubai lacks. They are served restroked to Kubai's 1.5 units
// (Lucide draws 2) so they weigh what the rest of the set weighs.
gpui_kit_assets::icon_assets!(
    Lucide,
    [
        ArrowDownNarrowWide,
        BringToFront,
        Crosshair,
        FilePlus,
        Heading,
        Link,
        Presentation,
        Quote,
        RotateCcw,
        RotateCcwSquare,
        SendToBack,
        Unlink,
        ZoomIn,
        ZoomOut,
    ]
);

macro_rules! phone_icons {
    ($($name:literal),* $(,)?) => {
        /// The phone app's own icons, drawn at the size of the slot their screens give them.
        const PHONE: &[(&str, &[u8])] = &[
            $((
                concat!("phone/", $name, ".svg"),
                include_bytes!(concat!("../assets/phone-icons/", $name, ".svg")),
            )),*
        ];
    };
}

phone_icons! {
    "align-center",
    "align-left",
    "align-right",
    "line-dashed",
    "line-dotted",
    "line-solid",
    "link",
    "lock",
    "select",
    "shape",
    "text",
    "to-back",
    "to-front",
    "unlock",
}

/// The SVG served at `path` as drawn, without its optics.
fn source(path: &str) -> Option<Cow<'static, [u8]>> {
    if let Some(&(_, bytes)) = BRANDS
        .iter()
        .chain(ICONS)
        .chain(PHONE)
        .find(|(p, _)| *p == path)
    {
        return Some(Cow::Borrowed(bytes));
    }
    let bytes = Lucide.load(path).ok()??;
    let text = std::str::from_utf8(&bytes).ok()?;
    Some(Cow::Owned(
        text.replace("stroke-width=\"2\"", "stroke-width=\"1.5\"")
            .into_bytes(),
    ))
}

/// GPUI [`AssetSource`] that resolves brand logos first, then the interface icons.
/// A path that none of them know yields `Ok(None)`.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let (raw, path) = match path.strip_prefix(RAW) {
            Some(path) => (true, path),
            None => (false, path),
        };
        let Some(bytes) = source(path) else {
            return Ok(None);
        };
        let optics = optics(path);
        if raw || optics == Optics::NONE {
            return Ok(Some(bytes));
        }
        Ok(Some(optical_svg(&bytes, optics).map_or(bytes, Cow::Owned)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut out: Vec<SharedString> = BRANDS
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| (*p).into())
            .collect();
        out.extend(
            ICONS
                .iter()
                .filter(|(p, _)| p.starts_with(path))
                .map(|(p, _)| SharedString::from(*p)),
        );
        out.extend(Lucide.list(path)?);
        Ok(out)
    }
}
