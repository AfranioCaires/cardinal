//! The Text panel: edits the active diagram as text-format source (`docs/text-format.md`) or Mermaid.
//!
//! The editor is regenerated from the diagram when the document changes (`sync_dsl`) and written back with Apply, which parses the text against the current diagram so unmentioned layout and properties survive.
//! A failed parse leaves the diagram untouched and lists the errors.
use crate::theme::tokens::{SPACE_10, SPACE_12, SPACE_2, SPACE_6, SPACE_8};
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, Context, Focusable as _, IntoElement, SharedString, Styled, Window,
};
use gpui_component::input::Editor;
use gpui_component::Sizable;

use crate::panels::text_sync::TextLanguage;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::{Tone, Workspace};

impl Workspace {
    fn sync_dsl(&mut self, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let source = (doc.id, doc.rev);
        let typing = self
            .panes
            .dsl_input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        let current = self.panes.dsl_source == Some(source);
        let same_doc = self.panes.dsl_source.is_some_and(|(id, _)| id == doc.id);
        if !force && (current || (same_doc && typing)) {
            return;
        }
        let language = self.text_language(doc.diagram.kind);
        let text = match (doc.diagram.kind, language) {
            (cardinal_core::DiagramKind::Document, _) => {
                cardinal_interop::nosql::json_schema(&doc.diagram)
            }
            (_, TextLanguage::Eraser) => cardinal_interop::eraser(&doc.diagram),
            (_, TextLanguage::Mermaid) => cardinal_interop::mermaid(&doc.diagram),
            (_, TextLanguage::Model) => cardinal_interop::dsl::print(&doc.diagram),
        };
        self.panes.dsl_text = text.clone();
        self.panes
            .dsl_input
            .update(cx, |s, cx| s.set_value(text, window, cx));
        self.panes.dsl_source = Some(source);
        self.panes.dsl_errors.clear();
        self.panes.dsl_sel.clear();
    }

    fn apply_dsl(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.panes.dsl_input.read(cx).value().to_string();
        let Some(kind) = self.doc().map(|doc| doc.diagram.kind) else {
            return;
        };
        let language = self.text_language(kind);
        let Some(doc) = self.doc_mut() else { return };
        if language != TextLanguage::Eraser && !super::text_sync::writable(kind) {
            return;
        }
        let res = match language {
            TextLanguage::Eraser => {
                cardinal_interop::apply_eraser(&text, &doc.diagram).map(|read| read.diagram)
            }
            TextLanguage::Mermaid => cardinal_interop::apply_mermaid(&text, &doc.diagram),
            TextLanguage::Model => cardinal_interop::dsl::apply(&text, &doc.diagram),
        };
        match res {
            Ok(new) => {
                doc.edit(tr!("text_panel.edit_label"), |d| *d = new);
                self.panes.dsl_text = text;
                self.panes.dsl_errors.clear();
                self.inspector.invalidate();
                self.sync_dsl(true, window, cx);
                self.say(crate::workspace::said!(tr!("text_panel.applied")), Tone::Ok);
            }
            Err(errors) => {
                self.panes.dsl_errors = errors.iter().map(ToString::to_string).collect();
            }
        }
        cx.notify();
    }

    /// Renders the editor, its Apply button and any parse errors, regenerating the text first when the document changed.
    pub fn render_text(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.sync_dsl(false, window, cx);
        self.show_selection_in_text(window, cx);
        let kind = self
            .doc()
            .map_or(cardinal_core::DiagramKind::Conceptual, |d| d.diagram.kind);
        let language = self.text_language(kind);
        let offered = super::text_sync::languages(kind);
        let read_only = language != TextLanguage::Eraser && !super::text_sync::writable(kind);
        let look = (tokens.dark, language == TextLanguage::Mermaid);
        if self.panes.dsl_highlight != Some(look) {
            let lang = if look.1 {
                super::syntax::Lang::Mermaid
            } else {
                super::syntax::Lang::Model
            };
            let factory = super::syntax::factory(tokens, lang);
            self.panes
                .dsl_input
                .update(cx, |s, cx| s.set_highlighter_factory(factory, cx));
            self.panes.dsl_highlight = Some(look);
        }
        let outdated = self
            .doc()
            .zip(self.panes.dsl_source)
            .is_some_and(|(d, (_, rev))| d.rev != rev);
        let errors = self.panes.dsl_errors.iter().map(|e| {
            div()
                .py(px(SPACE_2))
                .text_size(ui::text_size(ui::TextRole::Control))
                .text_color(tokens.danger)
                .child(SharedString::from(e.clone()))
        });
        let ent = cx.entity().downgrade();
        let names = offered.iter().map(|l| match l {
            TextLanguage::Model => "Cardinal",
            TextLanguage::Mermaid => "Mermaid",
            TextLanguage::Eraser => "Eraser",
        });
        let names: Vec<&str> = names.collect();
        let picker = ui::segmented(
            tokens,
            "dsl-language",
            &names,
            offered.iter().position(|l| *l == language).unwrap_or(0),
            {
                let offered = offered.clone();
                move |i, window, cx| {
                    let Some(chosen) = offered.get(i).copied() else {
                        return;
                    };
                    if let Some(ent) = ent.upgrade() {
                        ent.update(cx, |this, cx| {
                            let kind = this.doc().map(|doc| doc.diagram.kind);
                            if kind.is_some_and(|kind| this.text_language(kind) != chosen) {
                                this.panes.dsl_mermaid = chosen == TextLanguage::Mermaid;
                                this.panes.dsl_eraser = chosen == TextLanguage::Eraser;
                                this.sync_dsl(true, window, cx);
                            }
                            cx.notify();
                        });
                    }
                }
            },
        );
        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(SPACE_8))
            .px(px(SPACE_12))
            .py(px(SPACE_10))
            .when(offered.len() > 1, |d| d.child(picker))
            .when(read_only, |d| {
                d.child(
                    div()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(tokens.text_muted)
                        .child(if super::text_sync::lacks_text_form(kind) {
                            tr!("text_panel.no_text_form")
                        } else {
                            tr!("text_panel.read_only_hint")
                        }),
                )
            })
            .child(
                div()
                    .flex()
                    .gap(px(SPACE_6))
                    .when(!read_only, |d| {
                        d.child(
                            ui::button(tokens, "dsl-apply", tr!("text_panel.apply"), Kind::Primary)
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.apply_dsl(window, cx)),
                                ),
                        )
                    })
                    .child(
                        ui::button(tokens, "dsl-reload", tr!("text_panel.reload"), Kind::Quiet)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.sync_dsl(true, window, cx);
                                cx.notify();
                            })),
                    ),
            )
            .when(outdated, |d| {
                d.child(
                    div()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(tokens.warning)
                        .child(tr!("text_panel.outdated")),
                )
            })
            .children(errors)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .font_family(MONO_FONT)
                    .child(Editor::new(&self.panes.dsl_input).small().h_full()),
            )
    }
}

#[cfg(test)]
mod tests;
