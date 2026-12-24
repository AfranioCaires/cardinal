//! Switching, creating, renaming and removing workspaces from the title bar menu, and the name dialog they share.
//!
//! The workspace folders and what they remember live in `cardinal_core::space` and `settings::Settings`; this file only
//! wires them to the window. Sending projects between workspaces and searching one are in `spaces/transfer.rs` and
//! `spaces/search.rs`.
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, Context, Entity, IntoElement, ParentElement, SharedString, Subscription,
    Window,
};
use gpui_component::input::{InputEvent, InputState};

use super::{Tone, Workspace};
use crate::shell::modal::Modal;
use crate::theme::Tokens;
use crate::ui::{self, Kind};

#[cfg(not(target_family = "wasm"))]
mod folders;
mod search;

pub use search::SpaceSearch;

/// State of the open dialog that names a new workspace or renames the current one.
pub struct SpaceDialog {
    rename: bool,
    pub(super) input: Entity<InputState>,
    _enter: Subscription,
}

impl SpaceDialog {
    /// Whether the dialog renames the current workspace instead of creating one.
    pub fn is_rename(&self) -> bool {
        self.rename
    }
}

impl Workspace {
    /// Names of the workspaces the title bar menu lists; the web build has only the current one.
    pub(crate) fn space_labels(&self) -> Vec<String> {
        self.settings
            .space_list()
            .into_iter()
            .map(|(_, name)| name)
            .collect()
    }

    /// Position of the current workspace in the menu list.
    pub(crate) fn space_index(&self) -> Option<usize> {
        let Some(current) = &self.settings.space else {
            return Some(0);
        };
        self.settings
            .space_list()
            .iter()
            .position(|(root, _)| root == current)
    }

    /// Switches to the workspace at `index` of the menu list.
    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn switch_space(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((root, _)) = self.settings.space_list().into_iter().nth(index) else {
            return;
        };
        if self.settings.space.as_ref() == Some(&root) {
            return;
        }
        let name = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        match self.settings.enter_space(&root, &name) {
            Ok(()) => self.space_changed(window, cx),
            Err(error) => self.say(error.to_string(), Tone::Error),
        }
        cx.notify();
    }

    /// The web build has the one workspace, so there is nothing to switch to.
    #[cfg(target_family = "wasm")]
    pub(crate) fn switch_space(
        &mut self,
        _index: usize,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    #[cfg(not(target_family = "wasm"))]
    /// Loads what the new current workspace keeps: its library, its templates and its preferences.
    pub(crate) fn space_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.library = crate::library::load(self.settings.space_dir());
        self.my_templates = crate::templates::mine::load(self.settings.space_dir());
        self.library_rename = None;
        crate::ui::set_language(
            self.settings
                .language
                .as_deref()
                .unwrap_or_else(|| cardinal_i18n::system_language()),
        );
        let appearance = crate::themes::Appearance::from_settings(&self.settings);
        self.set_appearance(appearance, window, cx);
    }

    /// Opens the dialog that names a new workspace, or renames the current one when `rename`.
    pub(crate) fn open_space_name(
        &mut self,
        rename: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let initial = if rename {
            self.settings.space_name.clone()
        } else {
            String::new()
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr!("workspace.space_name_placeholder"))
                .default_value(initial)
        });
        let enter = cx.subscribe_in(
            &input,
            window,
            |this: &mut Workspace, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.confirm_space_name(window, cx);
                }
            },
        );
        self.close_app_menu(window, cx);
        input.update(cx, |state, cx| state.focus(window, cx));
        self.space_dialog = Some(SpaceDialog {
            rename,
            input,
            _enter: enter,
        });
        self.open_modal(Modal::SpaceName, window, cx);
        cx.notify();
    }

    /// Creates the workspace, or renames the current one, with the typed name; a blank name keeps the dialog open.
    pub(crate) fn confirm_space_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.space_dialog.as_ref() else {
            return;
        };
        let name = dialog.input.read(cx).value().trim().to_string();
        if name.is_empty() {
            return;
        }
        let rename = dialog.rename;
        self.dismiss_modal(Modal::SpaceName, window, cx);
        if rename {
            if let Err(error) = self.settings.rename_space(&name) {
                self.say(error.to_string(), Tone::Error);
            }
            cx.notify();
            return;
        }
        #[cfg(not(target_family = "wasm"))]
        match self.settings.create_space(&name) {
            Ok(()) => self.space_changed(window, cx),
            Err(error) => self.say(error.to_string(), Tone::Error),
        }
        cx.notify();
    }

    /// The body of the name dialog: the field.
    pub(crate) fn space_name_body(
        &self,
        tokens: &Tokens,
        _: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(dialog) = self.space_dialog.as_ref() else {
            return div();
        };
        ui::dialog::body().child(ui::dialog::field(
            tokens,
            tr!("workspace.space_name_label"),
            ui::input(&dialog.input),
        ))
    }

    /// Cancel, and Create or Rename.
    pub(crate) fn space_name_footer(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<ui::dialog::Footer> {
        let go = if self.space_dialog.as_ref()?.rename {
            tr!("workspace.space_rename_ok")
        } else {
            tr!("workspace.space_create")
        };
        Some(
            ui::dialog::footer()
                .action(
                    ui::dialog::action(tokens, "space-cancel", tr!("shell.cancel"), Kind::Quiet)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.dismiss_modal(Modal::SpaceName, window, cx)
                        })),
                )
                .main(
                    ui::dialog::action(tokens, SharedString::from("space-go"), go, Kind::Primary)
                        .on_click(
                            cx.listener(|this, _, window, cx| this.confirm_space_name(window, cx)),
                        ),
                ),
        )
    }
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use crate::shell::appmenu::Which;
    use crate::shell::modal::tests::{settle, window};
    use gpui::{Entity, TestAppContext, VisualTestContext};
    use std::path::PathBuf;

    use super::Workspace;

    /// A window that has two workspaces, `A` (index 0) and `B`, with `A` open.
    fn two_spaces<'a>(
        cx: &'a mut TestAppContext,
        name: &str,
    ) -> (&'a mut VisualTestContext, Entity<Workspace>, PathBuf) {
        let (cx, workspace) = window(cx);
        let base = std::env::temp_dir().join(format!("cardinal-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&base).ok();
        workspace.update(cx, |this, _| {
            this.settings.spaces.clear();
            assert!(this.settings.enter_space(&base.join("a"), "A").is_ok());
            assert!(this.settings.enter_space(&base.join("b"), "B").is_ok());
            assert!(this.settings.enter_space(&base.join("a"), "A").is_ok());
        });
        (cx, workspace, base)
    }

    fn current(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) -> String {
        workspace.read_with(cx, |this, _| this.settings.space_name.clone())
    }

    #[gpui::test]
    fn the_title_menu_lists_the_workspaces_and_enter_switches(cx: &mut TestAppContext) {
        let (cx, workspace, base) = two_spaces(cx, "menu-switch");
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.toggle_menu(Which::Space, 44.0, window, cx)
            })
        });
        settle(cx);
        assert_eq!(
            workspace.read_with(cx, |this, _| this.space_labels()),
            ["A", "B"]
        );
        cx.simulate_keystrokes("down down enter");
        settle(cx);
        assert!(workspace.read_with(cx, |this, _| this.app_menu.is_none()));
        assert_eq!(current(cx, &workspace), "B");
        std::fs::remove_dir_all(base).ok();
    }

    #[gpui::test]
    fn ctrl_alt_number_switches_workspace(cx: &mut TestAppContext) {
        let (cx, workspace, base) = two_spaces(cx, "ctrl-alt");
        cx.simulate_keystrokes("ctrl-alt-2");
        settle(cx);
        assert_eq!(current(cx, &workspace), "B");
        cx.simulate_keystrokes("ctrl-alt-1");
        settle(cx);
        assert_eq!(current(cx, &workspace), "A");
        cx.simulate_keystrokes("ctrl-alt-9");
        settle(cx);
        assert_eq!(
            current(cx, &workspace),
            "A",
            "a number with no workspace does nothing"
        );
        std::fs::remove_dir_all(base).ok();
    }

    #[gpui::test]
    fn ctrl_alt_number_makes_a_heading_instead_while_writing_a_document(cx: &mut TestAppContext) {
        let (cx, workspace, base) = two_spaces(cx, "ctrl-alt-paper");
        cx.update(|_, cx| {
            workspace.update(cx, |this, cx| {
                this.new_doc(cardinal_core::DiagramKind::Logical, cx);
                this.add_paper(cx);
            })
        });
        settle(cx);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                let first = this
                    .doc()
                    .and_then(|d| d.paper()?.blocks.first().map(|b| b.id));
                if let Some(first) = first {
                    this.paper_edit_block(first, Some(0), window, cx);
                }
            })
        });
        settle(cx);
        cx.simulate_keystrokes("ctrl-alt-2");
        settle(cx);
        assert_eq!(current(cx, &workspace), "A");
        let kind = workspace.read_with(cx, |this, _| {
            this.doc()
                .and_then(|d| d.paper()?.blocks.first().map(|b| b.kind.clone()))
        });
        assert!(matches!(
            kind,
            Some(cardinal_core::paper::BlockKind::Heading { level: 2, .. })
        ));
        std::fs::remove_dir_all(base).ok();
    }

    #[gpui::test]
    fn switching_brings_the_preferences_of_the_workspace(cx: &mut TestAppContext) {
        let (cx, workspace, base) = two_spaces(cx, "switch-prefs");
        workspace.update(cx, |this, _| {
            this.settings.sql_dialect = Some("sqlite".into());
            this.settings.save();
        });
        cx.simulate_keystrokes("ctrl-alt-2");
        settle(cx);
        workspace.update(cx, |this, _| {
            this.settings.sql_dialect = Some("postgresql".into());
            this.settings.save();
        });
        cx.simulate_keystrokes("ctrl-alt-1");
        settle(cx);
        let dialect = |cx: &mut VisualTestContext| {
            workspace.read_with(cx, |this, _| this.settings.sql_dialect.clone())
        };
        assert_eq!(dialect(cx).as_deref(), Some("sqlite"));
        cx.simulate_keystrokes("ctrl-alt-2");
        settle(cx);
        assert_eq!(dialect(cx).as_deref(), Some("postgresql"));
        std::fs::remove_dir_all(base).ok();
    }

    #[gpui::test]
    fn the_name_dialog_renames_the_current_workspace(cx: &mut TestAppContext) {
        let (cx, workspace, base) = two_spaces(cx, "rename");
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.open_space_name(true, window, cx))
        });
        settle(cx);
        let input = workspace.read_with(cx, |this, _| {
            this.space_dialog
                .as_ref()
                .map(|dialog| dialog.input.clone())
        });
        let input = input.expect("the dialog is open");
        cx.update(|window, cx| input.update(cx, |state, cx| state.set_value("Casa", window, cx)));
        cx.simulate_keystrokes("enter");
        settle(cx);
        assert!(workspace.read_with(cx, |this, _| this.space_dialog.is_none()));
        assert_eq!(current(cx, &workspace), "Casa");
        assert_eq!(
            workspace.read_with(cx, |this, _| this.space_labels()),
            ["Casa", "B"]
        );
        std::fs::remove_dir_all(base).ok();
    }

    #[gpui::test]
    fn removing_a_workspace_asks_first_and_keeps_its_folder(cx: &mut TestAppContext) {
        let (cx, workspace, base) = two_spaces(cx, "remove-ask");
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.ask_remove_space(window, cx)));
        settle(cx);
        assert!(workspace.read_with(cx, |this, _| this.confirm.is_some()));
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.answer(Some(0), window, cx)));
        settle(cx);
        assert_eq!(current(cx, &workspace), "B");
        assert!(base
            .join("a")
            .join(cardinal_core::space::MANIFEST_FILE)
            .is_file());
        std::fs::remove_dir_all(base).ok();
    }

    #[gpui::test]
    fn the_search_jumps_to_the_element_in_a_project_of_the_workspace(cx: &mut TestAppContext) {
        use cardinal_core::{edit, format, shapes, Diagram, DiagramKind, Point};
        let (cx, workspace, base) = two_spaces(cx, "search");
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "Main");
        let def = shapes::def("flow_process").unwrap();
        edit::create_shape(&mut diagram, def, Point::new(0.0, 0.0));
        let target = edit::create_shape(&mut diagram, def, Point::new(400.0, 300.0));
        diagram.get_mut(target).unwrap().text = "Faturamento mensal".into();
        let project = cardinal_core::project::Project::single(diagram);
        let folder = base.join("a").join("projects");
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("vendas.cardinal");
        std::fs::write(&file, format::write(&project).unwrap()).unwrap();

        cx.simulate_keystrokes("ctrl-shift-f");
        settle(cx);
        let command = workspace.read_with(cx, |this, _| {
            this.space_search
                .as_ref()
                .map(|search| search.command.clone())
        });
        let command = command.expect("the search is open");
        cx.update(|window, cx| {
            command.update(cx, |state, cx| state.set_query("faturamento", window, cx))
        });
        settle(cx);
        cx.simulate_keystrokes("enter");
        settle(cx);
        workspace.read_with(cx, |this, _| {
            assert!(this.space_search.is_none());
            let doc = this.doc().expect("the project opened");
            assert_eq!(doc.path.as_deref(), Some(file.as_path()));
            assert_eq!(doc.selection, [target]);
        });
        std::fs::remove_dir_all(base).ok();
    }
}
