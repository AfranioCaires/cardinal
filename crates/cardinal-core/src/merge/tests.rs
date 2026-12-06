use super::*;
use crate::geom::Rect;
use crate::model::{Diagram, DiagramKind, ElementKind};

fn rect(x: f32) -> Rect {
    Rect {
        x,
        y: 0.0,
        w: 10.0,
        h: 10.0,
    }
}

fn merge3(base: &Project, mine: &Project, theirs: &Project) -> MergeOutcome {
    super::merge3(base, mine, theirs).unwrap()
}

fn merge3_preferring(
    base: &Project,
    mine: &Project,
    theirs: &Project,
    prefer: Prefer,
) -> MergeOutcome {
    super::merge3_preferring(base, mine, theirs, prefer).unwrap()
}

fn base_project() -> Project {
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "d");
    diagram.add(ElementKind::Entity, rect(0.0), "A");
    diagram.add(ElementKind::Entity, rect(20.0), "B");
    diagram.add(ElementKind::Entity, rect(40.0), "C");
    Project::single(diagram)
}

fn diagram_of(project: &mut Project) -> &mut Diagram {
    &mut project.models[0].diagram
}

fn element(project: &mut Project, id: u32) -> &mut Element {
    diagram_of(project)
        .elements
        .iter_mut()
        .find(|e| e.id == ElementId(id))
        .unwrap()
}

fn texts(project: &Project) -> Vec<String> {
    project.models[0]
        .diagram
        .elements
        .iter()
        .map(|e| e.text.clone())
        .collect()
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_change_on_one_side_only_is_taken() {
    let base = base_project();
    let mut theirs = base.clone();
    element(&mut theirs, 2).text = "B2".into();
    assert_eq!(merge3(&base, &base, &theirs).merged, theirs);
    let mut mine = base.clone();
    element(&mut mine, 1).text = "A2".into();
    let outcome = merge3(&base, &mine, &base);
    assert_eq!(outcome.merged, mine);
    assert!(outcome.conflicts.is_empty());
}

#[test]
fn changes_to_different_elements_are_both_kept() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    element(&mut mine, 1).text = "A2".into();
    element(&mut theirs, 2).text = "B2".into();
    let outcome = merge3(&base, &mine, &theirs);
    assert!(outcome.conflicts.is_empty());
    assert_eq!(texts(&outcome.merged), strings(&["A2", "B2", "C"]));
}

#[test]
fn different_fields_of_one_element_are_joined() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    element(&mut mine, 1).text = "A2".into();
    element(&mut theirs, 1).bounds = rect(99.0);
    let outcome = merge3(&base, &mine, &theirs);
    assert!(outcome.conflicts.is_empty());
    let merged = outcome.merged.models[0].diagram.get(ElementId(1)).unwrap();
    assert_eq!(merged.text, "A2");
    assert_eq!(merged.bounds, rect(99.0));
}

#[test]
fn the_same_field_changed_differently_is_a_conflict_that_keeps_mine() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    element(&mut mine, 1).text = "mine".into();
    element(&mut theirs, 1).text = "theirs".into();
    let outcome = merge3(&base, &mine, &theirs);
    assert_eq!(texts(&outcome.merged)[0], "mine");
    assert_eq!(outcome.conflicts.len(), 1);
    assert_eq!(outcome.conflicts[0].place, Place::Element(ElementId(1)));
    assert_eq!(outcome.conflicts[0].fields, ["text"]);
    let model = outcome.merged.models[0].id.clone();
    assert_eq!(outcome.conflicting_elements(&model), [ElementId(1)]);
    let taken = merge3_preferring(&base, &mine, &theirs, Prefer::Theirs);
    assert_eq!(texts(&taken.merged)[0], "theirs");
}

#[test]
fn the_same_change_on_both_sides_is_not_a_conflict() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    element(&mut mine, 1).text = "same".into();
    element(&mut theirs, 1).text = "same".into();
    element(&mut theirs, 2).text = "B2".into();
    let outcome = merge3(&base, &mine, &theirs);
    assert!(outcome.conflicts.is_empty());
    assert_eq!(texts(&outcome.merged), strings(&["same", "B2", "C"]));
}

#[test]
fn extra_keys_are_merged_one_by_one() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    element(&mut mine, 1).extra.insert("one".into(), "1".into());
    element(&mut theirs, 1)
        .extra
        .insert("two".into(), "2".into());
    diagram_of(&mut mine).extra.insert("k".into(), "m".into());
    diagram_of(&mut theirs).extra.insert("k".into(), "t".into());
    let outcome = merge3(&base, &mine, &theirs);
    let merged = outcome.merged.models[0].diagram.get(ElementId(1)).unwrap();
    assert_eq!(merged.extra.len(), 2);
    assert_eq!(outcome.conflicts.len(), 1);
    assert_eq!(outcome.conflicts[0].place, Place::Diagram);
    assert_eq!(outcome.conflicts[0].fields, ["extra.k"]);
    assert_eq!(outcome.merged.models[0].diagram.extra["k"], "m");
}

#[test]
fn diagram_and_project_properties_follow_the_field_rule() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    diagram_of(&mut mine).notes = "mine".into();
    diagram_of(&mut theirs).name = "renamed".into();
    mine.author = "me".into();
    theirs.author = "them".into();
    let outcome = merge3(&base, &mine, &theirs);
    let diagram = &outcome.merged.models[0].diagram;
    assert_eq!(diagram.notes, "mine");
    assert_eq!(diagram.name, "renamed");
    assert_eq!(outcome.merged.author, "me");
    assert_eq!(outcome.conflicts.len(), 1);
    assert_eq!(outcome.conflicts[0].place, Place::Project);
}

#[test]
fn elements_added_on_one_side_enter() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    diagram_of(&mut mine).add(ElementKind::Entity, rect(0.0), "mine-new");
    diagram_of(&mut theirs).add(ElementKind::Entity, rect(0.0), "theirs-new");
    let outcome = merge3(&base, &mine, &theirs);
    assert!(outcome.conflicts.is_empty());
    assert_eq!(texts(&outcome.merged).len(), 5);
}

#[test]
fn elements_added_on_both_sides_with_the_same_id_get_a_new_id_for_theirs() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    diagram_of(&mut mine).add(ElementKind::Entity, rect(0.0), "mine-new");
    let id = diagram_of(&mut theirs).add(ElementKind::Entity, rect(0.0), "theirs-new");
    let child = diagram_of(&mut theirs).add(ElementKind::Text, rect(0.0), "child");
    element(&mut theirs, child.0).parent = Some(id);
    let outcome = merge3(&base, &mine, &theirs);
    assert!(outcome.conflicts.is_empty());
    let diagram = &outcome.merged.models[0].diagram;
    assert_eq!(diagram.elements.len(), 6);
    let theirs_new = diagram
        .elements
        .iter()
        .find(|e| e.text == "theirs-new")
        .unwrap();
    let theirs_child = diagram.elements.iter().find(|e| e.text == "child").unwrap();
    assert_ne!(theirs_new.id, ElementId(4));
    assert_eq!(theirs_child.parent, Some(theirs_new.id));
}

#[test]
fn a_removal_against_an_untouched_element_is_taken() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    diagram_of(&mut theirs).remove(&[ElementId(2)]);
    element(&mut mine, 1).text = "A2".into();
    let outcome = merge3(&base, &mine, &theirs);
    assert!(outcome.conflicts.is_empty());
    assert_eq!(texts(&outcome.merged), strings(&["A2", "C"]));
    let outcome = merge3(&base, &theirs, &mine);
    assert_eq!(texts(&outcome.merged), strings(&["A2", "C"]));
}

#[test]
fn a_removal_against_a_change_is_a_conflict_that_keeps_the_element() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    element(&mut mine, 2).text = "B2".into();
    diagram_of(&mut theirs).remove(&[ElementId(2)]);
    let outcome = merge3(&base, &mine, &theirs);
    assert_eq!(texts(&outcome.merged), strings(&["A", "B2", "C"]));
    assert_eq!(outcome.conflicts[0].kind, ConflictKind::DeletedVsChanged);
    let outcome = merge3(&base, &theirs, &mine);
    assert_eq!(texts(&outcome.merged), strings(&["A", "B2", "C"]));
    assert_eq!(outcome.conflicts[0].kind, ConflictKind::DeletedVsChanged);
    let taken = merge3_preferring(&base, &mine, &theirs, Prefer::Theirs);
    assert_eq!(texts(&taken.merged), strings(&["A", "C"]));
}

#[test]
fn an_edit_beats_my_removal_whichever_side_is_preferred() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    diagram_of(&mut mine).remove(&[ElementId(2)]);
    element(&mut theirs, 2).text = "B2".into();
    for prefer in [Prefer::Mine, Prefer::Theirs] {
        let outcome = merge3_preferring(&base, &mine, &theirs, prefer);
        assert_eq!(texts(&outcome.merged), strings(&["A", "B2", "C"]));
        assert_eq!(outcome.conflicts[0].kind, ConflictKind::DeletedVsChanged);
    }
}

#[test]
fn a_reference_to_a_removed_element_restores_it_and_reports_the_referrer() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    let child = diagram_of(&mut mine).add(ElementKind::Text, rect(0.0), "child");
    element(&mut mine, child.0).parent = Some(ElementId(2));
    diagram_of(&mut theirs).remove(&[ElementId(2)]);
    let outcome = merge3(&base, &mine, &theirs);
    let diagram = &outcome.merged.models[0].diagram;
    assert!(diagram.get(ElementId(2)).is_some());
    assert!(outcome
        .conflicts
        .iter()
        .any(|c| c.kind == ConflictKind::DanglingReference && c.place == Place::Element(child)));
    for e in &diagram.elements {
        assert!(e.parent.is_none_or(|p| diagram.get(p).is_some()));
    }
}

#[test]
fn new_elements_from_theirs_go_after_their_predecessor() {
    let base = base_project();
    let (mut mine, mut theirs) = (base.clone(), base.clone());
    diagram_of(&mut mine).elements.reverse();
    diagram_of(&mut theirs).add(ElementKind::Entity, rect(0.0), "N");
    let added = diagram_of(&mut theirs).elements.pop().unwrap();
    diagram_of(&mut theirs).elements.insert(1, added);
    let outcome = merge3(&base, &mine, &theirs);
    assert_eq!(texts(&outcome.merged), strings(&["C", "B", "A", "N"]));
}

#[test]
fn a_reorder_made_only_on_disk_is_kept() {
    let base = base_project();
    let mut theirs = base.clone();
    diagram_of(&mut theirs).elements.reverse();
    let mut mine = base.clone();
    element(&mut mine, 1).text = "A2".into();
    let outcome = merge3(&base, &mine, &theirs);
    assert_eq!(texts(&outcome.merged), strings(&["C", "B", "A2"]));
}

#[test]
fn merging_a_side_with_itself_or_an_untouched_base_is_idempotent() {
    let base = base_project();
    let mut changed = base.clone();
    element(&mut changed, 1).text = "x".into();
    diagram_of(&mut changed).add(ElementKind::Text, rect(1.0), "n");
    assert_eq!(merge3(&base, &changed, &changed).merged, changed);
    assert_eq!(merge3(&base, &base, &changed).merged, changed);
    assert_eq!(merge3(&base, &changed, &base).merged, changed);
}

#[test]
fn a_model_removed_on_disk_takes_its_comments_along() {
    let mut base = base_project();
    let second = base.add_model(Diagram::new(DiagramKind::Conceptual, "two"));
    base.comments.push(crate::project::Comment {
        id: 1,
        model: second.clone(),
        element: None,
        block: None,
        author: String::new(),
        text: "hi".into(),
        created: String::new(),
        resolved: false,
        reply_to: None,
        at: None,
    });
    let mut mine = base.clone();
    element(&mut mine, 1).text = "A2".into();
    let mut theirs = base.clone();
    theirs.remove_model(&second);
    let outcome = merge3(&base, &mine, &theirs);
    assert_eq!(outcome.merged.models.len(), 1);
    assert!(outcome.merged.comments.is_empty());
    assert!(outcome.conflicts.is_empty());
}

#[test]
fn an_id_reused_for_another_kind_is_a_conflict_of_the_whole_element() {
    let base = base_project();
    let mut mine = base.clone();
    let diagram = diagram_of(&mut mine);
    diagram.elements.retain(|e| e.id != ElementId(3));
    let reused = diagram.add(ElementKind::Relationship, rect(60.0), "New");
    assert_eq!(reused, ElementId(3));
    let mut theirs = base.clone();
    element(&mut theirs, 3).text = "Renamed".into();

    let outcome = merge3(&base, &mine, &theirs);
    assert_eq!(
        outcome.conflicts,
        vec![Conflict {
            model: Some(outcome.merged.models[0].id.clone()),
            place: Place::Element(ElementId(3)),
            kind: ConflictKind::BothChanged,
            fields: vec!["*".to_string()],
        }]
    );
    let kept = &outcome.merged.models[0].diagram.get(ElementId(3)).unwrap();
    assert_eq!(
        (kept.kind.clone(), kept.text.as_str()),
        (ElementKind::Relationship, "New")
    );

    let taken = merge3_preferring(&base, &mine, &theirs, Prefer::Theirs);
    let kept = taken.merged.models[0].diagram.get(ElementId(3)).unwrap();
    assert_eq!(
        (kept.kind.clone(), kept.text.as_str()),
        (ElementKind::Entity, "Renamed")
    );
}

fn paper_project() -> (Project, ModelId) {
    use crate::paper::BlockKind;
    let mut project = base_project();
    let id = project.add_paper("doc");
    let paper = project.paper_mut(&id).unwrap();
    paper.push(BlockKind::heading(1, "Title"));
    paper.push(BlockKind::paragraph("Body"));
    (project, id)
}

#[test]
fn papers_merge_block_by_block() {
    use crate::paper::{edit, BlockId, BlockKind, Cover};
    let (base, id) = paper_project();
    let mut mine = base.clone();
    let paper = mine.paper_mut(&id).unwrap();
    assert!(edit::insert_text(paper, BlockId(1), 5, "!"));
    let mut theirs = base.clone();
    let paper = theirs.paper_mut(&id).unwrap();
    assert!(edit::insert_text(paper, BlockId(2), 0, "New "));
    paper.push(BlockKind::Divider);
    paper.props.cover = Cover::Dark;

    let outcome = merge3(&base, &mine, &theirs);
    assert!(outcome.conflicts.is_empty(), "{:?}", outcome.conflicts);
    let merged = outcome.merged.paper(&id).unwrap();
    let texts: Vec<_> = merged.blocks.iter().filter_map(|b| b.kind.text()).collect();
    assert_eq!(texts, vec!["Title!", "New Body"]);
    assert_eq!(merged.blocks.len(), 3);
    assert_eq!(merged.props.cover, Cover::Dark);
}

#[test]
fn the_same_block_edited_on_both_sides_is_a_conflict_in_its_paper() {
    use crate::paper::{edit, BlockId};
    let (base, id) = paper_project();
    let mut mine = base.clone();
    assert!(edit::insert_text(
        mine.paper_mut(&id).unwrap(),
        BlockId(2),
        4,
        " mine"
    ));
    let mut theirs = base.clone();
    assert!(edit::insert_text(
        theirs.paper_mut(&id).unwrap(),
        BlockId(2),
        4,
        " theirs"
    ));

    let outcome = merge3(&base, &mine, &theirs);
    assert_eq!(outcome.conflicts.len(), 1);
    assert_eq!(outcome.conflicts[0].model, Some(id.clone()));
    assert_eq!(outcome.conflicts[0].place, Place::Item("blocks"));
    assert_eq!(
        outcome.merged.paper(&id).unwrap().blocks[1].kind.text(),
        Some("Body mine")
    );
}

#[test]
fn comments_on_a_paper_survive_the_merge() {
    use crate::paper::BlockId;
    let (mut base, id) = paper_project();
    base.comments.push(crate::project::Comment {
        id: 1,
        model: id.clone(),
        element: None,
        block: Some(BlockId(1)),
        author: String::new(),
        text: "check".into(),
        created: String::new(),
        resolved: false,
        reply_to: None,
        at: None,
    });
    let mut mine = base.clone();
    element(&mut mine, 1).text = "A2".into();
    let mut theirs = base.clone();
    theirs.paper_mut(&id).unwrap().name = "renamed".into();
    let outcome = merge3(&base, &mine, &theirs);
    assert_eq!(outcome.merged.comments.len(), 1);
    assert_eq!(outcome.merged.paper(&id).unwrap().name, "renamed");
}

#[test]
fn a_presentation_added_on_one_side_and_commented_survives_the_merge() {
    use crate::presentation::{edit, SlideLayout};
    let base = base_project();
    let mut theirs = base.clone();
    let id = theirs.add_presentation("Slides");
    let presentation = theirs.presentation_mut(&id).unwrap();
    edit::add_slide(presentation, 0, SlideLayout::Title);
    theirs.comments.push(crate::project::Comment {
        id: 1,
        model: id.clone(),
        element: None,
        block: None,
        author: String::new(),
        text: "revisar".into(),
        created: String::new(),
        resolved: false,
        reply_to: None,
        at: None,
    });

    let outcome = merge3(&base, &base, &theirs);
    assert!(outcome.conflicts.is_empty(), "{:?}", outcome.conflicts);
    assert_eq!(outcome.merged.presentation(&id).unwrap().slides.len(), 1);
    assert_eq!(outcome.merged.comments.len(), 1);
}
