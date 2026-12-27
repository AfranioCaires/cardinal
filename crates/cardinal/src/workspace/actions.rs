//! Keyboard shortcuts: one table maps each key to the [`Cmd`] it runs, and the gpui actions, their bindings,
//! the wiring to [`Workspace::run_cmd`] and the shortcut hints shown in menus and the palette all come from it.
//!
//! Bindings live in key contexts. `Workspace` shortcuts work anywhere in the window; `Canvas` shortcuts apply only
//! while the canvas has focus, so text fields keep their own editing keys.
use cardinal_core::{DiagramKind, Flag};
use cardinal_i18n::tr;
use gpui::{actions, App, Context, InteractiveElement, KeyBinding};

use super::Workspace;
use crate::commands::Cmd;
use crate::panels::side::Side;
use crate::paper::text::PaperStyle;

/// The group a shortcut is listed under in the settings, in the order shown.
#[derive(Clone, Copy, PartialEq)]
pub enum Area {
    General,
    Editing,
    Canvas,
    Document,
    Presentation,
}

impl Area {
    pub const ALL: [Self; 5] = [
        Self::General,
        Self::Editing,
        Self::Canvas,
        Self::Document,
        Self::Presentation,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => tr!("settings.keys.general"),
            Self::Editing => tr!("settings.keys.editing"),
            Self::Canvas => tr!("settings.keys.canvas"),
            Self::Document => tr!("settings.keys.document"),
            Self::Presentation => tr!("settings.keys.presentation"),
        }
    }
}

macro_rules! keymap {
    ($($action:ident => $cmd:expr, $area:ident, $label:expr, [$(($key:literal, $ctx:literal)),+ $(,)?];)*) => {
        actions!(cardinal, [$($action),*]);

        /// Registers every key binding with the application.
        pub fn bind_keys(cx: &mut App) {
            cx.bind_keys(
                [$($(bound($key).then(|| KeyBinding::new($key, $action, Some($ctx)))),+),*]
                    .into_iter()
                    .flatten(),
            );
        }

        /// Attaches an action handler for each shortcut to `el`, which must be the workspace root element.
        pub fn wire<E: InteractiveElement>(el: E, cx: &mut Context<Workspace>) -> E {
            $(let el = el.on_action(cx.listener(|this, _: &$action, window, cx| this.run_cmd($cmd, window, cx)));)*
            el
        }

        /// Keeps the canvas shortcuts from acting on the diagram while a text editor drawn over the canvas, `el`,
        /// has focus. Text fields handle undo, the clipboard and select all themselves; this swallows the rest.
        pub fn shield_canvas_keys<E: InteractiveElement>(el: E) -> E {
            $(let el = if [$($ctx),+].iter().all(|c| *c != "Workspace") && !text_field_key(&$cmd) {
                el.on_action(|_: &$action, _, _| {})
            } else {
                el
            };)*
            el
        }

        /// Every command with a shortcut, with its first key.
        fn table() -> Vec<(Cmd, &'static str)> {
            vec![$(($cmd, [$($key),+][0])),*]
        }

        /// Every bound action, in table order: its area, its name and its first key as [`hint`] spells it.
        pub fn listing() -> Vec<(Area, String, String)> {
            vec![$((Area::$area, $label, shown([$($key),+][0]))),*]
        }
    };
}

/// Whether `key` is bound here. In a browser the page zoom keys stay the browser's: taking them would stop anyone
/// from enlarging the interface.
fn bound(key: &str) -> bool {
    !cfg!(target_family = "wasm") || !matches!(key, "ctrl-=" | "ctrl-+" | "ctrl--" | "ctrl-0")
}

fn text_field_key(cmd: &Cmd) -> bool {
    matches!(
        cmd,
        Cmd::Undo | Cmd::Redo | Cmd::Copy | Cmd::Cut | Cmd::SelectAll
    )
}

keymap! {
    NewConceptual => Cmd::New(DiagramKind::Conceptual), General, tr!("palette.new_diagram_kind", kind = DiagramKind::Conceptual.label()), [("ctrl-n", "Workspace")];
    NewLogical => Cmd::New(DiagramKind::Logical), General, tr!("palette.new_diagram_kind", kind = DiagramKind::Logical.label()), [("ctrl-shift-n", "Workspace")];
    OpenFile => Cmd::Open, General, tr!("settings.keys.open").to_string(), [("ctrl-o", "Workspace")];
    Save => Cmd::Save, General, tr!("settings.keys.save").to_string(), [("ctrl-s", "Workspace")];
    SaveAs => Cmd::SaveAs, General, tr!("menu.save_as").to_string(), [("ctrl-shift-s", "Workspace")];
    CloseTab => Cmd::Close, General, tr!("menu.close_tab").to_string(), [("ctrl-w", "Workspace")];
    Undo => Cmd::Undo, Editing, tr!("settings.keys.undo").to_string(), [("ctrl-z", "Canvas"), ("ctrl-z", "Paper"), ("ctrl-z", "Slides")];
    Redo => Cmd::Redo, Editing, tr!("settings.keys.redo").to_string(), [("ctrl-y", "Canvas"), ("ctrl-shift-z", "Canvas"), ("ctrl-y", "Paper"), ("ctrl-shift-z", "Paper"), ("ctrl-y", "Slides"), ("ctrl-shift-z", "Slides")];
    CopySel => Cmd::Copy, Editing, tr!("settings.keys.copy").to_string(), [("ctrl-c", "Canvas"), ("ctrl-c", "Paper")];
    CutSel => Cmd::Cut, Editing, tr!("menu.cut").to_string(), [("ctrl-x", "Canvas"), ("ctrl-x", "Paper")];
    // Workspace-wide so a schema can be pasted on the start screen; text fields keep their own Ctrl+V (deeper contexts win).
    PasteSel => Cmd::Paste, Editing, tr!("settings.keys.paste").to_string(), [("ctrl-v", "Workspace")];
    Duplicate => Cmd::Duplicate, Editing, tr!("settings.keys.duplicate").to_string(), [("ctrl-d", "Canvas")];
    CopyStyle => Cmd::CopyStyle(None), Editing, tr!("menu.copy_style").to_string(), [("ctrl-shift-c", "Canvas")];
    PasteStyle => Cmd::PasteStyle, Editing, tr!("menu.paste_style").to_string(), [("ctrl-shift-v", "Canvas")];
    PastePlain => Cmd::PastePlain, Document, tr!("settings.keys.paste_plain").to_string(), [("ctrl-shift-v", "Paper")];
    Indent => Cmd::Indent(false), Document, tr!("settings.keys.indent").to_string(), [("tab", "Paper")];
    Outdent => Cmd::Indent(true), Document, tr!("settings.keys.outdent").to_string(), [("shift-tab", "Paper")];
    LockSel => Cmd::Lock, Editing, tr!("menu.lock").to_string(), [("ctrl-alt-l", "Canvas")];
    GroupSel => Cmd::Group, Editing, tr!("menu.group").to_string(), [("ctrl-g", "Canvas")];
    UngroupSel => Cmd::Ungroup, Editing, tr!("menu.ungroup").to_string(), [("ctrl-shift-u", "Canvas")];
    SelectAll => Cmd::SelectAll, Editing, tr!("menu.select_all").to_string(), [("ctrl-a", "Canvas"), ("ctrl-a", "Paper")];
    DeleteSel => Cmd::Delete, Editing, tr!("settings.keys.delete").to_string(), [("delete", "Canvas"), ("backspace", "Canvas")];
    ZoomIn => Cmd::ZoomIn, Canvas, tr!("settings.keys.zoom_in").to_string(), [("=", "Canvas"), ("+", "Canvas")];
    ZoomOut => Cmd::ZoomOut, Canvas, tr!("settings.keys.zoom_out").to_string(), [("-", "Canvas")];
    ZoomFit => Cmd::Fit, Canvas, tr!("settings.keys.fit").to_string(), [("shift-1", "Canvas")];
    ZoomReset => Cmd::ZoomReset, Canvas, tr!("settings.keys.zoom_reset").to_string(), [("shift-0", "Canvas")];
    InterfaceBigger => Cmd::InterfaceZoom(Some(true)), General, tr!("settings.keys.interface_bigger").to_string(), [("ctrl-=", "Workspace"), ("ctrl-+", "Workspace")];
    InterfaceSmaller => Cmd::InterfaceZoom(Some(false)), General, tr!("settings.keys.interface_smaller").to_string(), [("ctrl--", "Workspace")];
    InterfaceActual => Cmd::InterfaceZoom(None), General, tr!("settings.keys.interface_actual").to_string(), [("ctrl-0", "Workspace")];
    Organize => Cmd::Organize, Canvas, tr!("menu.organize").to_string(), [("ctrl-l", "Workspace")];
    Tidy => Cmd::Tidy, Canvas, tr!("settings.keys.tidy").to_string(), [("ctrl-shift-l", "Workspace")];
    Palette => Cmd::Palette, General, tr!("settings.keys.palette").to_string(), [("ctrl-k", "Workspace"), ("ctrl-shift-p", "Workspace")];
    OpenSettings => Cmd::Settings, General, tr!("palette.settings").to_string(), [("ctrl-,", "Workspace")];
    AppMenu => Cmd::AppMenu, General, tr!("settings.keys.menu").to_string(), [("f10", "Workspace")];
    Find => Cmd::Find(false), General, tr!("settings.keys.find").to_string(), [("ctrl-f", "Workspace")];
    Replace => Cmd::Find(true), General, tr!("palette.find_replace").to_string(), [("ctrl-h", "Workspace")];
    ToggleSidePanel => Cmd::SidePanel, Canvas, tr!("settings.keys.side_panel").to_string(), [("ctrl-\\", "Workspace")];
    ToggleToolNames => Cmd::ToolNames, Canvas, tr!("settings.keys.tool_names").to_string(), [("ctrl-shift-b", "Workspace")];
    PrimaryAction => Cmd::Primary, General, tr!("settings.keys.primary").to_string(), [("ctrl-enter", "Workspace")];
    PresentFromStart => Cmd::Present(true), Presentation, tr!("slides.present.start").to_string(), [("f5", "Slides")];
    PresentFromHere => Cmd::Present(false), Presentation, tr!("slides.present.here").to_string(), [("shift-f5", "Slides")];
    PresentWithNotes => Cmd::PresentWithNotes, Presentation, tr!("slides.present.presenter").to_string(), [("ctrl-f5", "Slides")];
    ExportPng => Cmd::ExportPng, General, tr!("settings.keys.export").to_string(), [("ctrl-e", "Workspace")];
    // Shift+Alt first: Ctrl+Alt is AltGr on many layouts (ć, ₢), so it stays off the page, where people type.
    CopyImage => Cmd::CopyImage, Editing, tr!("menu.copy_image").to_string(), [("shift-alt-c", "Canvas"), ("ctrl-alt-c", "Canvas"), ("shift-alt-c", "Paper")];
    RotateRight => Cmd::Rotate(Some(90)), Editing, tr!("menu.rotate_right").to_string(), [("ctrl-r", "Canvas")];
    RotateLeft => Cmd::Rotate(Some(-90)), Editing, tr!("menu.rotate_left").to_string(), [("ctrl-shift-r", "Canvas")];
    ItemsMenu => Cmd::ItemsMenu, General, tr!("settings.keys.items").to_string(), [("ctrl-p", "Workspace")];
    ProjectPanel => Cmd::ProjectPanel, General, tr!("palette.project_panel").to_string(), [("ctrl-shift-e", "Workspace")];
    FrameMeter => Cmd::FrameMeter, General, tr!("palette.show_frame_meter").to_string(), [("ctrl-shift-f12", "Workspace")];
    NextTab => Cmd::NextTab(1), General, tr!("settings.keys.next_tab").to_string(), [("ctrl-tab", "Workspace")];
    PrevTab => Cmd::NextTab(-1), General, tr!("settings.keys.prev_tab").to_string(), [("ctrl-shift-tab", "Workspace")];
    Cancel => Cmd::Cancel, General, tr!("settings.keys.cancel").to_string(), [("escape", "Workspace")];
    Rename => Cmd::Rename, Editing, tr!("menu.rename").to_string(), [("f2", "Canvas")];
    EnterSel => Cmd::Enter, Canvas, tr!("settings.keys.sibling").to_string(), [("enter", "Canvas")];
    TabSel => Cmd::Branch, Canvas, tr!("settings.keys.child").to_string(), [("tab", "Canvas")];
    ToggleSql => Cmd::ToggleSide(Side::Sql), Canvas, tr!("settings.keys.sql_panel").to_string(), [("ctrl-shift-q", "Workspace")];
    Space1 => Cmd::Space(0), General, tr!("settings.keys.workspace", number = 1), [("ctrl-alt-1", "Workspace")];
    Space2 => Cmd::Space(1), General, tr!("settings.keys.workspace", number = 2), [("ctrl-alt-2", "Workspace")];
    Space3 => Cmd::Space(2), General, tr!("settings.keys.workspace", number = 3), [("ctrl-alt-3", "Workspace")];
    Space4 => Cmd::Space(3), General, tr!("settings.keys.workspace", number = 4), [("ctrl-alt-4", "Workspace")];
    Space5 => Cmd::Space(4), General, tr!("settings.keys.workspace", number = 5), [("ctrl-alt-5", "Workspace")];
    Space6 => Cmd::Space(5), General, tr!("settings.keys.workspace", number = 6), [("ctrl-alt-6", "Workspace")];
    Space7 => Cmd::Space(6), General, tr!("settings.keys.workspace", number = 7), [("ctrl-alt-7", "Workspace")];
    Space8 => Cmd::Space(7), General, tr!("settings.keys.workspace", number = 8), [("ctrl-alt-8", "Workspace")];
    Space9 => Cmd::Space(8), General, tr!("settings.keys.workspace", number = 9), [("ctrl-alt-9", "Workspace")];
    SearchSpace => Cmd::SearchSpace, General, tr!("menu.space_search").to_string(), [("ctrl-shift-f", "Workspace")];
    Quit => Cmd::Quit, General, tr!("settings.keys.quit").to_string(), [("alt-f4", "Workspace")];
    FormatBold => Cmd::Format(Flag::Bold), Editing, tr!("settings.keys.bold").to_string(), [("ctrl-b", "Canvas"), ("ctrl-b", "Inspector"), ("ctrl-b", "Paper")];
    FormatItalic => Cmd::Format(Flag::Italic), Editing, tr!("settings.keys.italic").to_string(), [("ctrl-i", "Canvas"), ("ctrl-i", "Inspector"), ("ctrl-i", "Paper")];
    FormatUnderline => Cmd::Format(Flag::Underline), Editing, tr!("settings.keys.underline").to_string(), [("ctrl-u", "Canvas"), ("ctrl-u", "Inspector"), ("ctrl-u", "Paper")];
    // As in Google Docs. Windows reports Ctrl+Shift+7 and 8 as the shifted characters, which differ by layout:
    // "&" and "*" on US keyboards, "/" and "(" on Brazilian ABNT2 ones.
    PaperParagraph => Cmd::PaperStyle(PaperStyle::Paragraph), Document, tr!("settings.keys.paragraph").to_string(), [("ctrl-alt-0", "Paper")];
    PaperHeading1 => Cmd::PaperStyle(PaperStyle::Heading(1)), Document, tr!("settings.keys.heading", level = 1), [("ctrl-alt-1", "Paper")];
    PaperHeading2 => Cmd::PaperStyle(PaperStyle::Heading(2)), Document, tr!("settings.keys.heading", level = 2), [("ctrl-alt-2", "Paper")];
    PaperHeading3 => Cmd::PaperStyle(PaperStyle::Heading(3)), Document, tr!("settings.keys.heading", level = 3), [("ctrl-alt-3", "Paper")];
    PaperNumbers => Cmd::PaperStyle(PaperStyle::Numbers), Document, tr!("settings.keys.numbers").to_string(), [("ctrl-shift-7", "Paper"), ("ctrl-&", "Paper"), ("ctrl-/", "Paper")];
    PaperBullets => Cmd::PaperStyle(PaperStyle::Bullets), Document, tr!("settings.keys.bullets").to_string(), [("ctrl-shift-8", "Paper"), ("ctrl-*", "Paper"), ("ctrl-(", "Paper")];
}

/// The shortcut that runs `cmd`, as shown next to it in menus and the palette, such as `Ctrl Shift S`.
pub fn hint(cmd: &Cmd) -> String {
    if let Cmd::Insert(entry, ..) = cmd {
        return entry.key().to_uppercase();
    }
    table()
        .into_iter()
        .find(|(c, _)| c == cmd)
        .map(|(_, key)| shown(key))
        .unwrap_or_default()
}

fn shown(key: &str) -> String {
    let (mods, last) = match key.strip_suffix("--") {
        Some(rest) => (rest, "-"),
        None if key == "-" => ("", key),
        None => key.rsplit_once('-').unwrap_or(("", key)),
    };
    let last = match last {
        "enter" => "Enter".to_string(),
        "delete" => "Del".to_string(),
        "escape" => "Esc".to_string(),
        "backspace" => "Backspace".to_string(),
        "tab" => "Tab".to_string(),
        k => k.to_uppercase(),
    };
    mods.split('-')
        .filter(|m| !m.is_empty())
        .map(|m| {
            let mut chars = m.chars();
            chars
                .next()
                .map(|f| f.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .chain([last])
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hints_read_like_the_keys_people_press() {
        assert_eq!(hint(&Cmd::SaveAs), "Ctrl Shift S");
        assert_eq!(hint(&Cmd::Primary), "Ctrl Enter");
        assert_eq!(hint(&Cmd::InterfaceZoom(Some(false))), "Ctrl -");
        assert_eq!(hint(&Cmd::ZoomOut), "-");
        assert_eq!(hint(&Cmd::Delete), "Del");
        assert_eq!(hint(&Cmd::Gallery), "");
    }

    #[test]
    fn copy_as_image_shows_a_shortcut_that_altgr_layouts_can_press() {
        assert_eq!(hint(&Cmd::CopyImage), "Shift Alt C");
        assert_eq!(hint(&Cmd::CopyStyle(None)), "Ctrl Shift C");
    }
}
