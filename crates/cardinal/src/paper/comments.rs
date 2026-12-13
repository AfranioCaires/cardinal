//! The Comments panel of a paper: its threads, each named after the block it is pinned to, and the box that answers
//! the selected block's thread or starts one on it.

use crate::theme::tokens::{SPACE_10, SPACE_12, SPACE_2, SPACE_4, SPACE_6, SPACE_8};
use cardinal_core::paper::{BlockId, BlockKind, Paper};
use cardinal_core::project::{Comment, Project};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, SharedString, Styled, Window};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Textarea;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::Sizable;
use gpui_kit_assets::IconName;

use crate::panels::comments::when;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// Longest a block's name gets before it is cut.
const LABEL_CHARS: usize = 48;

/// What a block of `paper` is called where comments name it, with its icon.
pub(crate) fn block_label(paper: &Paper, project: &Project, block: BlockId) -> (IconName, String) {
    let cut = |text: &str| -> String {
        let line = text.lines().next().unwrap_or("").trim();
        if line.chars().count() > LABEL_CHARS {
            format!("{}…", line.chars().take(LABEL_CHARS).collect::<String>())
        } else {
            line.to_string()
        }
    };
    let Some(found) = paper.block(block) else {
        return (IconName::FileText, String::new());
    };
    match &found.kind {
        BlockKind::Heading { text, .. } => (IconName::Heading, cut(&text.text)),
        BlockKind::Diagram { .. } => {
            let name = paper
                .diagram_caption(project, block)
                .map(|(n, name)| format!("{} {n} — {name}", tr!("paper.diagram")))
                .unwrap_or_else(|| tr!("paper.diagram").to_string());
            (IconName::Network, name)
        }
        BlockKind::Table { rows } => {
            let first: Vec<&str> = rows
                .first()
                .map(|row| {
                    row.iter()
                        .map(|c| c.text.as_str())
                        .filter(|t| !t.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            (IconName::Table, cut(&first.join(" · ")))
        }
        BlockKind::Image { caption, .. } => (
            IconName::Image,
            if caption.is_empty() {
                tr!("paper.image").to_string()
            } else {
                cut(caption)
            },
        ),
        BlockKind::Code { text, .. } => (IconName::Code, cut(text)),
        kind => (IconName::FileText, kind.text().map(cut).unwrap_or_default()),
    }
}

impl Workspace {
    /// What the status bar says of the selection in `paper`: the words selected in the block being written, or
    /// the block selected.
    pub(crate) fn paper_selection_label(&self, paper: &Paper, cx: &gpui::App) -> Option<String> {
        let words = self.paper_selected_words(cx);
        if words > 0 {
            return Some(cardinal_i18n::tr_n!("paper.words_selected", words));
        }
        if self.paper.editing.is_some() {
            return None;
        }
        let project = self.doc()?.project_ref();
        let broken = cardinal_paper::broken_links(paper, project).len();
        let named = self.paper.selected.and_then(|block| {
            let (_, name) = block_label(paper, project, block);
            (!name.is_empty()).then_some(name)
        });
        named.or_else(|| (broken > 0).then(|| cardinal_i18n::tr_n!("paper.link.broken", broken)))
    }

    /// The Comments panel of the open paper.
    pub(crate) fn render_paper_comments(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.panes.author_input.read(cx).value().is_empty() && !self.settings.author.is_empty() {
            let text = self.settings.author.clone();
            self.panes
                .author_input
                .update(cx, |s, cx| s.set_value(text, window, cx));
        }
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let Some(paper) = doc.paper() else {
            return div().into_any_element();
        };
        let project = doc.project_ref();
        let all: Vec<&Comment> = project
            .comments
            .iter()
            .filter(|c| c.model == paper.id)
            .collect();
        let mut threads: Vec<&Comment> = all
            .iter()
            .copied()
            .filter(|c| c.reply_to.is_none())
            .collect();
        threads.sort_by_key(|c| c.block.and_then(|b| paper.index_of(b)));
        let resolved = threads.iter().filter(|c| c.resolved).count();
        let show_resolved = self.panes.show_resolved;
        let selected = self.paper.selected;
        let mut list = div().flex().flex_col();
        for (index, thread) in threads
            .iter()
            .filter(|c| show_resolved || !c.resolved)
            .enumerate()
        {
            let active = thread.block.is_some() && thread.block == selected && !thread.resolved;
            let replies: Vec<&Comment> = all
                .iter()
                .copied()
                .filter(|r| r.reply_to == Some(thread.id))
                .collect();
            let anchor = thread.block.map(|b| block_label(paper, project, b));
            let entry = |comment: &Comment| {
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(SPACE_6))
                            .min_w(px(0.0))
                            .text_size(ui::text_size(ui::TextRole::Label))
                            .child(div().font_weight(FontWeight::SEMIBOLD).truncate().child(
                                SharedString::from(if comment.author.is_empty() {
                                    tr!("comments.anonymous").to_string()
                                } else {
                                    comment.author.clone()
                                }),
                            ))
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(tokens.text_muted)
                                    .child(SharedString::from(when(&comment.created))),
                            ),
                    )
                    .child(
                        div()
                            .mt(px(SPACE_2))
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .line_height(ui::line_height(ui::TextRole::Code))
                            .when(comment.resolved, |d| d.text_color(tokens.text_muted))
                            .child(SharedString::from(comment.text.clone())),
                    )
            };
            let id = thread.id;
            let block = thread.block;
            let mut card = div()
                .p(px(SPACE_12))
                .when(index > 0, |d| d.border_t_1().border_color(tokens.hairline))
                .when(active, |d| d.bg(tokens.chrome))
                .when_some(anchor, |d, (icon, name)| {
                    d.child(
                        ui::plain_button(("paper-thread", id as usize))
                            .mb(px(SPACE_6))
                            .ml(px(-4.0))
                            .px(px(SPACE_4))
                            .h(px(22.0))
                            .accessibility_label(SharedString::from(name.clone()))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(block) = block {
                                    this.paper_commit(cx);
                                    this.paper.selected = Some(block);
                                    cx.notify();
                                }
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(SPACE_6))
                                    .min_w(px(0.0))
                                    .text_size(ui::text_size(ui::TextRole::Control))
                                    .font_weight(FontWeight::NORMAL)
                                    .child(ui::icon_sized(
                                        icon,
                                        tokens.text_muted,
                                        ui::IconSize::Inline,
                                    ))
                                    .child(
                                        div()
                                            .min_w(px(0.0))
                                            .truncate()
                                            .underline()
                                            .text_decoration_color(tokens.border_hover)
                                            .child(SharedString::from(name)),
                                    ),
                            ),
                    )
                })
                .child(entry(thread));
            for reply in replies {
                card = card.child(div().mt(px(SPACE_10)).ml(px(SPACE_12)).child(entry(reply)));
            }
            if active {
                card = card.child(
                    div()
                        .flex()
                        .gap(px(SPACE_4))
                        .mt(px(SPACE_8))
                        .ml(px(-8.0))
                        .child(
                            small_ghost(
                                SharedString::from(format!("paper-reply-{id}")),
                                tr!("comments.reply"),
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.panes.reply_to = Some(id);
                                    this.panes
                                        .comment_input
                                        .update(cx, |state, cx| state.focus(window, cx));
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            small_ghost(
                                SharedString::from(format!("paper-resolve-{id}")),
                                tr!("comments.resolve"),
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.edit_comment(id, cx, |c| c.resolved = true)
                                },
                            )),
                        ),
                );
            }
            list = list.child(card);
        }
        let target_block = self
            .panes
            .reply_to
            .and_then(|id| all.iter().find(|c| c.id == id))
            .and_then(|c| c.block)
            .or(selected);
        let target = target_block.map(|b| block_label(paper, project, b).1);
        let replying = self.panes.reply_to.is_some();
        let prompt = match (replying, target) {
            (true, Some(name)) => tr!("paper.comments.reply_on", name = name),
            (true, None) => tr!("comments.replying").to_string(),
            (false, Some(name)) => tr!("comments.comment_on", name = name),
            (false, None) => tr!("comments.comment_model").to_string(),
        };
        let composer = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(SPACE_6))
            .px(px(SPACE_12))
            .py(px(SPACE_10))
            .border_t_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(div().truncate().child(SharedString::from(prompt)))
                    .when(replying, |d| {
                        d.child(
                            small_ghost("paper-reply-cancel", tr!("comments.cancel_reply"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.panes.reply_to = None;
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .child(Textarea::new(&self.panes.comment_input).small().h(px(64.0)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_6))
                    .child(
                        div().flex_1().child(
                            ui::input(&self.panes.author_input)
                                .aria_label(tr!("side.author_placeholder")),
                        ),
                    )
                    .child(
                        ui::button(
                            tokens,
                            "paper-comment-post",
                            if replying {
                                tr!("comments.reply")
                            } else {
                                tr!("comments.post")
                            },
                            ui::Kind::Primary,
                        )
                        .on_click(cx.listener(|this, _, window, cx| this.post_comment(window, cx))),
                    ),
            );
        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(40.0))
                    .flex_none()
                    .pl(px(SPACE_12))
                    .pr(px(SPACE_6))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_8))
                    .text_size(ui::text_size(ui::TextRole::Label))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.text_muted)
                    .child(div().flex_1().truncate().child(tr!("paper.comments.title")))
                    .when(resolved > 0, |d| {
                        d.child(
                            small_ghost(
                                "paper-comments-resolved",
                                if show_resolved {
                                    tr!("comments.hide_resolved").to_string()
                                } else {
                                    tr!("paper.comments.resolved", count = resolved)
                                },
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.panes.show_resolved = !this.panes.show_resolved;
                                cx.notify();
                            })),
                        )
                    }),
            )
            .child(
                div()
                    .id("paper-comments")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scrollbar()
                    .child(list),
            )
            .child(composer)
            .into_any_element()
    }
}

/// A small ghost button of the panel.
fn small_ghost(id: impl Into<gpui::ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .h(ui::height(ui::Control::Button))
        .px(px(SPACE_8))
        .text_size(ui::text_size(ui::TextRole::Control))
        .label(label)
}
