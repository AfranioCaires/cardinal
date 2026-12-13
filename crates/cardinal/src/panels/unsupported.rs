//! The dialog for content no editor reads yet: a diagram or file of a kind Cardinal does not support.
//!
//! Callers hand the content to [`Workspace::report_unsupported`], which has no window; the workspace opens the dialog
//! on its next render. The dialog offers to open the raw text as a document.
use cardinal_core::paper::Paper;
use cardinal_core::project::{ModelId, Project};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, Context, IntoElement, Window};

use crate::doc::Document;
use crate::shell::modal::Modal;
use crate::shell::start::parts::{empty, Illustration};
use crate::theme::tokens::{SPACE_16, SPACE_4, SPACE_8};
use crate::theme::Tokens;
use crate::ui::{self, Kind, TextRole, TextRoleExt as _};
use crate::workspace::Workspace;

/// Content that was refused, with what the dialog says about it.
pub struct Unsupported {
    /// The kind of content, such as `Mermaid diagram: gantt`.
    pub kind: String,
    /// The name of the document the text opens as.
    pub name: String,
    /// The raw text.
    pub text: String,
}

impl Workspace {
    /// Remembers `found`, so the dialog opens on the next render.
    pub(crate) fn report_unsupported(&mut self, found: Unsupported, cx: &mut Context<Self>) {
        self.unsupported = Some(found);
        cx.notify();
    }

    /// Opens the dialog for refused content that is waiting for a window.
    pub(crate) fn open_pending_unsupported(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.modals.iter().any(|(m, _)| *m == Modal::Unsupported);
        if self.unsupported.is_none() || shown {
            return;
        }
        cx.defer_in(window, |this, window, cx| {
            if this.unsupported.is_some() {
                this.open_modal(Modal::Unsupported, window, cx);
            }
        });
    }

    /// Closes the dialog and opens the refused text as a document.
    fn open_unsupported_as_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(found) = self.unsupported.take() else {
            return;
        };
        self.shut(Modal::Unsupported, window, cx);
        let mut project = Project::new(found.name.clone());
        project.papers.push(Paper::raw_text(
            ModelId("m1".into()),
            found.name,
            &found.text,
        ));
        let doc = Document::from_project(self.new_doc_id(), project);
        self.add_doc(doc, cx);
        cx.notify();
    }

    pub(crate) fn unsupported_body(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(found) = self.unsupported.as_ref() else {
            return div();
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(SPACE_4))
            .child(empty(
                tokens,
                Illustration::Broken,
                tr!("workspace.unsupported_title"),
                None,
            ))
            .child(
                div()
                    .text_role(TextRole::Body)
                    .text_color(tokens.text_muted)
                    .child(found.kind.clone()),
            )
            .child(
                div()
                    .mt(px(SPACE_16))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_8))
                    .child(
                        ui::dialog_button(
                            tokens,
                            "unsupported-close",
                            tr!("workspace.unsupported_close"),
                            Kind::Quiet,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.dismiss_modal(Modal::Unsupported, window, cx);
                        })),
                    )
                    .child(
                        ui::dialog_button(
                            tokens,
                            "unsupported-text",
                            tr!("workspace.unsupported_as_text"),
                            Kind::Primary,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_unsupported_as_text(window, cx);
                        })),
                    ),
            )
    }
}

#[cfg(test)]
mod tests;
