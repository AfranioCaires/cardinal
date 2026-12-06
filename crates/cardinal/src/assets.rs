//! Embedded resources served to GPUI through [`AppAssets`].
//!
//! The interface icons are Kubai Icons (line style) from `assets/ui-icons`, served at the
//! `icons/<name>.svg` paths that `gpui_kit_assets::IconName` and `gpui_component` request.
//! Database brand logos in `assets/brands` are embedded here directly.
//! An icon missing from the `ui_icons!` table fails to load at run time without an error.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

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
    "arrow-left" => "arrow-left",
    "arrow-right" => "arrow-right",
    "arrow-up" => "arrow-up",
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

/// GPUI [`AssetSource`] that resolves brand logos first, then the interface icons.
/// A path that none of them know yields `Ok(None)`.
pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = BRANDS.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        let icon = ICONS.iter().find(|(p, _)| *p == path);
        Ok(icon.map(|(_, bytes)| Cow::Borrowed(*bytes)))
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
        Ok(out)
    }
}
