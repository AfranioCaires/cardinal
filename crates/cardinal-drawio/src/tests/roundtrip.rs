use std::collections::HashSet;

use cardinal_core::{
    Bends, Color, Diagram, DiagramKind, ElementKind, Line, LineEnd, LinePath, Marker, Point, Rect,
};

use super::{by_id, file, line_of, one_page, shape_of, BOXES, EDGES};
use crate::{keys, read, write};

fn cycle(d: &Diagram) -> Diagram {
    let xml = write(&[("Page", d)]);
    one_page(&xml).diagram
}

#[test]
fn read_write_read_preserves_everything_it_read() {
    let original = one_page(&file(&format!("{BOXES}{EDGES}")));
    let xml = write(&[(original.name.as_str(), &original.diagram)]);
    assert!(xml.starts_with("<mxfile"));
    for kept in [
        "shadow=1",
        "glass=1",
        "sketch=1",
        "jumpStyle=arc",
        r#"id="e1-dst""#,
    ] {
        assert!(xml.contains(kept), "{kept} missing from\n{xml}");
    }
    let again = one_page(&xml);
    assert_eq!(again.name, original.name);
    assert_eq!(
        again.diagram.elements.len(),
        original.diagram.elements.len()
    );
    for (a, b) in original
        .diagram
        .elements
        .iter()
        .zip(&again.diagram.elements)
    {
        assert_eq!(a.extra.get(keys::ID), b.extra.get(keys::ID));
        assert_eq!(a.bounds, b.bounds);
        assert_eq!(a.extra.get(keys::STYLE), b.extra.get(keys::STYLE));
    }
    assert_eq!(again.diagram, original.diagram);
}

#[test]
fn edits_override_only_the_modelled_style_keys() {
    let mut d = one_page(&file(BOXES)).diagram;
    let id = by_id(&d, "box").id;
    let e = d.get_mut(id).unwrap();
    e.style.fill = Some(Color(255, 0, 0, 255));
    e.style.border = Some(Color(255, 255, 255, 0));
    e.bounds = e.bounds.translate(10.0, 5.0);
    e.text = "Renamed".into();
    let xml = write(&[("Page", &d)]);
    assert!(
        xml.contains(r#"style="rounded=0;whiteSpace=wrap;html=1;fillColor=#FF0000;strokeColor=none;shadow=1;glass=1;""#),
        "{xml}"
    );
    let again = one_page(&xml).diagram;
    let b = by_id(&again, "box");
    assert_eq!(b.bounds, Rect::new(50.0, 65.0, 120.0, 60.0));
    assert_eq!(b.text, "Renamed");
    assert_eq!(b.style.fill, Some(Color(255, 0, 0, 255)));
}

#[test]
fn children_are_written_relative_to_their_moved_container() {
    let cells = r#"
<mxCell id="lane" value="Lane" style="swimlane;" vertex="1" parent="1">
  <mxGeometry x="100" y="100" width="400" height="300" as="geometry" />
</mxCell>
<mxCell id="kid" value="Kid" style="rounded=0;" vertex="1" parent="lane">
  <mxGeometry x="10" y="30" width="60" height="30" as="geometry" />
</mxCell>"#;
    let mut d = one_page(&file(cells)).diagram;
    let lane = by_id(&d, "lane").id;
    let kid = by_id(&d, "kid").id;
    for id in [lane, kid] {
        let e = d.get_mut(id).unwrap();
        e.bounds = e.bounds.translate(50.0, 0.0);
    }
    let xml = write(&[("Page", &d)]);
    assert!(
        xml.contains(r#"<mxGeometry x="10" y="30" width="60" height="30" as="geometry" />"#),
        "{xml}"
    );
    let again = cycle(&d);
    assert_eq!(
        by_id(&again, "kid").bounds,
        Rect::new(160.0, 130.0, 60.0, 30.0)
    );
}

#[test]
fn line_edits_rewrite_arrows_but_keep_other_edge_style() {
    let mut d = one_page(&file(EDGES)).diagram;
    let id = by_id(&d, "e1").id;
    let l = d.get_mut(id).unwrap().line_mut().unwrap();
    l.b.marker = Marker::Diamond;
    l.dashed = false;
    l.a.label = String::new();
    let xml = write(&[("Page", &d)]);
    assert!(xml.contains("endArrow=diamond;endFill=0;"), "{xml}");
    assert!(xml.contains("jumpStyle=arc"));
    assert!(
        !xml.contains(r#"id="e1-src""#),
        "an emptied end label is dropped"
    );
    let again = cycle(&d);
    let l = line_of(by_id(&again, "e1"));
    assert_eq!(l.b.marker, Marker::Diamond);
    assert!(!l.dashed);
    assert_eq!((l.a.label.as_str(), l.b.label.as_str()), ("", "0..*"));
}

#[test]
fn diagrams_made_in_cardinal_read_back_as_the_same_shapes() {
    let mut d = Diagram::new(DiagramKind::Free, "Made here");
    let shapes: Vec<_> = cardinal_core::shapes::SHAPES.iter().map(|s| s.id).collect();
    let mut ids = Vec::new();
    for (i, shape) in shapes.iter().enumerate() {
        let r = Rect::new(i as f32 * 150.0, 40.0, 120.0, 60.0);
        let kind = ElementKind::Shape {
            shape: shape.to_string(),
        };
        ids.push(d.add(kind, r, format!("Shape {i}\nsecond line")));
    }
    let line = Line {
        a: LineEnd {
            element: Some(ids[0]),
            marker: Marker::Diamond,
            label: "1".into(),
            ..LineEnd::default()
        },
        b: LineEnd {
            element: Some(ids[1]),
            arrow: true,
            label: "many".into(),
            ..LineEnd::default()
        },
        points: vec![
            Point::new(60.0, 70.0),
            Point::new(60.0, 200.0),
            Point::new(210.0, 200.0),
            Point::new(210.0, 70.0),
        ],
        dashed: true,
        width: 2.0,
        open_arrow: false,
        smart: false,
        path: LinePath::Orthogonal,
        bends: Bends::Curved,
        jumps: true,
    };
    let lid = d.add(ElementKind::Line(line.clone()), Rect::default(), "relates");
    d.get_mut(ids[2]).unwrap().style.fill = Some(Color(1, 2, 3, 255));

    let again = cycle(&d);
    assert_eq!(again.elements.len(), d.elements.len());
    for (a, b) in d.elements.iter().zip(&again.elements) {
        assert_eq!(a.text, b.text);
        if let ElementKind::Shape { shape } = &a.kind {
            assert_eq!(shape_of(b), shape);
            assert_eq!(a.bounds, b.bounds, "{shape}");
        }
    }
    assert_eq!(again.elements[2].style.fill, Some(Color(1, 2, 3, 255)));
    let l = line_of(&again.elements[lid.0 as usize - 1]);
    assert_eq!(l.a.marker, Marker::Diamond);
    assert!(l.b.arrow && !l.open_arrow && l.dashed && !l.smart);
    assert_eq!(l.width, 2.0);
    assert_eq!(l.points[1..3], line.points[1..3]);
    assert_eq!((l.a.label.as_str(), l.b.label.as_str()), ("1", "many"));
}

#[test]
fn duplicated_ids_are_made_unique_on_write() {
    let mut d = one_page(&file(BOXES)).diagram;
    let mut copy = by_id(&d, "box").clone();
    copy.id = d.next_id();
    copy.bounds = copy.bounds.translate(0.0, 200.0);
    d.elements.push(copy);
    let again = cycle(&d);
    let ids: HashSet<_> = again.elements.iter().map(|e| &e.extra[keys::ID]).collect();
    assert_eq!(ids.len(), 3);
    assert_eq!(
        again.elements[2].extra[keys::STYLE],
        again.elements[0].extra[keys::STYLE]
    );
}

#[test]
fn several_pages_are_written_in_order() {
    let a = one_page(&file(BOXES)).diagram;
    let b = Diagram::new(DiagramKind::Free, "Empty");
    let pages = read(&write(&[("One", &a), ("Two", &b)])).unwrap();
    let names: Vec<_> = pages.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["One", "Two"]);
    assert_eq!(pages[0].diagram.elements.len(), 2);
}

/// Reads every `.drawio` file in the folder named by `DRAWIO_SAMPLES` and checks each round trips.
#[test]
#[ignore = "needs DRAWIO_SAMPLES pointing at a folder of .drawio files"]
fn sample_folder_round_trips() {
    let dir = std::env::var("DRAWIO_SAMPLES").expect("DRAWIO_SAMPLES is not set");
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|x| x != "drawio") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let pages = read(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let refs: Vec<_> = pages
            .iter()
            .map(|p| (p.name.as_str(), &p.diagram))
            .collect();
        let again = read(&write(&refs)).unwrap();
        assert_eq!(again, pages, "{}", path.display());
    }
}

#[test]
fn crows_foot_markers_read_and_write() {
    let names = [
        "ERone",
        "ERmandOne",
        "ERmany",
        "ERoneToMany",
        "ERzeroToMany",
        "ERzeroToOne",
    ];
    let want = [
        Marker::One,
        Marker::MandatoryOne,
        Marker::Many,
        Marker::OneOrMany,
        Marker::ZeroOrMany,
        Marker::ZeroOrOne,
    ];
    let mut cells = String::from(
        r#"<mxCell id="a" value="A" vertex="1" parent="1"><mxGeometry x="0" y="0" width="80" height="40" as="geometry"/></mxCell><mxCell id="b" value="B" vertex="1" parent="1"><mxGeometry x="200" y="0" width="80" height="40" as="geometry"/></mxCell>"#,
    );
    for (i, n) in names.iter().enumerate() {
        cells += &format!(
            r#"<mxCell id="e{i}" edge="1" parent="1" source="a" target="b" style="endArrow={n};endFill=0;startArrow=ERmandOne;"><mxGeometry relative="1" as="geometry"/></mxCell>"#
        );
    }
    let mut d = one_page(&file(&cells)).diagram;
    let ends = |d: &Diagram| -> Vec<(Marker, Marker, bool)> {
        d.elements
            .iter()
            .filter_map(|e| e.line())
            .map(|l| (l.a.marker, l.b.marker, l.b.arrow))
            .collect()
    };
    let read: Vec<_> = want
        .iter()
        .map(|m| (Marker::MandatoryOne, *m, false))
        .collect();
    assert_eq!(ends(&d), read);
    let ids: Vec<_> = d
        .elements
        .iter()
        .filter(|e| e.line().is_some())
        .map(|e| e.id)
        .collect();
    for (i, id) in ids.iter().enumerate() {
        let Some(ElementKind::Line(l)) = d.get_mut(*id).map(|e| &mut e.kind) else {
            unreachable!()
        };
        l.b.marker = want[(i + 1) % want.len()];
    }
    let rotated: Vec<_> = (0..want.len())
        .map(|i| (Marker::MandatoryOne, want[(i + 1) % want.len()], false))
        .collect();
    assert_eq!(ends(&cycle(&d)), rotated);
}

#[test]
fn table_cells_border_only_the_rules_between_them() {
    let flat = "top=0;left=0;bottom=0;right=0;";
    let mut cells = format!(
        r#"<mxCell id="t" value="" style="shape=table;startSize=0;container=1;childLayout=tableLayout;" vertex="1" parent="1"><mxGeometry x="10" y="10" width="120" height="60" as="geometry"/></mxCell>"#
    );
    for r in 0..2 {
        cells += &format!(
            r#"<mxCell id="r{r}" style="shape=tableRow;horizontal=0;startSize=0;fillColor=none;{flat}" vertex="1" parent="t"><mxGeometry y="{}" width="120" height="30" as="geometry"/></mxCell>"#,
            r * 30
        );
        for k in 0..2 {
            cells += &format!(
                r#"<mxCell id="c{r}{k}" value="v" style="shape=partialRectangle;html=1;fillColor=none;{flat}" vertex="1" parent="r{r}"><mxGeometry x="{}" width="60" height="30" as="geometry"/></mxCell>"#,
                k * 60
            );
        }
    }
    let d = one_page(&file(&cells)).diagram;
    let sides = |id: &str| by_id(&d, id).style.sides;
    let none = cardinal_core::Sides::default();
    assert_eq!(sides("t"), None);
    assert_eq!(sides("r0"), Some(none));
    assert_eq!(
        sides("r1"),
        Some(cardinal_core::Sides { top: true, ..none })
    );
    assert_eq!(sides("c00"), Some(none));
    assert_eq!(
        sides("c01"),
        Some(cardinal_core::Sides { left: true, ..none })
    );
    assert_eq!(sides("c10"), Some(none));
    let xml = write(&[("Page", &d)]);
    assert!(xml.contains("shape=tableRow;"), "{xml}");
    assert_eq!(cycle(&d).elements, d.elements);
}

#[test]
fn gradients_read_back() {
    let mut d = Diagram::new(DiagramKind::Free, "g");
    let id = d.add(
        ElementKind::Shape {
            shape: "free_rectangle".into(),
        },
        Rect::new(0.0, 0.0, 120.0, 60.0),
        "G",
    );
    let g = cardinal_core::Gradient {
        start: Color(255, 0, 0, 255),
        end: Color(0, 0, 255, 255),
        direction: 0,
    };
    let e = d.get_mut(id).unwrap();
    e.style.fill = Some(g.start);
    e.style.gradient = Some(g);
    let again = cycle(&d);
    assert_eq!(again.elements[0].style.gradient, Some(g));
    assert_eq!(cycle(&again).elements, again.elements);
}

#[test]
fn partial_borders_round_trip_without_replacing_the_shape() {
    let mut d = Diagram::new(DiagramKind::Free, "p");
    let mut add = |shape: &str, x: f32| {
        let kind = ElementKind::Shape {
            shape: shape.into(),
        };
        d.add(kind, Rect::new(x, 0.0, 100.0, 50.0), shape)
    };
    let store = add("dfd_store", 0.0);
    let cell = add("free_rectangle", 200.0);
    let drum = add("free_cylinder", 400.0);
    let left = cardinal_core::Sides {
        left: true,
        ..cardinal_core::Sides::default()
    };
    for id in [cell, drum] {
        d.get_mut(id).unwrap().style.sides = Some(left);
    }
    let xml = write(&[("Page", &d)]);
    assert!(xml.contains("shape=cylinder3;"), "{xml}");
    let again = cycle(&d);
    let sides = |id: cardinal_core::ElementId| again.get(id).unwrap().style.sides;
    assert_eq!(
        sides(store),
        None,
        "the store's open side is its own look, not an override"
    );
    assert_eq!(sides(cell), Some(left));
    assert_eq!(shape_of(again.get(drum).unwrap()), "free_cylinder");
    assert_eq!(cycle(&again).elements, again.elements);
}
