//! Copy, cut and paste.
//!
//! Elements travel as JSON behind [`CLIP_MARK`], so they paste across windows. Text that is not marked but looks like a SQL, Prisma or Mermaid schema is imported as a new diagram instead.
use super::*;
use cardinal_i18n::tr;
use cardinal_i18n::tr_n;

use cardinal_core::{layout, ElementKind};
use gpui::{ClipboardEntry, ClipboardItem, Context};

impl Workspace {
    /// Puts the selection and everything attached to it on the clipboard; with `cut`, also deletes it.
    pub fn copy(&mut self, cut: bool, cx: &mut Context<Self>) {
        let Some((payload, count)) = self.selection_payload() else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(payload.clone()));
        self.clipboard_cache = Some(payload);
        if cut {
            if let Some(doc) = self.doc_mut() {
                doc.field = None;
            }
            self.delete_selection(cx);
            self.say(
                crate::workspace::said!(tr_n!("workspace.cut_n", count)),
                Tone::Info,
            );
        } else {
            self.say(
                crate::workspace::said!(tr_n!("workspace.copied_n", count)),
                Tone::Info,
            );
        }
        cx.notify();
    }

    /// The selection and everything it needs (lines, labels), as the text Copy puts on the clipboard, with how
    /// many elements it holds.
    pub(crate) fn selection_payload(&self) -> Option<(String, usize)> {
        let doc = self.doc()?;
        if doc.selection.is_empty() {
            return None;
        }
        let ids = layout::closure(&doc.diagram, &doc.selection);
        let els: Vec<_> = ids
            .iter()
            .filter_map(|id| doc.diagram.get(*id).cloned())
            .collect();
        let json = serde_json::to_string(&els).ok()?;
        Some((format!("{CLIP_MARK}{json}"), els.len()))
    }

    /// Pastes clipboard content `offset` diagram units from the original position.
    /// When the clipboard cannot be read synchronously, the read is awaited and the cached copy is the fallback.
    pub fn paste(&mut self, offset: f32, cx: &mut Context<Self>) {
        if self.confirm.is_some() {
            return;
        }
        let item = cx.read_from_clipboard();
        if let Some(image) = item.as_ref().and_then(clipboard_image) {
            self.insert_pictures(vec![image], None, cx);
            return;
        }
        if let Some(text) = item.and_then(|c| c.text()) {
            self.paste_text(text, offset, cx);
            return;
        }
        let read = cx.read_from_clipboard_async();
        cx.spawn(async move |this, cx| {
            let item = read.await.ok().flatten();
            let image = item.as_ref().and_then(clipboard_image);
            let text = item.and_then(|c| c.text());
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    if let Some(image) = image {
                        this.insert_pictures(vec![image], None, cx);
                        return;
                    }
                    let Some(text) = text.or_else(|| this.clipboard_cache.clone()) else {
                        this.say(
                            crate::workspace::said!(tr!("workspace.clipboard_empty")),
                            Tone::Info,
                        );
                        cx.notify();
                        return;
                    };
                    this.paste_text(text, offset, cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn paste_text(&mut self, text: String, offset: f32, cx: &mut Context<Self>) {
        let Some(json) = text.strip_prefix(CLIP_MARK) else {
            if cardinal_drawio::looks_like_drawio(text.as_bytes()) {
                self.paste_drawio(&text, offset, cx);
                return;
            }
            if cardinal_excalidraw::looks_like_excalidraw(text.as_bytes()) {
                self.paste_excalidraw(&text, offset, cx);
                return;
            }
            if self.paste_outline(&text, cx) {
                return;
            }
            let org = self
                .doc()
                .is_some_and(|d| d.diagram.kind == cardinal_core::DiagramKind::OrgChart);
            let people = org
                .then(|| cardinal_interop::org::people_from_table(&text))
                .flatten();
            if let Some(people) = people {
                self.edit_doc(tr!("workspace.edit.paste_people"), cx, |diagram| {
                    cardinal_interop::org::add_people(diagram, &people);
                    cardinal_layout::keep_arranged(diagram);
                });
                self.say(
                    crate::workspace::said!(tr!("workspace.pasted_people", count = people.len())),
                    Tone::Ok,
                );
                return;
            }
            let Some(kind) = super::imports::sniff_schema(&text) else {
                if let Some(format) = crate::formats::detect_pasted(&text) {
                    self.open_pasted(format, &text, cx);
                    return;
                }
                self.say(
                    crate::workspace::said!(tr!("workspace.clipboard_nothing")),
                    Tone::Info,
                );
                cx.notify();
                return;
            };
            if kind == super::imports::ImportKind::Eraser && self.doc().is_some() {
                self.paste_eraser(&text, cx);
                return;
            }
            let blank = self.blank_active();
            let before = self.docs.len();
            self.import_bytes(kind, tr!("workspace.pasted_name"), text.into_bytes(), cx);
            self.fill_blank(blank, before, cx);
            return;
        };
        let Ok(elements) = serde_json::from_str::<Vec<cardinal_core::Element>>(json) else {
            return;
        };
        self.paste_elements(elements, offset, cx);
    }

    /// Opens pasted text in a file format the registry reads, such as PlantUML or a brModelo XML export.
    fn open_pasted(
        &mut self,
        format: &dyn crate::formats::Format,
        text: &str,
        cx: &mut Context<Self>,
    ) {
        let blank = self.blank_active();
        let before = self.docs.len();
        let name = tr!("workspace.pasted_name");
        let res = crate::io::open_as(format, text.as_bytes(), name, None, &mut self.next_id).map(
            |mut docs| {
                for doc in &mut docs {
                    doc.dirty = true;
                }
                docs
            },
        );
        self.add_opened(res, None, name, cx);
        self.fill_blank(blank, before, cx);
        cx.notify();
    }

    /// The active document's index when it is [blank](crate::doc::Document::is_blank), so a paste can take its place.
    fn blank_active(&self) -> Option<usize> {
        let i = self.active?;
        self.docs.get(i).filter(|d| d.is_blank()).map(|_| i)
    }

    /// Puts the one document a paste just opened in the place of the blank tab it was pasted into, instead of leaving
    /// an empty tab behind. `before` is the number of documents before the paste.
    fn fill_blank(&mut self, blank: Option<usize>, before: usize, cx: &mut Context<Self>) {
        let Some(i) = blank else { return };
        if self.docs.len() != before + 1 || i + 1 >= self.docs.len() {
            return;
        }
        let Some(doc) = self.docs.pop() else { return };
        let Some(slot) = self.docs.get_mut(i) else {
            self.docs.push(doc);
            return;
        };
        *slot = doc;
        self.activate(Some(i), cx);
    }

    /// Draws pasted Eraser code into the open diagram, below what is there, and offers to undo it.
    fn paste_eraser(&mut self, text: &str, cx: &mut Context<Self>) {
        let read = match cardinal_interop::parse_eraser(text) {
            Ok(read) => read,
            Err(errors) => {
                let error = errors
                    .iter()
                    .take(3)
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                self.say(
                    crate::workspace::said!(tr!(
                        "workspace.import_failed",
                        error = error.join("; ")
                    )),
                    Tone::Error,
                );
                cx.notify();
                return;
            }
        };
        let below = self
            .doc()
            .and_then(|doc| doc.diagram.extent())
            .map_or(0.0, |extent| extent.bottom());
        let count = read.diagram.elements.len();
        self.paste_elements_shifted(read.diagram.elements, 0.0, below, cx);
        self.toast(tr_n!("workspace.pasted_eraser", count), true, cx);
    }

    /// Adds draw.io clipboard content: into the open diagram as elements, or as a new document when none is open.
    fn paste_drawio(&mut self, text: &str, offset: f32, cx: &mut Context<Self>) {
        let pages = match cardinal_drawio::read(text) {
            Ok(pages) => pages,
            Err(error) => {
                self.say(
                    crate::workspace::said!(tr!("workspace.import_failed", error = error)),
                    Tone::Error,
                );
                cx.notify();
                return;
            }
        };
        if self.doc().is_none() {
            let name = tr!("workspace.pasted_name");
            match crate::io::drawio_project(text, name) {
                Ok(project) => {
                    let id = self.new_doc_id();
                    let mut doc = crate::doc::Document::from_project(id, project);
                    doc.dirty = true;
                    self.add_doc(doc, cx);
                }
                Err(error) => self.say(
                    crate::workspace::said!(tr!("workspace.import_failed", error = error)),
                    Tone::Error,
                ),
            }
            cx.notify();
            return;
        }
        let els: Vec<_> = pages.into_iter().flat_map(|p| p.diagram.elements).collect();
        self.paste_elements(els, offset, cx);
    }

    /// Adds Excalidraw clipboard content: into the open diagram as elements, or as a new document when none is open.
    fn paste_excalidraw(&mut self, text: &str, offset: f32, cx: &mut Context<Self>) {
        if self.doc().is_none() {
            match crate::io::excalidraw_project(text, tr!("workspace.pasted_name")) {
                Ok(project) => {
                    let id = self.new_doc_id();
                    let mut doc = crate::doc::Document::from_project(id, project);
                    doc.dirty = true;
                    self.add_doc(doc, cx);
                }
                Err(error) => self.say(
                    crate::workspace::said!(tr!("workspace.import_failed", error = error)),
                    Tone::Error,
                ),
            }
            cx.notify();
            return;
        }
        match cardinal_excalidraw::read(text) {
            Ok(scene) => self.paste_elements(scene.diagram.elements, offset, cx),
            Err(error) => {
                self.say(
                    crate::workspace::said!(tr!("workspace.import_failed", error = error)),
                    Tone::Error,
                );
                cx.notify();
            }
        }
    }

    /// Copies the selection as Excalidraw clipboard JSON, which Excalidraw pastes as editable shapes.
    pub fn copy_excalidraw(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let ids = layout::closure(&doc.diagram, &doc.selection);
        let mut part = crate::render::services::cards_as_text(&doc.diagram);
        if !ids.is_empty() {
            part.elements.retain(|e| ids.contains(&e.id));
        }
        let count = part.elements.len();
        let scene = cardinal_excalidraw::write(&part).replacen(
            "\"type\": \"excalidraw\"",
            "\"type\": \"excalidraw/clipboard\"",
            1,
        );
        cx.write_to_clipboard(ClipboardItem::new_string(scene));
        self.say(
            crate::workspace::said!(tr_n!("workspace.copied_excalidraw_n", count)),
            Tone::Info,
        );
        cx.notify();
    }

    /// Copies the selection as a draw.io model, which draw.io pastes as editable shapes.
    pub fn copy_drawio(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let ids = layout::closure(&doc.diagram, &doc.selection);
        let mut part = doc.diagram.clone();
        if !ids.is_empty() {
            part.elements.retain(|e| ids.contains(&e.id));
        }
        let count = part.elements.len();
        let part = crate::render::services::drawio_ready(&part);
        let xml = cardinal_drawio::write(&[(part.name.as_str(), &part)]);
        cx.write_to_clipboard(ClipboardItem::new_string(xml));
        self.say(
            crate::workspace::said!(tr_n!("workspace.copied_drawio_n", count)),
            Tone::Info,
        );
        cx.notify();
    }

    /// Pastes `els` into the open diagram with fresh ids, shifted by `offset`, and selects them.
    fn paste_elements(
        &mut self,
        els: Vec<cardinal_core::Element>,
        offset: f32,
        cx: &mut Context<Self>,
    ) {
        self.paste_elements_shifted(els, offset, offset, cx);
    }

    /// Pastes `els` into the open diagram with fresh ids, moved by `(dx, dy)`, and selects them.
    fn paste_elements_shifted(
        &mut self,
        els: Vec<cardinal_core::Element>,
        dx: f32,
        dy: f32,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut() else { return };
        let mut new_ids = Vec::new();
        doc.edit(tr!("workspace.edit.paste"), |diagram| {
            let next = diagram.next_id().0;
            let fresh = layout::clone_remapped(&els, next, dx, dy);
            new_ids = fresh
                .iter()
                .filter(|e| !matches!(e.kind, ElementKind::Cardinality(_)))
                .map(|e| e.id)
                .collect();
            diagram.elements.extend(fresh);
        });
        doc.select(new_ids);
        self.inspector.invalidate();
        cx.notify();
    }
}

/// The image on the clipboard as a file name and its bytes, when it holds an image and no text: text copied from
/// a spreadsheet often comes with a picture of the cells, and the text is what is meant.
fn clipboard_image(item: &ClipboardItem) -> Option<(String, Vec<u8>)> {
    if item.text().is_some_and(|t| !t.trim().is_empty()) {
        return None;
    }
    item.entries().iter().find_map(|e| match e {
        ClipboardEntry::Image(i) => Some((
            format!("clipboard.{}", i.format.extension()),
            i.bytes.clone(),
        )),
        _ => None,
    })
}

#[cfg(test)]
mod tests;
