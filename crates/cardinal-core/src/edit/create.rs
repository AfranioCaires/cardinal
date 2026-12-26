//! Creating single elements, lines and cardinality labels.

use super::*;
use crate::geom::{Point, Rect};
use crate::kinds::NewLine;
use crate::layout;
use crate::model::*;
use cardinal_i18n::tr;

fn unique_name(diagram: &Diagram, base: &str, same: impl Fn(&ElementKind) -> bool) -> String {
    let taken: Vec<&str> = diagram
        .elements
        .iter()
        .filter(|e| same(&e.kind))
        .map(|e| e.text.as_str())
        .collect();
    crate::codec::unique_name(base, "", |c| taken.contains(&c))
}

/// Adds an element of `kind` centered on `at`, with a localized default name.
///
/// Entities, relationships, associative entities and tables get a unique name
/// (`Entity`, `Entity2`, ...) among their own kind. Attribute and relationship widths
/// are fitted to the name, and an associative entity also receives a default
/// [`extra::RELATIONSHIP`](crate::extra::RELATIONSHIP).
pub fn create(diagram: &mut Diagram, kind: ElementKind, at: Point) -> ElementId {
    let (w, h) = default_size(&kind);
    let base = match &kind {
        ElementKind::Entity => tr!("core.new_name.entity"),
        ElementKind::AssociativeEntity => tr!("core.new_name.associative"),
        ElementKind::Relationship => tr!("core.new_name.relationship"),
        ElementKind::Attribute(_) => tr!("core.new_name.attribute"),
        ElementKind::Table(_) if diagram.kind == DiagramKind::Document => {
            tr!("core.new_name.collection")
        }
        ElementKind::Table(_) => tr!("core.new_name.table"),
        ElementKind::Text => tr!("core.new_name.text"),
        _ => "",
    };
    let collection = diagram.kind == DiagramKind::Document && matches!(kind, ElementKind::Table(_));
    let disc = std::mem::discriminant(&kind);
    let name = if base.is_empty() || matches!(kind, ElementKind::Attribute(_) | ElementKind::Text) {
        base.to_string()
    } else {
        unique_name(diagram, base, |k| std::mem::discriminant(k) == disc)
    };
    let w = match kind {
        ElementKind::Attribute(_) => attribute_width(&name),
        ElementKind::Relationship => diamond_width(&name, w),
        _ => w,
    };
    let is_assoc = matches!(kind, ElementKind::AssociativeEntity);
    let id = diagram.add(
        kind,
        Rect::new((at.x - w / 2.0).round(), (at.y - h / 2.0).round(), w, h),
        name,
    );
    dress(diagram, id);
    if collection {
        add_field(diagram, id, true, false);
    }
    if is_assoc {
        if let Some(element) = diagram.get_mut(id) {
            element.extra.insert(
                crate::extra::RELATIONSHIP.into(),
                tr!("core.new_name.associative_relation").into(),
            );
        }
    }
    id
}

/// Adds a plain line from `source` to `target` without arrowheads, starting between their anchors. No check is made that the ends exist or may be connected; see [`connect_conceptual`].
pub fn add_line(
    diagram: &mut Diagram,
    source: ElementId,
    target: ElementId,
    smart: bool,
) -> ElementId {
    let pa = diagram.get(source).map(layout::anchor).unwrap_or_default();
    let pb = diagram.get(target).map(layout::anchor).unwrap_or_default();
    diagram.add(
        ElementKind::Line(Line {
            a: LineEnd {
                element: Some(source),
                arrow: false,
                ..Default::default()
            },
            line_end: LineEnd {
                element: Some(target),
                arrow: false,
                ..Default::default()
            },
            points: vec![pa, pb],
            smart,
            ..Line::default()
        }),
        Rect::default(),
        "",
    )
}

/// Adds a catalogue shape centered on `at`, using its default size and text.
pub fn create_shape(diagram: &mut Diagram, def: &crate::shapes::ShapeDef, at: Point) -> ElementId {
    let def = crate::dfd::in_notation(diagram, def);
    let text = def.text();
    let (w, h) = match def.glyph {
        crate::shapes::Glyph::Class => {
            let (fw, fh) = crate::uml::class_size(text);
            (fw.max(def.size.0), fh)
        }
        _ => def.size,
    };
    let id = diagram.add(
        ElementKind::Shape {
            shape: def.id.to_string(),
        },
        Rect::new((at.x - w / 2.0).round(), (at.y - h / 2.0).round(), w, h),
        text,
    );
    dress(diagram, id);
    crate::dfd::number_new(diagram, id);
    id
}

/// Adds an image shape showing `pic`, `size` big and centered on `at`, and returns its id.
pub fn create_picture(
    diagram: &mut Diagram,
    pic: crate::Picture,
    at: Point,
    size: (f32, f32),
) -> ElementId {
    let (w, h) = size;
    let id = diagram.add(
        ElementKind::Shape {
            shape: crate::shapes::IMAGE.to_string(),
        },
        Rect::new((at.x - w / 2.0).round(), (at.y - h / 2.0).round(), w, h),
        "",
    );
    if let Some(element) = diagram.get_mut(id) {
        element.picture = Some(pic);
    }
    id
}

/// The size an image `px` pixels big takes in a diagram: its own size, shrunk to fit `max` units on its longer
/// side and grown to at least 16 on its shorter one, keeping its proportions.
pub fn picture_size(px: (f32, f32), max: f32) -> (f32, f32) {
    let (w, h) = (px.0.max(1.0), px.1.max(1.0));
    let k = (max / w.max(h)).min(1.0).max(16.0 / w.min(h));
    ((w * k).round(), (h * k).round())
}

/// Gives the new element `id` the look its diagram starts elements with. On an Excalidraw board those are
/// Excalidraw's own defaults: a see-through fill, 20 unit [`Font::HAND_FAMILY`] text, round rectangle corners and
/// arrows with an open head.
fn dress(diagram: &mut Diagram, id: ElementId) {
    if !diagram.kind.spec().whiteboard {
        return;
    }
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    element.style.font = Some(Font {
        family: Font::HAND_FAMILY.into(),
        size: 20.0,
        bold: false,
        italic: false,
    });
    if let ElementKind::Shape { shape } = &element.kind {
        if shape == "sketch_rectangle" {
            crate::extra::set_rounded(&mut element.extra, true);
        }
        element.style.fill = Some(crate::geom::Color(0, 0, 0, 0));
    }
    if let Some(line) = element.line_mut() {
        line.open_arrow = true;
        // Excalidraw's default arrow type is "round": a bend dragged out of it makes a smooth curve.
        line.bends = Bends::Curved;
    }
}

/// Checks that `source` and `target` can be linked as shapes: both exist, neither is a line, and they differ outside UML
/// diagrams, where a self-link is a self-message or self-transition. Returns the localized reason when not.
fn check_shape_ends(diagram: &Diagram, source: ElementId, target: ElementId) -> Result<(), String> {
    let (ea, eb) = (
        diagram
            .get(source)
            .ok_or(tr!("core.link.missing_element"))?,
        diagram
            .get(target)
            .ok_or(tr!("core.link.missing_element"))?,
    );
    if [ea, eb].iter().any(|e| e.kind.is_line()) {
        return Err(tr!("core.link.shapes_only").into());
    }
    if source == target && !diagram.kind.is_uml() {
        return Err(tr!("core.link.two_different").into());
    }
    Ok(())
}

/// Connects two shapes the way diagrams of their kind link shapes: through the kind's own `connect` in
/// [`crate::kinds::KindSpec`] (a bar between WBS packages, styled BPMN flows, answered decision tree branches),
/// or as [`link_shapes`] does in data diagrams.
pub fn connect_shapes(
    diagram: &mut Diagram,
    source: ElementId,
    target: ElementId,
) -> Result<Vec<ElementId>, String> {
    let spec = diagram.kind.spec();
    match spec.family {
        crate::kinds::Family::Data => link_shapes(diagram, source, target),
        _ => (spec.connect)(diagram, source, target),
    }
}

/// Links two shapes with a plain new line, the generic way of the shape diagram kinds (flowchart, activity, free).
///
/// Returns the ids created, or a localized error when an end is missing, is a
/// line, or both are the same element outside UML diagrams, where a self-link is a
/// self-message or self-transition. UML diagrams give the line the first relation of
/// [`crate::uml::Relation::for_kind`]; elsewhere it starts out as the kind's [`NewLine`] says.
pub fn link_shapes(
    diagram: &mut Diagram,
    source: ElementId,
    target: ElementId,
) -> Result<Vec<ElementId>, String> {
    check_shape_ends(diagram, source, target)?;
    let line = add_line(diagram, source, target, true);
    if let Some(relation) = crate::uml::Relation::default_for(diagram.kind) {
        if let Some(element) = diagram.get_mut(line) {
            relation.apply(element);
        }
        return Ok(vec![line]);
    }
    let new_line = diagram.kind.spec().new_line;
    if let Some(created) = diagram.get_mut(line).and_then(|e| e.line_mut()) {
        match new_line {
            NewLine::Plain => {}
            NewLine::Orthogonal => created.path = LinePath::Orthogonal,
            NewLine::Curved => {
                created.path = LinePath::Orthogonal;
                created.bends = Bends::Curved;
            }
            NewLine::Arrow => {
                created.line_end.arrow = true;
                created.open_arrow = false;
            }
        }
    }
    dress(diagram, line);
    Ok(vec![line])
}

/// Connects two shapes of a WBS diagram: two packages are joined through a new `wbs_bar` shape (returned first,
/// then the two lines); anything else as [`link_shapes`] does.
pub fn connect_wbs(
    diagram: &mut Diagram,
    source: ElementId,
    target: ElementId,
) -> Result<Vec<ElementId>, String> {
    check_shape_ends(diagram, source, target)?;
    let package = |id: ElementId| matches!(diagram.get(id).map(|e| &e.kind), Some(ElementKind::Shape { shape }) if shape == "wbs_package");
    if !(package(source) && package(target)) {
        return link_shapes(diagram, source, target);
    }
    let (Some(ra), Some(rb), Some(bar)) = (
        diagram.get(source).map(|e| e.bounds),
        diagram.get(target).map(|e| e.bounds),
        crate::shapes::def("wbs_bar"),
    ) else {
        return Err(tr!("core.link.missing_element").into());
    };
    let mid = Point::new(
        (ra.center().x + rb.center().x) / 2.0,
        (ra.center().y + rb.center().y) / 2.0,
    );
    let bar = create_shape(diagram, bar, mid);
    let l1 = add_line(diagram, source, bar, true);
    let l2 = add_line(diagram, bar, target, true);
    Ok(vec![bar, l1, l2])
}

/// Connects two shapes of a decision tree as [`link_shapes`] does; a branch out of a question is labelled yes
/// when it is the first, no when it is the second.
pub fn connect_tree(
    diagram: &mut Diagram,
    source: ElementId,
    target: ElementId,
) -> Result<Vec<ElementId>, String> {
    let ids = link_shapes(diagram, source, target)?;
    if let Some(answer) = branch_answer(diagram, source, ids[0]) {
        if let Some(element) = diagram.get_mut(ids[0]) {
            element.text = answer.into();
        }
    }
    Ok(ids)
}

/// The answer a new branch `line` out of decision tree question `element_id` starts with: yes for the first branch, no
/// for the second, none after that or when `element_id` is not a question.
fn branch_answer(
    diagram: &Diagram,
    element_id: ElementId,
    line: ElementId,
) -> Option<&'static str> {
    let question = matches!(
        diagram.get(element_id).map(|e| &e.kind),
        Some(ElementKind::Shape { shape }) if shape == "tree_question"
    );
    if !question {
        return None;
    }
    let before = diagram
        .elements
        .iter()
        .filter(|e| e.id != line)
        .filter_map(|e| e.line())
        .filter(|l| l.a.element == Some(element_id))
        .count();
    [tr!("core.tree.yes"), tr!("core.tree.no")]
        .get(before)
        .copied()
}

/// Draws a line from `start` to `end` the way the arrow and line tools do. Each end is glued to the element given with
/// its point, or left free at that point. `arrow` puts an arrowhead at `end`. Returns `None` when both ends are on
/// the same element.
pub fn draw_line(
    diagram: &mut Diagram,
    start: (Point, Option<ElementId>),
    end: (Point, Option<ElementId>),
    arrow: bool,
) -> Option<ElementId> {
    if start.1.is_some() && start.1 == end.1 {
        return None;
    }
    let line = diagram.add(
        ElementKind::Line(Line {
            a: LineEnd {
                element: start.1,
                ..Default::default()
            },
            line_end: LineEnd {
                element: end.1,
                arrow,
                ..Default::default()
            },
            points: vec![start.0, end.0],
            smart: false,
            open_arrow: false,
            ..Line::default()
        }),
        Rect::from_points(start.0, end.0),
        "",
    );
    dress(diagram, line);
    Some(line)
}

/// Adds an automatically placed cardinality label to `line`, at its `b` end when `at_b` is set.
pub fn add_card(diagram: &mut Diagram, line: ElementId, card: Card, at_b: bool) -> ElementId {
    diagram.add(
        ElementKind::Cardinality(CardLabel {
            card,
            role: String::new(),
            line: Some(line),
            manual: false,
            at_b,
        }),
        Rect::new(0.0, 0.0, 35.0, 15.0),
        "",
    )
}

/// Adds a smart line from `source` to `target` with its arrow at `target`, labelled `card_a` at `source` and `card_b` at `target`.
///
/// Returns the line, the label at `source` and the label at `target`.
pub fn add_link(
    diagram: &mut Diagram,
    source: ElementId,
    target: ElementId,
    card_a: Card,
    card_b: Card,
) -> [ElementId; 3] {
    let line = add_line(diagram, source, target, true);
    if let Some(created) = diagram.get_mut(line).and_then(|e| e.line_mut()) {
        created.line_end.arrow = true;
    }
    let ca = add_card(diagram, line, card_a, false);
    let cb = add_card(diagram, line, card_b, true);
    [line, ca, cb]
}

/// Adds an empty copy of element `src` at `bounds`: same kind, look and layer, but no text, fields, notes, link,
/// extras or lock, and not a container. A collection starts with its id field, as a new one does. Returns the
/// copy, or `None` when `src` does not exist.
pub fn blank_copy(diagram: &mut Diagram, src: ElementId, bounds: Rect) -> Option<ElementId> {
    let mut element = diagram.get(src)?.clone();
    let id = diagram.next_id();
    element.id = id;
    element.text.clear();
    element.bounds = bounds;
    element.locked = false;
    element.container = false;
    element.owner = None;
    element.rich = None;
    element.link.clear();
    element.notes.clear();
    element.dictionary.clear();
    element.extra.clear();
    let collection =
        matches!(element.kind, ElementKind::Table(_)) && diagram.kind == DiagramKind::Document;
    if let ElementKind::Table(table) = &mut element.kind {
        table.fields.clear();
    }
    diagram.elements.push(element);
    if collection {
        add_field(diagram, id, true, false);
    }
    Some(id)
}

/// Copies `ids`, with what they hold, `offset` diagram units down and to the right, and returns the copies to select:
/// every new element but the cardinality labels, which follow their line.
pub fn duplicate(diagram: &mut Diagram, ids: &[ElementId], offset: f32) -> Vec<ElementId> {
    let originals: Vec<Element> = layout::closure(diagram, ids)
        .iter()
        .filter_map(|id| diagram.get(*id).cloned())
        .collect();
    let copies = layout::clone_remapped(&originals, diagram.next_id().0, offset, offset);
    let selected = copies
        .iter()
        .filter(|e| !matches!(e.kind, ElementKind::Cardinality(_)))
        .map(|e| e.id)
        .collect();
    diagram.elements.extend(copies);
    selected
}
