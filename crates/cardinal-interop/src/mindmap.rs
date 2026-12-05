use std::collections::HashMap;

use cardinal_core::edit::create_shape;
use cardinal_core::extra::{self, mermaid as keys};
use cardinal_core::{mind, shapes, Diagram, DiagramKind, Element, ElementId, Point};

use crate::util::{ident_map, mermaid_title};

/// Node brackets, longest first so `((` is not read as `(`. A topic drawn with the model's own shape has none.
const BRACKETS: &[(&str, &str)] = &[
    ("((", "))"),
    ("))", "(("),
    ("{{", "}}"),
    ("(", ")"),
    ("[", "]"),
    (")", "("),
];

/// The text of a node label: quotes and the backticks of a Markdown string taken off, `<br>` made a line break.
/// Returns the text and whether it was a Markdown string.
fn label(raw: &str) -> (String, bool) {
    let raw = raw.trim();
    let quoted = raw
        .strip_prefix('"')
        .and_then(|r| r.strip_suffix('"'))
        .unwrap_or(raw);
    if let Some(markdown) = quoted.strip_prefix('`').and_then(|r| r.strip_suffix('`')) {
        return (markdown.to_string(), true);
    }
    let text = ["<br/>", "<br />", "<br>"]
        .iter()
        .fold(quoted.to_string(), |text, br| text.replace(br, "\n"));
    (text, false)
}

/// One node of a mind map: its id, brackets (`None` for the default shape), text and whether it is Markdown.
struct Node {
    id: String,
    brackets: Option<usize>,
    text: String,
    markdown: bool,
}

/// Reads one node statement: `id[text]`, `id((text))`, `id))text((`... or bare text.
fn node(statement: &str) -> Node {
    let open = statement.find(['(', ')', '[', '{']);
    let found = open.and_then(|at| {
        let rest = statement.get(at..)?;
        BRACKETS
            .iter()
            .enumerate()
            .filter(|(_, (o, c))| rest.starts_with(o) && rest.len() > o.len() && rest.ends_with(c))
            .map(|(i, (o, c))| (i, rest.get(o.len()..rest.len() - c.len())))
            .find_map(|(i, inner)| Some((i, inner?)))
            .map(|(i, inner)| (at, i, inner))
    });
    match found {
        Some((at, i, inner)) => {
            let (text, markdown) = label(inner);
            Node {
                id: statement.get(..at).unwrap_or("").trim().to_string(),
                brackets: Some(i),
                text,
                markdown,
            }
        }
        None => {
            let (text, markdown) = label(statement);
            Node {
                id: statement.to_string(),
                brackets: None,
                text,
                markdown,
            }
        }
    }
}

/// Builds a mind map from Mermaid `mindmap` text: the indentation makes the tree, the brackets, `::icon()` and
/// `:::` classes are kept in each topic's extra. Topics deeper than the first one are hung under it, since a mind
/// map has one central topic. Returns `None` when there is no node.
pub(crate) fn read(text: &str) -> Option<Diagram> {
    let mut diagram = Diagram::new(DiagramKind::MindMap, "");
    let mut started = false;
    // The open topics, outermost first, with their indents.
    let mut chain: Vec<(usize, ElementId)> = Vec::new();
    let mut last: Option<ElementId> = None;
    let mut front = false;
    let mut body: Vec<String> = Vec::new();
    for (i, raw) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let statement = raw.trim();
        if started {
            // A quoted label left open goes on over the next lines.
            match body.last_mut().filter(|l| l.matches('"').count() % 2 == 1) {
                Some(open) => {
                    open.push('\n');
                    open.push_str(raw);
                }
                None => body.push(raw.to_string()),
            }
            continue;
        }
        if statement == "---" && (i == 0 || front) {
            front = !front;
            continue;
        }
        if let Some(title) = statement.strip_prefix("title:").filter(|_| front) {
            diagram.name = label(title).0;
        }
        started = !front && statement.split_whitespace().next() == Some("mindmap");
    }
    for raw in &body {
        let statement = raw.trim();
        if statement.is_empty() || statement.starts_with("%%") {
            continue;
        }
        if let Some(icon) = statement
            .strip_prefix("::icon(")
            .and_then(|s| s.strip_suffix(')'))
        {
            if let Some(element) = last.and_then(|id| diagram.get_mut(id)) {
                element.extra.insert(keys::ICON.into(), icon.trim().into());
            }
            continue;
        }
        if let Some(classes) = statement.strip_prefix(":::") {
            if let Some(element) = last.and_then(|id| diagram.get_mut(id)) {
                extra::set_or_remove(&mut element.extra, keys::CLASS, classes.trim().into());
            }
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        while chain.len() > 1 && chain.last().is_some_and(|(at, _)| *at >= indent) {
            chain.pop();
        }
        let id = match chain.last() {
            Some(&(_, parent)) => match mind::add_topic(&mut diagram, parent) {
                Ok(id) => id,
                Err(_) => continue,
            },
            None => {
                let def = shapes::def("mind_root")?;
                create_shape(&mut diagram, def, Point::new(0.0, 0.0))
            }
        };
        let node = node(statement);
        if let Some(element) = diagram.get_mut(id) {
            element.set_text(node.text.clone());
            if node.id != node.text && node.brackets.is_some() {
                element.extra.insert(keys::ID.into(), node.id);
            }
            if let Some((open, close)) = node.brackets.and_then(|b| BRACKETS.get(b)) {
                element
                    .extra
                    .insert(keys::SHAPE.into(), format!("{open}{close}"));
            }
            if node.markdown {
                element.extra.insert(keys::MARKDOWN.into(), "true".into());
            }
        }
        chain.push((indent, id));
        last = Some(id);
    }
    last?;
    cardinal_layout::keep_arranged(&mut diagram);
    Some(diagram)
}

/// The text of `element` as a node label: a Markdown string when it was one, quoted when brackets in it would end
/// the label early, line breaks as `<br/>` otherwise.
fn written_label(element: &Element) -> String {
    let text = element.text.trim();
    if element
        .extra
        .get(keys::MARKDOWN)
        .is_some_and(|v| v == "true")
    {
        return format!("\"`{text}`\"");
    }
    let text = text.replace('\n', "<br/>");
    match text.contains(['(', ')', '[', ']', '{', '}']) {
        true => format!("\"{}\"", text.replace('"', "#quot;")),
        false => text,
    }
}

/// `diagram`'s mind map as Mermaid `mindmap` text: one node per topic, indented under its parent, children in the
/// order they were added; brackets, icons and classes kept from Mermaid are written back.
pub(crate) fn write(diagram: &Diagram) -> String {
    let links = mind::parents(diagram);
    let topics = diagram.elements.iter().filter(|e| mind::is_topic(e));
    let ids: HashMap<ElementId, String> = ident_map(topics.clone().map(|e| (e.id, e.text.trim())));
    let mut out = mermaid_title(diagram) + "mindmap\n";
    let roots = topics.filter(|e| !links.contains_key(&e.id));
    for root in roots {
        let mut stack = vec![(root.id, 1usize)];
        while let Some((id, depth)) = stack.pop() {
            let Some(element) = diagram.get(id) else {
                continue;
            };
            let pad = "  ".repeat(depth);
            let brackets = element
                .extra
                .get(keys::SHAPE)
                .and_then(|shape| BRACKETS.iter().find(|(o, c)| format!("{o}{c}") == *shape));
            let line = match brackets {
                Some((open, close)) => {
                    let text = element.text.trim();
                    let plain = !text.is_empty()
                        && text
                            .chars()
                            .all(|c| c.is_alphanumeric() || c == '_' || c == '-');
                    let name = match element.extra.get(keys::ID) {
                        Some(name) => name.as_str(),
                        None if plain => text,
                        None => ids.get(&id).map_or("", String::as_str),
                    };
                    format!("{name}{open}{}{close}", written_label(element))
                }
                None => written_label(element),
            };
            out.push_str(&format!("{pad}{line}\n"));
            if let Some(icon) = element.extra.get(keys::ICON) {
                out.push_str(&format!("{pad}  ::icon({icon})\n"));
            }
            if let Some(classes) = element.extra.get(keys::CLASS) {
                out.push_str(&format!("{pad}  :::{classes}\n"));
            }
            let mut children: Vec<ElementId> = links
                .iter()
                .filter(|(_, p)| **p == id)
                .map(|(c, _)| *c)
                .collect();
            children.sort();
            stack.extend(children.into_iter().rev().map(|c| (c, depth + 1)));
        }
    }
    out
}
