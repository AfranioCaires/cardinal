// Test helpers may panic: a failed test should point at the line that broke.
#![allow(clippy::expect_used)]

use cardinal_core::describe::{alt_text, outline};
use cardinal_core::edit::{self, create_shape};
use cardinal_core::shapes;
use cardinal_core::{Diagram, DiagramKind, ElementId, ElementKind, Point, Rect};

fn shape(diagram: &mut Diagram, id: &str, text: &str, y: f32) -> ElementId {
    let def = shapes::def(id).expect("known shape");
    let element = create_shape(diagram, def, Point::new(0.0, y));
    diagram
        .get_mut(element)
        .expect("created")
        .set_text(text.into());
    element
}

fn link(diagram: &mut Diagram, from: ElementId, to: ElementId) -> ElementId {
    let created = (diagram.kind.spec().connect)(diagram, from, to).expect("linked");
    *created.first().expect("a line")
}

fn flowchart() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Login");
    let start = shape(&mut diagram, "flow_terminator", "Start", 0.0);
    // Placed out of flow order: reading order follows the lines.
    let end = shape(&mut diagram, "flow_terminator", "End", 100.0);
    let ask = shape(&mut diagram, "flow_process", "Ask password", 200.0);
    let check = shape(&mut diagram, "flow_decision", "Valid?", 300.0);
    link(&mut diagram, start, ask);
    link(&mut diagram, ask, check);
    let yes = link(&mut diagram, check, end);
    diagram.get_mut(yes).expect("line").text = "yes".into();
    diagram
}

#[test]
fn a_flowchart_counts_steps_and_decisions_from_start_to_end() {
    assert_eq!(
        alt_text(&flowchart()),
        "Flowchart with 3 steps, 1 decision, from 'Start' to 'End'"
    );
}

#[test]
fn a_flowchart_outline_reads_along_the_flow_with_both_directions() {
    let text = outline(&flowchart()).to_markdown();
    let order: Vec<usize> = ["- Start", "- Ask password", "- Valid?", "- End"]
        .iter()
        .map(|name| text.find(name).expect("listed"))
        .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{text}");
    assert!(text.contains("  - Goes to End: yes\n"), "{text}");
    assert!(text.contains("  - Comes from Valid?: yes\n"), "{text}");
}

#[test]
fn a_logical_model_counts_tables_and_foreign_keys_and_lists_columns() {
    let mut diagram = Diagram::new(DiagramKind::Logical, "Store");
    let mut table = |name: &str, x: f32| {
        let id = edit::create(
            &mut diagram,
            ElementKind::Table(Default::default()),
            Point::new(x, 0.0),
        );
        diagram.get_mut(id).expect("created").text = name.into();
        edit::add_field(&mut diagram, id, true, false).expect("key");
        id
    };
    let customer = table("Customer", 0.0);
    let order = table("Order", 400.0);
    link(&mut diagram, customer, order);
    assert_eq!(
        alt_text(&diagram),
        "Logical model with 2 tables and 1 foreign key"
    );
    let text = outline(&diagram).to_text();
    assert!(text.contains("primary key"), "{text}");
    assert!(text.contains("foreign key"), "{text}");
    assert!(text.contains("Goes to "), "{text}");
}

#[test]
fn a_conceptual_model_links_relationships_to_entities_with_cardinalities() {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "Store");
    let mut entity =
        |name: &str, x: f32| diagram.add(ElementKind::Entity, Rect::new(x, 0.0, 120.0, 60.0), name);
    let customer = entity("Customer", 0.0);
    let order = entity("Order", 400.0);
    (diagram.kind.spec().connect)(&mut diagram, customer, order).expect("linked");
    edit::add_attribute(&mut diagram, customer, "Email");
    assert_eq!(
        alt_text(&diagram),
        "Conceptual model with 2 entities and 1 relationship"
    );
    let text = outline(&diagram).to_text();
    assert!(text.contains("  - Email"), "{text}");
    assert!(text.contains("Goes to Customer: ("), "{text}");
}

#[test]
fn a_mind_map_outline_is_nested_under_its_central_topic() {
    let mut diagram = Diagram::new(DiagramKind::MindMap, "Trip");
    let root = shape(&mut diagram, "mind_root", "Trip", 0.0);
    let food = cardinal_core::mind::add_topic(&mut diagram, root).expect("topic");
    diagram.get_mut(food).expect("topic").text = "Food".into();
    let fruit = cardinal_core::mind::add_topic(&mut diagram, food).expect("topic");
    diagram.get_mut(fruit).expect("topic").text = "Fruit".into();
    assert_eq!(
        alt_text(&diagram),
        "Mind map with 3 items, 3 levels, starting at 'Trip'"
    );
    let text = outline(&diagram).to_text();
    assert!(text.starts_with("- Trip"), "{text}");
    assert!(text.contains("\n    - Fruit"), "{text}");
}

#[test]
fn a_sequence_diagram_numbers_its_messages_from_top_to_bottom() {
    let mut diagram = Diagram::new(DiagramKind::Sequence, "Call");
    let lifeline = |diagram: &mut Diagram, name: &str, x: f32| {
        let def = shapes::def("uml_lifeline").expect("lifeline");
        let id = create_shape(diagram, def, Point::new(x, 0.0));
        diagram.get_mut(id).expect("created").text = name.into();
        diagram.get_mut(id).expect("created").bounds.h = 400.0;
        id
    };
    let client = lifeline(&mut diagram, "Client", 0.0);
    let server = lifeline(&mut diagram, "Server", 300.0);
    let reply = link(&mut diagram, server, client);
    let request = link(&mut diagram, client, server);
    for (line, y, text) in [(reply, 200.0, "200 OK"), (request, 100.0, "GET /")] {
        let element = diagram.get_mut(line).expect("line");
        element.text = text.into();
        cardinal_core::uml::set_message_height(element, y);
    }
    assert_eq!(
        alt_text(&diagram),
        "Sequence diagram with 2 participants and 2 messages"
    );
    let text = outline(&diagram).to_text();
    assert!(text.contains("1. Client to Server: GET /"), "{text}");
    assert!(text.contains("2. Server to Client: 200 OK"), "{text}");
}

#[test]
fn a_bpmn_outline_groups_steps_under_their_pool() {
    let mut diagram = Diagram::new(DiagramKind::Bpmn, "Order");
    let pool = shape(&mut diagram, "bpmn_pool", "Shop", 0.0);
    let start = shape(&mut diagram, "bpmn_start", "Order received", 20.0);
    let task = shape(&mut diagram, "bpmn_task", "Pack", 20.0);
    for id in [start, task] {
        diagram.get_mut(id).expect("created").owner = Some(pool);
    }
    link(&mut diagram, start, task);
    let outline = outline(&diagram);
    assert_eq!(outline.sections.len(), 1);
    assert_eq!(outline.sections[0].title, "Shop");
    assert_eq!(outline.sections[0].items.len(), 2);
}

#[test]
fn an_empty_diagram_says_it_has_no_elements() {
    let diagram = Diagram::new(DiagramKind::Flowchart, "");
    assert_eq!(alt_text(&diagram), "Flowchart without elements");
    assert!(outline(&diagram).sections.is_empty());
}
