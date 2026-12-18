//! Searching the elements of every project in the current workspace, on the kit's `Command` list.
use cardinal_core::project::ModelId;
use cardinal_core::space::{self, Entry};
use cardinal_core::ElementId;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, Context, Entity, IntoElement, ParentElement, SharedString, Styled, Task,
    Window,
};
use gpui_component::command::{Command, CommandItem, CommandState};
use gpui_component::IndexPath;
use std::path::Path;

use crate::shell::modal::Modal;
use crate::theme::{tokens, Tokens};
use crate::ui::{self, Component, TextRole, TextRoleExt as _};
use crate::workspace::Workspace;

/// Most matches the list shows.
const LIMIT: usize = 60;
/// Tallest the list grows before it scrolls, in pixels.
const LIST_HEIGHT: f32 = 420.0;

/// State of the open search: the query field and the elements it looks through, once they are read.
pub struct SpaceSearch {
    pub(super) command: Entity<CommandState>,
    index: Option<Vec<Entry>>,
    _reading: Task<()>,
}

impl Workspace {
    /// Opens the workspace search, or closes it when it is already open. The projects are read in the background.
    pub(crate) fn open_space_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal_shown(Modal::SpaceSearch) {
            self.dismiss_modal(Modal::SpaceSearch, window, cx);
            return;
        }
        self.inspector.cancel_focus();
        self.close_app_menu(window, cx);
        let command = cx.new(|cx| CommandState::new(window, cx));
        let read = self.settings.space_index();
        let task = cx.spawn(async move |this, cx| {
            let entries = cx.background_spawn(async move { read() }).await;
            let Some(this) = this.upgrade() else { return };
            this.update(cx, |this, cx| {
                if let Some(search) = this.space_search.as_mut() {
                    search.index = Some(entries);
                }
                cx.notify();
            });
        });
        self.space_search = Some(SpaceSearch {
            command: command.clone(),
            index: None,
            _reading: task,
        });
        self.open_modal(Modal::SpaceSearch, window, cx);
        command.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    fn space_hits(&self, cx: &gpui::App) -> Vec<Entry> {
        let Some(search) = self.space_search.as_ref() else {
            return Vec::new();
        };
        let query = search.command.read(cx).query(cx).to_string();
        space::find(search.index.as_deref().unwrap_or_default(), &query, LIMIT)
            .into_iter()
            .cloned()
            .collect()
    }

    /// Opens the project, shows the model and selects the element a search hit points at.
    pub(crate) fn open_hit(
        &mut self,
        path: &Path,
        model: &ModelId,
        element: ElementId,
        cx: &mut Context<Self>,
    ) {
        self.open_path(path, cx);
        if self
            .doc()
            .is_some_and(|doc| doc.path.as_deref() == Some(path))
        {
            self.switch_model(model, cx);
            if let Some(doc) = self.doc_mut() {
                doc.needs_fit = false;
            }
            self.reveal(element, cx);
        }
    }

    fn run_space_hit(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        let hits = self.space_hits(cx);
        self.dismiss_modal(Modal::SpaceSearch, window, cx);
        let Some(hit) = hits.into_iter().nth(row) else {
            return;
        };
        self.open_hit(&hit.path, &hit.model, hit.element, cx);
    }

    /// The search dialog's body: the kit's command list over the elements that match the typed query.
    pub(crate) fn space_search_body(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(command) = self
            .space_search
            .as_ref()
            .map(|search| search.command.clone())
        else {
            return div().into_any_element();
        };
        let reading = self
            .space_search
            .as_ref()
            .is_some_and(|search| search.index.is_none());
        let items = self.space_hits(cx).into_iter().map(|hit| {
            let tokens = *tokens;
            let label = SharedString::from(hit.text.clone());
            let place = SharedString::from(format!("{} · {}", hit.project, hit.model_name));
            let kind = hit.kind;
            CommandItem::new().label(label.clone()).child(move |_, _| {
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(tokens::space::ROWS))
                    .text_role(TextRole::Control)
                    .child(div().min_w_0().truncate().child(label.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(tokens::space::RELATED))
                            .flex_none()
                            .text_role(TextRole::Label)
                            .text_color(tokens.text_muted)
                            .child(place.clone())
                            .child(ui::kbd(&tokens, &kind)),
                    )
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
            .placeholder(tr!("workspace.space_search_placeholder"))
            .empty(move |_, _, _| {
                div()
                    .px(px(tokens::inset::PANEL))
                    .py(px(tokens::inset::CONTROL))
                    .text_role(TextRole::Control)
                    .child(if reading {
                        tr!("workspace.space_search_reading")
                    } else {
                        tr!("workspace.space_search_none")
                    })
            })
            .on_query(move |_, _, cx| on_query.update(cx, |_, cx| cx.notify()))
            .on_confirm(move |IndexPath { row, .. }, window, cx| {
                workspace.update(cx, |this, cx| this.run_space_hit(row, window, cx))
            })
            .into_any_element()
    }
}
