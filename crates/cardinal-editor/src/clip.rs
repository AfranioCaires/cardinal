//! The selection as other tools paste it: draw.io and Excalidraw.

use cardinal_core::{layout, Diagram, ElementId};
use cardinal_scene::services::{cards_as_text, drawio_ready};

/// The part of `diagram` that `ids` and what travels with them make up, or all of it when `ids` is empty.
fn part(mut diagram: Diagram, ids: &[ElementId]) -> Diagram {
    let keep = layout::closure(&diagram, ids);
    if !keep.is_empty() {
        diagram.elements.retain(|e| keep.contains(&e.id));
    }
    diagram
}

/// Excalidraw clipboard JSON of the selection, which Excalidraw pastes as editable shapes, and how many elements it
/// holds.
pub fn excalidraw(diagram: &Diagram, ids: &[ElementId]) -> (String, usize) {
    let part = part(cards_as_text(diagram), ids);
    let scene = cardinal_excalidraw::write(&part).replacen(
        "\"type\": \"excalidraw\"",
        "\"type\": \"excalidraw/clipboard\"",
        1,
    );
    (scene, part.elements.len())
}

/// A draw.io model of the selection, which draw.io pastes as editable shapes, and how many elements it holds.
pub fn drawio(diagram: &Diagram, ids: &[ElementId]) -> (String, usize) {
    let part = part(diagram.clone(), ids);
    let count = part.elements.len();
    let part = drawio_ready(&part);
    (
        cardinal_drawio::write(&[(part.name.as_str(), &part)]),
        count,
    )
}
