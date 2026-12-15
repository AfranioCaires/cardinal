use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use super::{Diagram, Element, ElementId, ElementKind};
use crate::geom::{Point, Rect};
use crate::layout::drawn_bounds;

/// Longest chain of owners followed, which also stops cycles in hand-edited files.
const MAX_DEPTH: usize = 64;

/// Identifier of a layer, unique within one [`Diagram`]. Serialized as a bare number.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct LayerId(pub u32);

/// A named sheet of a diagram whose elements are hidden or locked together. [`Diagram::layers`] lists them back to front.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub id: LayerId,
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// Free-form settings, such as the draw.io cell the layer was read from.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, String>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl Layer {
    pub fn new(id: LayerId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            hidden: false,
            locked: false,
            extra: BTreeMap::new(),
        }
    }
}

impl Diagram {
    /// Position of `element`'s layer in [`Diagram::layers`]. Elements without a layer, or on one that no longer exists, are on the first.
    pub fn layer_index(&self, element: &Element) -> usize {
        element
            .layer
            .and_then(|l| self.layers.iter().position(|x| x.id == l))
            .unwrap_or(0)
    }

    fn layer_of(&self, element: &Element) -> Option<&Layer> {
        self.layers.get(self.layer_index(element))
    }

    /// Whether `element` is drawn, which it is unless its layer is hidden or it sits in a folded mind map branch.
    pub fn shown(&self, element: &Element) -> bool {
        !self.layer_of(element).is_some_and(|l| l.hidden) && !crate::extra::folded(&element.extra)
    }

    /// Whether the canvas may pick `element`: drawn, not locked itself and not on a locked layer.
    pub fn pickable(&self, element: &Element) -> bool {
        !element.locked
            && !crate::extra::folded(&element.extra)
            && self
                .layer_of(element)
                .is_none_or(|l| !l.hidden && !l.locked)
    }

    /// Whether a marquee or Select All takes `element` on its own: [pickable](Self::pickable), and neither a
    /// cardinality label (it goes with its line) nor a group (its members are taken instead).
    pub fn selectable(&self, element: &Element) -> bool {
        !matches!(
            element.kind,
            ElementKind::Cardinality(_) | ElementKind::Group
        ) && self.pickable(element)
    }

    /// One above the highest layer id.
    pub fn next_layer_id(&self) -> LayerId {
        LayerId(self.layers.iter().map(|l| l.id.0).max().unwrap_or(0) + 1)
    }

    /// `id` followed by its owner, its owner's owner and so on.
    pub fn owner_path(&self, id: ElementId) -> Vec<ElementId> {
        let mut path = vec![id];
        let mut current = id;
        while path.len() < MAX_DEPTH {
            let Some(next) = self.get(current).and_then(|e| e.owner) else {
                break;
            };
            if path.contains(&next) {
                break;
            }
            path.push(next);
            current = next;
        }
        path
    }

    /// The elements below `ids` at any depth through [`Element::parent`] (labels, attributes and their parts), without
    /// `ids` themselves: what moves along when `ids` move.
    pub fn descendants(&self, ids: &[ElementId]) -> HashSet<ElementId> {
        let given: HashSet<ElementId> = ids.iter().copied().collect();
        let mut out: HashSet<ElementId> = HashSet::new();
        loop {
            let before = out.len();
            for element in &self.elements {
                let under = element
                    .parent
                    .is_some_and(|p| given.contains(&p) || out.contains(&p));
                if under && !given.contains(&element.id) {
                    out.insert(element.id);
                }
            }
            if out.len() == before {
                break;
            }
        }
        out
    }

    /// Everything that `ids` hold, directly or through nested groups and containers, without `ids` themselves.
    pub fn held_by(&self, ids: &[ElementId]) -> Vec<ElementId> {
        let given: HashSet<ElementId> = ids.iter().copied().collect();
        let mut set = given.clone();
        loop {
            let before = set.len();
            for element in &self.elements {
                if element.owner.is_some_and(|o| set.contains(&o)) {
                    set.insert(element.id);
                }
            }
            if set.len() == before {
                break;
            }
        }
        self.elements
            .iter()
            .filter(|e| set.contains(&e.id) && !given.contains(&e.id))
            .map(|e| e.id)
            .collect()
    }

    fn is_group(&self, id: ElementId) -> bool {
        self.get(id)
            .is_some_and(|e| matches!(e.kind, ElementKind::Group))
    }

    /// What a click on `id` selects: the outermost group around it, or `id` when no group holds it.
    ///
    /// When one of those groups is already in `current`, the click goes one level in: to the outermost group below it, or to `id` itself.
    pub fn pick_target(&self, id: ElementId, current: &[ElementId]) -> ElementId {
        let path = self.owner_path(id);
        let stop = path
            .iter()
            .skip(1)
            .position(|p| current.contains(p))
            .map_or(path.len(), |i| i + 1);
        path[..stop]
            .iter()
            .rev()
            .find(|p| self.is_group(**p))
            .copied()
            .unwrap_or(id)
    }

    /// Wraps `ids` in a new group and returns it. Elements held by another of `ids` stay with their holder.
    ///
    /// The group sits where the first member was in the paint order, on that member's layer, and inside the holder the members shared, if any.
    pub fn group(&mut self, ids: &[ElementId]) -> Option<ElementId> {
        let members: Vec<ElementId> = self
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id) && !e.owner.is_some_and(|o| ids.contains(&o)))
            .map(|e| e.id)
            .collect();
        let first = self.elements.iter().position(|e| members.contains(&e.id))?;
        let owners: HashSet<Option<ElementId>> = members
            .iter()
            .filter_map(|id| self.get(*id))
            .map(|e| e.owner)
            .collect();
        let shared = (owners.len() == 1)
            .then(|| owners.into_iter().next().flatten())
            .flatten();
        let id = self.next_id();
        let mut element = Element::new(id, ElementKind::Group, Rect::default(), "");
        element.owner = shared;
        element.layer = self.elements[first].layer;
        self.elements.insert(first, element);
        for element in self.elements.iter_mut().filter(|e| members.contains(&e.id)) {
            element.owner = Some(id);
        }
        self.refit_groups();
        Some(id)
    }

    /// Dissolves the groups among `ids`: their members move up to the group's own holder. Returns the freed members.
    pub fn ungroup(&mut self, ids: &[ElementId]) -> Vec<ElementId> {
        let groups: Vec<(ElementId, Option<ElementId>)> = self
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id) && matches!(e.kind, ElementKind::Group))
            .map(|e| (e.id, e.owner))
            .collect();
        let mut freed = Vec::new();
        for (element_id, up) in &groups {
            for element in self
                .elements
                .iter_mut()
                .filter(|e| e.owner == Some(*element_id))
            {
                element.owner = *up;
                freed.push(element.id);
            }
        }
        self.elements
            .retain(|e| !groups.iter().any(|(g, _)| *g == e.id));
        self.refit_groups();
        freed
    }

    /// Sets every group's bounds to the box around its members, innermost groups first, and drops groups left empty.
    pub fn refit_groups(&mut self) {
        let mut groups: Vec<(usize, ElementId)> = self
            .elements
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Group))
            .map(|e| (self.owner_path(e.id).len(), e.id))
            .collect();
        groups.sort_by_key(|g| std::cmp::Reverse(g.0));
        let mut empty = Vec::new();
        for (_, element_id) in groups {
            let around = self
                .elements
                .iter()
                .filter(|e| e.owner == Some(element_id) && !e.kind.is_line())
                .map(drawn_bounds)
                .reduce(|a, b| a.union(&b));
            match (around, self.get_mut(element_id)) {
                (Some(bounds), Some(group)) => group.bounds = bounds,
                _ => empty.push(element_id),
            }
        }
        self.elements.retain(|e| !empty.contains(&e.id));
    }

    /// The topmost shown container whose box holds `point`, ignoring the elements in `skip`.
    pub fn container_at(&self, point: Point, skip: &HashSet<ElementId>) -> Option<ElementId> {
        self.elements
            .iter()
            .rev()
            .find(|e| {
                e.container
                    && !skip.contains(&e.id)
                    && self.shown(e)
                    && drawn_bounds(e).contains(point)
            })
            .map(|e| e.id)
    }

    /// After `ids` moved, puts each of them in the container its center now lies in, or in none when it left its container.
    ///
    /// Only elements that are free or held by a container are considered: group members stay in their group, attached
    /// elements follow their `parent`, and an element whose holder moved along keeps it. An element that joins a
    /// container is moved above it in the paint order, with what it holds.
    pub fn adopt(&mut self, ids: &[ElementId]) {
        let mut skip: HashSet<ElementId> = ids.iter().copied().collect();
        skip.extend(self.held_by(ids));
        let movers: Vec<ElementId> = self
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id) && !e.kind.is_line() && e.parent.is_none())
            .filter(|e| {
                !e.owner
                    .is_some_and(|o| skip.contains(&o) || self.is_group(o))
            })
            .map(|e| e.id)
            .collect();
        for id in movers {
            let Some(mover) = self.get(id) else { continue };
            let target = self.container_at(drawn_bounds(mover).center(), &skip);
            if target == mover.owner {
                continue;
            }
            if let Some(element) = self.get_mut(id) {
                element.owner = target;
            }
            if let Some(element_id) = target {
                let mut lift = vec![id];
                lift.extend(self.held_by(&[id]));
                self.raise_above(&lift, element_id);
            }
        }
    }

    /// Moves `ids` right above `anchor` in the paint order when any of them is below it, keeping their own order.
    fn raise_above(&mut self, ids: &[ElementId], anchor: ElementId) {
        let pos = |d: &Diagram, id: ElementId| d.elements.iter().position(|e| e.id == id);
        let Some(at) = pos(self, anchor) else { return };
        if ids.iter().all(|id| pos(self, *id).is_none_or(|i| i > at)) {
            return;
        }
        let (moving, mut rest): (Vec<Element>, Vec<Element>) = std::mem::take(&mut self.elements)
            .into_iter()
            .partition(|e| ids.contains(&e.id));
        let at = rest
            .iter()
            .position(|e| e.id == anchor)
            .map_or(rest.len(), |i| i + 1);
        rest.splice(at..at, moving);
        self.elements = rest;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DiagramKind;

    fn sheet() -> (Diagram, ElementId, ElementId, ElementId) {
        let mut diagram = Diagram::new(DiagramKind::Free, "t");
        let first = diagram.add(ElementKind::Text, Rect::new(0.0, 0.0, 10.0, 10.0), "a");
        let second = diagram.add(ElementKind::Text, Rect::new(20.0, 0.0, 10.0, 10.0), "b");
        let third = diagram.add(ElementKind::Text, Rect::new(100.0, 0.0, 10.0, 10.0), "c");
        (diagram, first, second, third)
    }

    #[test]
    fn groups_fit_their_members_and_clicks_go_in_one_level_at_a_time() {
        let (mut diagram, first, second, third) = sheet();
        let inner = diagram.group(&[first, second]).unwrap();
        assert_eq!(
            diagram.get(inner).unwrap().bounds,
            Rect::new(0.0, 0.0, 30.0, 10.0)
        );
        let outer = diagram.group(&[inner, third]).unwrap();
        assert_eq!(diagram.pick_target(first, &[]), outer);
        assert_eq!(diagram.pick_target(first, &[outer]), inner);
        assert_eq!(diagram.pick_target(first, &[inner]), first);
        assert_eq!(diagram.pick_target(third, &[outer]), third);
        assert_eq!(diagram.held_by(&[outer]).len(), 4);
    }

    #[test]
    fn ungrouping_hands_members_to_the_outer_group_and_empty_groups_vanish() {
        let (mut diagram, first, second, third) = sheet();
        let inner = diagram.group(&[first, second]).unwrap();
        let outer = diagram.group(&[inner, third]).unwrap();
        diagram.ungroup(&[inner]);
        assert_eq!(diagram.get(first).unwrap().owner, Some(outer));
        diagram.remove(&[first, second, third]);
        diagram.refit_groups();
        assert!(diagram.get(outer).is_none());
    }

    #[test]
    fn dropping_into_a_container_adopts_and_raises_and_leaving_releases() {
        let (mut diagram, first, third, _) = sheet();
        let frame = diagram.add(
            ElementKind::Text,
            Rect::new(-10.0, -10.0, 60.0, 40.0),
            "frame",
        );
        diagram.get_mut(frame).unwrap().container = true;
        diagram.adopt(&[first, third]);
        assert_eq!(diagram.get(first).unwrap().owner, Some(frame));
        let order: Vec<ElementId> = diagram.elements.iter().map(|e| e.id).collect();
        assert!(order.iter().position(|x| *x == frame) < order.iter().position(|x| *x == first));
        diagram.get_mut(first).unwrap().bounds = Rect::new(500.0, 0.0, 10.0, 10.0);
        diagram.adopt(&[first]);
        assert_eq!(diagram.get(first).unwrap().owner, None);
        diagram.remove(&[frame]);
        assert!(diagram.get(third).is_none());
    }

    #[test]
    fn hidden_and_locked_layers_stop_picking() {
        let (mut diagram, element_id, _, _) = sheet();
        let mut top = Layer::new(LayerId(2), "top");
        top.locked = true;
        diagram.layers = vec![Layer::new(LayerId(1), "base"), top];
        diagram.get_mut(element_id).unwrap().layer = Some(LayerId(2));
        let element = diagram.get(element_id).unwrap();
        assert!(diagram.shown(element) && !diagram.pickable(element));
        assert_eq!(diagram.layer_index(element), 1);
    }
}
