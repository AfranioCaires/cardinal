use super::*;
use cardinal_i18n::{tr, tr_n};

use std::sync::Mutex;

use cardinal_core::edit::{apply_style, same_kind, style_of, ElementStyle};
use cardinal_core::ElementId;
use gpui::Context;

/// The style last copied with Copy style, shared by every window of the app.
static STYLE_CLIP: Mutex<Option<ElementStyle>> = Mutex::new(None);

impl Workspace {
    /// Remembers the style of `from`, or of the first selected element, for [`Workspace::paste_style`].
    pub fn copy_style(&mut self, from: Option<ElementId>, cx: &mut Context<Self>) {
        let style = self.doc().and_then(|d| {
            let id = from.or_else(|| d.selection.first().copied())?;
            d.diagram.get(id).map(style_of)
        });
        let Some(style) = style else {
            self.say(
                crate::workspace::said!(tr!("workspace.style_nothing")),
                Tone::Info,
            );
            cx.notify();
            return;
        };
        if let Ok(mut clip) = STYLE_CLIP.lock() {
            *clip = Some(style);
        }
        self.say(
            crate::workspace::said!(tr!("workspace.style_copied")),
            Tone::Info,
        );
        cx.notify();
    }

    /// Gives every selected element the copied style, as one undo step.
    pub fn paste_style(&mut self, cx: &mut Context<Self>) {
        let Some(style) = self.style_to_paste(cx) else {
            return;
        };
        let Some(ids) = self.doc().map(|d| d.selection.clone()) else {
            return;
        };
        self.restyle_with(ids, &style, tr!("workspace.edit.paste_style"), cx);
    }

    /// Gives the copied style to every element of the kind it was copied from, as one undo step.
    pub fn apply_style_to_kind(&mut self, cx: &mut Context<Self>) {
        let Some(style) = self.style_to_paste(cx) else {
            return;
        };
        let Some(ids) = self.doc().map(|d| same_kind(&d.diagram, &style)) else {
            return;
        };
        if ids.is_empty() {
            self.say(
                crate::workspace::said!(tr!("workspace.style_no_match")),
                Tone::Info,
            );
            cx.notify();
            return;
        }
        self.restyle_with(ids, &style, tr!("workspace.edit.apply_style_kind"), cx);
    }

    fn style_to_paste(&mut self, cx: &mut Context<Self>) -> Option<ElementStyle> {
        let style = copied_style();
        if style.is_none() {
            self.say(
                crate::workspace::said!(tr!("workspace.style_empty")),
                Tone::Info,
            );
            cx.notify();
        }
        style
    }

    fn restyle_with(
        &mut self,
        ids: Vec<ElementId>,
        style: &ElementStyle,
        label: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut() else { return };
        if ids.is_empty() {
            return;
        }
        doc.edit(label, |diagram| {
            for id in &ids {
                if let Some(element) = diagram.get_mut(*id) {
                    apply_style(element, style);
                }
            }
        });
        self.say(
            crate::workspace::said!(tr_n!("workspace.style_pasted_n", ids.len())),
            Tone::Info,
        );
        self.inspector.invalidate();
        cx.notify();
    }
}

fn copied_style() -> Option<ElementStyle> {
    STYLE_CLIP.lock().ok().and_then(|c| c.clone())
}

/// Whether a style has been copied since the app started.
pub(crate) fn has_copied_style() -> bool {
    STYLE_CLIP.lock().is_ok_and(|c| c.is_some())
}

#[cfg(test)]
mod tests {
    use cardinal_core::edit::create;
    use cardinal_core::geom::Point;
    use cardinal_core::{rgb, DiagramKind, ElementKind};
    use gpui::TestAppContext;

    use crate::shell::modal::tests::window;

    #[gpui::test]
    fn applying_a_style_to_its_kind_is_one_undo_step(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        workspace.update(cx, |this, cx| {
            this.open_blank(DiagramKind::Conceptual, cx);
            this.edit_doc("add", cx, |diagram| {
                for x in [0.0, 300.0, 600.0] {
                    create(diagram, ElementKind::Entity, Point::new(x, 0.0));
                }
                if let Some(first) = diagram.elements.first_mut() {
                    first.style.fill = Some(rgb(0xff0000));
                }
            });
            let first = this.doc().unwrap().diagram.elements[0].id;
            this.copy_style(Some(first), cx);
            this.apply_style_to_kind(cx);
        });
        let filled = |cx: &mut gpui::VisualTestContext| {
            workspace.read_with(cx, |this, _| {
                let elements = &this.doc().unwrap().diagram.elements;
                elements.iter().filter(|e| e.style.fill.is_some()).count()
            })
        };
        assert_eq!(filled(cx), 3);
        workspace.update(cx, |this, cx| this.undo(false, cx));
        assert_eq!(filled(cx), 1);
    }
}
