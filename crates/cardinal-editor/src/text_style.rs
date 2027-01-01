//! Changes to the whole text of an element, made the same way from the desktop's format bar and the phone's sheet.

use cardinal_core::{edit, Diagram, Element, ElementId, ElementKind, Font, Rect};

use cardinal_scene::glyphs;
use cardinal_scene::scene::{label_is_bold, wrap, CHAR_EM};

/// What the drawing keeps free beside a label, both sides together, and above and below it.
const LABEL_BESIDE: f32 = 8.0;
const LABEL_AROUND: f32 = 12.0;
/// The height of a line of text over its size, the most any shape draws it with.
const LINE: f32 = 16.0 / 12.0;
/// The estimated width of a character of a name in bold, in ems.
const NAME_EM: f32 = 0.55;
/// The widest a shape grows for one long word.
const WIDEST_WORD: f32 = 400.0;

/// The share of a diamond's height its text may take, the step it grows by, and the widest it grows.
const DIAMOND_TEXT: f32 = 0.3;
const DIAMOND_STEP: f32 = 1.12;
const WIDEST_DIAMOND: f32 = 480.0;

/// Font sizes the size buttons step through, within what the canvas draws.
const SIZES: [f32; 14] = [
    8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 36.0, 40.0,
];

/// Whether the label of `element` is written straight on the canvas by a double click: text, ER shapes, table names,
/// free shapes and the label in the middle of a line. Pictures, UML class boxes and the parts drawn from data (lines, labels, groups) are edited elsewhere.
pub fn editable_in_place(element: &Element) -> bool {
    let kind = matches!(
        element.kind,
        ElementKind::Text
            | ElementKind::Entity
            | ElementKind::AssociativeEntity
            | ElementKind::Relationship
            | ElementKind::Attribute(_)
            | ElementKind::Table(_)
            | ElementKind::Shape { .. }
            | ElementKind::Line(_)
    );
    kind && element.picture.is_none() && !cardinal_core::uml::is_class_box(element)
}

/// Whether the alignment buttons apply to `element`: free shapes and text boxes.
pub fn alignable(element: &Element) -> bool {
    matches!(element.kind, ElementKind::Text | ElementKind::Shape { .. })
}

/// The size of the text of `element`, in diagram units.
pub fn font_size(element: &Element) -> f32 {
    element.style.font.as_ref().map_or(12.0, |f| f.size)
}

/// Makes the text of `element` one size step bigger, or smaller unless `up`; at either end it stays.
pub fn step_font_size(element: &mut Element, up: bool) {
    let now = font_size(element);
    let next = if up {
        SIZES.iter().copied().find(|s| *s > now + 0.1)
    } else {
        SIZES.iter().rev().copied().find(|s| *s < now - 0.1)
    };
    let Some(size) = next else { return };
    let bold = label_is_bold(element);
    element
        .style
        .font
        .get_or_insert_with(|| Font {
            family: Font::default().family,
            size,
            bold,
            italic: false,
        })
        .size = size;
}

/// Whether the text of an element of `kind` is a name, drawn on one line.
pub fn named(kind: &ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::Entity
            | ElementKind::AssociativeEntity
            | ElementKind::Relationship
            | ElementKind::Attribute(_)
            | ElementKind::Table(_)
    )
}

/// Gives element `id` the text `text`, and the room to show it whole when it had too little.
pub fn rewrite(diagram: &mut Diagram, id: ElementId, text: String) {
    let name = diagram.get(id).is_some_and(|e| named(&e.kind));
    let text = if name {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        text
    };
    match diagram.get(id).map(|e| &e.kind) {
        Some(ElementKind::Relationship) => edit::rename_relationship(diagram, id, text),
        Some(_) => {
            if let Some(element) = diagram.get_mut(id) {
                element.set_text(text);
            }
        }
        None => return,
    }
    make_room(diagram, id);
}

/// Grows element `id` until its text fits in it. Nothing shrinks but bare text and class boxes, which are exactly as
/// big as their text.
pub fn make_room(diagram: &mut Diagram, id: ElementId) {
    let bare = diagram.get(id).is_some_and(|e| edit::bare_text(diagram, e));
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    if element.picture.is_some() {
        return;
    }
    let size = font_size(element);
    let bounds = element.bounds;
    match &element.kind {
        ElementKind::Text if cardinal_core::extra::is_code(&element.extra) => {}
        ElementKind::Text if bare => {
            let (w, h) = edit::text_size(&element.text, size);
            element.bounds = Rect::new(bounds.x, bounds.y, w, h);
        }
        ElementKind::Text => {
            if element.style.wrap.is_none() {
                element.style.wrap = Some(true);
            }
            grow(element, size, |bounds| {
                Some(Rect::new(
                    bounds.x + 4.0,
                    bounds.y,
                    bounds.w - LABEL_BESIDE,
                    bounds.h,
                ))
            });
        }
        ElementKind::Attribute(attribute) => {
            let w = edit::attribute_width(&element.text);
            let circle_right = attribute.direction != 0;
            if circle_right {
                element.bounds.x = bounds.right() - w;
            }
            element.bounds.w = w;
        }
        ElementKind::Entity | ElementKind::AssociativeEntity => {
            let w = element.text.chars().count() as f32 * size * NAME_EM + LABEL_BESIDE * 2.0;
            let more = ((w - bounds.w) / 2.0).ceil().max(0.0);
            element.bounds.x -= more;
            element.bounds.w += 2.0 * more;
            spread_attributes(diagram, id, more);
        }
        ElementKind::Shape { .. } if cardinal_core::uml::is_class_box(element) => {
            cardinal_core::uml::fit_class_box(element)
        }
        ElementKind::Shape { .. } => match element.glyph() {
            Some(cardinal_core::shapes::Glyph::Diamond) => grow_diamond(element, size),
            Some(glyph) => grow(element, size, |bounds| glyphs::label_rect(glyph, bounds)),
            None => {}
        },
        _ => {}
    }
}

/// Moves the attributes of element `owner` `by` farther out, each to its own side, as `owner` grew by that to both.
fn spread_attributes(diagram: &mut Diagram, owner: ElementId, by: f32) {
    let Some(center) = diagram.get(owner).map(|e| e.bounds.center()) else {
        return;
    };
    for id in diagram.neighbors(owner) {
        let attribute = diagram
            .get(id)
            .filter(|e| matches!(e.kind, ElementKind::Attribute(_)));
        let Some(side) = attribute.map(|e| e.bounds.center().x - center.x) else {
            continue;
        };
        let away = if side < 0.0 { -by } else { by };
        cardinal_core::layout::move_elements(diagram, &[id], away, 0.0);
    }
}

/// Grows a diamond to the right and down, keeping its proportions, until its wrapped text sits inside the slanted
/// sides. One line sits in the middle, where the diamond is widest; more are wrapped to 0.7 of the width, so their
/// block clears the sides while it is at most 0.3 of the height.
fn grow_diamond(element: &mut Element, size: f32) {
    if element.style.wrap == Some(false) {
        return;
    }
    for _ in 0..16 {
        let Some(area) = glyphs::label_rect(cardinal_core::shapes::Glyph::Diamond, element.bounds)
        else {
            return;
        };
        let lines = wrap(&element.text, area.w - LABEL_BESIDE, size).len() as f32;
        if lines < 2.0
            || lines * size * LINE <= DIAMOND_TEXT * element.bounds.h
            || element.bounds.w >= WIDEST_DIAMOND
        {
            return;
        }
        element.bounds.w = (element.bounds.w * DIAMOND_STEP)
            .min(WIDEST_DIAMOND)
            .round();
        element.bounds.h = (element.bounds.h * DIAMOND_STEP).round();
    }
}

/// Grows `element` downward, and sideways for a long word, until its text at `size` fits the area `label` gives it
/// for its bounds. An area outside the shape, or one that does not grow with it, is left alone.
fn grow(element: &mut Element, size: f32, label: impl Fn(Rect) -> Option<Rect>) {
    let start = element.bounds;
    let Some(area) = label(start).filter(|area| {
        area.y >= start.y - 1.0 && area.bottom() <= start.bottom() + 1.0 && area.w <= start.w
    }) else {
        return;
    };
    let word = element
        .text
        .split_whitespace()
        .map(|word| word.chars().count())
        .max()
        .unwrap_or(0) as f32;
    let wanted = (word * size * CHAR_EM + 1.0).min(WIDEST_WORD);
    if wanted > area.w && element.style.wrap != Some(false) {
        element.bounds.w = (start.w * wanted / area.w.max(1.0)).min(WIDEST_WORD.max(start.w));
        element.bounds.w = element.bounds.w.round();
    }
    // Each round adds what is missing; an area that is a share of the shape needs a few of them.
    for _ in 0..12 {
        let Some(area) = label(element.bounds) else {
            break;
        };
        let lines = match element.style.wrap {
            Some(false) => element.text.lines().count(),
            _ => wrap(&element.text, area.w - LABEL_BESIDE, size).len(),
        };
        let missing = lines as f32 * size * LINE + LABEL_AROUND - area.h;
        if lines < 2 || missing <= 0.5 {
            return;
        }
        element.bounds.h = (element.bounds.h + missing).round();
        let grew = label(element.bounds).is_some_and(|now| now.h > area.h);
        if !grew {
            break;
        }
    }
    element.bounds.h = start.h;
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{DiagramKind, Point};

    const LONG: &str =
        "Check the stock and set the units aside for the customer before the end of the day";

    fn shape(id: &str) -> (Diagram, ElementId) {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
        let def = cardinal_core::shapes::def(id).unwrap();
        let id = edit::create_shape(&mut diagram, def, Point::new(0.0, 0.0));
        (diagram, id)
    }

    #[test]
    fn a_shape_grows_down_until_its_text_fits_and_a_short_text_leaves_it_alone() {
        for name in [
            "flow_process",
            "flow_decision",
            "flow_terminator",
            "flow_connector",
        ] {
            let (mut diagram, id) = shape(name);
            let before = diagram.get(id).unwrap().bounds;
            rewrite(&mut diagram, id, "Go".into());
            assert_eq!(diagram.get(id).unwrap().bounds, before, "{name}");
            rewrite(&mut diagram, id, LONG.into());
            let element = diagram.get(id).unwrap();
            let area = glyphs::label_rect(element.glyph().unwrap(), element.bounds).unwrap();
            let lines = wrap(LONG, area.w - LABEL_BESIDE, 12.0).len() as f32;
            assert!(lines * 15.0 <= area.h, "{name}: {lines} lines in {area:?}");
            assert_eq!((element.bounds.x, element.bounds.y), (before.x, before.y));
        }
    }

    #[test]
    fn a_note_wraps_and_grows_and_shows_every_line() {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
        let id = edit::create(&mut diagram, ElementKind::Text, Point::new(0.0, 0.0));
        rewrite(&mut diagram, id, format!("{LONG}\n\nlast"));
        let paint = cardinal_scene::scene::Paint::plain(cardinal_scene::Palette::light());
        let drawn: Vec<String> = cardinal_scene::scene::build(&diagram, &paint)
            .into_iter()
            .filter_map(|prim| match prim {
                cardinal_scene::scene::Prim::Text(text) => Some(text.text),
                _ => None,
            })
            .collect();
        assert!(drawn.len() > 3);
        assert_eq!(drawn.last().map(String::as_str), Some("last"));
    }

    #[test]
    fn an_entity_with_a_longer_name_grows_to_both_sides_and_keeps_its_attributes_beside_it() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
        let entity = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
        let attributes: Vec<ElementId> = ["code", "name"]
            .into_iter()
            .filter_map(|name| {
                edit::add_attribute(&mut diagram, entity, name)
                    .first()
                    .copied()
            })
            .collect();
        rewrite(
            &mut diagram,
            entity,
            "Wholesale customer with a contract".into(),
        );
        let bounds = diagram.get(entity).unwrap().bounds;
        assert!(bounds.w > 180.0 && bounds.center().x.abs() < 1.0);
        for id in attributes {
            assert!(!diagram.get(id).unwrap().bounds.intersects(&bounds));
        }
    }

    #[test]
    fn a_diamond_grows_both_ways_until_its_text_clears_the_slanted_sides() {
        let (mut diagram, id) = shape("flow_decision");
        let before = diagram.get(id).unwrap().bounds;
        rewrite(
            &mut diagram,
            id,
            "Cliente tem o cadastro completo e em dia?".into(),
        );
        let bounds = diagram.get(id).unwrap().bounds;
        assert!(bounds.w > before.w && bounds.h > before.h);
        let area = glyphs::label_rect(cardinal_core::shapes::Glyph::Diamond, bounds).unwrap();
        let lines = wrap(
            "Cliente tem o cadastro completo e em dia?",
            area.w - LABEL_BESIDE,
            12.0,
        )
        .len();
        assert!(lines as f32 * 12.0 * LINE <= DIAMOND_TEXT * bounds.h);
        assert_eq!((bounds.x, bounds.y), (before.x, before.y));
    }

    #[test]
    fn a_word_longer_than_its_shape_widens_it() {
        let (mut diagram, id) = shape("flow_process");
        rewrite(&mut diagram, id, "Internationalizationally-checked".into());
        assert!(diagram.get(id).unwrap().bounds.w > 200.0);
    }
}
