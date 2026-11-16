use std::collections::{HashMap, HashSet};

use cardinal_core::{Diagram, Element, ElementId, Rect};

use super::{edges, emitted, form_of, holder_of, holders, mermaid_ids, FORMS};
use crate::util::mermaid_title;

/// Edge operators by `[dashed][heads]`, where `heads` counts the arrowheads (0, 1 or 2).
const OPS: [[&str; 3]; 2] = [["---", "-->", "<-->"], ["-.-", "-.->", "<-.->"]];

/// Exports the shapes and text of `diagram` as a Mermaid `flowchart`.
///
/// The direction is `TD` when the drawing is taller than wide and `LR` otherwise. Each shape or text
/// element becomes one node named by [`super::mermaid_ids`], with the bracket form of its glyph;
/// containers become `subgraph` blocks holding their members. Lines whose two ends are nodes
/// become edges, dashed or solid, with their arrowheads and label. Positions and styles are not
/// written; [`super::apply_flowchart`] keeps them when the text is read back.
pub fn flowchart(diagram: &Diagram) -> String {
    let ids: HashMap<ElementId, String> = mermaid_ids(diagram).into_iter().collect();
    let holders = holders(diagram);
    let mut out = mermaid_title(&diagram.name);
    let nodes: Vec<&Element> = diagram.elements.iter().filter(|e| emitted(e)).collect();
    let tall = nodes
        .iter()
        .map(|e| e.bounds)
        .reduce(|a, b| a.union(&b))
        .is_some_and(|r: Rect| r.h > r.w);
    out.push_str(["flowchart LR\n", "flowchart TD\n"][tall as usize]);
    let parent: HashMap<ElementId, Option<ElementId>> = nodes
        .iter()
        .map(|e| (e.id, holder_of(diagram, e.id, &holders)))
        .collect();
    let writer = Writer {
        nodes: &nodes,
        ids: &ids,
        parent: &parent,
        holders: &holders,
    };
    writer.block(None, 1, &mut out);
    for edge in edges(diagram, &ids) {
        let op = OPS[edge.dashed as usize][edge.head as usize + edge.tail as usize];
        let label = if edge.label.is_empty() {
            String::new()
        } else {
            format!("|{}|", label(&edge.label))
        };
        out.push_str(&format!(
            "    {} {op}{label} {}\n",
            ids[&edge.from], ids[&edge.to]
        ));
    }
    out
}

/// What the recursive node writer needs to know about the diagram.
struct Writer<'a> {
    nodes: &'a [&'a Element],
    ids: &'a HashMap<ElementId, String>,
    parent: &'a HashMap<ElementId, Option<ElementId>>,
    holders: &'a HashSet<ElementId>,
}

impl Writer<'_> {
    /// Writes the nodes held directly by `owner` (the top level for `None`), recursing into subgraphs.
    fn block(&self, owner: Option<ElementId>, depth: usize, out: &mut String) {
        let pad = "    ".repeat(depth);
        for element in self.nodes.iter().filter(|e| self.parent[&e.id] == owner) {
            let id = &self.ids[&element.id];
            if !self.holders.contains(&element.id) {
                let form = &FORMS[form_of(element)];
                out.push_str(&format!(
                    "{pad}{id}{}{}{}\n",
                    form.open,
                    label(&element.text),
                    form.close
                ));
                continue;
            }
            out.push_str(&format!("{pad}subgraph {id} [{}]\n", label(&element.text)));
            // The depth bound stops an owner cycle in a corrupted file from recursing forever.
            if depth < 64 {
                self.block(Some(element.id), depth + 1, out);
            }
            out.push_str(&format!("{pad}end\n"));
        }
    }
}

/// Renders a node or edge label: bare when Mermaid's grammar accepts it as is, quoted otherwise.
///
/// Inside quotes, `"`, `#` and `|` become Mermaid entity codes and line breaks become `<br>`, the
/// forms [`super::read`] decodes. An empty label is written as one quoted space.
pub(super) fn label(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "");
    if text.is_empty() {
        return "\" \"".into();
    }
    let safe = |c: char| c.is_alphanumeric() || " _.,:?!'".contains(c);
    let edges_clean = !text.starts_with(' ') && !text.ends_with(' ');
    if edges_clean && text.chars().all(safe) {
        return text;
    }
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("#quot;"),
            '#' => quoted.push_str("#35;"),
            '|' => quoted.push_str("#124;"),
            '\n' => quoted.push_str("<br>"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}
