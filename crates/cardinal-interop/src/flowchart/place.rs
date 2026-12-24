use cardinal_core::extra::FlowDirection;
use cardinal_core::{Diagram, Point};

pub(crate) use cardinal_layout::layered::{place as arrange, straighten};

/// Gap between the existing drawing and the block of new elements.
const GAP: f32 = 80.0;

/// The direction a Mermaid direction word names: `TB` (or `TD`), `BT`, `LR` or `RL`.
pub(crate) fn mermaid_direction(word: &str) -> Option<FlowDirection> {
    match word.trim() {
        "TB" | "TD" => Some(FlowDirection::Down),
        "BT" => Some(FlowDirection::Up),
        "LR" => Some(FlowDirection::Right),
        "RL" => Some(FlowDirection::Left),
        _ => None,
    }
}

/// Top-left corner for the new elements: below everything already in `diagram`.
pub(crate) fn origin(diagram: &Diagram) -> Point {
    diagram.extent().map_or(Point::new(40.0, 40.0), |r| {
        Point::new(r.x, r.bottom() + GAP)
    })
}
