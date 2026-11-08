//! Copy, cut and paste.
//!
//! Elements travel as JSON behind [`CLIP_MARK`], so they paste across windows. Text that is not marked but looks like a SQL, Prisma or Mermaid schema is imported as a new diagram instead.
use super::*;
use cardinal_i18n::tr;
use cardinal_i18n::tr_n;

use cardinal_core::{layout, ElementKind};
use gpui::{ClipboardItem, Context};

impl Workspace {
    /// Puts the selection and everything attached to it on the clipboard; with `cut`, also deletes it.
    pub fn copy(&mut self, cut: bool, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        if doc.selection.is_empty() {
            return;
        }
        let ids = layout::closure(&doc.diagram, &doc.selection);
        let els: Vec<_> = ids
            .iter()
            .filter_map(|id| doc.diagram.get(*id).cloned())
            .collect();
        let Ok(json) = serde_json::to_string(&els) else {
            return;
        };
        let payload = format!("{CLIP_MARK}{json}");
        cx.write_to_clipboard(ClipboardItem::new_string(payload.clone()));
        self.clipboard_cache = Some(payload);
        let n = els.len();
        if cut {
            self.delete_selection(cx);
            self.say(tr_n!("workspace.cut_n", n), Tone::Info);
        } else {
            self.say(tr_n!("workspace.copied_n", n), Tone::Info);
        }
        cx.notify();
    }

    /// Pastes clipboard content `offset` diagram units from the original position.
    /// When the clipboard cannot be read synchronously, the read is awaited and the cached copy is the fallback.
    pub fn paste(&mut self, offset: f32, cx: &mut Context<Self>) {
        if self.confirm.is_some() {
            return;
        }
        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
            self.paste_text(text, offset, cx);
            return;
        }
        let read = cx.read_from_clipboard_async();
        cx.spawn(async move |this, cx| {
            let text = read.await.ok().flatten().and_then(|c| c.text());
            let _ = this.update(cx, |this, cx| {
                match text.or_else(|| this.clipboard_cache.clone()) {
                    Some(t) => this.paste_text(t, offset, cx),
                    None => {
                        this.say(tr!("workspace.clipboard_empty"), Tone::Info);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(super) fn paste_text(&mut self, text: String, offset: f32, cx: &mut Context<Self>) {
        let marked = text
            .strip_prefix(CLIP_MARK)
            .or_else(|| text.strip_prefix(LEGACY_CLIP_MARK));
        let Some(json) = marked else {
            match super::imports::sniff_schema(&text) {
                Some(kind) => {
                    self.import_bytes(kind, tr!("workspace.pasted_name"), text.into_bytes(), cx)
                }
                None => {
                    self.say(tr!("workspace.clipboard_nothing"), Tone::Info);
                    cx.notify();
                }
            }
            return;
        };
        let Ok(els) = serde_json::from_str::<Vec<cardinal_core::Element>>(json) else {
            return;
        };
        let Some(doc) = self.doc_mut() else { return };
        let mut new_ids = Vec::new();
        doc.edit(tr!("workspace.edit.paste"), |d| {
            let next = d.next_id().0;
            let fresh = layout::clone_remapped(&els, next, offset, offset);
            new_ids = fresh
                .iter()
                .filter(|e| !matches!(e.kind, ElementKind::Cardinality(_)))
                .map(|e| e.id)
                .collect();
            d.elements.extend(fresh);
        });
        doc.select(new_ids);
        self.inspector.invalidate();
        cx.notify();
    }
}
