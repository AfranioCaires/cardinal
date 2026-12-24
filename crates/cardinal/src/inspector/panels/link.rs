use super::*;
use crate::theme::tokens::space;
use cardinal_core::refs::LinkTarget;
use cardinal_i18n::tr;

use cardinal_core::Element;
use gpui::{
    div, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, Window,
};

use crate::doc::Document;
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::links::{element_name, paper_targets};
use crate::workspace::Workspace;

impl Workspace {
    /// Where the element links to: an address box with a button that follows it, the diagrams, documents and headings
    /// of the project to pick instead, and for a diagram, which of its elements.
    pub(super) fn section_link(
        &self,
        tokens: &Tokens,
        doc: &Document,
        element: &Element,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let id = element.id;
        let mut field = div().flex().gap(px(space::RELATED)).items_center().child(
            div()
                .flex_1()
                .child(self.input(Key::Link, tr!("inspector.link"))),
        );
        if !element.link.is_empty() {
            field = field.child(
                ui::button(tokens, "link-open", tr!("inspector.open_link"), Kind::Quiet)
                    .on_click(cx.listener(move |this, _, _, cx| this.open_link(id, cx))),
            );
        }
        let mut out = vec![div()
            .pt(px(space::ROWS))
            .child(row(tokens, tr!("inspector.link"), field))
            .into_any_element()];

        let current = doc.refs().resolve(&element.link);
        let targets: Vec<(SharedString, LinkTarget)> = doc
            .models()
            .into_iter()
            .map(|(model, kind, name)| {
                let label = format!("{}  {name}", (crate::kinds::ui(kind).chip)());
                (label.into(), LinkTarget::Model(model))
            })
            .chain(
                paper_targets(doc)
                    .into_iter()
                    .map(|(label, target)| (label.into(), target)),
            )
            .collect();
        let shown = match &current {
            Some(LinkTarget::Element(model, _)) => Some(LinkTarget::Model(model.clone())),
            other => other.clone(),
        };
        let chosen = shown.and_then(|shown| targets.iter().position(|(_, t)| *t == shown));
        let mut labels = vec![SharedString::from(tr!("inspector.link_none"))];
        labels.extend(targets.iter().map(|(label, _)| label.clone()));
        let pick = self.on_workspace(cx, move |this, index, cx| {
            let target = index.checked_sub(1).and_then(|i| targets.get(i));
            this.set_link(id, target.map(|(_, t)| t.clone()), cx);
        });
        let select = ui::select(
            window,
            cx,
            "link-target",
            gpui::relative(1.0),
            tr!("inspector.link_to"),
            labels,
            Some(chosen.map_or(0, |i| i + 1)),
            pick,
        );
        out.push(row(tokens, tr!("inspector.link_to"), select).into_any_element());

        let (model, part) = match current {
            Some(LinkTarget::Model(model)) => (model, None),
            Some(LinkTarget::Element(model, part)) => (model, Some(part)),
            _ => return out,
        };
        let Some(diagram) = doc.model_diagram(&model) else {
            return out;
        };
        let parts: Vec<_> = diagram
            .elements
            .iter()
            .filter(|e| !e.kind.is_line() && !e.text.trim().is_empty())
            .filter(|e| !(model == doc.active_model && e.id == id))
            .map(|e| (e.id, SharedString::from(element_name(e))))
            .collect();
        if parts.is_empty() {
            return out;
        }
        let chosen = part.and_then(|part| parts.iter().position(|(e, _)| *e == part));
        let mut labels = vec![SharedString::from(tr!("inspector.link_whole"))];
        labels.extend(parts.iter().map(|(_, label)| label.clone()));
        let pick = self.on_workspace(cx, move |this, index, cx| {
            let target = match index.checked_sub(1).and_then(|i| parts.get(i)) {
                Some((part, _)) => LinkTarget::Element(model.clone(), *part),
                None => LinkTarget::Model(model.clone()),
            };
            this.set_link(id, Some(target), cx);
        });
        let select = ui::select(
            window,
            cx,
            "link-element",
            gpui::relative(1.0),
            tr!("inspector.link_element"),
            labels,
            Some(chosen.map_or(0, |i| i + 1)),
            pick,
        );
        out.push(row(tokens, tr!("inspector.link_element"), select).into_any_element());
        out
    }
}
