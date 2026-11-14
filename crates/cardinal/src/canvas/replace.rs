use cardinal_core::project::ModelId;
use cardinal_core::text::replace_folded;
use cardinal_core::{Diagram, Element, ElementKind};
use cardinal_i18n::{tr, tr_n};
use gpui::{div, prelude::*, px, Context, IntoElement, ParentElement, Styled};
use gpui_component::input::Input;

use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::{Tone, Workspace};

/// Replaces `find` with `with` in the texts of `e` a search looks at: its label and, for a line, both end labels.
/// Returns whether anything changed.
pub(crate) fn rewrite(e: &mut Element, find: &str, with: &str) -> bool {
    if !super::find::searched(e) {
        return false;
    }
    let mut changed = false;
    if let Some(t) = replace_folded(&e.text, find, with) {
        e.set_text(t);
        changed = true;
    }
    if let ElementKind::Line(l) = &mut e.kind {
        for label in [&mut l.a.label, &mut l.b.label] {
            if let Some(t) = replace_folded(label, find, with) {
                *label = t;
                changed = true;
            }
        }
    }
    changed
}

/// How many elements of `d` hold `find`.
fn count_in(d: &Diagram, find: &str) -> usize {
    d.elements
        .iter()
        .filter(|e| rewrite(&mut (*e).clone(), find, ""))
        .count()
}

impl Workspace {
    /// Opens the find bar with the replace row showing, focused on the search text.
    pub fn open_replace(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        self.open_find(window, cx);
        if let Some(f) = &mut self.find {
            f.replacing = true;
        }
        cx.notify();
    }

    /// Shows or hides the replace row.
    pub(crate) fn toggle_replace(&mut self, cx: &mut Context<Self>) {
        if let Some(f) = &mut self.find {
            f.replacing = !f.replacing;
        }
        cx.notify();
    }

    /// The search and replacement texts, when the bar is open and the search isn't blank.
    fn replace_terms(&self, cx: &Context<Self>) -> Option<(String, String)> {
        let f = self.find.as_ref()?;
        let find = f.input.read(cx).value().trim().to_string();
        let with = f.with.read(cx).value().to_string();
        (!find.is_empty()).then_some((find, with))
    }

    /// Replaces the search text in the match on screen, as one undo step, then shows the next match.
    pub(crate) fn replace_one(&mut self, cx: &mut Context<Self>) {
        let Some((find, with)) = self.replace_terms(cx) else {
            return;
        };
        let hit = self.find.as_ref().and_then(|f| f.hits.get(f.at).cloned());
        let Some((model, id)) = hit else { return };
        let Some(doc) = self.doc_mut() else { return };
        let holds = doc
            .diagram
            .get(id)
            .is_some_and(|e| rewrite(&mut e.clone(), &find, &with));
        if doc.active_model != model || !holds {
            self.step_find(1, cx);
            return;
        }
        doc.edit(tr!("canvas.edit.replace"), |d| {
            if let Some(e) = d.get_mut(id) {
                rewrite(e, &find, &with);
            }
        });
        self.inspector.invalidate();
        self.after_replace(cx);
    }

    /// Replaces the search text everywhere the bar searches, one undo step per model, and reports how many elements changed.
    pub(crate) fn replace_all(&mut self, cx: &mut Context<Self>) {
        let Some((find, with)) = self.replace_terms(cx) else {
            return;
        };
        let all = self.find.as_ref().is_some_and(|f| f.all_models);
        let Some(doc) = self.doc_mut() else { return };
        let models: Vec<ModelId> = if all {
            doc.models().into_iter().map(|(id, _, _)| id).collect()
        } else {
            vec![doc.active_model.clone()]
        };
        let mut total = 0;
        for m in models {
            let Some(d) = doc.model_diagram(&m) else {
                continue;
            };
            let n = count_in(d, &find);
            if n == 0 {
                continue;
            }
            let mut next = d.clone();
            for e in &mut next.elements {
                rewrite(e, &find, &with);
            }
            doc.replace_model(&m, tr!("canvas.edit.replace"), next);
            total += n;
        }
        self.inspector.invalidate();
        match total {
            0 => self.say(tr!("canvas.replace_none"), Tone::Info),
            n => self.say(tr_n!("canvas.replaced_n", n), Tone::Ok),
        }
        self.after_replace(cx);
    }

    /// Searches again once the texts changed, so the matches follow the edit.
    fn after_replace(&mut self, cx: &mut Context<Self>) {
        let at = self.find.as_ref().map_or(0, |f| f.at);
        self.refresh_find_keeping(at, cx);
    }

    /// The row under the find bar with the replacement text and the two replace buttons.
    pub(crate) fn render_replace_row(
        &self,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let f = self.find.as_ref().filter(|f| f.replacing)?;
        let ready = !f.input.read(cx).value().trim().is_empty();
        Some(
            div()
                .h(px(40.0))
                .pl(px(10.0))
                .pr(px(6.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .border_t_1()
                .border_color(t.hairline)
                .child(ui::icon(
                    gpui_kit_assets::IconName::Replace,
                    t.text_muted,
                    15.0,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(Input::new(&f.with).appearance(false)),
                )
                .child(
                    ui::button_if(t, "replace-one", tr!("canvas.replace"), Kind::Quiet, ready)
                        .when(ready, |b| {
                            b.on_click(cx.listener(|this, _, _, cx| this.replace_one(cx)))
                        }),
                )
                .child(
                    ui::button_if(
                        t,
                        "replace-all",
                        tr!("canvas.replace_all"),
                        Kind::Quiet,
                        ready,
                    )
                    .when(ready, |b| {
                        b.on_click(cx.listener(|this, _, _, cx| this.replace_all(cx)))
                    }),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{DiagramKind, Rect};

    #[test]
    fn rewriting_touches_labels_and_line_ends() {
        let mut d = Diagram::new(DiagramKind::Conceptual, "t");
        let a = d.add(
            ElementKind::Entity,
            Rect::new(0.0, 0.0, 10.0, 10.0),
            "Cliente",
        );
        let b = d.add(
            ElementKind::Entity,
            Rect::new(0.0, 0.0, 10.0, 10.0),
            "Pedido",
        );
        assert!(rewrite(d.get_mut(a).unwrap(), "cliente", "Comprador"));
        assert_eq!(d.get(a).unwrap().text, "Comprador");
        assert!(!rewrite(d.get_mut(b).unwrap(), "cliente", "x"));
        assert_eq!(count_in(&d, "pedido"), 1);
    }
}
