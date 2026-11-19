use super::*;
use cardinal_core::geom::Rect;
use cardinal_core::model::ElementKind;

fn rect() -> Rect {
    Rect {
        x: 0.0,
        y: 0.0,
        w: 10.0,
        h: 10.0,
    }
}

fn opened() -> Document {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "d");
    diagram.add(ElementKind::Entity, rect(), "A");
    diagram.add(ElementKind::Entity, rect(), "B");
    Document::new(1, diagram)
}

fn rename(project: &mut Project, id: u32, text: &str) {
    if let Some(e) = project.models[0].diagram.get_mut(ElementId(id)) {
        e.text = text.into();
    }
}

#[test]
fn merging_disk_changes_without_conflicts_keeps_both_and_stays_unsaved() {
    let mut doc = opened();
    let mut theirs = doc.project();
    rename(&mut theirs, 2, "B-disk");
    doc.edit("rename", |d| d.elements[0].text = "A-mine".into());
    doc.merge_disk("merge", theirs.clone());
    assert!(doc.conflicts.is_none());
    assert!(doc.dirty);
    assert_eq!(doc.diagram.elements[0].text, "A-mine");
    assert_eq!(doc.diagram.elements[1].text, "B-disk");
    assert_eq!(doc.base, theirs);
}

#[test]
fn merging_disk_changes_is_one_undo_step() {
    let mut doc = opened();
    let mut theirs = doc.project();
    rename(&mut theirs, 2, "B-disk");
    doc.edit("rename", |d| d.elements[0].text = "A-mine".into());
    doc.merge_disk("merge", theirs);
    assert_eq!(doc.undo().as_deref(), Some("merge"));
    assert_eq!(doc.diagram.elements[1].text, "B");
    assert_eq!(doc.diagram.elements[0].text, "A-mine");
}

#[test]
fn a_conflict_keeps_my_value_and_taking_the_disk_side_swaps_it() {
    let mut doc = opened();
    let mut theirs = doc.project();
    rename(&mut theirs, 1, "A-disk");
    doc.edit("rename", |d| d.elements[0].text = "A-mine".into());
    doc.merge_disk("merge", theirs.clone());
    let conflicts = doc.conflicts.as_ref().unwrap();
    assert_eq!(conflicts.count, 1);
    assert_eq!(conflicts.elements, [ElementId(1)]);
    assert_eq!(doc.diagram.elements[0].text, "A-mine");
    doc.select_conflicts();
    assert_eq!(doc.selection, [ElementId(1)]);
    doc.take_disk_side("use disk");
    assert!(doc.conflicts.is_none());
    assert_eq!(doc.diagram.elements[0].text, "A-disk");
    assert!(!doc.dirty);
}

#[test]
fn a_conflict_lists_its_place_for_the_host_notice() {
    let mut doc = opened();
    let mut theirs = doc.project();
    theirs.models[0]
        .diagram
        .elements
        .retain(|e| e.id != ElementId(1));
    doc.edit("rename", |d| d.elements[0].text = "A-mine".into());
    doc.merge_disk("merge", theirs);
    let notices = cardinal_core::bridge::conflict_notices(&doc.conflicts.as_ref().unwrap().places);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].kind, "deleted-vs-changed");
    assert_eq!(notices[0].id, Some(1));
    assert_eq!(doc.diagram.elements[0].text, "A-mine");
}

#[test]
fn a_merge_equal_to_the_file_leaves_the_document_clean() {
    let mut doc = opened();
    let mut theirs = doc.project();
    rename(&mut theirs, 1, "A2");
    doc.edit("rename", |d| d.elements[0].text = "A2".into());
    doc.merge_disk("merge", theirs);
    assert!(!doc.dirty);
}
