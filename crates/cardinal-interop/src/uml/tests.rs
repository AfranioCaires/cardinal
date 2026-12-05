use cardinal_core::edit::{connect_shapes, create_shape};
use cardinal_core::uml::{set_message_height, Relation};
use cardinal_core::{shapes, Diagram, DiagramKind, ElementId, Point};

fn shape(diagram: &mut Diagram, id: &str, x: f32, y: f32, text: &str) -> ElementId {
    let element_id = create_shape(diagram, shapes::def(id).unwrap(), Point::new(x, y));
    diagram.get_mut(element_id).unwrap().text = text.into();
    element_id
}

fn link(diagram: &mut Diagram, from: ElementId, to: ElementId, relation: Relation) -> ElementId {
    let element_id = connect_shapes(diagram, from, to).unwrap()[0];
    relation.apply(diagram.get_mut(element_id).unwrap());
    element_id
}

#[test]
fn class_diagram_exports_members_and_relationships() {
    let mut diagram = Diagram::new(DiagramKind::Class, "");
    let shape_ = shape(
        &mut diagram,
        "uml_class",
        100.0,
        100.0,
        "«abstract»\nShape\n--\n- name: String\n--\n+ area(): Float",
    );
    let circle = shape(
        &mut diagram,
        "uml_class",
        100.0,
        300.0,
        "Circle\n--\n- r: Float",
    );
    let canvas = shape(&mut diagram, "uml_class", 400.0, 100.0, "Canvas");
    link(&mut diagram, circle, shape_, Relation::Generalization);
    let owns = link(&mut diagram, shape_, canvas, Relation::Composition);
    let line = diagram.get_mut(owns).unwrap().line_mut().unwrap();
    line.a.label = "0..*".into();
    line.line_end.label = "1".into();

    let mermaid = super::mermaid(&diagram).unwrap();
    assert!(mermaid.starts_with("classDiagram\n"), "{mermaid}");
    assert!(mermaid.contains("    <<abstract>> Shape\n"), "{mermaid}");
    assert!(
        mermaid.contains("    Shape : + area(): Float\n"),
        "{mermaid}"
    );
    assert!(mermaid.contains("Shape <|-- Circle\n"), "{mermaid}");
    assert!(
        mermaid.contains("Canvas \"1\" *-- \"0..*\" Shape\n"),
        "{mermaid}"
    );

    let text = super::plantuml(&diagram).unwrap();
    assert!(
        text.contains(
            "abstract class \"Shape\" as Shape {\n  - name: String\n  --\n  + area(): Float\n}\n"
        ),
        "{text}"
    );
    assert!(text.ends_with("@enduml\n"), "{text}");
}

#[test]
fn use_cases_are_grouped_by_system_and_include_is_labelled() {
    let mut diagram = Diagram::new(DiagramKind::UseCase, "");
    shape(&mut diagram, "uml_system", 400.0, 200.0, "Shop");
    let actor = shape(&mut diagram, "uml_actor", 50.0, 200.0, "Customer");
    let buy = shape(&mut diagram, "uml_use_case", 400.0, 150.0, "Buy");
    let pay = shape(&mut diagram, "uml_use_case", 400.0, 280.0, "Pay");
    link(&mut diagram, actor, buy, Relation::Association);
    link(&mut diagram, buy, pay, Relation::Include);

    let text = super::plantuml(&diagram).unwrap();
    assert!(text.contains("actor \"Customer\" as Customer\n"), "{text}");
    assert!(
        text.contains(
            "rectangle \"Shop\" {\n  usecase \"Buy\" as Buy\n  usecase \"Pay\" as Pay\n}\n"
        ),
        "{text}"
    );
    assert!(text.contains("Customer -- Buy\n"), "{text}");
    assert!(text.contains("Buy ..> Pay : <<include>>\n"), "{text}");
    let text = super::mermaid(&diagram).unwrap();
    assert!(
        text.starts_with("usecase-beta\nsystemBoundary Shop\n  Buy\n  Pay\nend\nactor Customer\n"),
        "{text}"
    );
    assert!(text.contains("Customer -- Buy\n"), "{text}");
    assert!(text.contains("Buy ..> : include Pay\n"), "{text}");
}

#[test]
fn sequence_steps_follow_height_and_fragments_wrap_them() {
    let mut diagram = Diagram::new(DiagramKind::Sequence, "");
    shape(&mut diagram, "uml_fragment", 250.0, 300.0, "loop retry");
    let client = shape(&mut diagram, "uml_lifeline", 100.0, 250.0, ":Client");
    let server = shape(&mut diagram, "uml_lifeline", 400.0, 250.0, ":Server");
    let messages = [
        (server, client, Relation::Reply, 320.0, "ok"),
        (client, server, Relation::SyncMessage, 150.0, "get()"),
    ];
    for (from, to, relation, y, text) in messages {
        let element_id = link(&mut diagram, from, to, relation);
        let element = diagram.get_mut(element_id).unwrap();
        element.text = text.into();
        set_message_height(element, y);
    }

    let mermaid = super::mermaid(&diagram).unwrap();
    let get = mermaid.find("Client->>Server: get()").expect(&mermaid);
    let open = mermaid.find("loop retry").expect(&mermaid);
    let reply = mermaid.find("Server-->>Client: ok").expect(&mermaid);
    assert!(get < open && open < reply, "{mermaid}");
    assert!(
        mermaid.contains("participant Client as :Client\n"),
        "{mermaid}"
    );

    let text = super::plantuml(&diagram).unwrap();
    assert!(
        text.contains("Client -> Server : get()\nloop retry\nServer --> Client : ok\nend\n"),
        "{text}"
    );
}

#[test]
fn state_machine_uses_terminal_markers() {
    let mut diagram = Diagram::new(DiagramKind::State, "");
    let start = shape(&mut diagram, "uml_initial_state", 0.0, 0.0, "");
    let idle = shape(&mut diagram, "uml_state", 100.0, 0.0, "Idle");
    let end = shape(&mut diagram, "uml_final_state", 300.0, 0.0, "");
    link(&mut diagram, start, idle, Relation::Transition);
    let go = link(&mut diagram, idle, end, Relation::Transition);
    diagram.get_mut(go).unwrap().text = "stop".into();

    let text = super::mermaid(&diagram).unwrap();
    assert!(text.contains("    state \"Idle\" as Idle\n"), "{text}");
    assert!(text.contains("    [*] --> Idle\n"), "{text}");
    assert!(text.contains("    Idle --> [*] : stop\n"), "{text}");
    assert_eq!(
        super::plantuml(&diagram).unwrap().lines().next(),
        Some("@startuml")
    );
}
