use std::collections::{HashMap, HashSet};

use cardinal_core::extra::{self, mermaid as keys, set_or_remove};
use cardinal_core::{shapes, Diagram, DiagramKind, Element, ElementId, Point};

use super::{add, body, connect, ids, lines, shape_of, unknown, Statement};
use crate::dsl::ParseError;
use crate::util::mermaid_title;

/// The icons Mermaid draws without an icon pack, and the system design shape each one becomes.
const ICONS: &[(&str, &str)] = &[
    ("cloud", "sys_external"),
    ("database", "sys_database"),
    ("disk", "sys_bucket"),
    ("internet", "sys_cdn"),
    ("server", "sys_service"),
];

/// The shape of a service with any other icon, or none.
const SERVICE: &str = "sys_service";
const GROUP: &str = "sys_zone";
const JUNCTION: &str = "free_junction";

/// Iconify AWS names that differ from the bundled icon's name.
const AWS_NAMES: &[(&str, &str)] = &[
    ("glacier", "s3-glacier"),
    ("elb", "elastic-load-balancing"),
    ("route53", "route-53"),
];

/// The bundled service icon an iconify name such as `logos:aws-ec2` stands for: `aws/...` for the AWS logos,
/// `brands/...` for other logos and Simple Icons. Icons that are not bundled are simply not drawn.
fn bundled(icon: &str) -> Option<String> {
    let (pack, name) = icon.split_once(':')?;
    match (pack, name.strip_prefix("aws-")) {
        ("logos", Some(service)) => {
            let known = AWS_NAMES.iter().find(|(from, _)| *from == service);
            Some(format!("aws/{}", known.map_or(service, |(_, to)| to)))
        }
        ("logos", None) => Some(format!("brands/{}", name.replace('-', ""))),
        ("simple-icons", _) => Some(format!("brands/{name}")),
        ("ph", _) => Some(format!("general/{name}")),
        _ => None,
    }
}

/// The iconify name of a bundled service icon, the inverse of [`bundled`].
fn iconify(service: &str) -> Option<String> {
    let (set, name) = service.split_once('/')?;
    match set {
        "aws" => {
            let known = AWS_NAMES.iter().find(|(_, to)| *to == name);
            Some(format!(
                "logos:aws-{}",
                known.map_or(name, |(from, _)| from)
            ))
        }
        "brands" => Some(format!("logos:{name}")),
        "general" => Some(format!("ph:{name}")),
        _ => None,
    }
}

/// A `group`, `service` or `junction` declaration after its keyword.
struct Declaration<'a> {
    id: &'a str,
    icon: Option<&'a str>,
    title: Option<&'a str>,
    parent: Option<&'a str>,
}

/// Reads `id(icon)[title] in parent`, each part but the id optional.
fn declaration(text: &str) -> Option<Declaration<'_>> {
    let end = text
        .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-'))
        .unwrap_or(text.len());
    let (id, mut rest) = text.split_at(end);
    if id.is_empty() {
        return None;
    }
    let mut icon = None;
    if let Some(inner) = rest.strip_prefix('(') {
        let close = inner.find(')')?;
        icon = Some(inner[..close].trim());
        rest = &inner[close + 1..];
    }
    let mut title = None;
    if let Some(inner) = rest.strip_prefix('[') {
        let close = inner.find(']')?;
        title = Some(inner[..close].trim());
        rest = &inner[close + 1..];
    }
    let rest = rest.trim();
    let parent = match rest.strip_prefix("in") {
        Some(parent) if parent.starts_with(char::is_whitespace) => Some(parent.trim()),
        _ if rest.is_empty() => None,
        _ => return None,
    };
    Some(Declaration {
        id,
        icon,
        title,
        parent,
    })
}

/// One end of an edge: the service, its side and whether it leaves the service's group.
struct End<'a> {
    id: &'a str,
    side: &'a str,
    group: bool,
}

/// Reads `id{group}:S`, or `S:id{group}` when `side_first`.
fn end(text: &str, side_first: bool) -> Option<End<'_>> {
    let (left, right) = text.trim().split_once(':')?;
    let (side, named) = if side_first {
        (left, right)
    } else {
        (right, left)
    };
    let (id, group) = match named.strip_suffix("{group}") {
        Some(id) => (id, true),
        None => (named, false),
    };
    matches!(side, "L" | "R" | "T" | "B").then_some(End { id, side, group })
}

/// An edge: its two ends and the arrowheads at each.
struct Edge<'a> {
    from: End<'a>,
    to: End<'a>,
    tail: bool,
    head: bool,
}

/// Reads `a:R <--> L:b`.
fn edge(text: &str) -> Option<Edge<'_>> {
    let (left, right) = text.split_once("--")?;
    let left = left.trim_end();
    let (left, tail) = match left.strip_suffix('<') {
        Some(left) => (left, true),
        None => (left, false),
    };
    let right = right.trim_start();
    let (right, head) = match right.strip_prefix('>') {
        Some(right) => (right, true),
        None => (right, false),
    };
    Some(Edge {
        from: end(left, false)?,
        to: end(right, true)?,
        tail,
        head,
    })
}

/// What reading has built so far: the diagram, its elements by Mermaid id, and the statements kept as written.
struct Reader {
    diagram: Diagram,
    named: HashMap<String, ElementId>,
    kept: Vec<String>,
}

impl Reader {
    /// Adds a group, service or junction declared by `rest`.
    fn declare(&mut self, keyword: &str, rest: &str) -> Option<()> {
        let declared = declaration(rest)?;
        let owner = match declared.parent {
            Some(parent) => Some(*self.named.get(parent)?),
            None => None,
        };
        let shape = match (keyword, declared.icon) {
            ("group", _) => GROUP,
            ("junction", _) => JUNCTION,
            (_, Some(icon)) => ICONS
                .iter()
                .find(|(name, _)| *name == icon)
                .map_or(SERVICE, |(_, shape)| shape),
            (_, None) => SERVICE,
        };
        let text = match (keyword, declared.title) {
            ("junction", _) => "",
            (_, Some(title)) => title,
            (_, None) => declared.id,
        };
        let id = add(&mut self.diagram, shape, text, owner);
        let element = self.diagram.get_mut(id)?;
        if declared.id != text {
            element.extra.insert(keys::ID.into(), declared.id.into());
        }
        if let Some(icon) = declared.icon {
            element.extra.insert(keys::ICON.into(), icon.into());
            if let Some(service) = bundled(icon).filter(|_| keyword == "service") {
                element.extra.insert(extra::ICON.into(), service);
            }
        }
        self.named.insert(declared.id.to_string(), id);
        Some(())
    }

    /// Draws the edge written as `text`.
    fn link(&mut self, text: &str) -> Option<()> {
        let edge = edge(text)?;
        let from = *self.named.get(edge.from.id)?;
        let to = *self.named.get(edge.to.id)?;
        let id = connect(&mut self.diagram, from, to, edge.tail, edge.head);
        let element = self.diagram.get_mut(id)?;
        let sides = format!("{} {}", edge.from.side, edge.to.side);
        element.extra.insert(keys::SIDES.into(), sides);
        let groups: Vec<&str> = [("from", edge.from.group), ("to", edge.to.group)]
            .into_iter()
            .filter(|(_, group)| *group)
            .map(|(end, _)| end)
            .collect();
        set_or_remove(&mut element.extra, keys::GROUP_ENDS, groups.join(" "));
        Some(())
    }

    /// Reads one statement.
    fn statement(&mut self, statement: &Statement) -> Option<()> {
        let (keyword, rest) = statement
            .text
            .split_once(char::is_whitespace)
            .unwrap_or((statement.text, ""));
        match keyword {
            "group" | "service" | "junction" => self.declare(keyword, rest.trim()),
            "align" => {
                self.kept.push(statement.text.to_string());
                Some(())
            }
            _ => self.link(statement.text),
        }
    }
}

/// Builds a system design from `architecture-beta` text: groups become zones holding their members, services the
/// shapes of their icons (the bundled service icon for iconify names), edges lines that keep their sides.
pub(super) fn read(text: &str) -> Result<Diagram, Vec<ParseError>> {
    let mut reader = Reader {
        diagram: Diagram::new(DiagramKind::SystemDesign, ""),
        named: HashMap::new(),
        kept: Vec::new(),
    };
    let mut errors = Vec::new();
    for statement in body(text).1 {
        if reader.statement(&statement).is_none() {
            errors.push(unknown(&statement));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut diagram = reader.diagram;
    set_or_remove(&mut diagram.extra, keys::STATEMENTS, reader.kept.join("\n"));
    let fresh: HashSet<ElementId> = diagram.elements.iter().map(|e| e.id).collect();
    let pairs: Vec<(ElementId, ElementId)> = lines(&diagram)
        .into_iter()
        .map(|(_, from, to)| (from, to))
        .collect();
    crate::flowchart::place::arrange(
        &mut diagram,
        &fresh,
        &pairs,
        cardinal_core::extra::FlowDirection::Right,
        Point::new(40.0, 40.0),
    );
    Ok(diagram)
}

/// The icon a group or service is written with: the one read from Mermaid, the one its shape draws (a plain service
/// has none), or the iconify name of the service icon bound to it.
fn icon_of(element: &Element) -> Option<String> {
    if let Some(icon) = element.extra.get(keys::ICON) {
        return Some(icon.clone());
    }
    let shape = shape_of(element)?;
    if let Some((icon, _)) = ICONS.iter().find(|(_, s)| *s == shape && *s != SERVICE) {
        return Some((*icon).to_string());
    }
    element.extra.get(extra::ICON).and_then(|s| iconify(s))
}

/// `diagram` as `architecture-beta` text: zones as groups, junctions as junctions, every other shape as a service,
/// and the lines between services and junctions as edges with their sides and arrowheads.
pub(super) fn write(diagram: &Diagram, keyword: &str) -> String {
    let nodes: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| shape_of(e).is_some())
        .collect();
    let names = ids(nodes.iter().copied());
    let groups: HashSet<ElementId> = nodes
        .iter()
        .filter(|e| shapes::holds_others(e))
        .map(|e| e.id)
        .collect();
    let mut out = mermaid_title(diagram) + keyword + "\n";
    for element in &nodes {
        let name = &names[&element.id];
        let parent = element
            .owner
            .and_then(|o| names.get(&o).filter(|_| groups.contains(&o)))
            .map(|p| format!(" in {p}"))
            .unwrap_or_default();
        let icon = icon_of(element)
            .map(|i| format!("({i})"))
            .unwrap_or_default();
        let title = element.text.replace(['[', ']'], "").replace('\n', " ");
        let line = match shape_of(element) {
            Some(JUNCTION) => format!("junction {name}{parent}"),
            _ if groups.contains(&element.id) => format!("group {name}{icon}[{title}]{parent}"),
            _ => format!("service {name}{icon}[{title}]{parent}"),
        };
        out.push_str(&format!("    {line}\n"));
    }
    let point = |id: &ElementId| names.get(id).filter(|_| !groups.contains(id));
    for (line, from, to) in lines(diagram) {
        let (Some(source), Some(target), Some(drawn)) = (point(&from), point(&to), line.line())
        else {
            continue;
        };
        let sides = line.extra.get(keys::SIDES).map_or("R L", String::as_str);
        let (from_side, to_side) = sides.split_once(' ').unwrap_or(("R", "L"));
        let ends = line.extra.get(keys::GROUP_ENDS).map_or("", String::as_str);
        let group = |end: &str| {
            if ends.split_whitespace().any(|e| e == end) {
                "{group}"
            } else {
                ""
            }
        };
        out.push_str(&format!(
            "    {source}{}:{from_side} {}--{} {to_side}:{target}{}\n",
            group("from"),
            if drawn.a.arrow { "<" } else { "" },
            if drawn.line_end.arrow { ">" } else { "" },
            group("to"),
        ));
    }
    for statement in diagram
        .extra
        .get(keys::STATEMENTS)
        .into_iter()
        .flat_map(|s| s.lines())
    {
        out.push_str(&format!("    {statement}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phosphor_iconify_name_binds_the_general_icon_and_back() {
        assert_eq!(bundled("ph:folder").as_deref(), Some("general/folder"));
        assert_eq!(iconify("general/folder").as_deref(), Some("ph:folder"));
    }
}
