use cardinal_core::{layout, Diagram, DiagramKind, Element, ElementId, ElementKind};
use serde::{Deserialize, Serialize};

/// Store key of the library, shared by every window and document.
const KEY: &str = "library.json";

/// Longest name taken from a shape's text.
const NAME_CHARS: usize = 40;

/// A piece of diagram saved for reuse in any document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    /// The kind of diagram it was saved from, so its shapes draw the same way in previews and exports.
    pub kind: DiagramKind,
    /// The elements with ids from 1, moved so their drawn extent starts at the origin and taken off any layer.
    pub elements: Vec<Element>,
}

impl Item {
    /// The elements `ids` of `d` and everything attached to or held by them, named `name`. `None` when nothing is picked.
    pub fn from_selection(d: &Diagram, ids: &[ElementId], name: String) -> Option<Item> {
        let picked = layout::closure(d, ids);
        let els: Vec<Element> = d
            .elements
            .iter()
            .filter(|e| picked.contains(&e.id))
            .cloned()
            .collect();
        Self::from_elements(name, d.kind, els)
    }

    /// An item holding `els`, normalized as [`Item::elements`] describes. `None` when `els` has no shape.
    pub fn from_elements(name: String, kind: DiagramKind, els: Vec<Element>) -> Option<Item> {
        if els.iter().all(|e| e.kind.is_line()) {
            return None;
        }
        let mut probe = Diagram::new(kind, "");
        probe.elements = els;
        let r = layout::extent(&probe)?;
        let mut elements = layout::clone_remapped(&probe.elements, 1, -r.x, -r.y);
        for e in &mut elements {
            e.layer = None;
            e.locked = false;
        }
        Some(Item {
            name,
            kind,
            elements,
        })
    }

    /// The item as a diagram of its own, for previews and draw.io export.
    pub fn diagram(&self) -> Diagram {
        let mut d = Diagram::new(self.kind, self.name.clone());
        d.elements = self.elements.clone();
        d
    }
}

/// A name for a new item: the first line of the first picked shape that has text, shortened.
pub fn suggest_name(d: &Diagram, ids: &[ElementId]) -> Option<String> {
    ids.iter()
        .filter_map(|id| d.get(*id))
        .filter(|e| !matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_)))
        .filter_map(|e| e.text.lines().map(str::trim).find(|l| !l.is_empty()))
        .map(|l| l.chars().take(NAME_CHARS).collect())
        .next()
}

/// The saved items, oldest first; empty when none were saved or the file cannot be read.
pub fn load() -> Vec<Item> {
    crate::store::read(KEY)
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Replaces the saved items with `items`.
pub fn save(items: &[Item]) {
    if let Ok(text) = serde_json::to_string(items) {
        crate::store::write(KEY, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{edit, shapes, Point};

    #[test]
    fn an_item_keeps_the_picked_shapes_and_their_line_at_the_origin() {
        let mut d = Diagram::new(DiagramKind::Flowchart, "");
        let def = shapes::def("flow_process").unwrap();
        let a = edit::create_shape(&mut d, def, Point::new(300.0, 200.0));
        let b = edit::create_shape(&mut d, def, Point::new(500.0, 200.0));
        let lone = edit::create_shape(&mut d, def, Point::new(900.0, 900.0));
        edit::connect_shapes(&mut d, a, b).unwrap();
        d.get_mut(a).unwrap().text = "  \nFirst step\nmore".into();
        let item = Item::from_selection(&d, &[a, b], "x".into()).unwrap();
        assert_eq!(
            item.elements.len(),
            3,
            "two shapes and the line between them"
        );
        let r = layout::extent(&item.diagram()).unwrap();
        assert!(r.x.abs() < 0.5 && r.y.abs() < 0.5, "{r:?}");
        assert!(item.elements.iter().all(|e| e.id.0 >= 1 && e.id.0 <= 3));
        assert_eq!(suggest_name(&d, &[a, b]).as_deref(), Some("First step"));
        let line_only: Vec<_> = d
            .elements
            .iter()
            .filter(|e| e.kind.is_line())
            .cloned()
            .collect();
        assert!(Item::from_elements("l".into(), d.kind, line_only).is_none());
        assert!(Item::from_selection(&d, &[lone], "y".into()).is_some());
    }
}
