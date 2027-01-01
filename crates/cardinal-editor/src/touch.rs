//! The rules of the phone's canvas that do not depend on a window: how far a finger reaches, what the row of actions
//! over the selection offers and where it goes, and which shapes can be written on.

use cardinal_core::layout::guides;
use cardinal_core::{Diagram, Element, ElementId, ElementKind, Rect};
use cardinal_i18n::tr;
use web_time::Duration;

/// How far from a shape, in screen pixels, a finger still picks it: a fingertip covers far more than a pointer.
pub const TOUCH_HIT_PX: f32 = 12.0;
/// The same for a line, which has no inside to land on.
pub const TOUCH_LINE_PX: f32 = 20.0;
/// Two taps closer in time and place than these are a double tap.
pub const DOUBLE_TAP: Duration = Duration::from_millis(350);
pub const DOUBLE_TAP_PX: f32 = 40.0;
/// How long a finger rests on a shape before its sheet of actions opens, and how far it may wander meanwhile.
pub const HOLD_DELAY: Duration = Duration::from_millis(500);
pub const HOLD_SLOP_PX: f32 = 8.0;
/// How far a press may wander and still be a tap. A stylus reports the wobble of its tip landing, a few pixels, which
/// a browser does not smooth out as it does for a finger.
pub const TAP_SLOP_PX: f32 = 6.0;
/// From the selection to the row of actions over it.
pub const ACTIONS_OUT: f32 = 40.0;
/// The widest the row of actions gets, and the widest over lines alone, which offer fewer actions.
pub const ACTIONS_MOST: f32 = 412.0;
pub const LINE_ACTIONS_MOST: f32 = 300.0;

/// Whether `element` is a line between two shapes, which has no place of its own.
pub fn attached(element: &Element) -> bool {
    element
        .line()
        .is_some_and(|line| line.a.element.is_some() && line.line_end.element.is_some())
}

/// What the row of actions and the sheets keep clear of: the selection, and for lines alone the shapes they join
/// too, so neither covers the shape a selected line starts or ends at.
pub fn actions_clear_of(diagram: &Diagram, selection: &[ElementId]) -> Option<Rect> {
    let rect = guides::drawn_extent(diagram, selection)?;
    let lines: Vec<&Element> = selection.iter().filter_map(|id| diagram.get(*id)).collect();
    if !lines.iter().all(|element| element.kind.is_line()) {
        return Some(rect);
    }
    let ends = lines
        .iter()
        .filter_map(|element| element.line())
        .flat_map(|line| [line.a.element, line.line_end.element])
        .flatten()
        .filter_map(|id| diagram.get(id))
        .map(|element| element.bounds);
    Some(ends.fold(rect, |all, bounds| all.union(&bounds)))
}

/// Whether `element`'s text is written on the canvas from the phone.
pub fn writable(element: &Element) -> bool {
    crate::text_style::editable_in_place(element) || cardinal_core::uml::is_class_box(element)
}

/// The actions the row over the selection offers besides Properties and Delete, which it always does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actions {
    pub edit_text: bool,
    pub link: bool,
    pub duplicate: bool,
    /// Every selected element is a line between two shapes, so the row is narrower.
    pub only_attached: bool,
}

/// What the row over `selection` offers; `gathering` is on while taps add to the selection.
pub fn actions(diagram: &Diagram, selection: &[ElementId], gathering: bool) -> Actions {
    let one = selection.len() == 1 && !gathering;
    let elements: Vec<&Element> = selection.iter().filter_map(|id| diagram.get(*id)).collect();
    let only_attached = selection
        .iter()
        .all(|id| diagram.get(*id).is_some_and(attached));
    Actions {
        edit_text: one && elements.first().is_some_and(|element| writable(element)),
        link: one && elements.iter().any(|element| !element.kind.is_line()),
        duplicate: !only_attached,
        only_attached,
    }
}

/// Where the row of actions goes: its top and its width, in pixels from the canvas's corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowPlace {
    pub y: f32,
    pub w: f32,
}

/// Places the row of actions over the selection drawn at `clear` (pixels from the canvas's corner) on a canvas of
/// `size`, whose top and bottom are `covered` by bars: above the selection when it has room, under it otherwise.
/// `tap` is the row's height and `gap` what it keeps from the bars and the sides. `None` when the selection is off the
/// canvas.
pub fn row_place(
    clear: Rect,
    size: (f32, f32),
    covered: (f32, f32),
    only_attached: bool,
    (tap, gap): (f32, f32),
) -> Option<RowPlace> {
    let (w, h) = size;
    if clear.right() < 0.0 || clear.bottom() < 0.0 || clear.x > w || clear.y > h {
        return None;
    }
    let most = if only_attached {
        LINE_ACTIONS_MOST
    } else {
        ACTIONS_MOST
    };
    let first = covered.0 + gap;
    let last = (h - covered.1 - gap - tap).max(first);
    let above = clear.y - ACTIONS_OUT - tap;
    let y = if above >= first {
        above
    } else {
        clear.bottom() + ACTIONS_OUT
    }
    .clamp(first, last);
    Some(RowPlace {
        y,
        w: (w - 2.0 * gap).min(most),
    })
}

/// How far to move a span from `start` to `end` so it lies between `least` and `most`: the least that brings it in,
/// or nothing when it is longer than the room.
pub fn nudge((start, end): (f32, f32), (least, most): (f32, f32)) -> f32 {
    if end - start > most - least {
        return 0.0;
    }
    (least - start).max(0.0) + (most - end).min(0.0)
}

/// What the shape `element` is called, such as "Process".
pub fn kind_name(element: &Element) -> Option<&'static str> {
    match &element.kind {
        ElementKind::Text => Some(tr!("tools.label.text")),
        ElementKind::Entity => Some(tr!("tools.label.entity")),
        ElementKind::AssociativeEntity => Some(tr!("tools.label.associative")),
        ElementKind::Relationship => Some(tr!("tools.label.relationship")),
        ElementKind::Attribute(attribute) if attribute.identifier => {
            Some(tr!("tools.label.identifier"))
        }
        ElementKind::Attribute(_) => Some(tr!("tools.label.attribute")),
        ElementKind::Specialization(_) => Some(tr!("tools.label.specialization")),
        ElementKind::Union(_) => Some(tr!("tools.label.union")),
        ElementKind::Table(_) => Some(tr!("tools.label.table")),
        ElementKind::Line(_) => Some(tr!("phone.line")),
        _ => element
            .shape_def()
            .map(|def| cardinal_i18n::get(def.label_key)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_goes_above_the_selection_with_room_and_under_it_without() {
        let place = |top| {
            row_place(
                Rect::new(100.0, top, 80.0, 40.0),
                (390.0, 800.0),
                (52.0, 90.0),
                false,
                (44.0, 8.0),
            )
        };
        assert_eq!(
            place(300.0).map(|row| row.y),
            Some(300.0 - ACTIONS_OUT - 44.0)
        );
        assert_eq!(
            place(80.0).map(|row| row.y),
            Some(80.0 + 40.0 + ACTIONS_OUT)
        );
        assert_eq!(place(900.0), None);
        assert_eq!(place(300.0).map(|row| row.w), Some(374.0));
    }

    #[test]
    fn a_nudge_is_the_least_that_brings_a_span_in() {
        assert_eq!(nudge((-10.0, 50.0), (20.0, 300.0)), 30.0);
        assert_eq!(nudge((280.0, 340.0), (20.0, 300.0)), -40.0);
        assert_eq!(nudge((30.0, 90.0), (20.0, 300.0)), 0.0);
        assert_eq!(nudge((-10.0, 500.0), (20.0, 300.0)), 0.0);
    }
}
