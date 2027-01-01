//! Keyboard shortcuts: each gpui action runs a [`Cmd`]; its keys, area and name come from the engine's table
//! ([`cardinal_core::keymap`], shared with the web app), and the bindings, the wiring to [`Workspace::run_cmd`] and
//! the shortcut hints shown in menus and the palette all come from them.
//!
//! Bindings live in key contexts. `Workspace` shortcuts work anywhere in the window; `Canvas` shortcuts apply only
//! while the canvas has focus, so text fields keep their own editing keys.
pub use cardinal_core::keymap::Area;
use cardinal_core::keymap::{self, shown};
use cardinal_core::{DiagramKind, Flag};
use gpui::{actions, App, Context, InteractiveElement, KeyBinding};

use super::Workspace;
use crate::commands::Cmd;
use crate::panels::side::Side;
use crate::paper::text::PaperStyle;

macro_rules! keymap {
    ($($action:ident => $cmd:expr;)*) => {
        actions!(cardinal, [$($action),*]);

        /// The keys of action `action` in the engine's table, each with its key context.
        fn keys_of(action: &str) -> &'static [(&'static str, &'static str)] {
            keymap::shortcut(action).map_or(&[], |shortcut| shortcut.keys)
        }

        /// Registers every key binding with the application.
        pub fn bind_keys(cx: &mut App) {
            let mut bindings = Vec::new();
            $(for (key, context) in keys_of(stringify!($action)) {
                if bound(key) {
                    bindings.push(KeyBinding::new(key, $action, Some(context)));
                }
            })*
            cx.bind_keys(bindings);
        }

        /// Attaches an action handler for each shortcut to `el`, which must be the workspace root element.
        pub fn wire<E: InteractiveElement>(el: E, cx: &mut Context<Workspace>) -> E {
            $(let el = el.on_action(cx.listener(|this, _: &$action, window, cx| this.run_cmd($cmd, window, cx)));)*
            el
        }

        /// Keeps the canvas shortcuts from acting on the diagram while a text editor drawn over the canvas, `el`,
        /// has focus. Text fields handle undo, the clipboard and select all themselves; this swallows the rest.
        pub fn shield_canvas_keys<E: InteractiveElement>(el: E) -> E {
            $(let el = if keys_of(stringify!($action)).iter().all(|(_, context)| *context != "Workspace")
                && !text_field_key(&$cmd)
            {
                el.on_action(|_: &$action, _, _| {})
            } else {
                el
            };)*
            el
        }

        /// Every command with a shortcut, with its first key.
        fn table() -> Vec<(Cmd, &'static str)> {
            let first = |action: &str| keys_of(action).first().map_or("", |(key, _)| *key);
            vec![$(($cmd, first(stringify!($action)))),*]
        }
    };
}

/// Every bound action, in the settings' order: its area, its name and its first key as [`hint`] spells it.
pub fn listing() -> Vec<(Area, String, String)> {
    keymap::SHORTCUTS
        .iter()
        .map(|shortcut| (shortcut.area, shortcut.label(), shortcut.hint()))
        .collect()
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
    NewConceptual => Cmd::New(DiagramKind::Conceptual);
    NewLogical => Cmd::New(DiagramKind::Logical);
    OpenFile => Cmd::Open;
    Save => Cmd::Save;
    SaveAs => Cmd::SaveAs;
    CloseTab => Cmd::Close;
    Undo => Cmd::Undo;
    Redo => Cmd::Redo;
    CopySel => Cmd::Copy;
    CutSel => Cmd::Cut;
    PasteSel => Cmd::Paste;
    Duplicate => Cmd::Duplicate;
    CopyStyle => Cmd::CopyStyle(None);
    PasteStyle => Cmd::PasteStyle;
    PastePlain => Cmd::PastePlain;
    Indent => Cmd::Indent(false);
    Outdent => Cmd::Indent(true);
    LockSel => Cmd::Lock;
    GroupSel => Cmd::Group;
    UngroupSel => Cmd::Ungroup;
    SelectAll => Cmd::SelectAll;
    DeleteSel => Cmd::Delete;
    ZoomIn => Cmd::ZoomIn;
    ZoomOut => Cmd::ZoomOut;
    ZoomFit => Cmd::Fit;
    ZoomReset => Cmd::ZoomReset;
    InterfaceBigger => Cmd::InterfaceZoom(Some(true));
    InterfaceSmaller => Cmd::InterfaceZoom(Some(false));
    InterfaceActual => Cmd::InterfaceZoom(None);
    Organize => Cmd::Organize;
    Tidy => Cmd::Tidy;
    Palette => Cmd::Palette;
    OpenSettings => Cmd::Settings;
    AppMenu => Cmd::AppMenu;
    Find => Cmd::Find(false);
    Replace => Cmd::Find(true);
    ToggleSidePanel => Cmd::SidePanel;
    ToggleToolNames => Cmd::ToolNames;
    PrimaryAction => Cmd::Primary;
    PresentFromStart => Cmd::Present(true);
    PresentFromHere => Cmd::Present(false);
    PresentWithNotes => Cmd::PresentWithNotes;
    ExportPng => Cmd::ExportPng;
    CopyImage => Cmd::CopyImage;
    RotateRight => Cmd::Rotate(Some(90));
    RotateLeft => Cmd::Rotate(Some(-90));
    ItemsMenu => Cmd::ItemsMenu;
    ProjectPanel => Cmd::ProjectPanel;
    FrameMeter => Cmd::FrameMeter;
    NextTab => Cmd::NextTab(1);
    PrevTab => Cmd::NextTab(-1);
    Cancel => Cmd::Cancel;
    Rename => Cmd::Rename;
    EnterSel => Cmd::Enter;
    TabSel => Cmd::Branch;
    ToggleSql => Cmd::ToggleSide(Side::Sql);
    Space1 => Cmd::Space(0);
    Space2 => Cmd::Space(1);
    Space3 => Cmd::Space(2);
    Space4 => Cmd::Space(3);
    Space5 => Cmd::Space(4);
    Space6 => Cmd::Space(5);
    Space7 => Cmd::Space(6);
    Space8 => Cmd::Space(7);
    Space9 => Cmd::Space(8);
    SearchSpace => Cmd::SearchSpace;
    Quit => Cmd::Quit;
    FormatBold => Cmd::Format(Flag::Bold);
    FormatItalic => Cmd::Format(Flag::Italic);
    FormatUnderline => Cmd::Format(Flag::Underline);
    PaperParagraph => Cmd::PaperStyle(PaperStyle::Paragraph);
    PaperHeading1 => Cmd::PaperStyle(PaperStyle::Heading(1));
    PaperHeading2 => Cmd::PaperStyle(PaperStyle::Heading(2));
    PaperHeading3 => Cmd::PaperStyle(PaperStyle::Heading(3));
    PaperNumbers => Cmd::PaperStyle(PaperStyle::Numbers);
    PaperBullets => Cmd::PaperStyle(PaperStyle::Bullets);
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
    fn every_action_finds_its_keys_in_the_engine_table() {
        assert!(table().iter().all(|(_, key)| !key.is_empty()));
        assert_eq!(table().len(), keymap::SHORTCUTS.len());
    }

    #[test]
    fn copy_as_image_shows_a_shortcut_that_altgr_layouts_can_press() {
        assert_eq!(hint(&Cmd::CopyImage), "Shift Alt C");
        assert_eq!(hint(&Cmd::CopyStyle(None)), "Ctrl Shift C");
    }
}
