use std::collections::{HashMap, HashSet};

use cardinal_core::{Diagram, Element, ElementId, Rect};

use super::{edges, emitted, form_of, holder_of, holders, mermaid_ids, FORMS};
use crate::util::plain_quote;

/// Edge operators by `[dashed][heads]`, where `heads` counts the arrowheads (0, 1 or 2).
const OPS: [[&str; 3]; 2] = [["---", "-->", "<-->"], ["-.-", "-.->", "<-.->"]];

/// Exports the shapes and text of `d` as a Mermaid `flowchart`.
///
/// The direction is `TD` when the drawing is taller than wide and `LR` otherwise. Each shape or text
/// element becomes one node named by [`super::mermaid_ids`], with the bracket form of its glyph;
/// containers become `subgraph` blocks holding their members. Lines whose two ends are nodes
/// become edges, dashed or solid, with their arrowheads and label. Positions and styles are not
/// written; [`super::apply_flowchart`] keeps them when the text is read back.
pub fn flowchart(d: &Diagram) -> String {
    let ids: HashMap<ElementId, String> = mermaid_ids(d).into_iter().collect();
    let holders = holders(d);
    let mut out = String::new();
    if !d.name.trim().is_empty() {
        out.push_str(&format!("---\ntitle: \"{}\"\n---\n", plain_quote(&d.name)));
    }
    let nodes: Vec<&Element> = d.elements.iter().filter(|e| emitted(e)).collect();
    let tall = nodes
        .iter()
        .map(|e| e.bounds)
        .reduce(|a, b| a.union(&b))
        .is_some_and(|r: Rect| r.h > r.w);
    out.push_str(["flowchart LR\n", "flowchart TD\n"][tall as usize]);
    let parent: HashMap<ElementId, Option<ElementId>> = nodes
        .iter()
        .map(|e| (e.id, holder_of(d, e.id, &holders)))
        .collect();
    let w = Writer {
        nodes: &nodes,
        ids: &ids,
        parent: &parent,
        holders: &holders,
    };
    w.block(None, 1, &mut out);
    for e in edges(d, &ids) {
        let op = OPS[e.dashed as usize][e.head as usize + e.tail as usize];
        let label = if e.label.is_empty() {
            String::new()
        } else {
            format!("|{}|", label(&e.label))
        };
        out.push_str(&format!(
            "    {} {op}{label} {}\n",
            ids[&e.from], ids[&e.to]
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
        for e in self.nodes.iter().filter(|e| self.parent[&e.id] == owner) {
            let id = &self.ids[&e.id];
            if !self.holders.contains(&e.id) {
                let f = &FORMS[form_of(e)];
                out.push_str(&format!(
                    "{pad}{id}{}{}{}\n",
                    f.open,
                    label(&e.text),
                    f.close
                ));
                continue;
            }
            out.push_str(&format!("{pad}subgraph {id} [{}]\n", label(&e.text)));
            // The depth bound stops an owner cycle in a corrupted file from recursing forever.
            if depth < 64 {
                self.block(Some(e.id), depth + 1, out);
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
    let mut s = String::with_capacity(text.len() + 2);
    s.push('"');
    for c in text.chars() {
        match c {
            '"' => s.push_str("#quot;"),
            '#' => s.push_str("#35;"),
            '|' => s.push_str("#124;"),
            '\n' => s.push_str("<br>"),
            _ => s.push(c),
        }
    }
    s.push('"');
    s
}
