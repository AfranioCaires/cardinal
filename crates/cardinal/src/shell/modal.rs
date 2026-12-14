//! Hosts the workspace's modal dialogs on the kit's `Dialog`.
//!
//! Each modal keeps its state on [`Workspace`] (`about`, `settings_open`, `export_dialog`…); opening one also opens
//! a kit dialog whose body is a [`Body`] view that draws that state. The kit owns the surface, the focus trap, Escape,
//! the backdrop and the focus return. A body whose state is gone closes its dialog, so code that only clears the
//! state, without a window at hand, still closes the modal.
use std::{cell::Cell, rc::Rc};

use gpui::{
    div, px, AnyElement, App, Context, Entity, IntoElement, ParentElement, Render, SharedString,
    Subscription, WeakEntity, Window,
};
use gpui::{AppContext as _, Styled as _};
use gpui_component::WindowExt as _;

use crate::theme::Tokens;
use crate::ui::{self, Component};
use crate::workspace::Workspace;

/// Dialog widths, in pixels.
mod width {
    pub const NAME: f32 = 400.0;
    pub const CONFIRM: f32 = 420.0;
    pub const NOTICE: f32 = 460.0;
    pub const ABOUT: f32 = 480.0;
    pub const EXPORT: f32 = 552.0;
    pub const SEARCH: f32 = 560.0;
    pub const PDF: f32 = 640.0;
    pub const SETTINGS: f32 = 880.0;
    pub const GALLERY: f32 = 900.0;
}

/// A modal dialog of the workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modal {
    Confirm,
    About,
    Settings,
    Export,
    Connect,
    Gallery,
    Palette,
    SpaceName,
    SpaceSearch,
    PaperPdf,
    Unsupported,
}

/// How a modal sits in its kit dialog.
struct Frame {
    title: Option<SharedString>,
    width: f32,
    /// Whether the dialog keeps the kit's padding; a body that lays out its own edges turns it off.
    padded: bool,
}

/// Marks one opening of a modal as closed, so it closes once however many paths ask.
type Open = Rc<Cell<bool>>;

struct Body {
    workspace: WeakEntity<Workspace>,
    modal: Modal,
    open: Open,
    _observe: Subscription,
}

impl Render for Body {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(workspace) = self.workspace.upgrade() else {
            return div().into_any_element();
        };
        if !workspace.read(cx).modal_open(self.modal) {
            if self.open.replace(false) {
                window.defer(cx, |window, cx| window.close_dialog(cx));
            }
            return div().into_any_element();
        }
        let tokens = workspace.read(cx).tokens();
        let modal = self.modal;
        workspace.update(cx, |this, cx| this.modal_body(modal, &tokens, window, cx))
    }
}

impl Workspace {
    /// Whether the state of `modal` says it is open.
    pub(crate) fn modal_open(&self, modal: Modal) -> bool {
        match modal {
            Modal::Confirm => self.confirm.is_some(),
            Modal::About => self.about,
            Modal::Settings => self.settings_open,
            Modal::Export => self.export_dialog.is_some(),
            Modal::Connect => self.connect.is_some(),
            Modal::Gallery => self.gallery_open,
            Modal::Palette => self.palette.is_some(),
            Modal::SpaceName => self.space_dialog.is_some(),
            Modal::SpaceSearch => self.space_search.is_some(),
            Modal::PaperPdf => self.paper.pdf_dialog.is_some(),
            Modal::Unsupported => self.unsupported.is_some(),
        }
    }

    /// Whether any modal is open.
    pub(crate) fn any_modal_open(&self) -> bool {
        [
            Modal::Confirm,
            Modal::About,
            Modal::Settings,
            Modal::Export,
            Modal::Connect,
            Modal::Gallery,
            Modal::Palette,
            Modal::SpaceName,
            Modal::SpaceSearch,
            Modal::PaperPdf,
            Modal::Unsupported,
        ]
        .into_iter()
        .any(|modal| self.modal_open(modal))
    }

    fn modal_frame(&self, modal: Modal) -> Frame {
        use cardinal_i18n::tr;
        let (title, width, padded) = match modal {
            Modal::Confirm => (
                self.confirm
                    .as_ref()
                    .map(|confirm| SharedString::from(confirm.title().to_string())),
                width::CONFIRM,
                true,
            ),
            Modal::About => (None, width::ABOUT, false),
            Modal::Settings => (None, width::SETTINGS, false),
            Modal::Export => (Some(tr!("canvas.export_title").into()), width::EXPORT, true),
            Modal::Connect => (Some(tr!("connect.title").into()), width::NOTICE, true),
            Modal::Gallery => (
                Some(tr!("start.gallery_title").into()),
                width::GALLERY,
                true,
            ),
            Modal::Palette => (None, width::SEARCH, false),
            Modal::SpaceName => (
                Some(
                    if self
                        .space_dialog
                        .as_ref()
                        .is_some_and(|dialog| dialog.is_rename())
                    {
                        tr!("workspace.space_rename_title")
                    } else {
                        tr!("workspace.space_new_title")
                    }
                    .into(),
                ),
                width::NAME,
                true,
            ),
            Modal::SpaceSearch => (None, width::SEARCH, false),
            Modal::PaperPdf => (Some(tr!("paper.pdf.title").into()), width::PDF, true),
            Modal::Unsupported => (None, width::NOTICE, true),
        };
        Frame {
            title,
            width,
            padded,
        }
    }

    fn modal_body(
        &mut self,
        modal: Modal,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match modal {
            Modal::Confirm => self.confirm_body(tokens, cx).into_any_element(),
            Modal::About => self.about_body(tokens, cx).into_any_element(),
            Modal::Settings => self.settings_body(tokens, window, cx).into_any_element(),
            Modal::Export => self.export_body(tokens, cx).into_any_element(),
            Modal::Connect => self.connect_body(tokens, cx).into_any_element(),
            Modal::Gallery => self.gallery_body(tokens, window, cx),
            Modal::Palette => self.palette_body(tokens, cx).into_any_element(),
            Modal::SpaceName => self.space_name_body(tokens, cx).into_any_element(),
            Modal::SpaceSearch => self.space_search_body(tokens, cx).into_any_element(),
            Modal::PaperPdf => self.paper_pdf_body(tokens, cx),
            Modal::Unsupported => self.unsupported_body(tokens, cx).into_any_element(),
        }
    }

    /// Opens `modal` in a kit dialog, closing the one of the same kind that is already open. The caller sets the
    /// modal's state first.
    pub(crate) fn open_modal(&mut self, modal: Modal, window: &mut Window, cx: &mut Context<Self>) {
        self.shut(modal, window, cx);
        let frame = self.modal_frame(modal);
        let open: Open = Rc::new(Cell::new(true));
        self.modals.push((modal, open.clone()));
        let workspace = cx.entity();
        let body: Entity<Body> = cx.new(|cx| Body {
            workspace: workspace.downgrade(),
            modal,
            open: open.clone(),
            _observe: cx.observe(&workspace, |_, _, cx| cx.notify()),
        });
        let weak = workspace.downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let ok = weak.clone();
            let cancel = weak.clone();
            let dialog = dialog
                .w(px(frame.width))
                .rounded(ui::radius(Component::Dialog))
                .overflow_hidden()
                .on_ok(move |_, window, cx| enter(&ok, modal, window, cx))
                .on_cancel(move |_, window, cx| {
                    leave(&cancel, modal, window, cx);
                    false
                })
                .child(body.clone());
            let dialog = match frame.title.clone() {
                Some(title) => dialog.title(title),
                None => dialog.close_button(false),
            };
            if frame.padded {
                dialog
            } else {
                dialog.p_0()
            }
        });
    }

    /// Closes the kit dialog of `modal` if it is open, without touching the modal's state.
    pub(crate) fn shut(&mut self, modal: Modal, window: &mut Window, cx: &mut App) {
        let Some(at) = self.modals.iter().position(|(m, _)| *m == modal) else {
            return;
        };
        let (_, open) = self.modals.remove(at);
        if open.replace(false) {
            window.close_dialog(cx);
        }
    }

    /// Clears the state of `modal` and closes its dialog.
    pub(crate) fn dismiss_modal(
        &mut self,
        modal: Modal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match modal {
            Modal::Confirm => {
                self.answer(None, window, cx);
                return;
            }
            Modal::About => self.about = false,
            Modal::Settings => self.settings_open = false,
            Modal::Export => self.export_dialog = None,
            Modal::Connect => self.connect = None,
            Modal::Gallery => self.gallery_open = false,
            Modal::Palette => self.palette = None,
            Modal::SpaceName => self.space_dialog = None,
            Modal::SpaceSearch => self.space_search = None,
            Modal::PaperPdf => self.paper.pdf_dialog = None,
            Modal::Unsupported => self.unsupported = None,
        }
        self.shut(modal, window, cx);
        cx.notify();
    }
}

fn leave(workspace: &WeakEntity<Workspace>, modal: Modal, window: &mut Window, cx: &mut App) {
    if let Some(workspace) = workspace.upgrade() {
        workspace.update(cx, |this, cx| this.dismiss_modal(modal, window, cx));
    }
}

/// What Enter does in `modal`: the default action. Returns whether the kit should close the dialog, which it never
/// should because the action closes it when it is done.
fn enter(
    workspace: &WeakEntity<Workspace>,
    modal: Modal,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    if let Some(workspace) = workspace.upgrade() {
        workspace.update(cx, |this, cx| match modal {
            Modal::Confirm => this.answer_default(window, cx),
            Modal::About => this.dismiss_modal(Modal::About, window, cx),
            Modal::Export => this.save_export(window, cx),
            Modal::Connect => this.run_connect(cx),
            Modal::SpaceName => this.confirm_space_name(window, cx),
            Modal::PaperPdf => this.save_paper_pdf(window, cx),
            Modal::Unsupported => this.dismiss_modal(Modal::Unsupported, window, cx),
            Modal::Settings | Modal::Gallery | Modal::Palette | Modal::SpaceSearch => {}
        });
    }
    false
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::panels::confirm::Confirm;
    use crate::ui::Kind;
    use gpui::{TestAppContext, VisualTestContext};
    use gpui_component::Root;
    use std::cell::RefCell;

    /// Held by every test that builds a workspace, which sets the process-wide language, and by the golden
    /// pictures, which need English.
    pub(crate) static LANGUAGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Takes the language lock and sets English, for tests that read translated text without building a window.
    pub(crate) fn english() -> std::sync::MutexGuard<'static, ()> {
        let guard = LANGUAGE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        cardinal_i18n::set_language("en");
        guard
    }

    thread_local! {
        static HELD: RefCell<Option<std::sync::MutexGuard<'static, ()>>> = const { RefCell::new(None) };
    }

    /// A window whose root is the kit's `Root` around a workspace, with the first-run setup out of the way.
    /// The language lock is held until the test's thread ends.
    pub(crate) fn window(cx: &mut TestAppContext) -> (&mut VisualTestContext, Entity<Workspace>) {
        let guard = LANGUAGE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        HELD.with(|held| *held.borrow_mut() = Some(guard));
        if !crate::store::in_test_dir() {
            crate::store::use_test_dir(
                std::env::temp_dir().join(format!("cardinal-ui-test-{}", std::process::id())),
            );
        }
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::workspace::actions::bind_keys(cx);
            cx.set_reduce_motion(true);
        });
        let slot: Rc<RefCell<Option<Entity<Workspace>>>> = Rc::default();
        let (_, cx) = cx.add_window_view({
            let slot = slot.clone();
            move |window, cx| {
                let workspace = cx.new(|cx| {
                    let mut workspace = Workspace::new(window, cx, Vec::new());
                    workspace.onboarding = None;
                    workspace
                });
                *slot.borrow_mut() = Some(workspace.clone());
                Root::new(workspace, window, cx)
            }
        });
        let workspace = slot.borrow().clone().expect("the window built a workspace");
        settle(cx);
        (cx, workspace)
    }

    pub(crate) fn settle(cx: &mut VisualTestContext) {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn ask(
        cx: &mut VisualTestContext,
        workspace: &Entity<Workspace>,
        chosen: &Rc<Cell<Option<usize>>>,
    ) {
        let chosen = chosen.clone();
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.ask(
                    Confirm::new(
                        "Discard changes?",
                        "They cannot be recovered.",
                        vec![("Keep", Kind::Quiet), ("Discard", Kind::Danger)],
                        0,
                        move |_, choice, _, _| chosen.set(Some(choice)),
                    ),
                    window,
                    cx,
                )
            })
        });
        settle(cx);
    }

    fn dialog_open(cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| window.has_active_dialog(cx))
    }

    #[gpui::test]
    fn escape_closes_a_confirmation_and_answers_with_its_cancel_choice(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        let chosen = Rc::new(Cell::new(None));
        ask(cx, &workspace, &chosen);
        assert!(dialog_open(cx));
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert_eq!(chosen.get(), Some(0));
        assert!(!dialog_open(cx));
        assert!(!workspace.read_with(cx, |this, _| this.confirm.is_some()));
    }

    #[gpui::test]
    fn enter_picks_the_last_choice_of_a_confirmation(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        let chosen = Rc::new(Cell::new(None));
        ask(cx, &workspace, &chosen);
        cx.simulate_keystrokes("enter");
        settle(cx);
        assert_eq!(chosen.get(), Some(1));
        assert!(!dialog_open(cx));
    }

    #[gpui::test]
    fn tab_stays_inside_an_open_dialog(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        ask(cx, &workspace, &Rc::new(Cell::new(None)));
        for _ in 0..8 {
            cx.simulate_keystrokes("tab");
            settle(cx);
            let outside = workspace.read_with(cx, |this, _| this.focus.clone());
            assert!(
                !cx.update(|window, cx| outside.contains_focused(window, cx)),
                "focus left the dialog"
            );
        }
    }

    #[gpui::test]
    fn focus_returns_to_the_canvas_when_a_dialog_closes(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        let canvas = workspace.read_with(cx, |this, _| this.canvas_focus.clone());
        cx.update(|window, cx| canvas.focus(window, cx));
        ask(cx, &workspace, &Rc::new(Cell::new(None)));
        assert!(!cx.update(|window, _| canvas.is_focused(window)));
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert!(cx.update(|window, _| canvas.is_focused(window)));
    }

    #[gpui::test]
    fn workspace_shortcuts_are_dead_under_a_dialog(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        ask(cx, &workspace, &Rc::new(Cell::new(None)));
        cx.simulate_keystrokes("ctrl-,");
        settle(cx);
        assert!(!workspace.read_with(cx, |this, _| this.settings_open));
    }

    #[gpui::test]
    fn escape_closes_the_settings_dialog(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.open_settings(window, cx)));
        settle(cx);
        assert!(dialog_open(cx));
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert!(!dialog_open(cx));
        assert!(!workspace.read_with(cx, |this, _| this.settings_open));
    }

    #[gpui::test]
    fn clearing_the_state_of_a_modal_closes_its_dialog(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.open_gallery(window, cx)));
        settle(cx);
        assert!(dialog_open(cx));
        workspace.update(cx, |this, cx| {
            this.gallery_open = false;
            cx.notify();
        });
        settle(cx);
        assert!(!dialog_open(cx));
    }

    #[gpui::test]
    fn ctrl_w_keeps_the_tab_while_the_palette_connect_or_gallery_is_open(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        type Opener = fn(&mut Workspace, &mut Window, &mut Context<Workspace>);
        let openers: [Opener; 3] = [
            |this, window, cx| this.open_palette(window, cx),
            |this, window, cx| this.open_connect(window, cx),
            |this, window, cx| this.open_gallery(window, cx),
        ];
        for opener in openers {
            workspace.update(cx, |this, cx| {
                this.docs.clear();
                this.open_blank(cardinal_core::DiagramKind::Logical, cx);
            });
            cx.update(|window, cx| workspace.update(cx, |this, cx| opener(this, window, cx)));
            settle(cx);
            cx.simulate_keystrokes("ctrl-w");
            settle(cx);
            assert_eq!(workspace.read_with(cx, |this, _| this.docs.len()), 1);
            cx.simulate_keystrokes("escape");
            settle(cx);
        }
    }

    fn asking(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) -> bool {
        workspace.read_with(cx, |this, _| this.confirm.is_some())
    }

    fn answer(cx: &mut VisualTestContext, workspace: &Entity<Workspace>, choice: usize) {
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.answer(Some(choice), window, cx))
        });
        settle(cx);
    }

    /// A logical diagram with one table, in the active tab.
    fn open_table(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) {
        workspace.update(cx, |this, cx| {
            let diagram = cardinal_interop::dsl::parse(
                "model logical \"m\"
table t { id: INT pk; }
",
            )
            .unwrap()
            .diagram;
            let id = this.new_doc_id();
            this.add_doc(crate::doc::Document::new(id, diagram), cx);
        });
    }

    #[gpui::test]
    fn deleting_a_layer_with_elements_asks_first(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        open_table(cx, &workspace);
        let layer = workspace.update(cx, |this, _| {
            let doc = this.doc_mut().unwrap();
            let layer = doc.diagram.add_layer("Top", "Base");
            for element in &mut doc.diagram.elements {
                element.layer = Some(layer);
            }
            layer
        });
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.delete_layer(layer, window, cx))
        });
        settle(cx);
        assert!(asking(cx, &workspace));
        assert_eq!(
            workspace.read_with(cx, |this, _| this.doc().unwrap().diagram.layers.len()),
            2
        );
        answer(cx, &workspace, 1);
        assert_eq!(
            workspace.read_with(cx, |this, _| this.doc().unwrap().diagram.layers.len()),
            2
        );
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.delete_layer(layer, window, cx))
        });
        settle(cx);
        answer(cx, &workspace, 0);
        assert_eq!(
            workspace.read_with(cx, |this, _| this.doc().unwrap().diagram.layers.len()),
            1
        );
    }

    #[gpui::test]
    fn deleting_an_empty_layer_needs_no_question(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        open_table(cx, &workspace);
        let layer = workspace.update(cx, |this, _| {
            this.doc_mut().unwrap().diagram.add_layer("Empty", "Base")
        });
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.delete_layer(layer, window, cx))
        });
        settle(cx);
        assert!(!asking(cx, &workspace));
        assert_eq!(
            workspace.read_with(cx, |this, _| this.doc().unwrap().diagram.layers.len()),
            1
        );
    }

    #[gpui::test]
    fn removing_a_view_asks_first(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        open_table(cx, &workspace);
        workspace.update(cx, |this, cx| {
            let doc = this.doc_mut().unwrap();
            let first = doc
                .diagram
                .elements
                .iter()
                .find(|e| !e.kind.is_line())
                .unwrap()
                .id;
            doc.select(vec![first]);
            this.add_view_from_selection(cx);
        });
        let views =
            |cx: &mut VisualTestContext| workspace.read_with(cx, |this, _| this.views().len());
        assert_eq!(views(cx), 1);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.remove_active_view(window, cx))
        });
        settle(cx);
        assert!(asking(cx, &workspace));
        assert_eq!(views(cx), 1);
        answer(cx, &workspace, 0);
        assert_eq!(views(cx), 0);
    }

    #[gpui::test]
    fn removing_a_model_asks_inside_the_app_not_in_a_system_prompt(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        open_table(cx, &workspace);
        // Everything happens before the next frame: the model bar with two tabs is not drawn in the test window.
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.add_model(cardinal_core::DiagramKind::Flowchart, cx);
                this.remove_active_model(window, cx);
                assert!(this.confirm.is_some());
                assert_eq!(this.doc().unwrap().models().len(), 2);
                this.answer(Some(0), window, cx);
                assert_eq!(this.doc().unwrap().models().len(), 1);
            })
        });
    }

    #[gpui::test]
    fn discarding_the_recovered_autosaves_asks_first(cx: &mut TestAppContext) {
        let dir = std::env::temp_dir().join(format!("cardinal-discard-{}", std::process::id()));
        crate::store::use_test_dir(dir.clone());
        let (cx, workspace) = window(cx);
        let diagram = cardinal_interop::dsl::parse(
            "model logical \"m\"
table t { id: INT pk; }
",
        )
        .unwrap()
        .diagram;
        crate::io::autosave(&crate::doc::Document::new(7, diagram));
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.discard_autosaves(window, cx)));
        settle(cx);
        assert!(asking(cx, &workspace));
        assert_eq!(crate::io::recoverable().len(), 1);
        answer(cx, &workspace, 0);
        assert!(crate::io::recoverable().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }
}
