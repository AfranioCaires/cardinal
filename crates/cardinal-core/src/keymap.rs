use cardinal_i18n::tr;

use crate::DiagramKind;

/// The group a shortcut is listed under in the settings, in the order shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

/// An action with a shortcut: the name the desktop gives its action, the area it is listed under and its keys, each
/// with the key context it works in. The first key is the one shown.
pub struct Shortcut {
    pub action: &'static str,
    pub area: Area,
    pub keys: &'static [(&'static str, &'static str)],
}

impl Shortcut {
    /// What the action does, as the settings list it.
    pub fn label(&self) -> String {
        label(self.action)
    }

    /// The first key, as [`shown`] spells it.
    pub fn hint(&self) -> String {
        self.keys
            .first()
            .map(|(key, _)| shown(key))
            .unwrap_or_default()
    }
}

macro_rules! shortcuts {
    ($($action:ident, $area:ident, [$(($key:literal, $ctx:literal)),+ $(,)?];)*) => {
        /// Every action with a shortcut, in the order the settings list them.
        pub const SHORTCUTS: &[Shortcut] = &[$(Shortcut {
            action: stringify!($action),
            area: Area::$area,
            keys: &[$(($key, $ctx)),+],
        }),*];
    };
}

shortcuts! {
    NewConceptual, General, [("ctrl-n", "Workspace")];
    NewLogical, General, [("ctrl-shift-n", "Workspace")];
    OpenFile, General, [("ctrl-o", "Workspace")];
    Save, General, [("ctrl-s", "Workspace")];
    SaveAs, General, [("ctrl-shift-s", "Workspace")];
    CloseTab, General, [("ctrl-w", "Workspace")];
    Undo, Editing, [("ctrl-z", "Canvas"), ("ctrl-z", "Paper"), ("ctrl-z", "Slides")];
    Redo, Editing, [("ctrl-y", "Canvas"), ("ctrl-shift-z", "Canvas"), ("ctrl-y", "Paper"), ("ctrl-shift-z", "Paper"), ("ctrl-y", "Slides"), ("ctrl-shift-z", "Slides")];
    CopySel, Editing, [("ctrl-c", "Canvas"), ("ctrl-c", "Paper")];
    CutSel, Editing, [("ctrl-x", "Canvas"), ("ctrl-x", "Paper")];
    // Workspace-wide so a schema can be pasted on the start screen; text fields keep their own Ctrl+V (deeper contexts win).
    PasteSel, Editing, [("ctrl-v", "Workspace")];
    Duplicate, Editing, [("ctrl-d", "Canvas")];
    CopyStyle, Editing, [("ctrl-shift-c", "Canvas")];
    PasteStyle, Editing, [("ctrl-shift-v", "Canvas")];
    PastePlain, Document, [("ctrl-shift-v", "Paper")];
    Indent, Document, [("tab", "Paper")];
    Outdent, Document, [("shift-tab", "Paper")];
    LockSel, Editing, [("ctrl-alt-l", "Canvas")];
    GroupSel, Editing, [("ctrl-g", "Canvas")];
    UngroupSel, Editing, [("ctrl-shift-u", "Canvas")];
    SelectAll, Editing, [("ctrl-a", "Canvas"), ("ctrl-a", "Paper")];
    DeleteSel, Editing, [("delete", "Canvas"), ("backspace", "Canvas")];
    ZoomIn, Canvas, [("=", "Canvas"), ("+", "Canvas")];
    ZoomOut, Canvas, [("-", "Canvas")];
    ZoomFit, Canvas, [("shift-1", "Canvas")];
    ZoomReset, Canvas, [("shift-0", "Canvas")];
    InterfaceBigger, General, [("ctrl-=", "Workspace"), ("ctrl-+", "Workspace")];
    InterfaceSmaller, General, [("ctrl--", "Workspace")];
    InterfaceActual, General, [("ctrl-0", "Workspace")];
    Organize, Canvas, [("ctrl-l", "Workspace")];
    Tidy, Canvas, [("ctrl-shift-l", "Workspace")];
    Palette, General, [("ctrl-k", "Workspace"), ("ctrl-shift-p", "Workspace")];
    OpenSettings, General, [("ctrl-,", "Workspace")];
    AppMenu, General, [("f10", "Workspace")];
    Find, General, [("ctrl-f", "Workspace")];
    Replace, General, [("ctrl-h", "Workspace")];
    ToggleSidePanel, Canvas, [("ctrl-\\", "Workspace")];
    ToggleToolNames, Canvas, [("ctrl-shift-b", "Workspace")];
    PrimaryAction, General, [("ctrl-enter", "Workspace")];
    PresentFromStart, Presentation, [("f5", "Slides")];
    PresentFromHere, Presentation, [("shift-f5", "Slides")];
    PresentWithNotes, Presentation, [("ctrl-f5", "Slides")];
    ExportPng, General, [("ctrl-e", "Workspace")];
    // Shift+Alt first: Ctrl+Alt is AltGr on many layouts (ć, ₢), so it stays off the page, where people type.
    CopyImage, Editing, [("shift-alt-c", "Canvas"), ("ctrl-alt-c", "Canvas"), ("shift-alt-c", "Paper")];
    RotateRight, Editing, [("ctrl-r", "Canvas")];
    RotateLeft, Editing, [("ctrl-shift-r", "Canvas")];
    ItemsMenu, General, [("ctrl-p", "Workspace")];
    ProjectPanel, General, [("ctrl-shift-e", "Workspace")];
    FrameMeter, General, [("ctrl-shift-f12", "Workspace")];
    NextTab, General, [("ctrl-tab", "Workspace")];
    PrevTab, General, [("ctrl-shift-tab", "Workspace")];
    Cancel, General, [("escape", "Workspace")];
    Rename, Editing, [("f2", "Canvas")];
    EnterSel, Canvas, [("enter", "Canvas")];
    TabSel, Canvas, [("tab", "Canvas")];
    ToggleSql, Canvas, [("ctrl-shift-q", "Workspace")];
    Space1, General, [("ctrl-alt-1", "Workspace")];
    Space2, General, [("ctrl-alt-2", "Workspace")];
    Space3, General, [("ctrl-alt-3", "Workspace")];
    Space4, General, [("ctrl-alt-4", "Workspace")];
    Space5, General, [("ctrl-alt-5", "Workspace")];
    Space6, General, [("ctrl-alt-6", "Workspace")];
    Space7, General, [("ctrl-alt-7", "Workspace")];
    Space8, General, [("ctrl-alt-8", "Workspace")];
    Space9, General, [("ctrl-alt-9", "Workspace")];
    SearchSpace, General, [("ctrl-shift-f", "Workspace")];
    Quit, General, [("alt-f4", "Workspace")];
    FormatBold, Editing, [("ctrl-b", "Canvas"), ("ctrl-b", "Inspector"), ("ctrl-b", "Paper")];
    FormatItalic, Editing, [("ctrl-i", "Canvas"), ("ctrl-i", "Inspector"), ("ctrl-i", "Paper")];
    FormatUnderline, Editing, [("ctrl-u", "Canvas"), ("ctrl-u", "Inspector"), ("ctrl-u", "Paper")];
    // As in Google Docs. Windows reports Ctrl+Shift+7 and 8 as the shifted characters, which differ by layout:
    // "&" and "*" on US keyboards, "/" and "(" on Brazilian ABNT2 ones.
    PaperParagraph, Document, [("ctrl-alt-0", "Paper")];
    PaperHeading1, Document, [("ctrl-alt-1", "Paper")];
    PaperHeading2, Document, [("ctrl-alt-2", "Paper")];
    PaperHeading3, Document, [("ctrl-alt-3", "Paper")];
    PaperNumbers, Document, [("ctrl-shift-7", "Paper"), ("ctrl-&", "Paper"), ("ctrl-/", "Paper")];
    PaperBullets, Document, [("ctrl-shift-8", "Paper"), ("ctrl-*", "Paper"), ("ctrl-(", "Paper")];
}

/// The shortcut of action `action`, when it has one.
pub fn shortcut(action: &str) -> Option<&'static Shortcut> {
    SHORTCUTS.iter().find(|shortcut| shortcut.action == action)
}

/// What action `action` does, as the settings list it; empty for an action with no shortcut.
pub fn label(action: &str) -> String {
    let new = |kind: DiagramKind| tr!("palette.new_diagram_kind", kind = kind.label());
    let space = |number: u8| tr!("settings.keys.workspace", number = number);
    let heading = |level: u8| tr!("settings.keys.heading", level = level);
    let text = match action {
        "NewConceptual" => return new(DiagramKind::Conceptual),
        "NewLogical" => return new(DiagramKind::Logical),
        "Space1" => return space(1),
        "Space2" => return space(2),
        "Space3" => return space(3),
        "Space4" => return space(4),
        "Space5" => return space(5),
        "Space6" => return space(6),
        "Space7" => return space(7),
        "Space8" => return space(8),
        "Space9" => return space(9),
        "PaperHeading1" => return heading(1),
        "PaperHeading2" => return heading(2),
        "PaperHeading3" => return heading(3),
        "OpenFile" => tr!("settings.keys.open"),
        "Save" => tr!("settings.keys.save"),
        "SaveAs" => tr!("menu.save_as"),
        "CloseTab" => tr!("menu.close_tab"),
        "Undo" => tr!("settings.keys.undo"),
        "Redo" => tr!("settings.keys.redo"),
        "CopySel" => tr!("settings.keys.copy"),
        "CutSel" => tr!("menu.cut"),
        "PasteSel" => tr!("settings.keys.paste"),
        "Duplicate" => tr!("settings.keys.duplicate"),
        "CopyStyle" => tr!("menu.copy_style"),
        "PasteStyle" => tr!("menu.paste_style"),
        "PastePlain" => tr!("settings.keys.paste_plain"),
        "Indent" => tr!("settings.keys.indent"),
        "Outdent" => tr!("settings.keys.outdent"),
        "LockSel" => tr!("menu.lock"),
        "GroupSel" => tr!("menu.group"),
        "UngroupSel" => tr!("menu.ungroup"),
        "SelectAll" => tr!("menu.select_all"),
        "DeleteSel" => tr!("settings.keys.delete"),
        "ZoomIn" => tr!("settings.keys.zoom_in"),
        "ZoomOut" => tr!("settings.keys.zoom_out"),
        "ZoomFit" => tr!("settings.keys.fit"),
        "ZoomReset" => tr!("settings.keys.zoom_reset"),
        "InterfaceBigger" => tr!("settings.keys.interface_bigger"),
        "InterfaceSmaller" => tr!("settings.keys.interface_smaller"),
        "InterfaceActual" => tr!("settings.keys.interface_actual"),
        "Organize" => tr!("menu.organize"),
        "Tidy" => tr!("settings.keys.tidy"),
        "Palette" => tr!("settings.keys.palette"),
        "OpenSettings" => tr!("palette.settings"),
        "AppMenu" => tr!("settings.keys.menu"),
        "Find" => tr!("settings.keys.find"),
        "Replace" => tr!("palette.find_replace"),
        "ToggleSidePanel" => tr!("settings.keys.side_panel"),
        "ToggleToolNames" => tr!("settings.keys.tool_names"),
        "PrimaryAction" => tr!("settings.keys.primary"),
        "PresentFromStart" => tr!("slides.present.start"),
        "PresentFromHere" => tr!("slides.present.here"),
        "PresentWithNotes" => tr!("slides.present.presenter"),
        "ExportPng" => tr!("settings.keys.export"),
        "CopyImage" => tr!("menu.copy_image"),
        "RotateRight" => tr!("menu.rotate_right"),
        "RotateLeft" => tr!("menu.rotate_left"),
        "ItemsMenu" => tr!("settings.keys.items"),
        "ProjectPanel" => tr!("palette.project_panel"),
        "FrameMeter" => tr!("palette.show_frame_meter"),
        "NextTab" => tr!("settings.keys.next_tab"),
        "PrevTab" => tr!("settings.keys.prev_tab"),
        "Cancel" => tr!("settings.keys.cancel"),
        "Rename" => tr!("menu.rename"),
        "EnterSel" => tr!("settings.keys.sibling"),
        "TabSel" => tr!("settings.keys.child"),
        "ToggleSql" => tr!("settings.keys.sql_panel"),
        "SearchSpace" => tr!("menu.space_search"),
        "Quit" => tr!("settings.keys.quit"),
        "FormatBold" => tr!("settings.keys.bold"),
        "FormatItalic" => tr!("settings.keys.italic"),
        "FormatUnderline" => tr!("settings.keys.underline"),
        "PaperParagraph" => tr!("settings.keys.paragraph"),
        "PaperNumbers" => tr!("settings.keys.numbers"),
        "PaperBullets" => tr!("settings.keys.bullets"),
        _ => "",
    };
    text.to_string()
}

/// A key press with its modifiers, as gpui names keys: the key alone, lower case (`s`, `enter`, `f5`, `+`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chord {
    pub key: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Chord {
    /// The press a browser reports: `key` is `KeyboardEvent.key`, `code` its `KeyboardEvent.code` (empty when
    /// unknown). Digits come from `code`, so Shift+1 stays `shift-1` whatever character the layout types; a printed
    /// symbol such as `+` already carries its Shift, which is then dropped.
    pub fn from_browser(key: &str, code: &str, ctrl: bool, alt: bool, shift: bool) -> Self {
        let mut chars = key.chars();
        let single = match (chars.next(), chars.next()) {
            (Some(c), None) => Some(c),
            _ => None,
        };
        let digit = code.strip_prefix("Digit").filter(|d| d.len() == 1);
        let letter = code
            .strip_prefix("Key")
            .filter(|l| l.len() == 1)
            .map(str::to_lowercase);
        let key = match (single, digit, letter) {
            (Some(c), _, _) if c.is_ascii_alphabetic() => c.to_ascii_lowercase().to_string(),
            (_, Some(digit), _) => digit.to_string(),
            (Some(_), _, Some(letter)) => letter,
            (Some(' '), _, _) => "space".to_string(),
            (Some(symbol), _, _) => {
                return Self {
                    key: symbol.to_string(),
                    ctrl,
                    alt,
                    shift: false,
                }
            }
            (None, _, _) => named(key),
        };
        Self {
            key,
            ctrl,
            alt,
            shift,
        }
    }

    /// Reads a key of [`SHORTCUTS`] (`ctrl-shift-s`, `ctrl--`), whatever order its modifiers come in.
    pub fn parse(spelled: &str) -> Self {
        let (mods, last) = match spelled.strip_suffix("--") {
            Some(rest) => (rest, "-"),
            None if spelled == "-" => ("", spelled),
            None => spelled.rsplit_once('-').unwrap_or(("", spelled)),
        };
        let has = |name: &str| mods.split('-').any(|m| m == name);
        Self {
            key: last.to_string(),
            ctrl: has("ctrl"),
            alt: has("alt"),
            shift: has("shift"),
        }
    }
}

/// A browser's name for a key that types nothing (`Enter`, `ArrowLeft`, `F5`) as gpui names it.
fn named(key: &str) -> String {
    match key {
        "ArrowLeft" => "left".to_string(),
        "ArrowRight" => "right".to_string(),
        "ArrowUp" => "up".to_string(),
        "ArrowDown" => "down".to_string(),
        "PageUp" => "pageup".to_string(),
        "PageDown" => "pagedown".to_string(),
        other => other.to_lowercase(),
    }
}

/// The action `chord` runs, looking in `contexts` from the deepest (`Canvas`) to the widest (`Workspace`), as gpui
/// lets a deeper context win.
pub fn action_of(chord: &Chord, contexts: &[&str]) -> Option<&'static str> {
    contexts.iter().find_map(|context| {
        SHORTCUTS.iter().find_map(|shortcut| {
            shortcut
                .keys
                .iter()
                .any(|(key, ctx)| ctx == context && Chord::parse(key) == *chord)
                .then_some(shortcut.action)
        })
    })
}

/// Key `key` as gpui names it (`ctrl-shift-s`) written the way people read it (`Ctrl Shift S`).
pub fn shown(key: &str) -> String {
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

    fn browser(key: &str, code: &str, ctrl: bool, alt: bool, shift: bool) -> Option<&'static str> {
        action_of(
            &Chord::from_browser(key, code, ctrl, alt, shift),
            &["Canvas", "Workspace"],
        )
    }

    #[test]
    fn browser_presses_find_the_actions_the_desktop_binds() {
        assert_eq!(browser("s", "KeyS", true, false, true), Some("SaveAs"));
        assert_eq!(browser("Z", "KeyZ", true, false, true), Some("Redo"));
        assert_eq!(browser("z", "KeyZ", true, false, false), Some("Undo"));
        assert_eq!(browser("!", "Digit1", false, false, true), Some("ZoomFit"));
        assert_eq!(
            browser("+", "Equal", true, false, true),
            Some("InterfaceBigger")
        );
        assert_eq!(
            browser("Enter", "Enter", true, false, false),
            Some("PrimaryAction")
        );
        assert_eq!(
            browser("Delete", "Delete", false, false, false),
            Some("DeleteSel")
        );
        assert_eq!(browser("Escape", "", false, false, false), Some("Cancel"));
        assert_eq!(browser("C", "KeyC", false, true, true), Some("CopyImage"));
        assert_eq!(browser("q", "KeyQ", false, false, false), None);
    }

    #[test]
    fn the_deeper_context_wins_a_key_both_bind() {
        let chord = Chord::from_browser("V", "KeyV", true, false, true);
        assert_eq!(
            action_of(&chord, &["Canvas", "Workspace"]),
            Some("PasteStyle")
        );
        assert_eq!(
            action_of(&chord, &["Paper", "Workspace"]),
            Some("PastePlain")
        );
    }

    #[test]
    fn a_letter_typed_by_another_layout_reads_by_its_place() {
        assert_eq!(browser("ф", "KeyA", true, false, false), Some("SelectAll"));
    }

    #[test]
    fn keys_read_like_the_keys_people_press() {
        assert_eq!(shown("ctrl-shift-s"), "Ctrl Shift S");
        assert_eq!(shown("ctrl--"), "Ctrl -");
        assert_eq!(shown("-"), "-");
        assert_eq!(shown("delete"), "Del");
        assert_eq!(shown("shift-alt-c"), "Shift Alt C");
    }

    #[test]
    fn every_shortcut_has_a_name_a_key_and_a_place_of_its_own() {
        for shortcut in SHORTCUTS {
            assert!(!shortcut.label().is_empty(), "{}", shortcut.action);
            assert!(!shortcut.keys.is_empty(), "{}", shortcut.action);
            let same = SHORTCUTS
                .iter()
                .filter(|other| other.action == shortcut.action)
                .count();
            assert_eq!(same, 1, "{}", shortcut.action);
        }
        assert!(label("NoSuchAction").is_empty());
    }

    #[test]
    fn a_shortcut_is_found_by_its_action_and_shows_its_first_key() {
        let save_as = shortcut("SaveAs").unwrap();
        assert_eq!(save_as.area, Area::General);
        assert_eq!(save_as.hint(), "Ctrl Shift S");
        assert_eq!(shortcut("Redo").unwrap().hint(), "Ctrl Y");
        assert!(shortcut("NoSuchAction").is_none());
    }
}
