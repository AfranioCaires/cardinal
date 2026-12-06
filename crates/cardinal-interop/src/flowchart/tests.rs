use cardinal_core::edit::{connect_shapes, create_shape};
use cardinal_core::shapes::{self, Glyph};
use cardinal_core::{Diagram, DiagramKind, Element, ElementId, ElementKind, Point};

use super::*;

fn shape(diagram: &mut Diagram, id: &str, x: f32, y: f32, text: &str) -> ElementId {
    let element_id = create_shape(diagram, shapes::def(id).unwrap(), Point::new(x, y));
    diagram.get_mut(element_id).unwrap().text = text.into();
    element_id
}

fn by_text<'a>(diagram: &'a Diagram, text: &str) -> &'a Element {
    diagram.elements.iter().find(|e| e.text == text).unwrap()
}

fn count(diagram: &Diagram, predicate: fn(&Element) -> bool) -> usize {
    diagram.elements.iter().filter(|e| predicate(e)).count()
}

/// Start, a decision and a step inside a lane, with one dashed labelled line.
fn sample() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Orders");
    let lane = shape(&mut diagram, "free_container", 300.0, 100.0, "Back office");
    diagram.get_mut(lane).unwrap().bounds = cardinal_core::Rect::new(200.0, 20.0, 400.0, 160.0);
    let start = shape(&mut diagram, "flow_terminator", 60.0, 100.0, "Pedido Novo");
    let check = shape(&mut diagram, "flow_decision", 300.0, 100.0, "Paid?");
    let ship = shape(
        &mut diagram,
        "flow_process",
        480.0,
        100.0,
        "Ship \"now\"\nfast",
    );
    for x in [check, ship] {
        diagram.get_mut(x).unwrap().owner = Some(lane);
    }
    connect_shapes(&mut diagram, start, check).unwrap();
    let element_id = connect_shapes(&mut diagram, check, ship).unwrap()[0];
    let line = diagram.get_mut(element_id).unwrap();
    line.text = "yes".into();
    line.line_mut().unwrap().dashed = true;
    diagram
}

#[test]
fn writes_nodes_subgraphs_and_edges() {
    let out = flowchart(&sample());
    let want = "---\ntitle: \"Orders\"\n---\nflowchart LR\n    subgraph back_office [Back office]\n        paid{Paid?}\n        ship_now_fast[\"Ship #quot;now#quot;<br>fast\"]\n    end\n    pedido_novo([Pedido Novo])\n    pedido_novo --> paid\n    paid -.->|yes| ship_now_fast\n";
    assert_eq!(out, want);
    assert_eq!(crate::mermaid(&sample()), out);
}

#[test]
fn ids_are_slugged_and_unique() {
    let mut diagram = Diagram::new(DiagramKind::Free, "");
    for label in ["Pedido Novo", "Pédido nóvo", "", "1st", "end"] {
        shape(&mut diagram, "free_rectangle", 0.0, 0.0, label);
    }
    let ids: Vec<String> = mermaid_ids(&diagram).into_iter().map(|(_, s)| s).collect();
    assert_eq!(
        ids,
        ["pedido_novo", "pedido_novo_2", "n3", "n_1st", "n_end"]
    );
}

#[test]
fn reads_every_form_and_edge() {
    let text = "%% demo\ngraph TD;\n  a[Rect] --> b(Round)\n  b --- c([Stadium]) -.-> d[[Sub]]\n  d ==> e[(Db)] & f((Circle))\n  f <--> g(((Final)))\n  g -- go --> h{Choice}\n  h -. maybe .-> i{{Hex}}\n  i --o j>Flag]\n  j -->|\"say #quot;hi#quot;\"| k[/Trap\\]\n  subgraph s1 [Group one]\n    k --x l[\"two<br>lines\"]\n  end\n  classDef hot fill:#f00\n  class a hot\n  style b fill:#0f0\n";
    let flow = read::read(text).unwrap();
    assert_eq!(flow.direction, "TB");
    let form = |id: &str| flow.nodes.iter().find(|n| n.id == id).unwrap();
    let glyph = |id: &str| FORMS[form(id).form].glyphs.first().copied();
    assert_eq!(glyph("a"), Some(Glyph::Rect));
    assert_eq!(glyph("b"), Some(Glyph::Rounded));
    assert_eq!(glyph("c"), Some(Glyph::Stadium));
    assert_eq!(glyph("d"), Some(Glyph::Documents));
    assert_eq!(glyph("e"), Some(Glyph::Cylinder));
    assert_eq!(glyph("f"), Some(Glyph::Ellipse));
    assert_eq!(glyph("g"), Some(Glyph::Bullseye));
    assert_eq!(glyph("h"), Some(Glyph::Diamond));
    assert_eq!(glyph("i"), Some(Glyph::Hexagon));
    assert_eq!(glyph("j"), Some(Glyph::Cloud));
    assert_eq!(glyph("k"), Some(Glyph::Triangle));
    assert_eq!(form("l").label, "two\nlines");
    assert_eq!(form("l").parent.as_deref(), Some("s1"));
    assert!(form("s1").subgraph && form("s1").label == "Group one");
    let edges: Vec<(String, bool, bool, bool, String)> = flow
        .edges
        .iter()
        .map(|edge| {
            let pair = format!("{}{}", edge.from, edge.to);
            (pair, edge.dashed, edge.tail, edge.head, edge.label.clone())
        })
        .collect();
    let want = [
        ("ab", false, false, true, ""),
        ("bc", false, false, false, ""),
        ("cd", true, false, true, ""),
        ("de", false, false, true, ""),
        ("df", false, false, true, ""),
        ("fg", false, true, true, ""),
        ("gh", false, false, true, "go"),
        ("hi", true, false, true, "maybe"),
        ("ij", false, false, true, ""),
        ("jk", false, false, true, "say \"hi\""),
        ("kl", false, false, true, ""),
    ];
    let want: Vec<_> = want
        .iter()
        .map(|(p, d, t, h, l)| (p.to_string(), *d, *t, *h, l.to_string()))
        .collect();
    assert_eq!(edges, want);
}

#[test]
fn malformed_lines_are_reported_and_the_rest_read() {
    let errs = read::read("flowchart LR\n  a --> b\n  c -> d\n  end\n  subgraph x\n").unwrap_err();
    let at: Vec<(usize, usize)> = errs.iter().map(|e| (e.line, e.col)).collect();
    assert_eq!(at, [(3, 5), (4, 3), (5, 1)]);
}

#[test]
fn round_trip_changes_nothing() {
    let diagram = sample();
    let back = apply_flowchart(&flowchart(&diagram), &diagram).unwrap();
    assert_eq!(back, diagram);
    let parsed = crate::parse_mermaid(&flowchart(&diagram)).unwrap();
    assert_eq!(parsed.kind, DiagramKind::Flowchart);
    assert_eq!(
        flowchart(&parsed).lines().count(),
        flowchart(&diagram).lines().count()
    );
    assert_eq!(
        crate::apply_mermaid(&flowchart(&diagram), &diagram).unwrap(),
        diagram
    );
}

#[test]
fn renamed_label_keeps_bounds_and_shape_changes_follow_the_form() {
    let diagram = sample();
    let text = flowchart(&diagram)
        .replace("([Pedido Novo])", "([Pedido aprovado])")
        .replace("paid{Paid?}", "paid((Paid?))");
    let back = apply_flowchart(&text, &diagram).unwrap();
    let old = by_text(&diagram, "Pedido Novo");
    let new = back.get(old.id).unwrap();
    assert_eq!(new.text, "Pedido aprovado");
    assert_eq!(new.bounds, old.bounds);
    let paid = back.get(by_text(&diagram, "Paid?").id).unwrap();
    assert!(matches!(&paid.kind, ElementKind::Shape { shape } if shape == "flow_connector"));
}

#[test]
fn new_nodes_are_created_and_removed_ones_deleted_with_their_lines() {
    let diagram = sample();
    let text = flowchart(&diagram).replace("    pedido_novo --> paid\n", "")
        + "    paid --> archive[(Archive)]\n    subgraph late [Later]\n      x[Extra]\n    end\n";
    let text = text.replace("    pedido_novo([Pedido Novo])\n", "");
    let back = apply_flowchart(&text, &diagram).unwrap();
    assert!(back.elements.iter().all(|e| e.text != "Pedido Novo"));
    let archive = by_text(&back, "Archive");
    assert!(matches!(&archive.kind, ElementKind::Shape { shape } if shape == "free_cylinder"));
    let extent = diagram.extent().unwrap();
    assert!(archive.bounds.y > extent.bottom());
    let late = by_text(&back, "Later");
    let element = by_text(&back, "Extra");
    assert_eq!(element.owner, Some(late.id));
    assert!(late.container && late.bounds.contains(element.bounds.center()));
    assert_eq!(count(&back, |e| e.kind.is_line()), 2);
    assert_eq!(back.lines_of(archive.id).count(), 1);
}

#[test]
fn every_shape_kind_mermaid_cannot_draw_natively_exports_as_a_flowchart() {
    for kind in DiagramKind::shape_kinds() {
        let Some(def) = shapes::for_kind(kind).next() else {
            continue;
        };
        let mut diagram = Diagram::new(kind, "");
        let element_id = create_shape(&mut diagram, def, Point::new(0.0, 0.0));
        diagram.get_mut(element_id).unwrap().text = "Node".into();
        let out = crate::mermaid(&diagram);
        let native = [
            "classDiagram",
            "sequenceDiagram",
            "stateDiagram-v2",
            "usecase-beta",
            "mindmap",
            "C4",
        ];
        if native.iter().any(|k| out.starts_with(k)) {
            continue;
        }
        assert!(out.starts_with("flowchart"), "{kind:?}: {out}");
        assert!(out.contains("Node"), "{kind:?}: {out}");
    }
}

#[test]
fn subgraphs_move_existing_elements_between_containers() {
    let diagram = sample();
    let text = flowchart(&diagram).replace("        paid{Paid?}\n", "") + "    paid{Paid?}\n";
    let back = apply_flowchart(&text, &diagram).unwrap();
    assert_eq!(back.get(by_text(&diagram, "Paid?").id).unwrap().owner, None);
    assert_eq!(back.elements.len(), diagram.elements.len());
}

#[test]
fn modern_node_shapes_are_read() {
    let text = "flowchart TD\n    A@{ shape: diam, label: \"Is it ok, really?\" }\n    B@{ shape: rect, label: \"Do it\" }\n    C@{ icon: \"fa:user\", form: \"square\", label: \"User\", pos: \"b\", h: 48 }\n    D@{ img: \"https://example.com/x.png\", label: \"Picture\", pos: \"t\", w: 60, h: 60, constraint: \"on\" }\n    E@{ shape: something-new }\n    A --> B\n    B --> C --> D --> E\n";
    let diagram = crate::parse_mermaid(text).unwrap();
    let decision = by_text(&diagram, "Is it ok, really?");
    assert_eq!(
        form_of(decision),
        FORMS.iter().position(|f| f.open == "{").unwrap()
    );
    assert_eq!(form_of(by_text(&diagram, "Do it")), 0);
    assert!(diagram.elements.iter().any(|e| e.text == "User"));
    assert!(diagram.elements.iter().any(|e| e.text == "Picture"));
    assert!(diagram.elements.iter().any(|e| e.text == "E"));
    assert_eq!(count(&diagram, |e| e.line().is_some()), 4);
}

#[test]
fn edge_ids_and_their_properties_are_read() {
    let text = "flowchart LR\n    A e1@--> B\n    B e2@-.->|go| C\n    e1@{ animate: true }\n    e2@{ animation: fast }\n";
    let diagram = crate::parse_mermaid(text).unwrap();
    assert_eq!(count(&diagram, |e| e.line().is_some()), 2);
    assert_eq!(count(&diagram, |e| e.line().is_none()), 3);
    assert_eq!(by_text(&diagram, "go").line().map(|l| l.dashed), Some(true));
}

#[test]
fn link_style_numbers_count_invisible_links() {
    let flow = read::read("flowchart LR\n    A ~~~ B\n    B --> C\n    linkStyle 1 stroke:#ff3\n")
        .unwrap();
    assert_eq!(flow.edges.len(), 1);
    assert_eq!(
        flow.edges[0].style,
        [("stroke".to_string(), "#ff3".to_string())]
    );
}

#[test]
fn mermaid_lean_and_trapezoid_shapes_read_as_the_native_shapes() {
    let text = "flowchart TD\n    A@{ shape: lean-r, label: \"In\" }\n    B@{ shape: lean-l, label: \"Out\" }\n    C@{ shape: trap-t, label: \"Top\" }\n    D@{ shape: trap-b, label: \"Bottom\" }\n    E[/\"Slanted\"/]\n";
    let diagram = crate::parse_mermaid(text).unwrap();
    let shape_of = |text: &str| match &by_text(&diagram, text).kind {
        ElementKind::Shape { shape } => shape.clone(),
        _ => String::new(),
    };
    assert_eq!(shape_of("In"), "flow_parallelogram");
    assert_eq!(shape_of("Out"), "flow_parallelogram");
    assert_eq!(shape_of("Top"), "flow_trapezoid");
    assert_eq!(shape_of("Bottom"), "flow_trapezoid");
    assert_eq!(shape_of("Slanted"), "flow_parallelogram");
}

#[test]
fn a_parallelogram_is_written_in_mermaid_and_read_back() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Io");
    shape(&mut diagram, "flow_parallelogram", 0.0, 0.0, "Input");
    let text = crate::mermaid(&diagram);
    assert!(text.contains("[/Input/]"), "{text}");
    let again = crate::parse_mermaid(&text).unwrap();
    assert!(matches!(
        &by_text(&again, "Input").kind,
        ElementKind::Shape { shape } if shape == "flow_parallelogram"
    ));
}

#[test]
fn a_circle_grows_to_fit_its_label() {
    let empty = Diagram::new(DiagramKind::Flowchart, "Orders");
    let diagram = apply_flowchart("flowchart LR\n  A((Backorder))\n  B((Go))\n", &empty).unwrap();
    let long = by_text(&diagram, "Backorder");
    let short = by_text(&diagram, "Go");
    assert_eq!(long.bounds.w, long.bounds.h);
    assert!(long.bounds.w >= 70.0);
    assert!(short.bounds.w < long.bounds.w);
}
