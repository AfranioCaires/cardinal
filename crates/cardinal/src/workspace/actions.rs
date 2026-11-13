//! Keyboard shortcuts: the gpui actions, their key bindings and the wiring to [`Workspace`] methods.
//!
//! Bindings live in two key contexts. `Workspace` shortcuts work anywhere in the window; `Canvas` shortcuts apply only while the canvas has focus, so text fields keep their own editing keys.
use cardinal_core::DiagramKind;
use gpui::{actions, App, Context, InteractiveElement, KeyBinding};

use super::Workspace;

actions!(
    cardinal,
    [
        NewConceptual,
        NewLogical,
        OpenFile,
        Save,
        SaveAs,
        CloseTab,
        Undo,
        Redo,
        CopySel,
        CutSel,
        PasteSel,
        Duplicate,
        SelectAll,
        DeleteSel,
        ZoomIn,
        ZoomOut,
        ZoomFit,
        ZoomReset,
        Palette,
        OpenSettings,
        AppMenu,
        Find,
        Replace,
        ToggleSidePanel,
        ToggleToolNames,
        ToggleTheme,
        PrimaryAction,
        ExportPng,
        CopyImage,
        RotateRight,
        RotateLeft,
        ExportSvg,
        Print,
        NextTab,
        PrevTab,
        Cancel,
        Rename,
        ToggleSql,
        Quit,
        Organize,
        Tidy,
        CopyStyle,
        PasteStyle,
        LockSel,
        GroupSel,
        UngroupSel,
        FormatBold,
        FormatItalic,
        FormatUnderline,
        EnterSel,
        TabSel,
    ]
);

/// Registers every key binding with the application.
pub fn bind_keys(cx: &mut App) {
    let w = Some("Workspace");
    let c = Some("Canvas");
    let i = Some("Inspector");
    cx.bind_keys([
        KeyBinding::new("ctrl-b", FormatBold, c),
        KeyBinding::new("ctrl-b", FormatBold, i),
        KeyBinding::new("ctrl-i", FormatItalic, c),
        KeyBinding::new("ctrl-i", FormatItalic, i),
        KeyBinding::new("ctrl-u", FormatUnderline, c),
        KeyBinding::new("ctrl-u", FormatUnderline, i),
        KeyBinding::new("ctrl-n", NewConceptual, w),
        KeyBinding::new("ctrl-shift-n", NewLogical, w),
        KeyBinding::new("ctrl-o", OpenFile, w),
        KeyBinding::new("ctrl-s", Save, w),
        KeyBinding::new("ctrl-shift-s", SaveAs, w),
        KeyBinding::new("ctrl-w", CloseTab, w),
        KeyBinding::new("ctrl-z", Undo, c),
        KeyBinding::new("ctrl-y", Redo, c),
        KeyBinding::new("ctrl-shift-z", Redo, c),
        KeyBinding::new("ctrl-c", CopySel, c),
        KeyBinding::new("ctrl-x", CutSel, c),
        // Workspace-wide so a schema can be pasted on the start screen; text fields keep their own Ctrl+V (deeper contexts win).
        KeyBinding::new("ctrl-v", PasteSel, w),
        KeyBinding::new("ctrl-d", Duplicate, c),
        KeyBinding::new("ctrl-shift-c", CopyStyle, c),
        KeyBinding::new("ctrl-shift-v", PasteStyle, c),
        KeyBinding::new("ctrl-alt-l", LockSel, c),
        KeyBinding::new("ctrl-g", GroupSel, c),
        KeyBinding::new("ctrl-shift-u", UngroupSel, c),
        KeyBinding::new("ctrl-a", SelectAll, c),
        KeyBinding::new("delete", DeleteSel, c),
        KeyBinding::new("backspace", DeleteSel, c),
        KeyBinding::new("ctrl-=", ZoomIn, w),
        KeyBinding::new("ctrl-+", ZoomIn, w),
        KeyBinding::new("ctrl--", ZoomOut, w),
        KeyBinding::new("ctrl-0", ZoomFit, w),
        KeyBinding::new("ctrl-l", Organize, w),
        KeyBinding::new("ctrl-shift-l", Tidy, w),
        KeyBinding::new("ctrl-1", ZoomReset, w),
        KeyBinding::new("ctrl-k", Palette, w),
        KeyBinding::new("ctrl-,", OpenSettings, w),
        KeyBinding::new("f10", AppMenu, w),
        KeyBinding::new("ctrl-shift-p", Palette, w),
        KeyBinding::new("ctrl-f", Find, w),
        KeyBinding::new("ctrl-h", Replace, w),
        KeyBinding::new("ctrl-\\", ToggleSidePanel, w),
        KeyBinding::new("ctrl-shift-b", ToggleToolNames, w),
        KeyBinding::new("ctrl-enter", PrimaryAction, w),
        KeyBinding::new("ctrl-e", ExportPng, w),
        KeyBinding::new("ctrl-alt-c", CopyImage, c),
        KeyBinding::new("ctrl-r", RotateRight, c),
        KeyBinding::new("ctrl-shift-r", RotateLeft, c),
        KeyBinding::new("ctrl-p", Print, w),
        KeyBinding::new("ctrl-tab", NextTab, w),
        KeyBinding::new("ctrl-shift-tab", PrevTab, w),
        KeyBinding::new("escape", Cancel, w),
        KeyBinding::new("f2", Rename, c),
        KeyBinding::new("enter", EnterSel, c),
        KeyBinding::new("tab", TabSel, c),
        KeyBinding::new("ctrl-shift-q", ToggleSql, w),
        KeyBinding::new("alt-f4", Quit, w),
    ]);
}

/// Keeps the canvas shortcuts that text fields don't handle themselves from acting on the diagram while a text
/// editor drawn over the canvas, `el`, has focus.
pub fn shield_canvas_keys<E: InteractiveElement>(el: E) -> E {
    el.on_action(|_: &Duplicate, _, _| {})
        .on_action(|_: &GroupSel, _, _| {})
        .on_action(|_: &UngroupSel, _, _| {})
        .on_action(|_: &LockSel, _, _| {})
        .on_action(|_: &CopyStyle, _, _| {})
        .on_action(|_: &PasteStyle, _, _| {})
        .on_action(|_: &FormatBold, _, _| {})
        .on_action(|_: &FormatItalic, _, _| {})
        .on_action(|_: &FormatUnderline, _, _| {})
        .on_action(|_: &Rename, _, _| {})
        .on_action(|_: &DeleteSel, _, _| {})
        .on_action(|_: &EnterSel, _, _| {})
        .on_action(|_: &TabSel, _, _| {})
        .on_action(|_: &CopyImage, _, _| {})
        .on_action(|_: &RotateRight, _, _| {})
        .on_action(|_: &RotateLeft, _, _| {})
}

/// Attaches an action handler for each shortcut to `el`, which must be the workspace root element.
pub fn wire<E: InteractiveElement>(el: E, cx: &mut Context<Workspace>) -> E {
    el.on_action(
        cx.listener(|this, _: &NewConceptual, _, cx| this.new_doc(DiagramKind::Conceptual, cx)),
    )
    .on_action(cx.listener(|this, _: &NewLogical, _, cx| this.new_doc(DiagramKind::Logical, cx)))
    .on_action(cx.listener(|this, _: &OpenFile, _, cx| this.open_dialog(cx)))
    .on_action(cx.listener(|this, _: &OpenSettings, window, cx| this.open_settings(window, cx)))
    .on_action(cx.listener(|this, _: &Save, _, cx| {
        this.save(false, cx);
    }))
    .on_action(cx.listener(|this, _: &SaveAs, _, cx| {
        this.save(true, cx);
    }))
    .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
        if let Some(i) = this.active {
            this.close_tab(i, window, cx)
        }
    }))
    .on_action(cx.listener(|this, _: &Undo, _, cx| this.undo(false, cx)))
    .on_action(cx.listener(|this, _: &Redo, _, cx| this.undo(true, cx)))
    .on_action(cx.listener(|this, _: &CopySel, _, cx| this.copy(false, cx)))
    .on_action(cx.listener(|this, _: &CutSel, _, cx| this.copy(true, cx)))
    .on_action(cx.listener(|this, _: &PasteSel, _, cx| this.paste(16.0, cx)))
    .on_action(cx.listener(|this, _: &Duplicate, _, cx| this.duplicate(cx)))
    .on_action(cx.listener(|this, _: &CopyStyle, _, cx| this.copy_style(None, cx)))
    .on_action(cx.listener(|this, _: &PasteStyle, _, cx| this.paste_style(cx)))
    .on_action(cx.listener(|this, _: &LockSel, _, cx| this.lock_selection(cx)))
    .on_action(cx.listener(|this, _: &GroupSel, _, cx| this.group_selection(cx)))
    .on_action(cx.listener(|this, _: &UngroupSel, _, cx| this.ungroup_selection(cx)))
    .on_action(cx.listener(|this, _: &SelectAll, _, cx| this.select_all(cx)))
    .on_action(cx.listener(|this, _: &DeleteSel, _, cx| this.delete_selection(cx)))
    .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom_by(1.2, None, cx)))
    .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom_by(1.0 / 1.2, None, cx)))
    .on_action(cx.listener(|this, _: &ZoomFit, _, cx| this.zoom_fit(cx)))
    .on_action(cx.listener(|this, _: &Organize, _, cx| this.organize(cx)))
    .on_action(cx.listener(|this, _: &Tidy, _, cx| this.tidy(cx)))
    .on_action(cx.listener(|this, _: &ZoomReset, _, cx| {
        let f = this.doc().map(|d| 1.0 / d.zoom).unwrap_or(1.0);
        this.zoom_by(f, None, cx)
    }))
    .on_action(cx.listener(|this, _: &Palette, window, cx| this.open_palette(window, cx)))
    .on_action(cx.listener(|this, _: &AppMenu, window, cx| this.toggle_app_menu(window, cx)))
    .on_action(cx.listener(|this, _: &Find, window, cx| this.open_find(window, cx)))
    .on_action(cx.listener(|this, _: &Replace, window, cx| this.open_replace(window, cx)))
    .on_action(cx.listener(|this, _: &ToggleSidePanel, _, cx| this.toggle_side_panel(cx)))
    .on_action(
        cx.listener(|this, _: &FormatBold, _, cx| {
            this.toggle_format(cardinal_core::Flag::Bold, cx)
        }),
    )
    .on_action(cx.listener(|this, _: &FormatItalic, _, cx| {
        this.toggle_format(cardinal_core::Flag::Italic, cx)
    }))
    .on_action(cx.listener(|this, _: &FormatUnderline, _, cx| {
        this.toggle_format(cardinal_core::Flag::Underline, cx)
    }))
    .on_action(cx.listener(|this, _: &ToggleToolNames, _, cx| this.toggle_tool_names(cx)))
    .on_action(cx.listener(|this, _: &ToggleTheme, window, cx| this.toggle_theme(window, cx)))
    .on_action(cx.listener(|this, _: &PrimaryAction, _, cx| {
        if this.review.is_some() {
            this.apply_review(cx);
        } else {
            this.primary_action(cx)
        }
    }))
    .on_action(cx.listener(|this, _: &ExportPng, _, cx| this.open_export(true, cx)))
    .on_action(cx.listener(|this, _: &CopyImage, _, cx| this.copy_image(cx)))
    .on_action(cx.listener(|this, _: &RotateRight, _, cx| this.rotate_selection(Some(90.0), cx)))
    .on_action(cx.listener(|this, _: &RotateLeft, _, cx| this.rotate_selection(Some(-90.0), cx)))
    .on_action(cx.listener(|this, _: &ExportSvg, _, cx| this.open_export(false, cx)))
    .on_action(cx.listener(|this, _: &Print, _, cx| this.print(cx)))
    .on_action(cx.listener(|this, _: &NextTab, _, cx| this.switch_tab(1, cx)))
    .on_action(cx.listener(|this, _: &PrevTab, _, cx| this.switch_tab(-1, cx)))
    .on_action(cx.listener(|this, _: &Cancel, window, cx| this.cancel(window, cx)))
    .on_action(cx.listener(|this, _: &Rename, window, cx| this.rename(window, cx)))
    .on_action(cx.listener(|this, _: &EnterSel, window, cx| {
        if !this.add_mind_topic(true, window, cx) {
            this.rename(window, cx)
        }
    }))
    .on_action(cx.listener(|this, _: &TabSel, window, cx| {
        this.add_mind_topic(false, window, cx);
    }))
    .on_action(cx.listener(|this, _: &ToggleSql, _, cx| {
        this.toggle_side(crate::panels::side::Side::Sql, cx)
    }))
    .on_action(cx.listener(|this, _: &Quit, window, _| {
        this.on_quit();
        window.remove_window();
    }))
}
