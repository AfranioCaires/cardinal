//! The [`Diagram`] container: an ordered list of [`Element`]s plus metadata.
//!
//! Every drawing in Cardinal, whatever its [`DiagramKind`], is a flat `Vec<Element>`;
//! relations between elements (line ends, parents, cardinality labels) are stored as
//! [`ElementId`] references, resolved through a self-checking id index. List order is paint order.
//! Methods here are the graph queries and structural edits that need no geometry; the
//! routed geometry lives in [`crate::layout`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{DiagramKind, Element, ElementId, ElementKind};
use crate::geom::{Point, Rect};

/// A whole diagram: its kind, descriptive metadata and elements in paint order.
///
/// This is the unit that is saved, undone ([`crate::history::History`]) and converted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Diagram {
    pub kind: DiagramKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    pub elements: Vec<Element>,
    /// Layers from back to front. Empty means a single unnamed layer holding everything.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<super::Layer>,
    /// Free-form settings keyed by the constants in [`crate::extra`].
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, String>,
    #[serde(skip)]
    index: super::index::IdIndex,
}

/// One line joining a relationship to an entity, as listed by [`Diagram::legs`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leg {
    pub line: ElementId,
    pub entity: ElementId,
    /// The cardinality written on the line; `None` when it has no label.
    pub card: Option<super::Card>,
}

impl Diagram {
    /// Whether the diagram is drawn as a hand sketch: a whiteboard kind, or any diagram with a sketch level set.
    pub fn sketched(&self) -> bool {
        self.kind.spec().whiteboard || super::extra::sketch_level(&self.extra).is_some()
    }

    pub fn new(kind: DiagramKind, name: impl Into<String>) -> Self {
        Self {
            kind,
            name: name.into(),
            author: String::new(),
            notes: String::new(),
            elements: Vec::new(),
            layers: Vec::new(),
            extra: BTreeMap::new(),
            index: Default::default(),
        }
    }

    /// A copy of everything but the elements, for the history, which keeps those apart.
    pub(crate) fn without_elements(&self) -> Diagram {
        Diagram {
            kind: self.kind,
            name: self.name.clone(),
            author: self.author.clone(),
            notes: self.notes.clone(),
            elements: Vec::new(),
            layers: self.layers.clone(),
            extra: self.extra.clone(),
            index: Default::default(),
        }
    }

    /// Moves the elements out, leaving the list empty.
    pub(crate) fn take_elements(&mut self) -> Vec<Element> {
        self.index = Default::default();
        std::mem::take(&mut self.elements)
    }

    /// One above the highest current id, so ids of removed elements can be reused once the highest one is deleted.
    pub fn next_id(&self) -> ElementId {
        ElementId(self.elements.iter().map(|e| e.id.0).max().unwrap_or(0) + 1)
    }

    /// Looks an element up by id, in constant time while the list keeps its order.
    pub fn get(&self, id: ElementId) -> Option<&Element> {
        let i = self.index.find(&self.elements, id)?;
        self.elements.get(i)
    }

    pub fn get_mut(&mut self, id: ElementId) -> Option<&mut Element> {
        let i = self.index.find(&self.elements, id)?;
        self.elements.get_mut(i)
    }

    /// Appends a new element on top of the paint order and returns its fresh id.
    pub fn add(&mut self, kind: ElementKind, bounds: Rect, text: impl Into<String>) -> ElementId {
        let id = self.next_id();
        self.elements.push(Element::new(id, kind, bounds, text));
        id
    }

    /// Lines that have `id` at either end.
    pub fn lines_of(&self, id: ElementId) -> impl Iterator<Item = &Element> {
        self.elements.iter().filter(move |e| {
            e.line()
                .is_some_and(|l| l.a.element == Some(id) || l.line_end.element == Some(id))
        })
    }

    /// Elements on the other end of every line attached to `id`, in list order. Dangling ends are skipped; duplicates are kept.
    pub fn neighbors(&self, id: ElementId) -> Vec<ElementId> {
        self.lines_of(id)
            .filter_map(|element| {
                let line = element.line()?;
                if line.a.element == Some(id) {
                    line.line_end.element
                } else {
                    line.a.element
                }
            })
            .collect()
    }

    /// The cardinality label element bound to `line`, if any.
    pub fn card_of_line(&self, line: ElementId) -> Option<&Element> {
        self.elements
            .iter()
            .find(|e| matches!(&e.kind, ElementKind::Cardinality(card_label) if card_label.line == Some(line)))
    }

    /// The lines joining relationship `rel` to entities, in list order. Lines to anything else and self-loops are
    /// left out.
    pub fn legs(&self, rel: ElementId) -> Vec<Leg> {
        self.lines_of(rel)
            .filter_map(|le| {
                let line = le.line()?;
                let other = if line.a.element == Some(rel) {
                    line.line_end.element?
                } else {
                    line.a.element?
                };
                if other == rel || !self.get(other)?.kind.is_entity() {
                    return None;
                }
                let card = match self.card_of_line(le.id).map(|c| &c.kind) {
                    Some(ElementKind::Cardinality(card_label)) => Some(card_label.card),
                    _ => None,
                };
                Some(Leg {
                    line: le.id,
                    entity: other,
                    card,
                })
            })
            .collect()
    }

    /// The element attribute `id` hangs from: its neighbor that is not an attribute, or the composite attribute
    /// above it. `None` when `id` is not an attribute or hangs from nothing.
    pub fn attribute_owner(&self, id: ElementId) -> Option<ElementId> {
        if !matches!(self.get(id)?.kind, ElementKind::Attribute(_)) {
            return None;
        }
        self.neighbors(id).into_iter().find(|n| {
            self.get(*n).is_some_and(|x| {
                !matches!(x.kind, ElementKind::Attribute(_)) || self.neighbors(*n).len() > 1
            })
        })
    }

    /// The first element that is not an attribute reachable from attribute `id` through other attributes: the
    /// entity or relationship at the top of a composite attribute. `None` for a detached attribute.
    pub fn attribute_root(&self, id: ElementId) -> Option<ElementId> {
        let mut seen = vec![id];
        let mut i = 0;
        while i < seen.len() {
            for neighbor in self.neighbors(seen[i]) {
                let Some(element) = self.get(neighbor) else {
                    continue;
                };
                if !matches!(element.kind, ElementKind::Attribute(_)) {
                    return Some(neighbor);
                }
                if !seen.contains(&neighbor) {
                    seen.push(neighbor);
                }
            }
            i += 1;
        }
        None
    }

    /// Removes `ids` and everything that depends on them.
    ///
    /// The set is closed transitively: lines attached to a removed element, cardinality
    /// labels of a removed line, children whose `parent` is removed and everything held by a removed group or container all go too.
    pub fn remove(&mut self, ids: &[ElementId]) {
        let mut doomed: std::collections::HashSet<ElementId> = ids.iter().copied().collect();
        loop {
            let before = doomed.len();
            for element in &self.elements {
                let held = element.owner.is_some_and(|o| doomed.contains(&o));
                let hit = held
                    || match &element.kind {
                        ElementKind::Line(line) => [line.a.element, line.line_end.element]
                            .iter()
                            .flatten()
                            .any(|x| doomed.contains(x)),
                        ElementKind::Cardinality(card_label) => {
                            card_label.line.is_some_and(|l| doomed.contains(&l))
                        }
                        _ => element.parent.is_some_and(|p| doomed.contains(&p)),
                    };
                if hit {
                    doomed.insert(element.id);
                }
            }
            if doomed.len() == before {
                break;
            }
        }
        self.elements.retain(|e| !doomed.contains(&e.id));
    }

    /// Apex of a specialization triangle drawn in `bounds`, using the direction codes of [`Specialization::direction`].
    pub fn triangle_apex(bounds: Rect, direction: u8) -> Point {
        match direction {
            1 => Point::new(bounds.right(), bounds.y + bounds.h / 2.0),
            2 => Point::new(bounds.x + bounds.w / 2.0, bounds.bottom()),
            3 => Point::new(bounds.x, bounds.y + bounds.h / 2.0),
            _ => Point::new(bounds.x + bounds.w / 2.0, bounds.y),
        }
    }

    /// The general entity of the specialization or union `id`.
    ///
    /// Uses [`Specialization::general`] when it names an existing element; otherwise the
    /// connected line whose end lies closest to the apex wins. `None` for other element
    /// kinds or when no line is attached.
    pub fn triangle_general(&self, id: ElementId) -> Option<ElementId> {
        let element = self.get(id)?;
        let (ElementKind::Specialization(specialization) | ElementKind::Union(specialization)) =
            &element.kind
        else {
            return None;
        };
        if let Some(element_id) = specialization.general.filter(|g| self.get(*g).is_some()) {
            return Some(element_id);
        }
        let apex = Self::triangle_apex(element.bounds, specialization.direction);
        self.lines_of(id)
            .filter_map(|le| {
                let line = le.line()?;
                let (near, other) = if line.a.element == Some(id) {
                    (line.points.first()?, line.line_end.element?)
                } else {
                    (line.points.last()?, line.a.element?)
                };
                Some((near.distance(apex), other))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, o)| o)
    }

    /// Union of the [`visual_bounds`](Self::visual_bounds) of all elements, or `None` when empty. Uses stored geometry, not routed lines; [`crate::layout::extent`] is the routed version.
    pub fn extent(&self) -> Option<Rect> {
        let mut it = self.elements.iter().map(|e| self.visual_bounds(e));
        let first = it.next()?;
        Some(it.fold(first, |a, b| a.union(&b)))
    }

    /// Bounding box of `element`: the stored polyline for lines with points, otherwise `bounds`.
    pub fn visual_bounds(&self, element: &Element) -> Rect {
        match &element.kind {
            ElementKind::Line(line) if !line.points.is_empty() => {
                let first = Rect::new(line.points[0].x, line.points[0].y, 0.0, 0.0);
                line.points
                    .iter()
                    .fold(first, |r, p| r.union(&Rect::new(p.x, p.y, 0.0, 0.0)))
            }
            _ => element.bounds,
        }
    }
}
