use std::collections::HashMap;

use cardinal_core::extra::{mermaid as keys, set_or_remove};
use cardinal_core::{Diagram, DiagramKind, Element, ElementId};

use super::{add, body, connect, lines, shape_of, unknown};
use crate::dsl::ParseError;
use crate::util::mermaid_title;

const NODE: &str = "tree_result";

/// The branch characters of box-drawing input, whose column gives a node's depth.
const BRANCHES: &[char] = &['├', '└', '┣', '┗'];
/// The characters drawing the trunk and the branches of box-drawing input.
const DRAWING: &[char] = &['│', '┃', '─', '━', '├', '└', '┣', '┗'];

/// A node: its label and annotations.
struct Node<'a> {
    label: &'a str,
    classes: Vec<&'a str>,
    icon: Option<&'a str>,
    description: Option<&'a str>,
}

/// Reads `label :::class icon(name) ## description`, the annotations in any order.
fn node(text: &str) -> Option<Node<'_>> {
    let (text, description) = match text.split_once("##") {
        Some((text, description)) => (text.trim(), Some(description.trim())),
        None => (text.trim(), None),
    };
    let (label, rest) = if let Some(quoted) = text.strip_prefix('"') {
        quoted.split_once('"')?
    } else {
        let cut = [" :::", " icon("]
            .iter()
            .filter_map(|mark| text.find(mark))
            .min()
            .unwrap_or(text.len());
        (text[..cut].trim(), &text[cut..])
    };
    let mut parsed = Node {
        label,
        classes: Vec::new(),
        icon: None,
        description,
    };
    for word in rest.split_whitespace() {
        if let Some(class) = word.strip_prefix(":::") {
            parsed.classes.push(class);
            continue;
        }
        let icon = word
            .strip_prefix("icon(")
            .and_then(|w| w.strip_suffix(')'))?;
        parsed.icon = Some(icon);
    }
    Some(parsed)
}

/// Builds a tree diagram from `treeView-beta` text, written with indentation or box-drawing characters: each node a
/// box linked to its parent, its classes, icon and description kept in extra.
pub(super) fn read(text: &str) -> Result<Diagram, Vec<ParseError>> {
    let mut diagram = Diagram::new(DiagramKind::Tree, "");
    let mut errors = Vec::new();
    // The open nodes, outermost first, with their depths.
    let mut chain: Vec<(usize, ElementId)> = Vec::new();
    for statement in &body(text).1 {
        let branch = statement.line.chars().position(|c| BRANCHES.contains(&c));
        let depth = branch.unwrap_or(statement.indent);
        let written = statement
            .text
            .trim_start_matches(|c: char| DRAWING.contains(&c) || c.is_whitespace())
            .trim();
        if written.is_empty() {
            continue;
        }
        let Some(parsed) = node(written) else {
            errors.push(unknown(statement));
            continue;
        };
        while chain.last().is_some_and(|(at, _)| *at >= depth) {
            chain.pop();
        }
        let id = add(&mut diagram, NODE, parsed.label, None);
        if let Some(&(_, parent)) = chain.last() {
            connect(&mut diagram, parent, id, false, false);
        }
        chain.push((depth, id));
        let Some(element) = diagram.get_mut(id) else {
            continue;
        };
        set_or_remove(&mut element.extra, keys::CLASS, parsed.classes.join(" "));
        if let Some(icon) = parsed.icon {
            element.extra.insert(keys::ICON.into(), icon.into());
        }
        if let Some(description) = parsed.description {
            element
                .extra
                .insert(keys::DESCRIPTION.into(), description.into());
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    cardinal_layout::arrange(&mut diagram, &cardinal_layout::LayoutOptions::default());
    Ok(diagram)
}

/// The line of a node: its label, quoted when it holds spaces, and its annotations.
fn line(element: &Element) -> String {
    let text = element.text.trim().replace('\n', " ");
    let mut out = if text.is_empty() || text.contains(char::is_whitespace) {
        format!("\"{}\"", text.replace('"', "'"))
    } else {
        text
    };
    for class in element
        .extra
        .get(keys::CLASS)
        .into_iter()
        .flat_map(|c| c.split_whitespace())
    {
        out.push_str(&format!(" :::{class}"));
    }
    if let Some(icon) = element.extra.get(keys::ICON) {
        out.push_str(&format!(" icon({icon})"));
    }
    if let Some(description) = element.extra.get(keys::DESCRIPTION) {
        out.push_str(&format!(" ## {description}"));
    }
    out
}

/// `diagram` as `treeView-beta` text, indented: each shape under the shape its first incoming line comes from,
/// children in element order.
pub(super) fn write(diagram: &Diagram, keyword: &str) -> String {
    let nodes: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| shape_of(e).is_some())
        .collect();
    let mut parent: HashMap<ElementId, ElementId> = HashMap::new();
    for (_, from, to) in lines(diagram) {
        parent.entry(to).or_insert(from);
    }
    let mut out = mermaid_title(diagram) + keyword + "\n";
    let mut todo: Vec<(ElementId, usize)> = nodes
        .iter()
        .rev()
        .filter(|e| !parent.contains_key(&e.id))
        .map(|e| (e.id, 1))
        .collect();
    let mut seen = std::collections::HashSet::new();
    while let Some((id, depth)) = todo.pop() {
        let Some(element) = diagram.get(id).filter(|_| seen.insert(id)) else {
            continue;
        };
        out.push_str(&format!("{}{}\n", "    ".repeat(depth), line(element)));
        let children = nodes
            .iter()
            .rev()
            .filter(|e| parent.get(&e.id) == Some(&id))
            .map(|e| (e.id, depth + 1));
        todo.extend(children);
    }
    out
}
