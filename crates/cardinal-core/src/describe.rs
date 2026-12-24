//! What a diagram says, in words: a one-sentence alternative text and a navigable outline of its elements and
//! connections, for screen readers, exports and the clipboard.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use cardinal_i18n::{tr, tr_n};

use crate::model::{ConstraintKind, Diagram, DiagramKind, Element, ElementId, ElementKind, Table};
use crate::shapes::{Bpmn, Glyph};

/// A diagram described in words.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub name: String,
    /// One sentence saying what the diagram is and how big it is.
    pub alt: String,
    pub sections: Vec<Section>,
}

/// Items that share a container, or one part of a sequence diagram. An empty title needs no heading.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The element described: the line for a sequence message.
    pub id: ElementId,
    /// Level below the root, for trees and mind maps.
    pub depth: usize,
    pub text: String,
    pub details: Vec<String>,
    pub links: Vec<Link>,
}

/// One connection of an item.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub target: ElementId,
    pub name: String,
    pub label: String,
    pub outgoing: bool,
}

impl Link {
    pub fn sentence(&self) -> String {
        let link = if self.outgoing {
            tr!("describe.link.to", name = self.name)
        } else {
            tr!("describe.link.from", name = self.name)
        };
        if self.label.is_empty() {
            return link;
        }
        tr!("describe.link.labelled", link = link, label = self.label)
    }
}

impl Outline {
    /// The sections as Markdown, under the diagram's name and alternative text.
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        if !self.name.is_empty() {
            out.push_str(&format!("# {}\n\n", self.name));
        }
        out.push_str(&self.alt);
        out.push('\n');
        self.write_sections(&mut out, true);
        out
    }

    /// The sections as indented plain text, without the name and alternative text.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        self.write_sections(&mut out, false);
        out.trim().to_string()
    }

    // Writing to a String cannot fail.
    #[allow(clippy::let_underscore_must_use)]
    fn write_sections(&self, out: &mut String, markdown: bool) {
        for section in &self.sections {
            out.push('\n');
            if !section.title.is_empty() {
                let mark = if markdown { "## " } else { "" };
                let _ = writeln!(out, "{mark}{}\n", section.title);
            }
            for item in &section.items {
                let indent = "  ".repeat(item.depth);
                let _ = writeln!(out, "{indent}- {}", item.text);
                for detail in &item.details {
                    let _ = writeln!(out, "{indent}  - {detail}");
                }
                for link in &item.links {
                    let _ = writeln!(out, "{indent}  - {}", link.sentence());
                }
            }
        }
    }
}

/// The alternative text of `diagram`, such as "Logical model with 8 tables and 9 foreign keys".
pub fn alt_text(diagram: &Diagram) -> String {
    Graph::of(diagram).alt()
}

/// `diagram` as sections of items in reading order: along the flow, down the tree or by place on the page.
pub fn outline(diagram: &Diagram) -> Outline {
    let graph = Graph::of(diagram);
    let sections = match diagram.kind {
        DiagramKind::Sequence => graph.sequence_sections(),
        kind if is_tree(kind) => graph.tree_sections(),
        _ => graph.container_sections(),
    };
    Outline {
        name: diagram.name.clone(),
        alt: graph.alt(),
        sections,
    }
}

fn is_tree(kind: DiagramKind) -> bool {
    matches!(
        kind,
        DiagramKind::OrgChart | DiagramKind::Tree | DiagramKind::MindMap | DiagramKind::Wbs
    )
}

/// A line between two described elements, from its source to its target.
struct Edge {
    line: ElementId,
    source: usize,
    target: usize,
    label: String,
}

/// The elements worth describing and what joins them.
struct Graph<'a> {
    diagram: &'a Diagram,
    nodes: Vec<&'a Element>,
    edges: Vec<Edge>,
    /// Elements that hold others, described as headings unless lines also join them.
    containers: HashSet<ElementId>,
}

fn shape_id(element: &Element) -> &str {
    match &element.kind {
        ElementKind::Shape { shape } => shape,
        _ => "",
    }
}

fn is_frame(element: &Element) -> bool {
    matches!(
        element.glyph(),
        Some(
            Glyph::Lane
                | Glyph::Boundary
                | Glyph::Zone
                | Glyph::Frame
                | Glyph::Bpmn(Bpmn::Pool | Bpmn::Lane)
        )
    )
}

fn is_decision(element: &Element) -> bool {
    matches!(
        element.glyph(),
        Some(Glyph::Diamond | Glyph::Bpmn(Bpmn::Gateway))
    )
}

/// Comments and loose text, which are read but not counted.
fn is_remark(element: &Element) -> bool {
    matches!(element.kind, ElementKind::Text)
        || matches!(
            element.glyph(),
            Some(Glyph::Note | Glyph::Bare | Glyph::Bpmn(Bpmn::DataObject))
        )
}

fn single_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn name_of(element: &Element) -> String {
    let text = if crate::uml::is_class_box(element) {
        crate::uml::compartments(&element.text)
            .first()
            .and_then(|head| head.iter().find(|line| !crate::uml::is_stereotype(line)))
            .map_or_else(String::new, |line| single_line(line))
    } else if crate::c4::kind_of(element).is_some() {
        single_line(crate::c4::name(element))
    } else {
        single_line(&element.text)
    };
    if text.is_empty() {
        return element.kind.label().to_string();
    }
    text
}

/// The name followed by what the element is, unless the name already says it.
fn title_of(element: &Element) -> String {
    let name = name_of(element);
    let kind = element.kind.label();
    if name == kind || kind.is_empty() {
        return name;
    }
    format!("{name} ({kind})")
}

fn columns(table: &Table) -> Vec<String> {
    let key = table.primary_key();
    table
        .columns()
        .map(|(i, field)| {
            let flags: Vec<&str> = [
                (key.contains(&i), tr!("describe.flag.primary_key")),
                (field.foreign_key, tr!("describe.flag.foreign_key")),
                (field.unique, tr!("describe.flag.unique")),
            ]
            .into_iter()
            .filter_map(|(on, flag)| on.then_some(flag))
            .collect();
            let column = single_line(&format!("{} {}", field.name, field.data_type));
            if flags.is_empty() {
                column
            } else {
                format!("{column} ({})", flags.join(", "))
            }
        })
        .collect()
}

impl<'a> Graph<'a> {
    fn of(diagram: &'a Diagram) -> Self {
        let shown = || diagram.elements.iter().filter(|e| diagram.shown(e));
        let described = |element: &Element| match element.kind {
            ElementKind::Line(_)
            | ElementKind::Cardinality(_)
            | ElementKind::Group
            | ElementKind::Legend { .. } => false,
            ElementKind::Attribute(_) => diagram.attribute_owner(element.id).is_none(),
            _ => shape_id(element) != "uml_activation",
        };
        let mut containers: HashSet<ElementId> = shown()
            .filter(|e| e.container || is_frame(e))
            .map(|e| e.id)
            .collect();
        containers.extend(
            shown()
                .filter_map(|e| e.owner)
                .filter(|owner| diagram.get(*owner).is_some_and(described)),
        );
        let joined: HashSet<ElementId> = shown()
            .filter_map(Element::line)
            .flat_map(|line| [line.a.element, line.line_end.element])
            .flatten()
            .collect();
        let mut nodes: Vec<&Element> = shown()
            .filter(|e| described(e) && (!containers.contains(&e.id) || joined.contains(&e.id)))
            .collect();
        nodes.sort_by(|a, b| {
            let (a, b) = (a.bounds, b.bounds);
            if diagram.kind == DiagramKind::Sequence {
                return a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y));
            }
            a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x))
        });
        let mut graph = Self {
            diagram,
            nodes,
            edges: Vec::new(),
            containers,
        };
        graph.edges = graph.read_edges();
        graph
    }

    /// The node an end of a line stands for: an activation bar stands for the lifeline under it.
    fn node_at(&self, index: &HashMap<ElementId, usize>, id: ElementId) -> Option<usize> {
        if let Some(found) = index.get(&id) {
            return Some(*found);
        }
        let bar = self.diagram.get(id)?;
        if shape_id(bar) != "uml_activation" {
            return None;
        }
        let distance = |i: usize| {
            self.nodes.get(i).map_or(f32::INFINITY, |node| {
                (node.bounds.center().x - bar.bounds.center().x).abs()
            })
        };
        (0..self.nodes.len())
            .filter(|i| {
                self.nodes
                    .get(*i)
                    .is_some_and(|n| n.glyph() == Some(Glyph::Lifeline))
            })
            .min_by(|a, b| distance(*a).total_cmp(&distance(*b)))
    }

    fn read_edges(&self) -> Vec<Edge> {
        let diagram = self.diagram;
        let index: HashMap<ElementId, usize> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, e)| (e.id, i))
            .collect();
        let foreign_key_lines: HashSet<ElementId> = self
            .nodes
            .iter()
            .filter_map(|e| e.table())
            .flat_map(|t| t.constraints.iter().filter_map(|c| c.line))
            .collect();
        let cards: HashMap<ElementId, &str> = diagram
            .elements
            .iter()
            .filter_map(|e| match &e.kind {
                ElementKind::Cardinality(card) => Some((card.line?, card.card.label())),
                _ => None,
            })
            .collect();
        let mut lines: Vec<&Element> = diagram
            .elements
            .iter()
            .filter(|e| e.line().is_some() && diagram.shown(e))
            .filter(|e| !foreign_key_lines.contains(&e.id))
            .collect();
        if diagram.kind == DiagramKind::Sequence {
            let height = |e: &Element| {
                e.line()
                    .and_then(|l| l.points.first())
                    .map_or(e.bounds.y, |p| p.y)
            };
            lines.sort_by(|a, b| height(a).total_cmp(&height(b)));
        }
        let mut edges = Vec::new();
        for element in lines {
            let Some(line) = element.line() else {
                continue;
            };
            let ends = (line.a.element, line.line_end.element);
            let (Some(a), Some(b)) = ends else {
                continue;
            };
            let (Some(a), Some(b)) = (self.node_at(&index, a), self.node_at(&index, b)) else {
                continue;
            };
            let backwards = (line.a.arrow && !line.line_end.arrow) || self.points_back(a, b);
            let (source, target) = if backwards { (b, a) } else { (a, b) };
            let mut parts: Vec<String> = [&element.text, &line.a.label, &line.line_end.label]
                .into_iter()
                .map(|text| single_line(text))
                .filter(|text| !text.is_empty())
                .collect();
            parts.extend(cards.get(&element.id).map(|card| (*card).to_string()));
            if matches!(diagram.kind, DiagramKind::Class | DiagramKind::UseCase) {
                let choices = diagram.kind.spec().relations;
                parts.extend(
                    crate::uml::Relation::of(element, choices)
                        .map(|relation| relation.label().to_string()),
                );
            }
            edges.push(Edge {
                line: element.id,
                source,
                target,
                label: parts.join(", "),
            });
        }
        for (source, table) in self.nodes.iter().enumerate() {
            let Some(table) = table.table() else {
                continue;
            };
            for constraint in &table.constraints {
                if constraint.kind != ConstraintKind::ForeignKey {
                    continue;
                }
                let Some(target) = constraint.references.and_then(|id| index.get(&id)) else {
                    continue;
                };
                let names = |of: &Table, indexes: &[usize]| {
                    indexes
                        .iter()
                        .filter_map(|i| of.fields.get(*i))
                        .map(|f| f.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let referenced = self.nodes.get(*target).and_then(|e| e.table());
                let label = referenced.map_or_else(String::new, |other| {
                    format!(
                        "{} → {}",
                        names(table, &constraint.fields),
                        names(other, &constraint.referenced_fields)
                    )
                });
                edges.push(Edge {
                    line: constraint.line.unwrap_or_default(),
                    source,
                    target: *target,
                    label,
                });
            }
        }
        edges
    }

    /// Whether a line from node `a` to node `b` reads the other way: relationships are read toward their
    /// entities and specializations from the general entity down.
    fn points_back(&self, a: usize, b: usize) -> bool {
        let (Some(first), Some(second)) = (self.nodes.get(a), self.nodes.get(b)) else {
            return false;
        };
        let general = |triangle: &Element| self.diagram.triangle_general(triangle.id);
        match (&first.kind, &second.kind) {
            (_, ElementKind::Relationship) => true,
            (ElementKind::Specialization(_) | ElementKind::Union(_), _) => {
                general(first) == Some(second.id)
            }
            (_, ElementKind::Specialization(_) | ElementKind::Union(_)) => {
                general(second) != Some(first.id)
            }
            _ => false,
        }
    }

    /// Node indexes along the flow: a node after everything that leads to it, ties and loops broken by place.
    fn flow_order(&self) -> Vec<usize> {
        let count = self.nodes.len();
        if self.diagram.kind.is_data() {
            return (0..count).collect();
        }
        let mut pending = vec![0usize; count];
        let mut next: Vec<Vec<usize>> = vec![Vec::new(); count];
        for edge in &self.edges {
            if edge.source != edge.target {
                if let (Some(n), Some(out)) =
                    (pending.get_mut(edge.target), next.get_mut(edge.source))
                {
                    *n += 1;
                    out.push(edge.target);
                }
            }
        }
        let mut reached = vec![false; count];
        let mut placed = vec![false; count];
        let mut order = Vec::with_capacity(count);
        let at = |list: &[bool], i: usize| list.get(i) == Some(&true);
        while order.len() < count {
            let free = || (0..count).filter(|i| !at(&placed, *i));
            let chosen = free()
                .find(|i| pending.get(*i) == Some(&0))
                .or_else(|| free().find(|i| at(&reached, *i)))
                .or_else(|| free().next());
            let Some(chosen) = chosen else {
                break;
            };
            if let Some(done) = placed.get_mut(chosen) {
                *done = true;
            }
            order.push(chosen);
            for target in next.get(chosen).into_iter().flatten() {
                if let (Some(n), Some(seen)) = (pending.get_mut(*target), reached.get_mut(*target))
                {
                    *n = n.saturating_sub(1);
                    *seen = true;
                }
            }
        }
        order
    }

    /// Node indexes and depths down the trees, children in the order they are placed.
    fn tree_order(&self) -> Vec<(usize, usize)> {
        let count = self.nodes.len();
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); count];
        let mut has_parent = vec![false; count];
        for edge in &self.edges {
            if let (Some(list), Some(child)) = (
                children.get_mut(edge.source),
                has_parent.get_mut(edge.target),
            ) {
                list.push(edge.target);
                *child = true;
            }
        }
        for list in &mut children {
            list.sort_unstable();
        }
        let roots = (0..count).filter(|i| has_parent.get(*i) == Some(&false));
        let mut seen = vec![false; count];
        let mut order = Vec::with_capacity(count);
        for start in roots.chain(0..count) {
            let mut stack = vec![(start, 0)];
            while let Some((node, depth)) = stack.pop() {
                let Some(visited) = seen.get_mut(node) else {
                    continue;
                };
                if std::mem::replace(visited, true) {
                    continue;
                }
                order.push((node, depth));
                let below = children.get(node).into_iter().flatten().rev();
                stack.extend(below.map(|child| (*child, depth + 1)));
            }
        }
        order
    }

    fn details(&self, element: &Element) -> Vec<String> {
        if let Some(table) = element.table() {
            return columns(table);
        }
        if crate::uml::is_class_box(element) {
            return crate::uml::compartments(&element.text)
                .iter()
                .skip(1)
                .flatten()
                .map(|line| single_line(line))
                .filter(|line| !line.is_empty())
                .collect();
        }
        if crate::c4::kind_of(element).is_some() {
            return [
                crate::c4::type_line(element),
                crate::c4::description(element),
            ]
            .iter()
            .map(|line| single_line(line))
            .filter(|line| !line.is_empty())
            .collect();
        }
        if !element.kind.takes_attributes() {
            return Vec::new();
        }
        self.diagram
            .elements
            .iter()
            .filter(|e| self.diagram.attribute_owner(e.id) == Some(element.id))
            .filter_map(|e| match &e.kind {
                ElementKind::Attribute(attribute) if attribute.identifier => Some(format!(
                    "{} ({})",
                    name_of(e),
                    tr!("describe.flag.identifier")
                )),
                ElementKind::Attribute(_) => Some(name_of(e)),
                _ => None,
            })
            .collect()
    }

    /// The items of the nodes of `order`, each with its connections in the reading order of the other end.
    fn items(&self, order: &[(usize, usize)]) -> Vec<(usize, Item)> {
        let mut rank = vec![0; self.nodes.len()];
        for (position, (node, _)) in order.iter().enumerate() {
            if let Some(slot) = rank.get_mut(*node) {
                *slot = position;
            }
        }
        let mut links: Vec<Vec<(bool, usize, Link)>> =
            self.nodes.iter().map(|_| Vec::new()).collect();
        for edge in &self.edges {
            for (here, there, outgoing) in [
                (edge.source, edge.target, true),
                (edge.target, edge.source, false),
            ] {
                let (Some(list), Some(other)) = (links.get_mut(here), self.nodes.get(there)) else {
                    continue;
                };
                let link = Link {
                    target: other.id,
                    name: name_of(other),
                    label: edge.label.clone(),
                    outgoing,
                };
                let position = rank.get(there).copied().unwrap_or_default();
                list.push((!outgoing, position, link));
            }
        }
        order
            .iter()
            .filter_map(|(node, depth)| {
                let element = self.nodes.get(*node)?;
                let mut own = std::mem::take(links.get_mut(*node)?);
                own.sort_by_key(|(incoming, position, _)| (*incoming, *position));
                let item = Item {
                    id: element.id,
                    depth: *depth,
                    text: title_of(element),
                    details: self.details(element),
                    links: own.into_iter().map(|(_, _, link)| link).collect(),
                };
                Some((*node, item))
            })
            .collect()
    }

    /// The names of the containers around `element`, outermost first.
    fn path(&self, element: &Element) -> String {
        let mut names: Vec<String> = self
            .diagram
            .owner_path(element.id)
            .into_iter()
            .skip(1)
            .filter(|id| self.containers.contains(id))
            .filter_map(|id| self.diagram.get(id))
            .map(name_of)
            .collect();
        names.reverse();
        names.join(" / ")
    }

    fn container_sections(&self) -> Vec<Section> {
        let order: Vec<(usize, usize)> = self.flow_order().into_iter().map(|i| (i, 0)).collect();
        let mut sections: Vec<Section> = Vec::new();
        for (node, item) in self.items(&order) {
            let title = self
                .nodes
                .get(node)
                .map_or_else(String::new, |e| self.path(e));
            match sections.iter_mut().find(|s| s.title == title) {
                Some(section) => section.items.push(item),
                None => sections.push(Section {
                    title,
                    items: vec![item],
                }),
            }
        }
        if sections.len() > 1 {
            for section in sections.iter_mut().filter(|s| s.title.is_empty()) {
                section.title = tr!("describe.heading.outside").to_string();
            }
        }
        sections
    }

    fn tree_sections(&self) -> Vec<Section> {
        let items: Vec<Item> = self
            .items(&self.tree_order())
            .into_iter()
            .map(|(_, mut item)| {
                // The nesting already says who is above whom.
                item.links.clear();
                item
            })
            .collect();
        if items.is_empty() {
            return Vec::new();
        }
        vec![Section {
            title: String::new(),
            items,
        }]
    }

    fn sequence_sections(&self) -> Vec<Section> {
        let participants: Vec<Item> = self
            .nodes
            .iter()
            .map(|element| Item {
                id: element.id,
                depth: 0,
                text: title_of(element),
                details: Vec::new(),
                links: Vec::new(),
            })
            .collect();
        let messages: Vec<Item> = self
            .edges
            .iter()
            .enumerate()
            .filter_map(|(i, edge)| {
                let (from, to) = (self.nodes.get(edge.source)?, self.nodes.get(edge.target)?);
                let mut text = tr!(
                    "describe.message",
                    number = i + 1,
                    from = name_of(from),
                    to = name_of(to)
                );
                if !edge.label.is_empty() {
                    text = tr!("describe.link.labelled", link = text, label = edge.label);
                }
                Some(Item {
                    id: edge.line,
                    depth: 0,
                    text,
                    details: Vec::new(),
                    links: Vec::new(),
                })
            })
            .collect();
        [
            (tr!("describe.heading.participants"), participants),
            (tr!("describe.heading.messages"), messages),
        ]
        .into_iter()
        .filter(|(_, items)| !items.is_empty())
        .map(|(title, items)| Section {
            title: title.to_string(),
            items,
        })
        .collect()
    }

    fn counted(&self, wanted: impl Fn(&Element) -> bool) -> usize {
        self.nodes.iter().filter(|e| wanted(e)).count()
    }

    fn alt(&self) -> String {
        let kind = self.diagram.kind;
        let name = kind_name(kind);
        let plain = |e: &Element| !is_remark(e) && !is_frame(e);
        let links = self.edges.len();
        let flow = matches!(
            kind,
            DiagramKind::Flowchart | DiagramKind::Activity | DiagramKind::Bpmn
        );
        // Each count with its phrase; the empty ones are left out.
        let counts: Vec<(usize, String)> = match kind {
            DiagramKind::Logical => {
                let tables = self.counted(|e| e.table().is_some());
                vec![
                    (tables, tr_n!("describe.count.table", tables)),
                    (links, tr_n!("describe.count.foreign_key", links)),
                ]
            }
            DiagramKind::Conceptual => {
                let entities = self.counted(|e| e.kind.is_entity());
                let relationships = self.counted(|e| matches!(e.kind, ElementKind::Relationship));
                vec![
                    (entities, tr_n!("describe.count.entity", entities)),
                    (
                        relationships,
                        tr_n!("describe.count.relationship", relationships),
                    ),
                ]
            }
            DiagramKind::Document => {
                let collections = self.counted(|e| e.table().is_some());
                vec![
                    (collections, tr_n!("describe.count.collection", collections)),
                    (links, tr_n!("describe.count.reference", links)),
                ]
            }
            DiagramKind::Sequence => {
                let participants = self.counted(|e| plain(e) && e.glyph() != Some(Glyph::Fragment));
                vec![
                    (
                        participants,
                        tr_n!("describe.count.participant", participants),
                    ),
                    (links, tr_n!("describe.count.message", links)),
                ]
            }
            DiagramKind::State => {
                let states = self.counted(|e| {
                    plain(e) && !matches!(shape_id(e), "uml_initial_state" | "uml_final_state")
                });
                vec![
                    (states, tr_n!("describe.count.state", states)),
                    (links, tr_n!("describe.count.transition", links)),
                ]
            }
            DiagramKind::Class => {
                let classes = self.counted(crate::uml::is_class_box);
                vec![
                    (classes, tr_n!("describe.count.class", classes)),
                    (links, tr_n!("describe.count.relationship", links)),
                ]
            }
            _ if is_tree(kind) => {
                let items = self.counted(plain);
                let levels = self
                    .tree_order()
                    .iter()
                    .map(|(_, depth)| depth + 1)
                    .max()
                    .unwrap_or_default();
                vec![
                    (items, tr_n!("describe.count.item", items)),
                    (levels, tr_n!("describe.count.level", levels)),
                ]
            }
            _ if flow => {
                let steps = self.counted(|e| plain(e) && !is_decision(e));
                let decisions = self.counted(is_decision);
                vec![
                    (steps, tr_n!("describe.count.step", steps)),
                    (decisions, tr_n!("describe.count.decision", decisions)),
                ]
            }
            _ => {
                let elements = self.counted(|e| !is_remark(e) && !is_frame(e));
                vec![
                    (elements, tr_n!("describe.count.element", elements)),
                    (links, tr_n!("describe.count.connection", links)),
                ]
            }
        };
        let phrases: Vec<String> = counts
            .into_iter()
            .filter(|(count, _)| *count > 0)
            .map(|(_, phrase)| phrase)
            .collect();
        let Some((last, rest)) = phrases.split_last() else {
            return tr!("describe.alt.empty", name = name);
        };
        let joined = if rest.is_empty() {
            last.clone()
        } else if flow || is_tree(kind) {
            phrases.join(", ")
        } else {
            tr!("describe.alt.and", first = rest.join(", "), second = last)
        };
        let text = tr!("describe.alt.with", name = name, counts = joined);
        if is_tree(kind) {
            return match self
                .tree_order()
                .first()
                .and_then(|(i, _)| self.nodes.get(*i))
            {
                Some(root) => tr!("describe.alt.rooted", text = text, root = name_of(root)),
                None => text,
            };
        }
        if !flow && kind != DiagramKind::State {
            return text;
        }
        match self.ends() {
            Some((from, to)) => {
                tr!("describe.alt.from_to", text = text, from = from, to = to)
            }
            None => text,
        }
    }

    /// The names of where the flow starts and where it ends, when it has both.
    fn ends(&self) -> Option<(String, String)> {
        let sources: HashSet<usize> = self.edges.iter().map(|e| e.source).collect();
        let targets: HashSet<usize> = self.edges.iter().map(|e| e.target).collect();
        let order = self.flow_order();
        let from = order
            .iter()
            .find(|i| sources.contains(i) && !targets.contains(i))?;
        let to = order
            .iter()
            .rev()
            .find(|i| targets.contains(i) && !sources.contains(i))?;
        Some((
            name_of(self.nodes.get(*from)?),
            name_of(self.nodes.get(*to)?),
        ))
    }
}

/// The diagram kind as the subject of a sentence.
fn kind_name(kind: DiagramKind) -> &'static str {
    match kind {
        DiagramKind::Conceptual => tr!("describe.name.conceptual"),
        DiagramKind::Logical => tr!("describe.name.logical"),
        DiagramKind::Document => tr!("describe.name.document"),
        DiagramKind::Flowchart => tr!("describe.name.flowchart"),
        DiagramKind::Activity => tr!("describe.name.activity"),
        DiagramKind::Wbs => tr!("describe.name.wbs"),
        DiagramKind::Free => tr!("describe.name.free"),
        DiagramKind::Class => tr!("describe.name.class"),
        DiagramKind::UseCase => tr!("describe.name.use_case"),
        DiagramKind::Sequence => tr!("describe.name.sequence"),
        DiagramKind::State => tr!("describe.name.state"),
        DiagramKind::SystemDesign => tr!("describe.name.system_design"),
        DiagramKind::Excalidraw => tr!("describe.name.excalidraw"),
        DiagramKind::Wireframe => tr!("describe.name.wireframe"),
        DiagramKind::OrgChart => tr!("describe.name.org_chart"),
        DiagramKind::Tree => tr!("describe.name.tree"),
        DiagramKind::MindMap => tr!("describe.name.mind_map"),
        DiagramKind::Network => tr!("describe.name.network"),
        DiagramKind::C4 => tr!("describe.name.c4"),
        DiagramKind::Dfd => tr!("describe.name.dfd"),
        DiagramKind::EventStorming => tr!("describe.name.event_storming"),
        DiagramKind::Bpmn => tr!("describe.name.bpmn"),
    }
}
