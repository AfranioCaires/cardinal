use cardinal_core::project::Project;
use cardinal_core::{edit, DiagramKind, Point};

use super::*;

fn flowchart() -> (Document, ElementId, ElementId) {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "Pedidos");
    let process = cardinal_core::shapes::def("flow_process").unwrap();
    let from = edit::create_shape(&mut diagram, process, Point::new(0.0, 0.0));
    let to = edit::create_shape(&mut diagram, process, Point::new(300.0, 0.0));
    diagram.get_mut(from).unwrap().text = "Conferir".into();
    diagram.get_mut(to).unwrap().text = "Enviar".into();
    edit::connect(&mut diagram, from, to).unwrap();
    let doc = Document::from_project(1, Project::single(diagram));
    (doc, from, to)
}

#[test]
fn a_view_is_named_after_its_first_two_members_and_shown() {
    let (mut doc, from, to) = flowchart();
    assert_eq!(add_view(&mut doc), None);
    doc.select(vec![from, to]);
    assert_eq!(add_view(&mut doc).as_deref(), Some("Conferir, Enviar…"));
    let views = &doc.project_ref().models[0].views;
    assert_eq!(views.len(), 1);
    assert_eq!(doc.view.as_deref(), Some("v1"));
    assert_eq!(expand(&doc.diagram, &[from, to]).len(), 3);
}

#[test]
fn turning_wraps_and_straightening_resets() {
    let (mut doc, from, _) = flowchart();
    let ids = turnable(&doc.diagram, &[from]);
    assert_eq!(ids, vec![from]);
    rotate(&mut doc.diagram, &ids, Some(-90.0));
    assert_eq!(doc.diagram.get(from).unwrap().rotation, 270.0);
    rotate(&mut doc.diagram, &ids, None);
    assert_eq!(doc.diagram.get(from).unwrap().rotation, 0.0);
}

#[test]
fn a_container_adopts_the_shapes_inside_it() {
    let (mut doc, from, _) = flowchart();
    let big = edit::create_shape(
        &mut doc.diagram,
        cardinal_core::shapes::def("flow_process").unwrap(),
        Point::new(0.0, 0.0),
    );
    doc.diagram.get_mut(big).unwrap().bounds = cardinal_core::Rect::new(-50.0, -50.0, 250.0, 200.0);
    assert_eq!(container(&doc.diagram, big), Some(false));
    set_container(&mut doc.diagram, &[big], true);
    assert_eq!(container(&doc.diagram, big), Some(true));
    assert_eq!(doc.diagram.get(from).unwrap().owner, Some(big));
    set_container(&mut doc.diagram, &[big], false);
    assert_eq!(doc.diagram.get(from).unwrap().owner, None);
}

#[test]
fn the_inspector_lists_neighbours_and_counts() {
    let (doc, from, to) = flowchart();
    let linked = linked_to(&doc.diagram, from);
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].0, to);
    assert!(linked[0].1.ends_with("Enviar"));
    let counts = count_summary(&doc.diagram);
    assert_eq!(counts.iter().map(|c| c.1).sum::<usize>(), 2);
}

#[test]
fn organizing_part_keeps_the_group_where_it_was() {
    let (mut doc, from, to) = flowchart();
    assert_eq!(top_boxes(&doc.diagram, &[from, to]), 2);
    let left = doc.diagram.get(from).unwrap().bounds.x;
    organize_part(&mut doc.diagram, &[from, to]);
    let bounds = |id| layout::drawn_bounds(doc.diagram.get(id).unwrap());
    assert!(bounds(from).x.min(bounds(to).x) >= left - 1.0);
}
