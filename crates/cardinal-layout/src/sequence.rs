//! Sequence diagrams: lifelines in an evenly spaced row and messages going down in the order they were drawn.

use std::collections::HashMap;

use cardinal_core::extra::mermaid::SECTIONS;
use cardinal_core::shapes::Glyph;
use cardinal_core::uml::{lifeline_head, set_message_height};
use cardinal_core::{Diagram, Element, ElementId, Rect};

use crate::{is_node, tidy, H_GAP};

/// Smallest distance between two messages, and between the first one and the lifeline heads.
const STEP: f32 = 40.0;
/// Height of the loop a message from a lifeline to itself draws below its own height.
const LOOP: f32 = 22.0;
/// Room left on each side of a message's label.
const LABEL_MARGIN: f32 = 12.0;

/// A message's old height and how far down it goes.
struct Shift {
    y: f32,
    by: f32,
}

/// Spaces the lifelines of `diagram` evenly from left to right, keeping their order, and pushes down the messages
/// that are too close to the one above. Activation bars, fragments and notes follow what they were drawn next to.
pub(crate) fn layout_sequence(diagram: &mut Diagram) {
    let mut lifelines: Vec<(ElementId, Rect)> = diagram
        .elements
        .iter()
        .filter(|e| is_node(e) && e.glyph() == Some(Glyph::Lifeline))
        .map(|e| (e.id, e.bounds))
        .collect();
    lifelines.sort_by(|a, b| {
        a.1.center()
            .x
            .total_cmp(&b.1.center().x)
            .then(a.0.cmp(&b.0))
    });
    let Some(corner) = lifelines.iter().map(|l| l.1).reduce(|a, b| a.union(&b)) else {
        tidy(diagram, &[]);
        return;
    };

    let step = spacing(diagram, &lifelines);
    let first = lifelines.first().map_or(0.0, |l| l.1.w / 2.0);
    let moves: Vec<(f32, f32)> = lifelines
        .iter()
        .enumerate()
        .map(|(i, (_, rect))| {
            let old = rect.center().x;
            (old, corner.x + first + i as f32 * step - old)
        })
        .collect();
    // How far the lifeline nearest to `x` moves sideways.
    let across = |x: f32| {
        moves
            .iter()
            .min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()))
            .map_or(0.0, |m| m.1)
    };

    let head = lifelines
        .iter()
        .map(|l| lifeline_head(l.1.h))
        .fold(0.0, f32::max);
    let shifts = message_shifts(diagram, corner.y + head + STEP);
    let down = |y: f32| {
        shifts
            .iter()
            .min_by(|a, b| (a.1.y - y).abs().total_cmp(&(b.1.y - y).abs()))
            .map_or(y, |s| y + s.1.by)
    };
    let last = shifts.iter().map(|s| down(s.1.y)).fold(corner.y, f32::max);

    for element in &mut diagram.elements {
        if let Some(shift) = shifts.get(&element.id) {
            set_message_height(element, shift.y + shift.by);
            continue;
        }
        if !is_node(element) {
            continue;
        }
        let old = element.bounds;
        match element.glyph() {
            Some(Glyph::Lifeline) => {
                element.bounds.x += across(old.center().x);
                element.bounds.y = corner.y;
                element.bounds.h = (down(old.bottom()).max(last + STEP)) - corner.y;
            }
            Some(Glyph::Fragment) => {
                let (left, right) = (old.x + across(old.x), old.right() + across(old.right()));
                let top = down(old.y);
                element.bounds = Rect::new(left, top, right - left, down(old.bottom()) - top);
                move_sections(element, |offset| down(old.y + offset) - top);
            }
            Some(Glyph::Rect) => {
                let top = down(old.y);
                element.bounds = Rect::new(
                    old.x + across(old.center().x),
                    top,
                    old.w,
                    down(old.bottom()) - top,
                );
            }
            _ => {
                element.bounds = old.translate(across(old.center().x), down(old.y) - old.y);
            }
        }
    }
}

/// The one distance between neighboring lifeline centers: enough for the widest head and the longest label.
fn spacing(diagram: &Diagram, lifelines: &[(ElementId, Rect)]) -> f32 {
    let widest = lifelines.iter().map(|l| l.1.w).fold(0.0, f32::max);
    let lane = |id: ElementId| {
        let x = diagram.get(id)?.bounds.center().x;
        lifelines
            .iter()
            .enumerate()
            .min_by(|a, b| {
                let (a, b) = (a.1 .1.center().x, b.1 .1.center().x);
                (a - x).abs().total_cmp(&(b - x).abs())
            })
            .map(|(i, _)| i)
    };
    diagram
        .elements
        .iter()
        .filter_map(|e| {
            let line = e.line()?;
            let span = lane(line.a.element?)?.abs_diff(lane(line.line_end.element?)?);
            // Characters are estimated at 0.6 of a 12 unit font, as in the layered layout.
            let label = e.text.chars().count() as f32 * 7.2 + 2.0 * LABEL_MARGIN;
            (span > 0).then_some(label / span as f32)
        })
        .fold(widest + H_GAP, f32::max)
        .ceil()
}

/// For each message, its height now and how far it moves so none sits closer than [`STEP`] to the one above or
/// above `top`. A message moved down takes everything below it along.
fn message_shifts(diagram: &Diagram, top: f32) -> HashMap<ElementId, Shift> {
    let mut messages: Vec<(f32, ElementId, bool)> = diagram
        .elements
        .iter()
        .filter_map(|e| {
            let line = e.line()?;
            let (from, to) = (line.a.element?, line.line_end.element?);
            let middle = || Some((diagram.get(from)?.bounds.center().y, from));
            let y = match line.points.first() {
                Some(point) => point.y,
                None => middle()?.0,
            };
            Some((y, e.id, from == to))
        })
        .collect();
    messages.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let (mut by, mut floor) = (0.0f32, top);
    messages
        .into_iter()
        .map(|(y, id, to_itself)| {
            by = by.max(floor - y);
            floor = y + by + STEP + if to_itself { LOOP } else { 0.0 };
            (id, Shift { y, by })
        })
        .collect()
}

/// Moves the dividers of a combined fragment, kept as offsets from its top.
fn move_sections(element: &mut Element, moved: impl Fn(f32) -> f32) {
    let Some(offsets) = element.extra.get(SECTIONS) else {
        return;
    };
    let offsets: Vec<String> = offsets
        .split(',')
        .filter_map(|offset| offset.trim().parse::<f32>().ok())
        .map(|offset| moved(offset).to_string())
        .collect();
    element.extra.insert(SECTIONS.into(), offsets.join(","));
}
