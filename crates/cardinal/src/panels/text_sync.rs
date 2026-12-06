use std::time::Duration;

use cardinal_core::{Diagram, DiagramKind, ElementId};
use gpui::{Context, Focusable as _, Window};

use crate::workspace::Workspace;

/// Typing pauses this long before the text is applied to the diagram.
const SETTLE: Duration = Duration::from_millis(400);

/// Whether diagrams of `kind` are shown as Mermaid only, having no text-format form.
pub(crate) fn mermaid_only(kind: DiagramKind) -> bool {
    !kind.is_relational()
}

/// Kinds that Mermaid can only draw as a generic flowchart. Applying that text back would drop what the flowchart
/// cannot say (C4 levels, BPMN gateway and task types, device types), so they stay read-only until each has its own
/// text form.
pub(crate) fn lacks_text_form(kind: DiagramKind) -> bool {
    use DiagramKind::*;
    matches!(
        kind,
        C4 | Bpmn | Wireframe | Network | Dfd | EventStorming | OrgChart | Tree | MindMap
    )
}

/// Whether the text can be applied back to diagrams of `kind`; the UML kinds are written but not read, document
/// diagrams show their JSON Schema, and [`lacks_text_form`] kinds are read-only.
pub(crate) fn writable(kind: DiagramKind) -> bool {
    !kind.is_uml() && kind != DiagramKind::Document && !lacks_text_form(kind)
}

/// The text format the Text panel shows a diagram in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextLanguage {
    /// Cardinal's own text format.
    Model,
    Mermaid,
    /// Eraser's diagram-as-code.
    Eraser,
}

/// Whether Eraser's diagram-as-code can say everything a diagram of `kind` holds.
pub(crate) fn eraser_capable(kind: DiagramKind) -> bool {
    use DiagramKind::*;
    matches!(kind, SystemDesign | Flowchart | Logical | Sequence | Bpmn)
}

/// The formats the Text panel offers for diagrams of `kind`, the first being the one it starts with.
pub(crate) fn languages(kind: DiagramKind) -> Vec<TextLanguage> {
    let mut offered = if mermaid_only(kind) {
        vec![TextLanguage::Mermaid]
    } else {
        vec![TextLanguage::Model, TextLanguage::Mermaid]
    };
    if eraser_capable(kind) {
        offered.push(TextLanguage::Eraser);
    }
    offered
}

/// The token naming each element in the text the panel shows for `d`, as Mermaid node ids or entity names.
fn names(diagram: &Diagram, mermaid: bool) -> Vec<(ElementId, String)> {
    if mermaid && mermaid_only(diagram.kind) {
        return cardinal_interop::mermaid_ids(diagram);
    }
    diagram
        .elements
        .iter()
        .filter(|e| !e.kind.is_line() && !e.text.trim().is_empty())
        .map(|e| {
            let word: String = e
                .text
                .lines()
                .next()
                .unwrap_or_default()
                .trim()
                .chars()
                .map(|c| if c.is_alphanumeric() { c } else { '_' })
                .collect();
            (e.id, word)
        })
        .collect()
}

/// The leading identifier of `line`, the way node declarations and entity blocks start.
fn lead(line: &str) -> &str {
    let text = line.trim_start();
    let end = text
        .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
        .unwrap_or(text.len());
    &text[..end]
}

/// Byte range of the first line of `text` declaring `name`.
fn line_of(text: &str, name: &str) -> Option<std::ops::Range<usize>> {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        if lead(line) == name {
            let body = line.trim_end_matches(['\n', '\r']);
            return Some(at..at + body.len());
        }
        at += line.len();
    }
    None
}

impl Workspace {
    /// The format the Text panel shows the active diagram in: the one chosen, when diagrams of `kind` offer it.
    pub(crate) fn text_language(&self, kind: DiagramKind) -> TextLanguage {
        let chosen = if self.panes.dsl_eraser {
            TextLanguage::Eraser
        } else if self.panes.dsl_mermaid {
            TextLanguage::Mermaid
        } else {
            TextLanguage::Model
        };
        let offered = languages(kind);
        if offered.contains(&chosen) {
            return chosen;
        }
        offered.first().copied().unwrap_or(TextLanguage::Model)
    }

    /// Shows the text panel with the diagram written as `language`.
    pub(crate) fn show_text_as(&mut self, language: TextLanguage) {
        self.side = crate::panels::side::Side::Text;
        self.settings.side_hidden = false;
        self.panes.dsl_mermaid = language == TextLanguage::Mermaid;
        self.panes.dsl_eraser = language == TextLanguage::Eraser;
        self.panes.dsl_source = None;
    }

    /// Called when the text in the panel's editor changes: applies it once typing settles.
    pub(crate) fn on_dsl_change(&mut self, cx: &mut Context<Self>) {
        let text = self.panes.dsl_input.read(cx).value().to_string();
        if text == self.panes.dsl_text {
            return;
        }
        self.panes.dsl_gen += 1;
        let gen = self.panes.dsl_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    if this.panes.dsl_gen == gen {
                        this.apply_live(cx);
                    }
                });
            }
        })
        .detach();
    }

    /// Applies the editor text to the diagram as one undoable step, keeping the text as typed; errors are listed
    /// under the editor and leave the diagram alone.
    fn apply_live(&mut self, cx: &mut Context<Self>) {
        let text = self.panes.dsl_input.read(cx).value().to_string();
        let Some(kind) = self.doc().map(|doc| doc.diagram.kind) else {
            return;
        };
        let language = self.text_language(kind);
        let Some(doc) = self.doc_mut() else { return };
        if language != TextLanguage::Eraser && !writable(kind) {
            return;
        }
        let res = match language {
            TextLanguage::Eraser => {
                cardinal_interop::apply_eraser(&text, &doc.diagram).map(|read| read.diagram)
            }
            TextLanguage::Mermaid => cardinal_interop::apply_mermaid(&text, &doc.diagram),
            TextLanguage::Model => cardinal_interop::dsl::apply(&text, &doc.diagram),
        };
        match res {
            Ok(new) => {
                if new != doc.diagram {
                    doc.edit(cardinal_i18n::tr!("text_panel.edit_label"), |d| *d = new);
                }
                self.panes.dsl_source = Some((doc.id, doc.rev));
                self.panes.dsl_text = text;
                self.panes.dsl_errors.clear();
                self.inspector.invalidate();
            }
            Err(errors) => {
                self.panes.dsl_errors = errors.iter().map(ToString::to_string).collect();
            }
        }
        cx.notify();
    }

    /// Selects in the editor the line declaring the element picked on the canvas, while the editor is not being typed in.
    pub(crate) fn show_selection_in_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        if doc.selection == self.panes.dsl_sel {
            return;
        }
        let selection = doc.selection.clone();
        let names = names(&doc.diagram, self.panes.dsl_mermaid);
        self.panes.dsl_sel = selection.clone();
        let input = self.panes.dsl_input.clone();
        if input.read(cx).focus_handle(cx).is_focused(window) {
            return;
        }
        let Some(first) = selection.first() else {
            return;
        };
        let Some((_, name)) = names.iter().find(|(id, _)| id == first) else {
            return;
        };
        let text = input.read(cx).value().to_string();
        if let Some(range) = line_of(&text, name) {
            input.update(cx, |s, cx| s.set_selected_range(range, cx));
        }
    }

    /// Selects on the canvas the element declared on the editor line holding the cursor, when that line changes.
    pub(crate) fn follow_text_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.panes.dsl_input.read(cx);
        if !input.focus_handle(cx).is_focused(window) {
            return;
        }
        let line = input.cursor_position().line as usize;
        if self.panes.dsl_line == Some(line) {
            return;
        }
        self.panes.dsl_line = Some(line);
        let text = input.value().to_string();
        let token = text
            .lines()
            .nth(line)
            .map(lead)
            .unwrap_or_default()
            .to_string();
        let mermaid = self.panes.dsl_mermaid;
        let Some(doc) = self.doc_mut() else { return };
        let hit = names(&doc.diagram, mermaid)
            .into_iter()
            .find(|(_, n)| *n == token)
            .map(|(id, _)| id);
        if let Some(id) = hit.filter(|id| doc.selection != [*id]) {
            doc.select(vec![id]);
            self.panes.dsl_sel = vec![id];
            self.inspector.invalidate();
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_found_by_their_leading_name() {
        let text = "flowchart LR\n    start([Start])\n    pay{Paid?}\n    start --> pay\n";
        let range = line_of(text, "pay").unwrap();
        assert_eq!(&text[range], "    pay{Paid?}");
        assert_eq!(lead("  order_2[\"Order\"]"), "order_2");
        assert!(line_of(text, "ship").is_none());
    }

    #[test]
    fn kinds_shown_as_a_generic_flowchart_are_read_only() {
        use DiagramKind::*;
        for kind in [
            C4,
            Bpmn,
            Wireframe,
            Network,
            Dfd,
            EventStorming,
            OrgChart,
            Tree,
            MindMap,
        ] {
            assert!(
                !writable(kind),
                "{kind:?} would lose data when the text is applied"
            );
            assert!(lacks_text_form(kind));
        }
        assert!(writable(Flowchart) && writable(Logical) && !lacks_text_form(Flowchart));
    }
}
