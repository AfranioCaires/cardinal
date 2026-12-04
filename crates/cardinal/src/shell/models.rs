//! Switching, adding and removing the models of a project, and the model bar that lists them.
//!
//! A project holds several models (conceptual, logical, flowchart and so on) while the document edits one at a time (`Document::active_model`).
//! The bar is hidden for a project with a single model and no views.
use cardinal_core::project::ModelId;
use cardinal_core::{Diagram, DiagramKind};
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled,
    Window,
};
use gpui_component::tab::{Tab, TabBar};
use gpui_component::Sizable;

use crate::theme::Tokens;
use crate::ui;
use crate::workspace::{Tone, Workspace};

impl Workspace {
    /// Makes `id` the active model; does nothing if it is already active or unknown.
    pub fn switch_model(&mut self, id: &ModelId, cx: &mut Context<Self>) {
        if let Some(doc) = self.doc_mut() {
            if doc.switch_model(id) {
                self.after_switch(cx);
            }
        }
    }

    /// Adds an empty model of `kind`, named after its kind and a running number, and switches to it.
    pub fn add_model(&mut self, kind: DiagramKind, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let number = doc.models().iter().filter(|m| m.1 == kind).count() + 1;
        doc.add_model(Diagram::new(kind, format!("{}_{number}", kind.label())));
        self.say(
            tr!("shell.model_added", kind = kind.label().to_lowercase()),
            Tone::Info,
        );
        self.after_switch(cx);
    }

    /// Asks for confirmation, then removes the active model.
    /// Refuses to remove the last model; the dialog warns when other models were derived from this one.
    pub fn remove_active_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        if doc.models().len() < 2 {
            self.say(tr!("shell.model_last"), Tone::Info);
            cx.notify();
            return;
        }
        let id = doc.active_model.clone();
        let name = doc.diagram.name.clone();
        let derived = doc.project_ref().derived_from(&id).count();
        let detail = if derived > 0 {
            tr!("shell.model_remove_derived").to_string()
        } else {
            tr!("shell.model_remove_plain").to_string()
        };
        let answer = window.prompt(
            gpui::PromptLevel::Warning,
            &tr!("shell.model_remove_title", name = name),
            Some(&detail),
            &[tr!("shell.remove"), tr!("shell.cancel")],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if answer.await.ok() == Some(0) {
                if let Some(this) = this.upgrade() {
                    this.update(cx, |this, cx| {
                        if let Some(doc) = this.doc_mut() {
                            doc.remove_model(&id);
                        }
                        this.say(tr!("shell.model_removed", name = name), Tone::Ok);
                        this.after_switch(cx);
                    });
                }
            }
        })
        .detach();
    }

    /// Renders the model tabs followed by the view chips, or an empty element when there is nothing to choose between.
    pub fn render_model_bar(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let models = doc.models();
        let several = models.len() > 1;
        if !several && self.views().is_empty() {
            return div().into_any_element();
        }
        let models = if several { models } else { Vec::new() };
        let active = doc.active_model.clone();
        let linked: Vec<ModelId> = doc
            .project_ref()
            .links
            .iter()
            .map(|l| l.to.clone())
            .collect();
        let side_hidden = self.settings.side_hidden;
        let ids: Vec<ModelId> = models.iter().map(|(id, _, _)| id.clone()).collect();
        let selected = ids.iter().position(|id| *id == active);
        let tabs = TabBar::new("model-tabs")
            .segmented()
            .small()
            .when_some(selected, |bar, index| bar.selected_index(index))
            .on_click(cx.listener(move |this, index: &usize, _, cx| {
                if let Some(id) = ids.get(*index) {
                    this.switch_model(&id.clone(), cx);
                }
            }))
            .children(models.into_iter().map(|(id, kind, name)| {
                let is_active = id == active;
                let is_linked = linked.contains(&id);
                Tab::new().aria_label(name.clone()).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(10.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if is_active {
                                    tokens.accent_text
                                } else {
                                    tokens.text_faint
                                })
                                .child((crate::kinds::ui(kind).chip)()),
                        )
                        .child(
                            div()
                                .min_w(px(0.0))
                                .max_w(px(180.0))
                                .text_size(px(12.0))
                                .truncate()
                                .child(SharedString::from(name)),
                        )
                        .when(is_linked, |row| {
                            row.child(
                                div()
                                    .id(SharedString::from(format!("model-link-{}", id.0)))
                                    .tooltip(|w, cx| {
                                        gpui_component::tooltip::Tooltip::new(tr!(
                                            "shell.model_linked_tip"
                                        ))
                                        .build(w, cx)
                                    })
                                    .child(ui::icon(
                                        gpui_kit_assets::IconName::Network,
                                        tokens.text_faint,
                                        11.0,
                                    )),
                            )
                        }),
                )
            }));
        let mut bar = div()
            .id("model-bar")
            .h(px(32.0))
            .flex_none()
            .px(px(8.0))
            .when(side_hidden, |d| d.pr(px(44.0)))
            .flex()
            .items_center()
            .gap(px(2.0))
            .bg(tokens.chrome)
            .border_b_1()
            .border_color(tokens.hairline)
            .overflow_x_hidden()
            .child(div().min_w(px(0.0)).flex_shrink(1.0).child(tabs));
        bar = bar.when(several, |b| {
            b.child(
                ui::icon_button(tokens, "model-add", gpui_kit_assets::IconName::Plus, false)
                    .tooltip(|w, cx| {
                        gpui_component::tooltip::Tooltip::new(tr!("shell.model_add_tip"))
                            .build(w, cx)
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_palette_with(
                            cardinal_i18n::tr!("palette.search_add_model"),
                            window,
                            cx,
                        )
                    })),
            )
        });
        bar.child(self.render_views(tokens, cx)).into_any_element()
    }
}
