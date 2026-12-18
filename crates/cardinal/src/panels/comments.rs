//! The Comments panel: threaded review comments pinned to the model, an element or a spot on the canvas.
//!
//! Comments live in the project ([`cardinal_core::project::Comment`]), not in a diagram, and are filtered by the active model.
//! A comment with `reply_to` set belongs to the thread of its parent; `thread.rs` draws one thread and `time.rs` converts timestamps.
use crate::doc::Document;
use crate::theme::tokens::{inset, space};
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::{Tone, Workspace};
use cardinal_core::project::Comment;
use cardinal_core::ElementId;
use cardinal_i18n::tr;
use gpui::{
    div, list, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, SharedString, Styled,
    Window,
};
use gpui_component::scroll::Scrollbar;
use std::rc::Rc;
use web_time::{SystemTime, UNIX_EPOCH};

#[cfg(test)]
mod tests;
mod thread;
mod time;
pub(crate) use time::*;

/// A row of the comments list, which builds only the rows in view.
#[derive(Clone, Copy)]
enum CommentRow {
    Header,
    Thread(u32),
}

/// How tall an unmeasured row is assumed to be, so the scrollbar is sized before every row has been seen.
const ROW_HINT_H: f32 = 120.0;

impl Workspace {
    fn author(&self, cx: &gpui::App) -> String {
        let typed = self.panes.author_input.read(cx).value().trim().to_string();
        if !typed.is_empty() {
            return typed;
        }
        std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_default()
    }

    /// Returns the author name for a new comment: the typed name, else the `USERNAME` or `USER` environment variable.
    /// A changed name is saved to the settings so it is remembered next time.
    pub(crate) fn sign_comment(&mut self, cx: &gpui::App) -> String {
        let author = self.author(cx);
        if self.settings.author != author {
            self.settings.author = author.clone();
            self.settings.save();
        }
        author
    }

    pub(crate) fn post_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.panes.comment_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        let author = self.sign_comment(cx);
        let reply_to = self.panes.reply_to.take();
        let Some(doc) = self.doc_mut() else { return };
        let on_paper = doc.active_paper.is_some();
        let element = match reply_to {
            Some(_) => None,
            None if on_paper => None,
            None => (doc.selection.len() == 1).then(|| doc.selection[0]),
        };
        let model = doc.open_item().clone();
        let block = self
            .paper
            .selected
            .filter(|_| on_paper && reply_to.is_none());
        let Some(doc) = self.doc_mut() else { return };
        doc.edit_project(|project| {
            let id = project.next_comment_id();
            project.comments.push(Comment {
                id,
                model,
                element,
                block,
                author,
                text,
                created: rfc3339(now_secs()),
                resolved: false,
                reply_to,
                at: None,
            });
        });
        self.panes
            .comment_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    /// Applies `change` to the comment with `id` as one project edit; does nothing when it no longer exists.
    pub(crate) fn edit_comment(
        &mut self,
        id: u32,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Comment),
    ) {
        if let Some(doc) = self.doc_mut() {
            doc.edit_project(|project| {
                if let Some(comment) = project.comments.iter_mut().find(|c| c.id == id) {
                    change(comment);
                }
            });
        }
        cx.notify();
    }

    /// Asks before deleting a comment together with all of its replies, which undo doesn't bring back.
    pub(crate) fn delete_comment(&mut self, id: u32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let replies = doc
            .project_ref()
            .comments
            .iter()
            .filter(|c| c.reply_to == Some(id))
            .count();
        let confirm = crate::panels::confirm::Confirm::new(
            tr!("comments.delete_title"),
            match replies {
                0 => tr!("comments.delete_detail_alone").to_string(),
                n => cardinal_i18n::tr_n!("comments.delete_detail", n),
            },
            vec![
                (tr!("comments.delete"), Kind::Danger),
                (tr!("shell.cancel"), Kind::Quiet),
            ],
            1,
            move |this, choice, _, cx| {
                if choice != 0 {
                    return;
                }
                if let Some(doc) = this.doc_mut() {
                    doc.edit_project(|project| {
                        project
                            .comments
                            .retain(|c| c.id != id && c.reply_to != Some(id))
                    });
                }
                this.say(crate::workspace::said!(tr!("comments.deleted")), Tone::Info);
                cx.notify();
            },
        );
        self.ask(confirm, window, cx);
    }

    /// The element the panel is narrowed to, the threads it shows and how many threads are resolved.
    fn comment_threads(&self, doc: &Document) -> (Option<ElementId>, Vec<u32>, usize) {
        let focus =
            (doc.selection.len() == 1 && doc.active_paper.is_none()).then(|| doc.selection[0]);
        let threads: Vec<&Comment> = doc
            .project_ref()
            .comments
            .iter()
            .filter(|c| &c.model == doc.open_item() && c.reply_to.is_none())
            .filter(|c| focus.is_none() || c.element == focus)
            .collect();
        let resolved = threads.iter().filter(|c| c.resolved).count();
        let shown = threads
            .iter()
            .filter(|c| self.panes.show_resolved || !c.resolved)
            .map(|c| c.id)
            .collect();
        (focus, shown, resolved)
    }

    /// The header of the list, or the thread `id` with its replies, as the list asks for them while they are in view.
    fn comment_row(
        &mut self,
        row: CommentRow,
        last: bool,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let (focus, shown, resolved) = self.comment_threads(doc);
        let show_resolved = self.panes.show_resolved;
        let element_name = |id: Option<ElementId>| {
            id.and_then(|id| doc.diagram.get(id))
                .map(|e| match e.text.trim() {
                    "" => e.kind.label().to_string(),
                    s => s.replace('\n', " "),
                })
        };
        let body = div()
            .px(px(inset::PANEL))
            .when(last, |d| d.pb(px(space::ROWS)))
            .when(!last && matches!(row, CommentRow::Thread(_)), |d| {
                d.pb(px(space::ROWS))
            });
        match row {
            CommentRow::Header => {
                let scope = match focus.and_then(|id| element_name(Some(id))) {
                    Some(name) => tr!("comments.scope_element", name = name),
                    None => tr!("comments.scope_model").to_string(),
                };
                body.pt(px(inset::PANEL))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .pb(px(space::RELATED))
                            .text_size(ui::text_size(ui::TextRole::Label))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(scope))
                            .when(resolved > 0, |d| {
                                d.child(
                                    ui::button(
                                        tokens,
                                        "comments-resolved",
                                        if show_resolved {
                                            tr!("comments.hide_resolved").to_string()
                                        } else {
                                            tr!("comments.show_resolved", count = resolved)
                                        },
                                        Kind::Quiet,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.panes.show_resolved = !this.panes.show_resolved;
                                            cx.notify();
                                        },
                                    )),
                                )
                            }),
                    )
                    .when(shown.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(ui::text_size(ui::TextRole::Control))
                                .text_color(tokens.text_muted)
                                .child(match (focus, resolved) {
                                    (_, 1..) => tr!("comments.empty_open"),
                                    (Some(_), _) => tr!("comments.empty_element"),
                                    (None, _) => tr!("comments.empty_model"),
                                }),
                        )
                    })
                    .into_any_element()
            }
            CommentRow::Thread(id) => {
                let comments = &doc.project_ref().comments;
                let Some(thread) = comments.iter().find(|c| c.id == id) else {
                    return body.into_any_element();
                };
                let replies: Vec<&Comment> = comments
                    .iter()
                    .filter(|r| r.reply_to == Some(id) && &r.model == doc.open_item())
                    .collect();
                body.child(
                    self.thread(
                        tokens,
                        thread,
                        &replies,
                        element_name(thread.element)
                            .map(|n| tr!("comments.on_element", name = n))
                            .or(thread.at.map(|_| tr!("comments.on_diagram").to_string())),
                        focus.is_none(),
                        cx,
                    ),
                )
                .into_any_element()
            }
        }
    }

    /// Renders the panel.
    /// With one element selected, only that element's threads are shown; otherwise every thread of the active model is.
    pub fn render_comments(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.panes.author_input.read(cx).value().is_empty() && !self.settings.author.is_empty() {
            let text = self.settings.author.clone();
            self.panes
                .author_input
                .update(cx, |s, cx| s.set_value(text, window, cx));
        }
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let (focus, shown, _) = self.comment_threads(doc);
        let element_name = |id: Option<ElementId>| {
            id.and_then(|id| doc.diagram.get(id))
                .map(|e| match e.text.trim() {
                    "" => e.kind.label().to_string(),
                    s => s.replace('\n', " "),
                })
        };
        let rows: Rc<Vec<CommentRow>> = Rc::new(
            std::iter::once(CommentRow::Header)
                .chain(shown.into_iter().map(CommentRow::Thread))
                .collect(),
        );
        let state = self.panes.comment_list.clone();
        let old = state.item_count();
        if old == 0 {
            state.reset_with_uniform_height(rows.len(), px(ROW_HINT_H));
        } else if old != rows.len() {
            state.splice(0..old, rows.len());
        }
        state.remeasure_items(0..rows.len().min(1));
        let workspace = cx.entity();
        let list_tokens = *tokens;
        let last = rows.len().saturating_sub(1);
        let list = list(state.clone(), move |ix, _, cx| {
            let Some(row) = rows.get(ix).copied() else {
                return div().into_any_element();
            };
            ui::list_row(workspace.update(cx, |this, cx| {
                this.comment_row(row, ix == last, &list_tokens, cx)
            }))
        });

        let target = match (
            self.panes.reply_to,
            focus.and_then(|id| element_name(Some(id))),
        ) {
            (Some(_), _) => tr!("comments.replying").to_string(),
            (None, Some(name)) => tr!("comments.comment_on", name = name),
            (None, None) => tr!("comments.comment_model").to_string(),
        };
        let composer = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .px(px(inset::PANEL))
            .py(px(inset::PANEL))
            .border_t_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(target))
                    .when(self.panes.reply_to.is_some(), |d| {
                        d.child(
                            ui::button(
                                tokens,
                                "reply-cancel",
                                tr!("comments.cancel_reply"),
                                Kind::Quiet,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.panes.reply_to = None;
                                cx.notify();
                            })),
                        )
                    }),
            )
            .child(ui::textarea(&self.panes.comment_input, ui::Lines::Short))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::RELATED))
                    .child(
                        div().flex_1().child(
                            ui::input(&self.panes.author_input)
                                .aria_label(tr!("side.author_placeholder")),
                        ),
                    )
                    .child(
                        ui::button(tokens, "comment-post", tr!("comments.post"), Kind::Primary)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.post_comment(window, cx)),
                            ),
                    ),
            );

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("comments-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .relative()
                    .child(list.size_full())
                    .child(Scrollbar::new(&state)),
            )
            .child(composer)
            .into_any_element()
    }
}
