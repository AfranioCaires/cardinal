//! The command palette.
//!
//! The overlay lists commands ([`Cmd`]) plus, after two typed characters, the diagram's elements. Searching inside the diagram is the find bar's job, see `crate::canvas`.
//! `items.rs` builds the candidate list for the current document and `commands.rs` dispatches the chosen [`Cmd`].
//! The kit's `Command` draws it inside a dialog: it owns the search field, the virtualized rows, the arrow keys and Enter. We filter, because the match is ours.
//! Matching is accent- and case-insensitive and requires every typed word to appear in the label.
use crate::commands::Cmd;
use crate::panels::side::Side;
use crate::shell::modal::Modal;
use crate::theme::tokens::{inset, space};
use crate::theme::Tokens;
use crate::tools::Tool;
use crate::ui::{self, Component, TextRole};
use crate::workspace::links::{element_name, use_label};
use crate::workspace::Workspace;
use cardinal_core::refs::Use;
use cardinal_core::{DiagramKind, ElementId};
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, Context, Entity, IntoElement, ParentElement, SharedString, Styled, Window,
};
use gpui_component::command::{Command, CommandItem, CommandState};
use gpui_component::IndexPath;

mod items;

/// Rows the list shows before it scrolls: a whole number of them, so the last one is never cut.
const LIST_ROWS: f32 = 14.0;
/// Tallest the list grows before it scrolls, in pixels.
const LIST_HEIGHT: f32 =
    LIST_ROWS * crate::theme::tokens::Control::MenuItem.height() + 2.0 * inset::POPOVER;

/// State of the open palette.
pub struct PaletteState {
    pub command: Entity<CommandState>,
    /// What the palette lists instead of the commands: where something is used.
    uses: Option<Uses>,
}

struct Uses {
    of: String,
    places: Vec<(String, &'static str, Use)>,
}

impl Workspace {
    /// Opens the command palette, or closes it when it is already open.
    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal_shown(Modal::Palette) {
            self.dismiss_modal(Modal::Palette, window, cx);
            return;
        }
        self.inspector.cancel_focus();
        let command = cx.new(|cx| CommandState::new(window, cx));
        self.palette = Some(PaletteState {
            command: command.clone(),
            uses: None,
        });
        self.open_modal(Modal::Palette, window, cx);
        command.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    /// Opens the palette over the places that use element `element` of the active diagram, or the diagram itself.
    pub(crate) fn open_where_used(
        &mut self,
        element: Option<ElementId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc() else { return };
        let refs = doc.refs();
        let (of, places) = match element {
            Some(id) => {
                let Some(found) = doc.diagram.get(id) else {
                    return;
                };
                (
                    element_name(found),
                    refs.uses_of_element(&doc.active_model, id),
                )
            }
            None => (
                doc.diagram.name.clone(),
                refs.uses_of_model(&doc.active_model),
            ),
        };
        let places = places
            .into_iter()
            .filter_map(|place| {
                let (label, kind) = use_label(doc, &place)?;
                Some((label, kind, place))
            })
            .collect();
        if !self.modal_shown(Modal::Palette) {
            self.open_palette(window, cx);
        }
        if let Some(palette) = self.palette.as_mut() {
            palette.uses = Some(Uses { of, places });
        }
        cx.notify();
    }

    fn run_palette(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.filtered(cx);
        self.dismiss_modal(Modal::Palette, window, cx);
        let Some(item) = items.into_iter().nth(index) else {
            return;
        };
        self.run_cmd(item.cmd, window, cx);
    }

    /// The palette dialog's body: the kit's command list over the matches of the typed query.
    pub(crate) fn palette_body(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(command) = self.palette.as_ref().map(|p| p.command.clone()) else {
            return div().into_any_element();
        };
        let uses = self.palette.as_ref().and_then(|p| p.uses.as_ref());
        let (placeholder, empty) = match uses {
            Some(uses) => (
                SharedString::from(tr!("palette.uses_search", name = uses.of)),
                tr!("palette.uses_none"),
            ),
            None => (
                SharedString::from(tr!("palette.placeholder")),
                tr!("palette.no_match"),
            ),
        };
        let items = self.filtered(cx).into_iter().map(|item| {
            let tokens = *tokens;
            let label = SharedString::from(item.label.clone());
            let hint = item.hint;
            CommandItem::new().label(label.clone()).child(move |_, _| {
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(space::ROWS))
                    .child(div().min_w_0().truncate().child(label.clone()))
                    .child(ui::kbd(&tokens, &hint))
            })
        });
        let workspace = cx.entity();
        let on_query = workspace.clone();
        Command::new(&command)
            .items(items)
            .filterable(false)
            .bordered(false)
            .rounded(ui::radius(Component::Dialog))
            .max_h(px(LIST_HEIGHT))
            .placeholder(placeholder)
            .empty({
                let muted = tokens.text_muted;
                move |_, _, _| {
                    div()
                        .px(px(inset::CONTROL))
                        .h(ui::height(ui::Control::MenuItem))
                        .flex()
                        .items_center()
                        .text_size(ui::text_size(TextRole::Control))
                        .text_color(muted)
                        .child(empty)
                }
            })
            .on_query(move |_, _, cx| on_query.update(cx, |_, cx| cx.notify()))
            .on_confirm(move |IndexPath { row, .. }, window, cx| {
                workspace.update(cx, |this, cx| this.run_palette(row, window, cx))
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use crate::shell::modal::tests::{settle, window};
    use gpui::TestAppContext;
    use gpui_component::WindowExt as _;

    #[gpui::test]
    fn enter_runs_the_command_the_query_leaves_first(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        let label = workspace.read_with(cx, |this, _| {
            this.palette_items()
                .into_iter()
                .find(|item| matches!(item.cmd, crate::commands::Cmd::Gallery))
                .map(|item| item.label)
                .expect("the palette lists the gallery")
        });
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.open_palette(window, cx);
                if let Some(palette) = &this.palette {
                    palette
                        .command
                        .update(cx, |state, cx| state.set_query(label.clone(), window, cx));
                }
            })
        });
        settle(cx);
        cx.simulate_keystrokes("enter");
        settle(cx);
        workspace.read_with(cx, |this, _| {
            assert!(this.palette.is_none());
            assert!(this.gallery_open);
        });
    }

    #[gpui::test]
    fn arrows_move_the_highlight_of_the_palette(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.open_palette(window, cx)));
        settle(cx);
        let row = |cx: &mut gpui::VisualTestContext| {
            workspace.read_with(cx, |this, cx| {
                this.palette
                    .as_ref()
                    .and_then(|p| p.command.read(cx).selected_index())
                    .map(|ix| ix.row)
            })
        };
        let first = row(cx);
        assert!(first.is_some(), "the first command starts highlighted");
        cx.simulate_keystrokes("down down");
        settle(cx);
        assert_eq!(row(cx), first.map(|row| row + 2));
        cx.simulate_keystrokes("up");
        settle(cx);
        assert_eq!(row(cx), first.map(|row| row + 1));
    }

    #[gpui::test]
    fn escape_closes_the_palette(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.open_palette(window, cx)));
        settle(cx);
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert!(workspace.read_with(cx, |this, _| this.palette.is_none()));
        assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));
    }
}
