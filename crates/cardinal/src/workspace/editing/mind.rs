use super::*;

use cardinal_core::extra::COLLAPSED;
use cardinal_core::{mind, ElementId, Point};

use crate::workspace::Tone;

impl Workspace {
    /// In a mind map, adds a topic under the selected topic, or next to it when `sibling` is set (under the central
    /// topic for the central topic itself), then selects it with its name in edit. Returns whether it did anything,
    /// so Enter can fall back to renaming elsewhere.
    pub(crate) fn add_mind_topic(
        &mut self,
        sibling: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(doc) = self.doc() else { return false };
        let d = &doc.diagram;
        let sel = match doc.selection.as_slice() {
            [id] if d.kind == DiagramKind::MindMap => *id,
            _ => return false,
        };
        if !d.get(sel).is_some_and(mind::is_topic) {
            return false;
        }
        let parent = mind::parents(d).get(&sel).copied().filter(|_| sibling);
        self.grow_topic(parent.unwrap_or(sel), window, cx);
        true
    }

    /// Adds a topic under mind map topic `parent`, opening its branch first when folded, as one undo step, then
    /// selects the new topic with its name in edit.
    pub(crate) fn grow_topic(
        &mut self,
        parent: ElementId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc_mut() else { return };
        let mut probe = doc.diagram.clone();
        if probe
            .get(parent)
            .is_some_and(|e| e.extra.contains_key(COLLAPSED))
        {
            mind::set_collapsed(&mut probe, parent, false);
        }
        let id = match mind::add_topic(&mut probe, parent) {
            Ok(id) => id,
            Err(msg) => {
                self.say(msg, Tone::Error);
                return;
            }
        };
        cardinal_layout::keep_arranged(&mut probe);
        let doc = self.doc_mut().unwrap();
        doc.history
            .record(tr!("canvas.edit.add_topic"), &doc.diagram);
        doc.diagram = probe;
        doc.touch();
        doc.select(vec![id]);
        self.inspector.invalidate();
        self.reveal_properties(cx);
        self.inspector.focus_name_next(window, cx);
        cx.notify();
    }

    /// Folds the branch below mind map topic `id` away, or opens it again.
    pub(crate) fn toggle_branch(&mut self, id: ElementId, cx: &mut Context<Self>) {
        self.edit_doc(tr!("canvas.edit.toggle_branch"), cx, |d| {
            let folded = d.get(id).is_some_and(|e| e.extra.contains_key(COLLAPSED));
            mind::set_collapsed(d, id, !folded);
            cardinal_layout::keep_arranged(d);
        });
    }

    /// The topic whose fold button is under `p`: shown on folded topics, and on selected topics with children.
    pub(crate) fn fold_badge_at(&self, p: Point) -> Option<ElementId> {
        let doc = self.doc()?;
        let d = &doc.diagram;
        if d.kind != DiagramKind::MindMap {
            return None;
        }
        let links = mind::parents(d);
        d.elements
            .iter()
            .filter(|e| mind::is_topic(e) && d.shown(e))
            .filter(|e| e.extra.contains_key(COLLAPSED) || doc.selection.contains(&e.id))
            .find(|e| {
                mind::fold_badge(d, &links, e.id)
                    .is_some_and(|r| r.inflate(3.0 / doc.zoom).contains(p))
            })
            .map(|e| e.id)
    }

    /// In a mind map, adds the Markdown outline `text` as a branch of the selected topic, or as a new central topic
    /// with its branches when no topic is selected. Returns whether `text` was an outline.
    pub(crate) fn paste_outline(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let Some(doc) = self.doc() else { return false };
        if doc.diagram.kind != DiagramKind::MindMap {
            return false;
        }
        let Some(topics) = cardinal_interop::outline::topics_from_markdown(text) else {
            return false;
        };
        let d = &doc.diagram;
        let parent = match doc.selection.as_slice() {
            [id] => Some(*id).filter(|id| d.get(*id).is_some_and(mind::is_topic)),
            _ => None,
        };
        self.edit_doc(tr!("canvas.edit.add_topic"), cx, |d| {
            if let Some(p) = parent {
                mind::set_collapsed(d, p, false);
            }
            cardinal_interop::outline::add_topics(d, parent, &topics);
            cardinal_layout::keep_arranged(d);
        });
        self.say(
            tr!("workspace.pasted_topics", count = topics.len()),
            Tone::Ok,
        );
        true
    }
}
