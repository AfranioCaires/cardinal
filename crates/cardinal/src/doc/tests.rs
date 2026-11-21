use super::*;
use cardinal_core::disk::{decide, Action};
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
    doc.merge_disk("merge", theirs.clone()).unwrap();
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
    doc.merge_disk("merge", theirs).unwrap();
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
    doc.merge_disk("merge", theirs.clone()).unwrap();
    let conflicts = doc.conflicts.as_ref().unwrap();
    assert_eq!(conflicts.count, 1);
    assert_eq!(conflicts.elements, [ElementId(1)]);
    assert_eq!(doc.diagram.elements[0].text, "A-mine");
    doc.select_conflicts();
    assert_eq!(doc.selection, [ElementId(1)]);
    doc.take_disk_side("use disk").unwrap();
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
    doc.merge_disk("merge", theirs).unwrap();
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
    doc.merge_disk("merge", theirs).unwrap();
    assert!(!doc.dirty);
}

/// Mirrors what the embedded editor does on `external-change`, which only builds for the web: the file's text is read,
/// `decide` picks the merge for a document with unsaved edits, and the conflicts become the `merge-notice` list.
fn external_change(doc: &mut Document, file_text: &str) -> Vec<(&'static str, Option<u32>)> {
    let theirs = cardinal_core::format::read(file_text).unwrap();
    assert_eq!(decide(true, true, doc.dirty), Action::Merge);
    doc.merge_disk("merge", theirs).unwrap();
    let notices = doc
        .conflicts
        .as_ref()
        .map(|conflicts| cardinal_core::bridge::conflict_notices(&conflicts.places))
        .unwrap_or_default();
    notices
        .into_iter()
        .map(|notice| (notice.kind, notice.id))
        .collect()
}

fn with_four_entities() -> Document {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "d");
    for name in ["A", "B", "C", "D"] {
        diagram.add(ElementKind::Entity, rect(), name);
    }
    Document::new(1, diagram)
}

fn text_of(doc: &Document, id: u32) -> Option<&str> {
    doc.diagram
        .elements
        .iter()
        .find(|e| e.id == ElementId(id))
        .map(|e| e.text.as_str())
}

#[test]
fn an_agent_rewrite_arriving_over_unsaved_edits_keeps_the_user_text_and_reports_each_conflict() {
    let mut doc = with_four_entities();
    let mut agent_file = doc.project();
    rename(&mut agent_file, 2, "B-agent");
    rename(&mut agent_file, 3, "C-agent");
    rename(&mut agent_file, 4, "D-agent");
    let agent_text = cardinal_core::format::write(&agent_file).unwrap();

    doc.edit("edit", |d| {
        d.elements[0].text = "A-user".into();
        d.elements[2].text = "C-user".into();
        d.elements.retain(|e| e.id != ElementId(4));
    });
    let notices = external_change(&mut doc, &agent_text);

    assert_eq!(text_of(&doc, 1), Some("A-user"));
    assert_eq!(text_of(&doc, 2), Some("B-agent"));
    assert_eq!(text_of(&doc, 3), Some("C-user"));
    assert_eq!(text_of(&doc, 4), Some("D-agent"));
    assert_eq!(
        notices,
        [("both-changed", Some(3)), ("deleted-vs-changed", Some(4))]
    );
    assert!(doc.dirty);
    assert_eq!(doc.base, agent_file);
}

#[test]
fn an_agent_edit_to_a_different_element_merges_without_a_notice() {
    let mut doc = with_four_entities();
    let mut agent_file = doc.project();
    rename(&mut agent_file, 2, "B-agent");
    let agent_text = cardinal_core::format::write(&agent_file).unwrap();

    doc.edit("edit", |d| d.elements[0].text = "A-user".into());
    let notices = external_change(&mut doc, &agent_text);

    assert!(notices.is_empty());
    assert!(doc.conflicts.is_none());
    assert_eq!(text_of(&doc, 1), Some("A-user"));
    assert_eq!(text_of(&doc, 2), Some("B-agent"));
    assert!(doc.dirty);
}

#[test]
fn the_user_can_still_take_the_agent_side_after_the_notice() {
    let mut doc = with_four_entities();
    let mut agent_file = doc.project();
    rename(&mut agent_file, 3, "C-agent");
    let agent_text = cardinal_core::format::write(&agent_file).unwrap();

    doc.edit("edit", |d| d.elements[2].text = "C-user".into());
    external_change(&mut doc, &agent_text);
    assert_eq!(text_of(&doc, 3), Some("C-user"));
    doc.take_disk_side("use disk").unwrap();

    assert_eq!(text_of(&doc, 3), Some("C-agent"));
    assert!(!doc.dirty);
}
