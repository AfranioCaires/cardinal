use cardinal_i18n::tr;

use crate::edit::{connect_shapes, create_shape};
use crate::extra::TECH;
use crate::geom::Rect;
use crate::model::*;
use crate::shapes::{self, Glyph, C4};

/// The C4 element `element` is, when it is one.
pub fn kind_of(element: &Element) -> Option<C4> {
    match &element.kind {
        ElementKind::Shape { shape } => match shapes::glyph(shape) {
            Glyph::C4(k) => Some(k),
            _ => None,
        },
        _ => None,
    }
}

/// The id of the shape that draws C4 element kind `c4`.
pub fn shape_id(c4: C4) -> &'static str {
    shapes::SHAPES
        .iter()
        .find(|d| matches!(d.glyph, Glyph::C4(kind) if kind == c4))
        .map_or("", |d| d.id)
}

/// The C4-PlantUML and Mermaid macro each element kind is written with. A boundary has two: the first for a
/// system boundary, the second for a container boundary.
pub const MACROS: &[(C4, &str)] = &[
    (C4::Person, "Person"),
    (C4::System, "System"),
    (C4::External, "System_Ext"),
    (C4::Container, "Container"),
    (C4::Database, "ContainerDb"),
    (C4::Component, "Component"),
    (C4::Boundary, "System_Boundary"),
    (C4::Boundary, "Container_Boundary"),
];

/// The macro element kind `c4` is written with; `container` picks the container boundary over the system one.
pub fn macro_name(c4: C4, container: bool) -> &'static str {
    MACROS
        .iter()
        .filter(|(m, _)| *m == c4)
        .nth((c4 == C4::Boundary && container) as usize)
        .map_or("", |(_, name)| name)
}

/// The element kind macro `name` writes, and for a boundary whether it frames a container.
pub fn from_macro(name: &str) -> Option<(C4, bool)> {
    MACROS
        .iter()
        .find(|(_, m)| *m == name)
        .map(|&(k, m)| (k, m == "Container_Boundary"))
}

/// Where the technology and the description sit among the arguments of element macro `name`, after the alias
/// (`0`) and the label (`1`). A boundary's or deployment node's `type` counts as its technology.
pub fn macro_slots(name: &str) -> (Option<usize>, Option<usize>) {
    match name {
        "Boundary" => (Some(2), None),
        _ if name.ends_with("Boundary") => (None, None),
        _ if ["Container", "Component", "Deployment_Node", "Node"]
            .iter()
            .any(|p| name.starts_with(p)) =>
        {
            (Some(2), Some(3))
        }
        _ => (None, Some(2)),
    }
}

/// The name of C4 element `element`: the first line of its text.
pub fn name(element: &Element) -> &str {
    element.text.lines().next().unwrap_or("").trim()
}

/// The description of C4 element `element`: the lines of its text after the name, joined.
pub fn description(element: &Element) -> String {
    element
        .text
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The technology of C4 element `element`, possibly empty.
pub fn tech(element: &Element) -> &str {
    element.extra.get(TECH).map_or("", |t| t.trim())
}

/// The bracketed type line under the name of C4 element `element`, such as `[Container: React]`.
pub fn type_line(element: &Element) -> String {
    let Some(c4) = kind_of(element) else {
        return String::new();
    };
    let word = match c4 {
        C4::Person => tr!("core.c4.person"),
        C4::System => tr!("core.c4.system"),
        C4::External => tr!("core.c4.external"),
        C4::Container | C4::Database => tr!("core.c4.container"),
        C4::Component => tr!("core.c4.component"),
        C4::Boundary if crate::extra::container_boundary(&element.extra) => {
            tr!("core.c4.container")
        }
        C4::Boundary => tr!("core.c4.system"),
    };
    let text = tech(element);
    if text.is_empty() {
        return format!("[{word}]");
    }
    format!("[{word}: {text}]")
}

/// The level a diagram zoomed in from element kind `c4` shows, or `None` when `c4` has nothing inside to show.
pub fn level_below(c4: C4) -> Option<&'static str> {
    match c4 {
        C4::System => Some(tr!("core.c4.level_containers")),
        C4::Container | C4::Database => Some(tr!("core.c4.level_components")),
        _ => None,
    }
}

/// Space between the boundary of a zoomed-in diagram and the neighbors drawn around it.
const AROUND: f32 = 180.0;

/// A new C4 diagram one level below element `id` of `diagram`: a boundary named after the element holding nothing yet,
/// with the people and systems linked to the element copied around it and linked to the boundary the same way,
/// sources on the left and targets on the right. Returns the diagram and the boundary, or `None` when the element
/// has no level below.
pub fn zoom_in(diagram: &Diagram, id: ElementId) -> Option<(Diagram, ElementId)> {
    let element = diagram.get(id)?;
    let level = level_below(kind_of(element)?)?;
    let mut out = Diagram::new(DiagramKind::C4, format!("{} · {level}", name(element)));
    let frame = Rect::new(300.0, 40.0, 520.0, 340.0);
    let def = shapes::def("c4_boundary")?;
    let boundary = create_shape(&mut out, def, frame.center());
    if let Some(boundary_shape) = out.get_mut(boundary) {
        boundary_shape.bounds = frame;
        boundary_shape.container = true;
        boundary_shape.set_text(name(element).to_string());
        let container = matches!(kind_of(element), Some(C4::Container | C4::Database));
        crate::extra::set_container_boundary(&mut boundary_shape.extra, container);
    }
    let neighbors = crate::zoom::copy_neighbors(diagram, id, &mut out, frame, AROUND, |o| {
        kind_of(o).is_some()
    });
    for neighbor in neighbors {
        let (source, target) =
            [(boundary, neighbor.copy), (neighbor.copy, boundary)][neighbor.source as usize];
        let line = connect_shapes(&mut out, source, target)
            .ok()
            .and_then(|l| l.last().copied());
        if let Some(element) = line.and_then(|l| out.get_mut(l)) {
            element.text = neighbor.label;
        }
    }
    Some((out, boundary))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Point;

    #[test]
    fn zooming_into_a_system_frames_it_and_keeps_its_neighbors() {
        let mut diagram = Diagram::new(DiagramKind::C4, "t");
        let def = |id| shapes::def(id).unwrap();
        let user = create_shape(&mut diagram, def("c4_person"), Point::new(0.0, 0.0));
        let shop = create_shape(&mut diagram, def("c4_system"), Point::new(300.0, 0.0));
        let pay = create_shape(&mut diagram, def("c4_external"), Point::new(600.0, 0.0));
        diagram
            .get_mut(shop)
            .unwrap()
            .set_text("Shop\nSells things".into());
        let element_id = connect_shapes(&mut diagram, user, shop).unwrap()[0];
        diagram.get_mut(element_id).unwrap().text = "uses".into();
        connect_shapes(&mut diagram, shop, pay).unwrap();
        assert_eq!(name(diagram.get(shop).unwrap()), "Shop");
        assert_eq!(description(diagram.get(shop).unwrap()), "Sells things");

        let (inner, boundary) = zoom_in(&diagram, shop).unwrap();
        assert_eq!(inner.get(boundary).unwrap().text, "Shop");
        let people: Vec<_> = inner
            .elements
            .iter()
            .filter(|e| kind_of(e) == Some(C4::Person))
            .collect();
        assert_eq!(people.len(), 1);
        assert!(people[0].bounds.right() < inner.get(boundary).unwrap().bounds.x);
        let lines: Vec<_> = inner
            .elements
            .iter()
            .filter_map(|e| e.line().map(|l| (e, l)))
            .collect();
        assert_eq!(lines.len(), 2);
        assert!(lines
            .iter()
            .any(|(e, l)| e.text == "uses" && l.line_end.element == Some(boundary)));
        assert!(
            zoom_in(&diagram, user).is_none(),
            "a person has no level below"
        );
    }

    #[test]
    fn technology_comes_before_the_description_only_in_containers_components_and_nodes() {
        assert_eq!(macro_slots("Person_Ext"), (None, Some(2)));
        assert_eq!(macro_slots("SystemQueue"), (None, Some(2)));
        assert_eq!(macro_slots("ContainerDb_Ext"), (Some(2), Some(3)));
        assert_eq!(macro_slots("Deployment_Node"), (Some(2), Some(3)));
        assert_eq!(macro_slots("Boundary"), (Some(2), None));
        assert_eq!(macro_slots("Enterprise_Boundary"), (None, None));
    }

    #[test]
    fn every_kind_has_a_shape_and_its_macros_read_back() {
        for &(c4, text) in MACROS {
            assert!(shapes::def(shape_id(c4)).is_some(), "{c4:?}");
            let container = text == "Container_Boundary";
            assert_eq!(macro_name(c4, container), text);
            assert_eq!(from_macro(text), Some((c4, container)));
        }
    }
}
