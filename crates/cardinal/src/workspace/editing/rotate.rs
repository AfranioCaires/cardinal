use super::*;
use cardinal_i18n::tr;

use cardinal_core::layout;
use gpui::Context;

impl Workspace {
    /// Sets the angle of the selected shapes that can turn to the number in `text`, as typed in the inspector. Typing
    /// and stepping on the same shapes within a moment are one undo step; text that is not a number does nothing.
    pub fn apply_rotation(&mut self, text: &str, cx: &mut Context<Self>) {
        let Ok(degrees) = text.trim().parse::<f32>() else {
            return;
        };
        let Some(doc) = self.doc_mut() else { return };
        let ids: Vec<_> = doc
            .selection
            .iter()
            .copied()
            .filter(|id| {
                doc.diagram
                    .get(*id)
                    .is_some_and(|e| layout::turns(e) && !e.locked)
            })
            .collect();
        if ids.is_empty() {
            return;
        }
        let key = format!("rotation:{ids:?}");
        doc.edit_coalesced(&key, tr!("canvas.edit.rotate"), |diagram| {
            for id in &ids {
                if let Some(element) = diagram.get_mut(*id) {
                    element.rotation = degrees.rem_euclid(360.0);
                }
            }
        });
        cx.notify();
    }

    /// Turns the selected shapes that can turn by `degrees` clockwise, or straightens them with `None`, as one undo step.
    pub fn rotate_selection(&mut self, degrees: Option<f32>, cx: &mut Context<Self>) {
        let Some(doc) = self.doc_mut() else { return };
        let ids: Vec<_> = doc
            .selection
            .iter()
            .copied()
            .filter(|id| {
                doc.diagram
                    .get(*id)
                    .is_some_and(|e| layout::turns(e) && !e.locked)
            })
            .collect();
        if ids.is_empty() {
            self.say(
                crate::workspace::said!(tr!("workspace.rotate_none")),
                Tone::Info,
            );
            return;
        }
        doc.edit(tr!("canvas.edit.rotate"), |diagram| {
            for id in &ids {
                if let Some(element) = diagram.get_mut(*id) {
                    element.rotation =
                        degrees.map_or(0.0, |by| (element.rotation + by).rem_euclid(360.0));
                }
            }
        });
        self.inspector.invalidate();
        cx.notify();
    }
}
