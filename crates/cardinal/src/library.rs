use cardinal_core::{layout, Diagram, DiagramKind, Element, ElementId};
use serde::{Deserialize, Serialize};

/// Name of the library file inside the workspace folder, and the store key of the web build.
const KEY: &str = cardinal_core::space::LIBRARY_FILE;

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
    /// The elements `ids` of `diagram` and everything attached to or held by them, named `name`. `None` when nothing is picked.
    pub fn from_selection(diagram: &Diagram, ids: &[ElementId], name: String) -> Option<Item> {
        let picked = layout::closure(diagram, ids);
        let els: Vec<Element> = diagram
            .elements
            .iter()
            .filter(|e| picked.contains(&e.id))
            .cloned()
            .collect();
        Self::from_elements(name, diagram.kind, els)
    }

    /// An item holding `els`, normalized as [`Item::elements`] describes. `None` when `els` has no shape.
    pub fn from_elements(name: String, kind: DiagramKind, els: Vec<Element>) -> Option<Item> {
        if els.iter().all(|e| e.kind.is_line()) {
            return None;
        }
        let mut probe = Diagram::new(kind, "");
        probe.elements = els;
        let rect = layout::extent(&probe)?;
        let mut elements = layout::clone_remapped(&probe.elements, 1, -rect.x, -rect.y);
        for element in &mut elements {
            element.layer = None;
            element.locked = false;
        }
        Some(Item {
            name,
            kind,
            elements,
        })
    }

    /// The item as a diagram of its own, for previews and draw.io export.
    pub fn diagram(&self) -> Diagram {
        let mut diagram = Diagram::new(self.kind, self.name.clone());
        diagram.elements = self.elements.clone();
        diagram
    }
}

/// A name for a new item: the first line of the first picked shape that has text, shortened.
pub fn suggest_name(diagram: &Diagram, ids: &[ElementId]) -> Option<String> {
    ids.iter()
        .filter_map(|id| diagram.get(*id))
        .filter(|e| !e.kind.is_connector())
        .filter_map(|e| e.text.lines().map(str::trim).find(|l| !l.is_empty()))
        .map(|l| l.chars().take(NAME_CHARS).collect())
        .next()
}

/// The saved items, oldest first; empty when none were saved or the file cannot be read.
pub fn load(dir: Option<&std::path::Path>) -> Vec<Item> {
    crate::store::read_json(dir, KEY)
}

/// Replaces the saved items with `items`.
///
/// # Errors
///
/// Returns the serialization or file error, when the items cannot be written.
pub fn save(dir: Option<&std::path::Path>, items: &[Item]) -> anyhow::Result<()> {
    crate::store::write_in(dir, KEY, &serde_json::to_string(items)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{edit, shapes, Point};

    #[test]
    fn an_item_keeps_the_picked_shapes_and_their_line_at_the_origin() {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "");
        let def = shapes::def("flow_process").unwrap();
        let from = edit::create_shape(&mut diagram, def, Point::new(300.0, 200.0));
        let element_id = edit::create_shape(&mut diagram, def, Point::new(500.0, 200.0));
        let lone = edit::create_shape(&mut diagram, def, Point::new(900.0, 900.0));
        edit::connect_shapes(&mut diagram, from, element_id).unwrap();
        diagram.get_mut(from).unwrap().text = "  \nFirst step\nmore".into();
        let item = Item::from_selection(&diagram, &[from, element_id], "x".into()).unwrap();
        assert_eq!(
            item.elements.len(),
            3,
            "two shapes and the line between them"
        );
        let rect = layout::extent(&item.diagram()).unwrap();
        assert!(rect.x.abs() < 0.5 && rect.y.abs() < 0.5, "{rect:?}");
        assert!(item.elements.iter().all(|e| e.id.0 >= 1 && e.id.0 <= 3));
        assert_eq!(
            suggest_name(&diagram, &[from, element_id]).as_deref(),
            Some("First step")
        );
        let line_only: Vec<_> = diagram
            .elements
            .iter()
            .filter(|e| e.kind.is_line())
            .cloned()
            .collect();
        assert!(Item::from_elements("l".into(), diagram.kind, line_only).is_none());
        assert!(Item::from_selection(&diagram, &[lone], "y".into()).is_some());
    }
}
