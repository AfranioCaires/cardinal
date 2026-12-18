use super::*;
use cardinal_i18n::{tr, tr_n};

use std::sync::Mutex;

use cardinal_core::{ElementId, Style};
use gpui::Context;

/// The style last copied with Copy style, shared by every window of the app.
static STYLE_CLIP: Mutex<Option<Style>> = Mutex::new(None);

impl Workspace {
    /// Remembers the style of `from`, or of the first selected element, for [`Workspace::paste_style`].
    ///
    /// Partial borders stay behind: they describe how a shape sits in a table, not how it looks.
    pub fn copy_style(&mut self, from: Option<ElementId>, cx: &mut Context<Self>) {
        let style = self.doc().and_then(|d| {
            let id = from.or_else(|| d.selection.first().copied())?;
            d.diagram.get(id).map(|e| Style {
                sides: None,
                ..e.style.clone()
            })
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

    /// Gives every selected element the copied style, each keeping its own partial borders, as one undo step.
    pub fn paste_style(&mut self, cx: &mut Context<Self>) {
        let Some(style) = copied_style() else {
            self.say(
                crate::workspace::said!(tr!("workspace.style_empty")),
                Tone::Info,
            );
            cx.notify();
            return;
        };
        let Some(doc) = self.doc_mut() else { return };
        let ids = doc.selection.clone();
        if ids.is_empty() {
            return;
        }
        doc.edit(tr!("workspace.edit.paste_style"), |diagram| {
            for id in &ids {
                if let Some(element) = diagram.get_mut(*id) {
                    element.style = Style {
                        sides: element.style.sides,
                        ..style.clone()
                    };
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

fn copied_style() -> Option<Style> {
    STYLE_CLIP.lock().ok().and_then(|c| c.clone())
}

/// Whether a style has been copied since the app started.
pub(crate) fn has_copied_style() -> bool {
    STYLE_CLIP.lock().is_ok_and(|c| c.is_some())
}
