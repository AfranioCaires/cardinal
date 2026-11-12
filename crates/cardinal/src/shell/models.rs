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

use crate::theme::Tokens;
use crate::ui;
use crate::workspace::{Tone, Workspace};

/// Short localized tag shown on tabs and the model bar for a diagram kind.
pub fn kind_chip(k: DiagramKind) -> &'static str {
    match k {
        DiagramKind::Conceptual => tr!("shell.chip.conceptual"),
        DiagramKind::Logical => tr!("shell.chip.logical"),
        DiagramKind::Document => tr!("shell.chip.document"),
        DiagramKind::Wireframe => tr!("shell.chip.wireframe"),
        DiagramKind::OrgChart => tr!("shell.chip.org_chart"),
        DiagramKind::Tree => tr!("shell.chip.tree"),
        DiagramKind::MindMap => tr!("shell.chip.mind_map"),
        DiagramKind::Network => tr!("shell.chip.network"),
        DiagramKind::C4 => tr!("shell.chip.c4"),
        DiagramKind::Dfd => tr!("shell.chip.dfd"),
        DiagramKind::EventStorming => tr!("shell.chip.event_storming"),
        DiagramKind::Bpmn => tr!("shell.chip.bpmn"),
        DiagramKind::Flowchart => tr!("shell.chip.flowchart"),
        DiagramKind::Activity => tr!("shell.chip.activity"),
        DiagramKind::Wbs => tr!("shell.chip.wbs"),
        DiagramKind::Free => tr!("shell.chip.free"),
        DiagramKind::Class => tr!("shell.chip.class"),
        DiagramKind::UseCase => tr!("shell.chip.use_case"),
        DiagramKind::Sequence => tr!("shell.chip.sequence"),
        DiagramKind::State => tr!("shell.chip.state"),
        DiagramKind::SystemDesign => tr!("shell.chip.system_design"),
        DiagramKind::Excalidraw => tr!("shell.chip.excalidraw"),
    }
}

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
        let n = doc.models().iter().filter(|m| m.1 == kind).count() + 1;
        doc.add_model(Diagram::new(kind, format!("{}_{n}", kind.label())));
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
                let _ = this.update(cx, |this, cx| {
                    if let Some(doc) = this.doc_mut() {
                        doc.remove_model(&id);
                    }
                    this.say(tr!("shell.model_removed", name = name), Tone::Ok);
                    this.after_switch(cx);
                });
            }
        })
        .detach();
    }

    /// Renders the model tabs followed by the view chips, or an empty element when there is nothing to choose between.
    pub fn render_model_bar(&mut self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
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
        let hov = t.hover;
        let side_hidden = self.settings.side_hidden;
        let mut bar = div()
            .id("model-bar")
            .h(px(32.0))
            .flex_none()
            .px(px(8.0))
            .when(side_hidden, |d| d.pr(px(44.0)))
            .flex()
            .items_center()
            .gap(px(2.0))
            .bg(t.chrome)
            .border_b_1()
            .border_color(t.hairline)
            .overflow_x_scroll();
        for (id, kind, name) in models {
            let is_active = id == active;
            let is_linked = linked.contains(&id);
            let target = id.clone();
            bar = bar.child(
                div()
                    .id(SharedString::from(format!("model-{}", id.0)))
                    .flex_none()
                    .max_w(px(200.0))
                    .h(px(24.0))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .when(is_active, |d| {
                        d.bg(t.panel).border_1().border_color(t.hairline)
                    })
                    .when(!is_active, |d| d.hover(move |s| s.bg(hov)))
                    .on_click(cx.listener(move |this, _, _, cx| this.switch_model(&target, cx)))
                    .child(
                        div()
                            .text_size(px(10.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if is_active {
                                t.accent_text
                            } else {
                                t.text_faint
                            })
                            .child(kind_chip(kind)),
                    )
                    .child(
                        div()
                            .min_w(px(0.0))
                            .text_size(px(12.0))
                            .truncate()
                            .text_color(if is_active { t.text } else { t.text_muted })
                            .child(SharedString::from(name)),
                    )
                    .when(is_linked, |d| {
                        d.child(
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
                                    t.text_faint,
                                    11.0,
                                )),
                        )
                    }),
            );
        }
        bar = bar.when(several, |b| {
            b.child(
                ui::icon_button(t, "model-add", gpui_kit_assets::IconName::Plus, false)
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
        bar.child(self.render_views(t, cx)).into_any_element()
    }
}
