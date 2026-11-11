//! Creating single elements, lines and cardinality labels.

use super::*;
use crate::geom::{Point, Rect};
use crate::layout;
use crate::model::*;
use cardinal_i18n::tr;

fn unique_name(d: &Diagram, base: &str, same: impl Fn(&ElementKind) -> bool) -> String {
    let taken: Vec<&str> = d
        .elements
        .iter()
        .filter(|e| same(&e.kind))
        .map(|e| e.text.as_str())
        .collect();
    crate::names::unique_suffixed(base, "", |c| taken.contains(&c))
}

/// Adds an element of `kind` centered on `at`, with a localized default name.
///
/// Entities, relationships, associative entities and tables get a unique name
/// (`Entity`, `Entity2`, ...) among their own kind. Attribute and relationship widths
/// are fitted to the name, and an associative entity also receives a default
/// [`extra::RELATIONSHIP`](crate::extra::RELATIONSHIP).
pub fn create(d: &mut Diagram, kind: ElementKind, at: Point) -> ElementId {
    let (w, h) = default_size(&kind);
    let base = match &kind {
        ElementKind::Entity => tr!("core.new_name.entity"),
        ElementKind::AssociativeEntity => tr!("core.new_name.associative"),
        ElementKind::Relationship => tr!("core.new_name.relationship"),
        ElementKind::Attribute(_) => tr!("core.new_name.attribute"),
        ElementKind::Table(_) if d.kind == DiagramKind::Document => {
            tr!("core.new_name.collection")
        }
        ElementKind::Table(_) => tr!("core.new_name.table"),
        ElementKind::Text => tr!("core.new_name.text"),
        _ => "",
    };
    let collection = d.kind == DiagramKind::Document && matches!(kind, ElementKind::Table(_));
    let disc = std::mem::discriminant(&kind);
    let name = if base.is_empty() || matches!(kind, ElementKind::Attribute(_) | ElementKind::Text) {
        base.to_string()
    } else {
        unique_name(d, base, |k| std::mem::discriminant(k) == disc)
    };
    let w = match kind {
        ElementKind::Attribute(_) => attribute_width(&name),
        ElementKind::Relationship => diamond_width(&name, w),
        _ => w,
    };
    let is_assoc = matches!(kind, ElementKind::AssociativeEntity);
    let id = d.add(
        kind,
        Rect::new((at.x - w / 2.0).round(), (at.y - h / 2.0).round(), w, h),
        name,
    );
    dress(d, id);
    if collection {
        add_field(d, id, true, false);
    }
    if is_assoc {
        if let Some(e) = d.get_mut(id) {
            e.extra.insert(
                crate::extra::RELATIONSHIP.into(),
                tr!("core.new_name.associative_relation").into(),
            );
        }
    }
    id
}

/// Adds a plain line from `a` to `b` without arrowheads, starting between their anchors. No check is made that the ends exist or may be connected; see [`connect_conceptual`].
pub fn add_line(d: &mut Diagram, a: ElementId, b: ElementId, smart: bool) -> ElementId {
    let pa = d.get(a).map(layout::anchor).unwrap_or_default();
    let pb = d.get(b).map(layout::anchor).unwrap_or_default();
    d.add(
        ElementKind::Line(Line {
            a: LineEnd {
                element: Some(a),
                arrow: false,
                ..Default::default()
            },
            b: LineEnd {
                element: Some(b),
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
pub fn create_shape(d: &mut Diagram, def: &crate::shapes::ShapeDef, at: Point) -> ElementId {
    let text = def.text();
    let (w, h) = match def.glyph {
        crate::shapes::Glyph::Class => {
            let (fw, fh) = crate::uml::class_size(text);
            (fw.max(def.size.0), fh)
        }
        _ => def.size,
    };
    let def = crate::dfd::in_notation(d, def);
    let (w, h) = [(w, h), def.size][(d.kind == DiagramKind::Dfd) as usize];
    let id = d.add(
        ElementKind::Shape {
            shape: def.id.to_string(),
        },
        Rect::new((at.x - w / 2.0).round(), (at.y - h / 2.0).round(), w, h),
        text,
    );
    dress(d, id);
    crate::dfd::number_new(d, id);
    id
}

/// Adds an image shape showing `pic`, `size` big and centered on `at`, and returns its id.
pub fn create_picture(
    d: &mut Diagram,
    pic: crate::Picture,
    at: Point,
    size: (f32, f32),
) -> ElementId {
    let (w, h) = size;
    let id = d.add(
        ElementKind::Shape {
            shape: crate::shapes::IMAGE.to_string(),
        },
        Rect::new((at.x - w / 2.0).round(), (at.y - h / 2.0).round(), w, h),
        "",
    );
    if let Some(e) = d.get_mut(id) {
        e.picture = Some(pic);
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
fn dress(d: &mut Diagram, id: ElementId) {
    if d.kind != DiagramKind::Excalidraw {
        return;
    }
    let Some(e) = d.get_mut(id) else { return };
    e.style.font = Some(Font {
        family: Font::HAND_FAMILY.into(),
        size: 20.0,
        bold: false,
        italic: false,
    });
    if let ElementKind::Shape { shape } = &e.kind {
        if shape == "sketch_rectangle" {
            e.extra.insert(crate::extra::EDGES.into(), "round".into());
        }
        e.style.fill = Some(crate::geom::Color(0, 0, 0, 0));
    }
    if let Some(l) = e.line_mut() {
        l.open_arrow = true;
        // Excalidraw's default arrow type is "round": a bend dragged out of it makes a smooth curve.
        l.bends = Bends::Curved;
    }
}

/// Connects two generic shapes (flowchart, activity, WBS, free diagrams).
///
/// Returns the ids created, or a localized error when an end is missing, is a
/// line, or both are the same element outside UML diagrams, where a self-link is a
/// self-message or self-transition. In WBS diagrams two packages are joined through a
/// new `wbs_bar` shape (returned first). UML diagrams give the line the first relation of
/// [`crate::uml::Relation::for_kind`]; elsewhere it gets a closed arrowhead at `b`, except in WBS
/// diagrams where it has none.
pub fn connect_shapes(
    d: &mut Diagram,
    a: ElementId,
    b: ElementId,
) -> Result<Vec<ElementId>, String> {
    let (ea, eb) = (
        d.get(a).ok_or(tr!("core.link.missing_element"))?,
        d.get(b).ok_or(tr!("core.link.missing_element"))?,
    );
    if [ea, eb].iter().any(|e| e.kind.is_line()) {
        return Err(tr!("core.link.shapes_only").into());
    }
    if a == b && !d.kind.is_uml() {
        return Err(tr!("core.link.two_different").into());
    }
    let class = |e: &Element| match &e.kind {
        ElementKind::Shape { shape } => shape.clone(),
        _ => String::new(),
    };
    let eap_packages =
        d.kind == DiagramKind::Wbs && class(ea) == "wbs_package" && class(eb) == "wbs_package";
    if eap_packages {
        let (ra, rb) = (ea.bounds, eb.bounds);
        let mid = Point::new(
            (ra.center().x + rb.center().x) / 2.0,
            (ra.center().y + rb.center().y) / 2.0,
        );
        let bar = crate::shapes::def("wbs_bar").expect("the WBS bar is defined");
        let bar = create_shape(d, bar, mid);
        let l1 = add_line(d, a, bar, true);
        let l2 = add_line(d, bar, b, true);
        return Ok(vec![bar, l1, l2]);
    }
    let line = add_line(d, a, b, true);
    if let Some(r) = crate::uml::Relation::default_for(d.kind) {
        if let Some(e) = d.get_mut(line) {
            r.apply(e);
        }
        return Ok(vec![line]);
    }
    let d_kind = d.kind;
    if let Some(l) = d.get_mut(line).and_then(|e| e.line_mut()) {
        match d_kind {
            DiagramKind::Wbs | DiagramKind::Tree | DiagramKind::Network => {}
            DiagramKind::OrgChart => l.path = LinePath::Orthogonal,
            DiagramKind::MindMap => {
                l.path = LinePath::Orthogonal;
                l.bends = Bends::Curved;
            }
            _ => {
                l.b.arrow = true;
                l.open_arrow = false;
            }
        }
    }
    if d.kind == DiagramKind::Bpmn {
        crate::bpmn::style_flow(d, line);
    }
    if let Some(answer) = branch_answer(d, a, line) {
        if let Some(e) = d.get_mut(line) {
            e.text = answer.into();
        }
    }
    dress(d, line);
    Ok(vec![line])
}

/// The answer a new branch `line` out of decision tree question `a` starts with: yes for the first branch, no
/// for the second, none after that or when `a` is not a question.
fn branch_answer(d: &Diagram, a: ElementId, line: ElementId) -> Option<&'static str> {
    let question = matches!(
        d.get(a).map(|e| &e.kind),
        Some(ElementKind::Shape { shape }) if shape == "tree_question"
    );
    if d.kind != DiagramKind::Tree || !question {
        return None;
    }
    let before = d
        .elements
        .iter()
        .filter(|e| e.id != line)
        .filter_map(|e| e.line())
        .filter(|l| l.a.element == Some(a))
        .count();
    [tr!("core.tree.yes"), tr!("core.tree.no")]
        .get(before)
        .copied()
}

/// Draws a line from `a` to `b` the way the arrow and line tools do. Each end is glued to the element given with
/// its point, or left free at that point. `arrow` puts an arrowhead at `b`. Returns `None` when both ends are on
/// the same element.
pub fn draw_line(
    d: &mut Diagram,
    a: (Point, Option<ElementId>),
    b: (Point, Option<ElementId>),
    arrow: bool,
) -> Option<ElementId> {
    if a.1.is_some() && a.1 == b.1 {
        return None;
    }
    let line = d.add(
        ElementKind::Line(Line {
            a: LineEnd {
                element: a.1,
                ..Default::default()
            },
            b: LineEnd {
                element: b.1,
                arrow,
                ..Default::default()
            },
            points: vec![a.0, b.0],
            smart: false,
            open_arrow: false,
            ..Line::default()
        }),
        Rect::from_points(a.0, b.0),
        "",
    );
    dress(d, line);
    Some(line)
}

/// Adds an automatically placed cardinality label to `line`, at its `b` end when `at_b` is set.
pub fn add_card(d: &mut Diagram, line: ElementId, card: Card, at_b: bool) -> ElementId {
    d.add(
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
