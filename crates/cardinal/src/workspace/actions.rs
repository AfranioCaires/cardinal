//! Keyboard shortcuts: one table maps each key to the [`Cmd`] it runs, and the gpui actions, their bindings,
//! the wiring to [`Workspace::run_cmd`] and the shortcut hints shown in menus and the palette all come from it.
//!
//! Bindings live in key contexts. `Workspace` shortcuts work anywhere in the window; `Canvas` shortcuts apply only
//! while the canvas has focus, so text fields keep their own editing keys.
use cardinal_core::{DiagramKind, Flag};
use gpui::{actions, App, Context, InteractiveElement, KeyBinding};

use super::Workspace;
use crate::commands::Cmd;
use crate::panels::side::Side;
use crate::paper::text::PaperStyle;

macro_rules! keymap {
    ($($action:ident => $cmd:expr, [$(($key:literal, $ctx:literal)),+ $(,)?];)*) => {
        actions!(cardinal, [$($action),*]);

        /// Registers every key binding with the application.
        pub fn bind_keys(cx: &mut App) {
            cx.bind_keys([$($(KeyBinding::new($key, $action, Some($ctx))),+),*]);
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
    };
}

fn text_field_key(cmd: &Cmd) -> bool {
    matches!(
        cmd,
        Cmd::Undo | Cmd::Redo | Cmd::Copy | Cmd::Cut | Cmd::SelectAll
    )
}

keymap! {
    NewConceptual => Cmd::New(DiagramKind::Conceptual), [("ctrl-n", "Workspace")];
    NewLogical => Cmd::New(DiagramKind::Logical), [("ctrl-shift-n", "Workspace")];
    OpenFile => Cmd::Open, [("ctrl-o", "Workspace")];
    Save => Cmd::Save, [("ctrl-s", "Workspace")];
    SaveAs => Cmd::SaveAs, [("ctrl-shift-s", "Workspace")];
    CloseTab => Cmd::Close, [("ctrl-w", "Workspace")];
    Undo => Cmd::Undo, [("ctrl-z", "Canvas"), ("ctrl-z", "Paper"), ("ctrl-z", "Slides")];
    Redo => Cmd::Redo, [("ctrl-y", "Canvas"), ("ctrl-shift-z", "Canvas"), ("ctrl-y", "Paper"), ("ctrl-shift-z", "Paper"), ("ctrl-y", "Slides"), ("ctrl-shift-z", "Slides")];
    CopySel => Cmd::Copy, [("ctrl-c", "Canvas"), ("ctrl-c", "Paper")];
    CutSel => Cmd::Cut, [("ctrl-x", "Canvas"), ("ctrl-x", "Paper")];
    // Workspace-wide so a schema can be pasted on the start screen; text fields keep their own Ctrl+V (deeper contexts win).
    PasteSel => Cmd::Paste, [("ctrl-v", "Workspace")];
    Duplicate => Cmd::Duplicate, [("ctrl-d", "Canvas")];
    CopyStyle => Cmd::CopyStyle(None), [("ctrl-shift-c", "Canvas")];
    PasteStyle => Cmd::PasteStyle, [("ctrl-shift-v", "Canvas")];
    PastePlain => Cmd::PastePlain, [("ctrl-shift-v", "Paper")];
    Indent => Cmd::Indent(false), [("tab", "Paper")];
    Outdent => Cmd::Indent(true), [("shift-tab", "Paper")];
    LockSel => Cmd::Lock, [("ctrl-alt-l", "Canvas")];
    GroupSel => Cmd::Group, [("ctrl-g", "Canvas")];
    UngroupSel => Cmd::Ungroup, [("ctrl-shift-u", "Canvas")];
    SelectAll => Cmd::SelectAll, [("ctrl-a", "Canvas"), ("ctrl-a", "Paper")];
    DeleteSel => Cmd::Delete, [("delete", "Canvas"), ("backspace", "Canvas")];
    ZoomIn => Cmd::ZoomIn, [("ctrl-=", "Workspace"), ("ctrl-+", "Workspace")];
    ZoomOut => Cmd::ZoomOut, [("ctrl--", "Workspace")];
    ZoomFit => Cmd::Fit, [("ctrl-0", "Workspace")];
    ZoomReset => Cmd::ZoomReset, [("ctrl-1", "Workspace")];
    Organize => Cmd::Organize, [("ctrl-l", "Workspace")];
    Tidy => Cmd::Tidy, [("ctrl-shift-l", "Workspace")];
    Palette => Cmd::Palette, [("ctrl-k", "Workspace"), ("ctrl-shift-p", "Workspace")];
    OpenSettings => Cmd::Settings, [("ctrl-,", "Workspace")];
    AppMenu => Cmd::AppMenu, [("f10", "Workspace")];
    Find => Cmd::Find(false), [("ctrl-f", "Workspace")];
    Replace => Cmd::Find(true), [("ctrl-h", "Workspace")];
    ToggleSidePanel => Cmd::SidePanel, [("ctrl-\\", "Workspace")];
    ToggleToolNames => Cmd::ToolNames, [("ctrl-shift-b", "Workspace")];
    PrimaryAction => Cmd::Primary, [("ctrl-enter", "Workspace")];
    PresentFromStart => Cmd::Present(true), [("f5", "Slides")];
    PresentFromHere => Cmd::Present(false), [("shift-f5", "Slides")];
    PresentWithNotes => Cmd::PresentWithNotes, [("ctrl-f5", "Slides")];
    ExportPng => Cmd::ExportPng, [("ctrl-e", "Workspace")];
    // Shift+Alt first: Ctrl+Alt is AltGr on many layouts (ć, ₢), so it stays off the page, where people type.
    CopyImage => Cmd::CopyImage, [("shift-alt-c", "Canvas"), ("ctrl-alt-c", "Canvas"), ("shift-alt-c", "Paper")];
    RotateRight => Cmd::Rotate(Some(90)), [("ctrl-r", "Canvas")];
    RotateLeft => Cmd::Rotate(Some(-90)), [("ctrl-shift-r", "Canvas")];
    ItemsMenu => Cmd::ItemsMenu, [("ctrl-p", "Workspace")];
    ProjectPanel => Cmd::ProjectPanel, [("ctrl-shift-e", "Workspace")];
    FrameMeter => Cmd::FrameMeter, [("ctrl-shift-f12", "Workspace")];
    NextTab => Cmd::NextTab(1), [("ctrl-tab", "Workspace")];
    PrevTab => Cmd::NextTab(-1), [("ctrl-shift-tab", "Workspace")];
    Cancel => Cmd::Cancel, [("escape", "Workspace")];
    Rename => Cmd::Rename, [("f2", "Canvas")];
    EnterSel => Cmd::Enter, [("enter", "Canvas")];
    TabSel => Cmd::Branch, [("tab", "Canvas")];
    ToggleSql => Cmd::ToggleSide(Side::Sql), [("ctrl-shift-q", "Workspace")];
    Space1 => Cmd::Space(0), [("ctrl-alt-1", "Workspace")];
    Space2 => Cmd::Space(1), [("ctrl-alt-2", "Workspace")];
    Space3 => Cmd::Space(2), [("ctrl-alt-3", "Workspace")];
    Space4 => Cmd::Space(3), [("ctrl-alt-4", "Workspace")];
    Space5 => Cmd::Space(4), [("ctrl-alt-5", "Workspace")];
    Space6 => Cmd::Space(5), [("ctrl-alt-6", "Workspace")];
    Space7 => Cmd::Space(6), [("ctrl-alt-7", "Workspace")];
    Space8 => Cmd::Space(7), [("ctrl-alt-8", "Workspace")];
    Space9 => Cmd::Space(8), [("ctrl-alt-9", "Workspace")];
    SearchSpace => Cmd::SearchSpace, [("ctrl-shift-f", "Workspace")];
    Quit => Cmd::Quit, [("alt-f4", "Workspace")];
    FormatBold => Cmd::Format(Flag::Bold), [("ctrl-b", "Canvas"), ("ctrl-b", "Inspector"), ("ctrl-b", "Paper")];
    FormatItalic => Cmd::Format(Flag::Italic), [("ctrl-i", "Canvas"), ("ctrl-i", "Inspector"), ("ctrl-i", "Paper")];
    FormatUnderline => Cmd::Format(Flag::Underline), [("ctrl-u", "Canvas"), ("ctrl-u", "Inspector"), ("ctrl-u", "Paper")];
    // As in Google Docs. Windows reports Ctrl+Shift+7 and 8 as the shifted characters, which differ by layout:
    // "&" and "*" on US keyboards, "/" and "(" on Brazilian ABNT2 ones.
    PaperParagraph => Cmd::PaperStyle(PaperStyle::Paragraph), [("ctrl-alt-0", "Paper")];
    PaperHeading1 => Cmd::PaperStyle(PaperStyle::Heading(1)), [("ctrl-alt-1", "Paper")];
    PaperHeading2 => Cmd::PaperStyle(PaperStyle::Heading(2)), [("ctrl-alt-2", "Paper")];
    PaperHeading3 => Cmd::PaperStyle(PaperStyle::Heading(3)), [("ctrl-alt-3", "Paper")];
    PaperNumbers => Cmd::PaperStyle(PaperStyle::Numbers), [("ctrl-shift-7", "Paper"), ("ctrl-&", "Paper"), ("ctrl-/", "Paper")];
    PaperBullets => Cmd::PaperStyle(PaperStyle::Bullets), [("ctrl-shift-8", "Paper"), ("ctrl-*", "Paper"), ("ctrl-(", "Paper")];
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
        assert_eq!(hint(&Cmd::ZoomOut), "Ctrl -");
        assert_eq!(hint(&Cmd::Delete), "Del");
        assert_eq!(hint(&Cmd::Gallery), "");
    }

    #[test]
    fn copy_as_image_shows_a_shortcut_that_altgr_layouts_can_press() {
        assert_eq!(hint(&Cmd::CopyImage), "Shift Alt C");
        assert_eq!(hint(&Cmd::CopyStyle(None)), "Ctrl Shift C");
    }
}
