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

fn paper_project() -> Project {
    let mut project = Project::new("Notas");
    let id = project.add_paper("Notas");
    if let Some(paper) = project.paper_mut(&id) {
        paper.push(cardinal_core::paper::BlockKind::paragraph("um"));
    }
    project
}

#[test]
fn a_project_of_papers_only_opens_its_first_paper_without_adding_a_model() {
    let doc = Document::from_project(1, paper_project());
    assert!(doc.project().models.is_empty());
    assert_eq!(doc.paper().map(|p| p.name.as_str()), Some("Notas"));
    assert_eq!(doc.title(), "Notas");
}

#[test]
fn undo_steps_back_through_the_open_paper_and_not_the_diagram() {
    let mut doc = opened();
    doc.edit("rename", |d| d.elements[0].text = "A2".into());
    doc.add_paper(Paper::new(ModelId::default(), "doc"));
    doc.edit_paper("add", |paper| {
        paper.push(cardinal_core::paper::BlockKind::paragraph("x"))
    });
    assert_eq!(doc.paper().map(|p| p.blocks.len()), Some(1));

    assert_eq!(doc.undo().as_deref(), Some("add"));
    assert_eq!(doc.paper().map(|p| p.blocks.len()), Some(0));
    assert_eq!(doc.diagram.elements[0].text, "A2");
    assert_eq!(doc.undo(), None);
    assert_eq!(doc.redo().as_deref(), Some("add"));
    assert_eq!(doc.paper().map(|p| p.blocks.len()), Some(1));
}

#[test]
fn typing_in_a_paper_becomes_one_step_when_recorded() {
    let mut doc = Document::from_project(1, paper_project());
    let before = doc.paper().unwrap().clone();
    let block = before.blocks[0].id;
    for text in ["um ", "um d", "um dois"] {
        doc.paper_live(|paper| cardinal_core::paper::edit::set_text(paper, block, text));
    }
    doc.record_paper("type", before);
    assert_eq!(doc.undo().as_deref(), Some("type"));
    assert_eq!(doc.paper().unwrap().blocks[0].kind.text(), Some("um"));
}

#[test]
fn switching_to_the_active_model_closes_the_open_paper() {
    let mut doc = opened();
    let model = doc.active_model.clone();
    let paper = doc.add_paper(Paper::new(ModelId::default(), "doc"));
    assert_eq!(doc.active_paper.as_ref(), Some(&paper));
    assert!(doc.switch_model(&model));
    assert!(doc.active_paper.is_none());
    assert!(!doc.switch_model(&model));
}

#[test]
fn the_last_item_of_a_project_cannot_be_removed() {
    let mut doc = Document::from_project(1, paper_project());
    let only = doc.active_paper.clone().unwrap();
    assert!(!doc.remove_paper(&only));
    let second = doc.add_paper(Paper::new(ModelId::default(), "two"));
    assert!(doc.remove_paper(&second));
    assert_eq!(doc.active_paper.as_ref(), Some(&only));
}

#[test]
fn a_project_of_one_presentation_opens_it() {
    let mut project = Project::new("Slides");
    project.add_presentation("Proposta");
    let doc = Document::from_project(1, project);
    assert_eq!(
        doc.presentation().map(|p| p.name.as_str()),
        Some("Proposta")
    );
    assert!(doc.project_ref().models.is_empty());
    assert_eq!(doc.title(), "Proposta");
}

#[test]
fn presentation_edits_undo_in_their_own_history() {
    use cardinal_core::presentation::{edit, SlideLayout};
    let mut doc = opened();
    let id = doc.add_presentation(Presentation::new(ModelId::default(), "p"));
    assert_eq!(doc.open_item(), &id);
    doc.edit_presentation("add", |p| edit::add_slide(p, 0, SlideLayout::Title));
    assert!(doc.dirty);
    assert!(doc.item_changed(&id));
    assert_eq!(doc.undo().as_deref(), Some("add"));
    assert_eq!(doc.presentation().map(|p| p.slides.len()), Some(0));
    assert_eq!(doc.diagram.elements.len(), 2);
}

#[test]
fn opening_a_paper_closes_the_presentation_and_back() {
    let mut doc = opened();
    let presentation = doc.add_presentation(Presentation::new(ModelId::default(), "p"));
    let paper = doc.add_paper(Paper::new(ModelId::default(), "doc"));
    assert!(doc.active_presentation.is_none());
    assert!(doc.open_presentation(&presentation));
    assert!(doc.active_paper.is_none());
    assert!(doc.remove_presentation(&presentation));
    assert!(doc.active_presentation.is_none());
    assert_eq!(doc.open_item(), &doc.active_model.clone());
    assert!(doc.project_ref().paper(&paper).is_some());
}

#[test]
fn the_tab_code_follows_the_open_paper_or_presentation() {
    let mut doc = opened();
    assert_eq!(doc.open_chip(), tr!("shell.chip.conceptual"));
    doc.add_paper(Paper::new(ModelId::default(), "doc"));
    assert_eq!(doc.open_chip(), tr!("shell.chip.paper"));
    doc.add_presentation(Presentation::new(ModelId::default(), "p"));
    assert_eq!(doc.open_chip(), tr!("shell.chip.presentation"));
}

#[test]
fn renaming_a_file_with_only_a_document_or_slides_renames_it() {
    let paper = Paper::new(ModelId("m1".into()), "old");
    let mut project = Project::new("old");
    project.papers.push(paper);
    let mut doc = Document::from_project(1, project);
    doc.rename("new".into());
    assert_eq!(doc.title(), "new");

    let mut project = Project::new("old");
    let id = ModelId("m1".into());
    project
        .presentations
        .push(cardinal_core::presentation::Presentation::new(id, "old"));
    let mut doc = Document::from_project(1, project);
    doc.rename("new".into());
    assert_eq!(doc.title(), "new");
}
