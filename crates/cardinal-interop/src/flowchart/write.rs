use std::collections::{HashMap, HashSet};

use cardinal_core::{Diagram, Element, ElementId, Rect};

use super::apply::class_props;
use super::style::{self, keys, Look, Props, THICK};
use super::{edges, emitted, form_of, holder_of, holders, mermaid_ids, Edge, FORMS};
use crate::util::mermaid_title;

/// Exports the shapes and text of `diagram` as a Mermaid `flowchart`.
///
/// The direction is `TD` when the drawing is taller than wide and `LR` otherwise. Each shape or text
/// element becomes one node named by [`super::mermaid_ids`], with the bracket form of its glyph;
/// containers become `subgraph` blocks holding their members. Lines whose two ends are nodes
/// become edges, dashed, thick or solid, with their arrowheads (or the circle and cross ends kept from
/// Mermaid) and label. Colors, outline width and dash, links, classes and the properties kept from
/// Mermaid are written as `classDef`, `class`, `style`, `linkStyle` and `click` statements. Positions
/// are not written; [`super::apply_flowchart`] keeps them when the text is read back.
pub fn flowchart(diagram: &Diagram) -> String {
    flowchart_as(diagram, "flowchart")
}

/// [`flowchart`] under another keyword that shares its syntax, such as `swimlane-beta`.
pub(crate) fn flowchart_as(diagram: &Diagram, keyword: &str) -> String {
    let ids: HashMap<ElementId, String> = mermaid_ids(diagram).into_iter().collect();
    let holders = holders(diagram);
    let mut out = mermaid_title(diagram);
    let nodes: Vec<&Element> = diagram.elements.iter().filter(|e| emitted(e)).collect();
    let tall = nodes
        .iter()
        .map(|e| e.bounds)
        .reduce(|a, b| a.union(&b))
        .is_some_and(|r: Rect| r.h > r.w);
    let direction = match diagram.extra.get(keys::DIRECTION).map(String::as_str) {
        Some(reversed @ ("RL" | "BT")) => reversed,
        _ if tall => "TD",
        _ => "LR",
    };
    out.push_str(&format!("{keyword} {direction}\n"));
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
    let links = edges(diagram, &ids);
    for edge in &links {
        let label = if edge.label.is_empty() {
            String::new()
        } else {
            format!("|{}|", label(&edge.label))
        };
        out.push_str(&format!(
            "    {} {}{label} {}\n",
            ids[&edge.from],
            operator(diagram, edge),
            ids[&edge.to]
        ));
    }
    styles(diagram, &nodes, &ids, &links, &mut out);
    out
}

/// The operator of `edge`: its body (solid, thick or dotted) between the marks of its two ends.
fn operator(diagram: &Diagram, edge: &Edge) -> String {
    let line = diagram.get(edge.line);
    let mark = |key: &str, arrow: char| {
        line.and_then(|l| l.extra.get(key))
            .and_then(|m| m.chars().next())
            .filter(|m| matches!(m, 'o' | 'x'))
            .unwrap_or(arrow)
    };
    let (from_key, to_key) = if edge.reversed {
        (keys::END_B, keys::END_A)
    } else {
        (keys::END_A, keys::END_B)
    };
    let width = line.and_then(|l| l.line()).map_or(1.0, |l| l.width);
    let thick = !edge.dashed && width == THICK;
    let mut op = String::new();
    if edge.tail {
        op.push(mark(from_key, '<'));
    }
    op.push_str(match (edge.dashed, thick) {
        (true, _) => "-.-",
        (false, true) => "==",
        (false, false) => "--",
    });
    match (edge.head, edge.dashed, thick) {
        (true, _, _) => op.push(mark(to_key, '>')),
        (false, true, _) => {}
        (false, false, true) => op.push('='),
        (false, false, false) => op.push('-'),
    }
    op
}

/// Appends the `classDef`, `class`, `style`, `linkStyle` and `click` statements that give `nodes` and `links`
/// their look and links.
fn styles(
    diagram: &Diagram,
    nodes: &[&Element],
    ids: &HashMap<ElementId, String>,
    links: &[Edge],
    out: &mut String,
) {
    let defs: Vec<(String, Props)> = diagram
        .extra
        .get(keys::CLASS_DEFS)
        .map(|text| {
            text.lines()
                .filter_map(|l| l.split_once(' '))
                .map(|(name, props)| (name.to_string(), style::parse(props)))
                .collect()
        })
        .unwrap_or_default();
    for (name, props) in &defs {
        out.push_str(&format!("    classDef {name} {}\n", style::text(props)));
    }
    for element in nodes {
        let id = &ids[&element.id];
        let classes: Vec<String> = element
            .extra
            .get(keys::CLASS)
            .map(|c| c.split_whitespace().map(str::to_string).collect())
            .unwrap_or_default();
        for class in &classes {
            out.push_str(&format!("    class {id} {class}\n"));
        }
        let base = Look::of(&class_props(&defs, &classes), false);
        let props = Look::of_node(element).props_over(&base);
        if !props.is_empty() {
            out.push_str(&format!("    style {id} {}\n", style::text(&props)));
        }
    }
    let default = diagram
        .extra
        .get(keys::LINK_DEFAULT)
        .map(|t| style::parse(t))
        .unwrap_or_default();
    if !default.is_empty() {
        out.push_str(&format!(
            "    linkStyle default {}\n",
            style::text(&default)
        ));
    }
    let base = Look::of(&default, true);
    for (i, edge) in links.iter().enumerate() {
        let Some(line) = diagram.get(edge.line) else {
            continue;
        };
        let props = Look::of_link(line).props_over(&base);
        if !props.is_empty() {
            out.push_str(&format!("    linkStyle {i} {}\n", style::text(&props)));
        }
    }
    for element in nodes {
        let id = &ids[&element.id];
        let quoted = |key: &str| {
            element
                .extra
                .get(key)
                .filter(|t| !t.is_empty())
                .map(|t| format!(" \"{}\"", t.replace('"', "#quot;")))
                .unwrap_or_default()
        };
        if !element.link.is_empty() {
            let target = element
                .extra
                .get(keys::TARGET)
                .map(|t| format!(" {t}"))
                .unwrap_or_default();
            out.push_str(&format!(
                "    click {id} href \"{}\"{}{target}\n",
                element.link.replace('"', "%22"),
                quoted(keys::TOOLTIP)
            ));
        } else if let Some(callback) = element.extra.get(keys::CALLBACK) {
            out.push_str(&format!("    click {id} {callback}\n"));
        }
    }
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
