use std::collections::{HashMap, HashSet};

use cardinal_i18n::tr;

use super::lex::{self, decode};
use crate::dsl::ParseError;

/// A node or subgraph read from the text.
#[derive(Debug)]
pub(super) struct Node {
    pub(super) id: String,
    pub(super) label: String,
    /// Index into [`super::FORMS`].
    pub(super) form: usize,
    /// Id of the innermost subgraph the node was first mentioned in.
    pub(super) parent: Option<String>,
    pub(super) subgraph: bool,
}

/// An edge read from the text, between node ids.
#[derive(Debug)]
pub(super) struct Edge {
    pub(super) from: String,
    pub(super) to: String,
    pub(super) label: String,
    pub(super) dashed: bool,
    pub(super) tail: bool,
    pub(super) head: bool,
}

/// Everything read from one flowchart.
#[derive(Debug, Default)]
pub(super) struct Flow {
    pub(super) title: Option<String>,
    /// `TD`, `TB` or `BT` rather than `LR` or `RL`.
    pub(super) vertical: bool,
    /// Nodes in order of first mention.
    pub(super) nodes: Vec<Node>,
    pub(super) edges: Vec<Edge>,
    index: HashMap<String, usize>,
    /// Ids given to edges (`e1@-->`), whose `e1@{ ... }` property statements are ignored.
    edge_ids: HashSet<String>,
}

impl Flow {
    /// Registers a mention of `id`, declaring its label and form when `decl` is given.
    fn mention(&mut self, id: &str, decl: Option<(String, usize)>, parent: Option<&String>) {
        let i = *self.index.entry(id.to_string()).or_insert_with(|| {
            self.nodes.push(Node {
                id: id.to_string(),
                label: id.to_string(),
                form: 0,
                parent: None,
                subgraph: false,
            });
            self.nodes.len() - 1
        });
        let node = &mut self.nodes[i];
        if let Some((label, form)) = decl {
            node.label = label;
            node.form = form;
        }
        if node.parent.is_none() && parent.is_some_and(|p| *p != node.id) {
            node.parent = parent.cloned();
        }
    }
}

// Statements Mermaid accepts in a flowchart that carry only styling, interaction or accessibility.
const IGNORED: &[&str] = &[
    "classDef",
    "class",
    "style",
    "linkStyle",
    "click",
    "direction",
    "accTitle",
    "accDescr",
];

/// Parses `flowchart` or `graph` text. Every malformed statement is reported; the rest is still read.
pub(super) fn read(text: &str) -> Result<Flow, Vec<ParseError>> {
    let mut flow = Flow::default();
    let mut errors = Vec::new();
    let mut stack: Vec<(String, usize)> = Vec::new();
    let mut header = false;
    let lines: Vec<&str> = text.lines().collect();
    let mut start = 0;
    if lines.first().is_some_and(|l| l.trim() == "---") {
        let close = lines[1..].iter().position(|l| l.trim() == "---");
        let end = close.map_or(lines.len(), |c| c + 1);
        for line in &lines[1..end] {
            if let Some(title) = line.trim().strip_prefix("title:") {
                flow.title = Some(decode(title, false));
            }
        }
        start = end + 1;
    }
    for (i, raw) in lines.iter().enumerate().skip(start) {
        let line_number = i + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with("%%") {
            continue;
        }
        for (off, seg) in statements(trimmed) {
            let col = raw.len() - raw.trim_start().len() + off + 1;
            let seg = seg.trim_end();
            let lead = seg.len() - seg.trim_start().len();
            let (seg, col) = (seg.trim_start(), col + lead);
            if seg.is_empty() {
                continue;
            }
            if !header {
                header = true;
                if let Err(offset) = heading(seg, &mut flow) {
                    errors.push(ParseError::new(line_number, col + offset, unknown(trimmed)));
                }
                continue;
            }
            let res = statement(seg, line_number, &mut flow, &mut stack);
            if let Err(offset) = res {
                errors.push(ParseError::new(line_number, col + offset, unknown(trimmed)));
            }
        }
    }
    if !header {
        errors.push(ParseError::new(1, 1, unknown(text.trim())));
    }
    if let Some((_, line)) = stack.last() {
        errors.push(ParseError::new(
            *line,
            1,
            tr!("interop.mermaid.unclosed_block"),
        ));
    }
    if errors.is_empty() {
        Ok(flow)
    } else {
        Err(errors)
    }
}

fn unknown(line: &str) -> String {
    tr!("interop.mermaid.unknown_line", line = line)
}

/// Splits a line at the `;` statement separators outside quotes, keeping `#code;` entities whole.
fn statements(line: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let (mut from, mut quoted, mut entity) = (0, false, false);
    for (i, character) in line.char_indices() {
        match character {
            '"' => (quoted, entity) = (!quoted, false),
            '#' => entity = true,
            ';' if entity => entity = false,
            ';' if !quoted => {
                out.push((from, &line[from..i]));
                from = i + 1;
            }
            character if character.is_ascii_alphanumeric() => {}
            _ => entity = false,
        }
    }
    out.push((from, &line[from..]));
    out
}

/// Reads the `flowchart` / `graph` keyword and its optional direction.
fn heading(text: &str, flow: &mut Flow) -> Result<(), usize> {
    let mut words = text.split_whitespace();
    if !matches!(words.next(), Some("flowchart" | "graph")) {
        return Err(0);
    }
    match words.next() {
        None | Some("LR" | "RL" | ">" | "<") => {}
        Some("TD" | "TB" | "BT" | "v" | "^") => flow.vertical = true,
        Some(_) => return Err(text.find(char::is_whitespace).unwrap_or(0) + 1),
    }
    Ok(())
}

/// Reads one statement. On failure returns the byte offset in `text` where reading stopped.
fn statement(
    text: &str,
    line_number: usize,
    flow: &mut Flow,
    stack: &mut Vec<(String, usize)>,
) -> Result<(), usize> {
    let word = text
        .split(|c: char| c.is_whitespace() || c == ':')
        .next()
        .unwrap_or("");
    if IGNORED.contains(&word) {
        return Ok(());
    }
    let (name, after_name) = lex::id(text);
    if after_name.starts_with("@{") && flow.edge_ids.contains(name) {
        return Ok(());
    }
    match word {
        "subgraph" => {
            let (id, label) = subgraph(text["subgraph".len()..].trim()).ok_or(text.len())?;
            flow.mention(&id, Some((label, 0)), stack.last().map(|(p, _)| p));
            if let Some(i) = flow.index.get(&id) {
                flow.nodes[*i].subgraph = true;
            }
            stack.push((id, line_number));
            Ok(())
        }
        "end" if text == "end" => stack.pop().map(|_| ()).ok_or(0),
        _ => chain(text, flow, stack.last().map(|(p, _)| p.clone())),
    }
}

/// Reads a subgraph header after the keyword: `id`, `id [label]`, `"label"` or a title with spaces.
fn subgraph(rest: &str) -> Option<(String, String)> {
    if rest.is_empty() {
        return None;
    }
    if rest.starts_with('"') {
        let label = decode(rest, false);
        return Some((label.clone(), label));
    }
    let (id, after) = lex::id(rest);
    let after = after.trim_start();
    if id.is_empty() {
        let label = decode(rest, false);
        return Some((label.clone(), label));
    }
    if after.is_empty() {
        return Some((id.to_string(), id.to_string()));
    }
    match lex::shape(after) {
        Some((label, _, tail)) if tail.trim().is_empty() => Some((id.to_string(), label)),
        _ => {
            let label = decode(rest, false);
            Some((label.clone(), label))
        }
    }
}

/// Reads `a --> b & c -.-> d ...`, registering every node and the edges between consecutive groups.
fn chain(text: &str, flow: &mut Flow, parent: Option<String>) -> Result<(), usize> {
    let at = |remaining: &str| text.len() - remaining.len();
    let (mut group, mut remaining) = nodes(text, flow, parent.as_ref()).ok_or(0usize)?;
    loop {
        remaining = remaining.trim_start();
        if remaining.is_empty() {
            return Ok(());
        }
        let (edge_id, unnamed) = lex::split_edge_id(remaining);
        flow.edge_ids.extend(edge_id.map(str::to_string));
        let (op, rest) = lex::op(unnamed).ok_or(at(remaining))?;
        let (next, rest) = nodes(rest, flow, parent.as_ref()).ok_or(at(rest))?;
        for from in group.iter().filter(|_| !op.invisible) {
            for to in &next {
                flow.edges.push(Edge {
                    from: from.clone(),
                    to: to.clone(),
                    label: op.label.clone(),
                    dashed: op.dashed,
                    tail: op.tail,
                    head: op.head,
                });
            }
        }
        (group, remaining) = (next, rest);
    }
}

/// Reads `node (& node)*`, returning the ids and the rest of the statement.
fn nodes<'a>(
    input: &'a str,
    flow: &mut Flow,
    parent: Option<&String>,
) -> Option<(Vec<String>, &'a str)> {
    let mut ids = Vec::new();
    let mut text = input;
    loop {
        let (id, rest) = lex::id(text.trim_start());
        if id.is_empty() {
            return None;
        }
        let (decl, mut rest) = match rest.strip_prefix('@') {
            Some(after) => {
                let (pairs, tail) = lex::props(after)?;
                let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
                let form = get("shape").map_or(0, |name| lex::modern_form(&name));
                (
                    Some((get("label").unwrap_or_else(|| id.to_string()), form)),
                    tail,
                )
            }
            None => match lex::shape(rest) {
                Some((label, form, tail)) => (Some((label, form)), tail),
                None => (None, rest),
            },
        };
        if let Some(class_suffix) = rest.strip_prefix(":::") {
            rest = lex::id(class_suffix).1;
        }
        flow.mention(id, decl, parent);
        ids.push(id.to_string());
        match rest.trim_start().strip_prefix('&') {
            Some(more) => text = more,
            None => return Some((ids, rest)),
        }
    }
}
