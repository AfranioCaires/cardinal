use cardinal_core::edit::{connect_shapes, create_shape};
use cardinal_core::uml::{set_message_height, Relation};
use cardinal_core::{shapes, Diagram, DiagramKind, ElementId, Point};

fn shape(d: &mut Diagram, id: &str, x: f32, y: f32, text: &str) -> ElementId {
    let e = create_shape(d, shapes::def(id).unwrap(), Point::new(x, y));
    d.get_mut(e).unwrap().text = text.into();
    e
}

fn link(d: &mut Diagram, a: ElementId, b: ElementId, r: Relation) -> ElementId {
    let l = connect_shapes(d, a, b).unwrap()[0];
    r.apply(d.get_mut(l).unwrap());
    l
}

#[test]
fn class_diagram_exports_members_and_relationships() {
    let mut d = Diagram::new(DiagramKind::Class, "");
    let shape_ = shape(
        &mut d,
        "uml_class",
        100.0,
        100.0,
        "«abstract»\nShape\n--\n- name: String\n--\n+ area(): Float",
    );
    let circle = shape(&mut d, "uml_class", 100.0, 300.0, "Circle\n--\n- r: Float");
    let canvas = shape(&mut d, "uml_class", 400.0, 100.0, "Canvas");
    link(&mut d, circle, shape_, Relation::Generalization);
    let owns = link(&mut d, shape_, canvas, Relation::Composition);
    let l = d.get_mut(owns).unwrap().line_mut().unwrap();
    l.a.label = "0..*".into();
    l.b.label = "1".into();

    let m = super::mermaid(&d).unwrap();
    assert!(m.starts_with("classDiagram\n"), "{m}");
    assert!(m.contains("    <<abstract>> Shape\n"), "{m}");
    assert!(m.contains("    Shape : + area(): Float\n"), "{m}");
    assert!(m.contains("Shape <|-- Circle\n"), "{m}");
    assert!(m.contains("Canvas \"1\" *-- \"0..*\" Shape\n"), "{m}");

    let p = super::plantuml(&d).unwrap();
    assert!(
        p.contains(
            "abstract class \"Shape\" as Shape {\n  - name: String\n  --\n  + area(): Float\n}\n"
        ),
        "{p}"
    );
    assert!(p.ends_with("@enduml\n"), "{p}");
}

#[test]
fn use_cases_are_grouped_by_system_and_include_is_labelled() {
    let mut d = Diagram::new(DiagramKind::UseCase, "");
    shape(&mut d, "uml_system", 400.0, 200.0, "Shop");
    let actor = shape(&mut d, "uml_actor", 50.0, 200.0, "Customer");
    let buy = shape(&mut d, "uml_use_case", 400.0, 150.0, "Buy");
    let pay = shape(&mut d, "uml_use_case", 400.0, 280.0, "Pay");
    link(&mut d, actor, buy, Relation::Association);
    link(&mut d, buy, pay, Relation::Include);

    let p = super::plantuml(&d).unwrap();
    assert!(p.contains("actor \"Customer\" as Customer\n"), "{p}");
    assert!(
        p.contains("rectangle \"Shop\" {\n  usecase \"Buy\" as Buy\n  usecase \"Pay\" as Pay\n}\n"),
        "{p}"
    );
    assert!(p.contains("Customer -- Buy\n"), "{p}");
    assert!(p.contains("Buy ..> Pay : <<include>>\n"), "{p}");
    assert!(super::mermaid(&d).is_none());
}

#[test]
fn sequence_steps_follow_height_and_fragments_wrap_them() {
    let mut d = Diagram::new(DiagramKind::Sequence, "");
    shape(&mut d, "uml_fragment", 250.0, 300.0, "loop retry");
    let client = shape(&mut d, "uml_lifeline", 100.0, 250.0, ":Client");
    let server = shape(&mut d, "uml_lifeline", 400.0, 250.0, ":Server");
    let messages = [
        (server, client, Relation::Reply, 320.0, "ok"),
        (client, server, Relation::SyncMessage, 150.0, "get()"),
    ];
    for (a, b, r, y, text) in messages {
        let l = link(&mut d, a, b, r);
        let e = d.get_mut(l).unwrap();
        e.text = text.into();
        set_message_height(e, y);
    }

    let m = super::mermaid(&d).unwrap();
    let get = m.find("Client->>Server: get()").expect(&m);
    let open = m.find("loop retry").expect(&m);
    let reply = m.find("Server-->>Client: ok").expect(&m);
    assert!(get < open && open < reply, "{m}");
    assert!(m.contains("participant Client as :Client\n"), "{m}");

    let p = super::plantuml(&d).unwrap();
    assert!(
        p.contains("Client -> Server : get()\nloop retry\nServer --> Client : ok\nend\n"),
        "{p}"
    );
}

#[test]
fn state_machine_uses_terminal_markers() {
    let mut d = Diagram::new(DiagramKind::State, "");
    let start = shape(&mut d, "uml_initial_state", 0.0, 0.0, "");
    let idle = shape(&mut d, "uml_state", 100.0, 0.0, "Idle");
    let end = shape(&mut d, "uml_final_state", 300.0, 0.0, "");
    link(&mut d, start, idle, Relation::Transition);
    let go = link(&mut d, idle, end, Relation::Transition);
    d.get_mut(go).unwrap().text = "stop".into();

    let m = super::mermaid(&d).unwrap();
    assert!(m.contains("    state \"Idle\" as Idle\n"), "{m}");
    assert!(m.contains("    [*] --> Idle\n"), "{m}");
    assert!(m.contains("    Idle --> [*] : stop\n"), "{m}");
    assert_eq!(
        super::plantuml(&d).unwrap().lines().next(),
        Some("@startuml")
    );
}
