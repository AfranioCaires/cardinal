use std::collections::{BTreeSet, HashMap, HashSet};

use cardinal_i18n::tr;
use serde_json::Value;

use crate::project::{ModelId, Project};
use crate::{Diagram, DiagramKind, Element, ElementId, ElementKind, Rect};

/// What differs between two versions of the same element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Aspect {
    Text,
    Moved,
    Resized,
    Style,
    /// The kind-specific content: fields of a table, the shape id, the ends or bends of a line.
    Content,
    /// Notes, dictionary entry, link, grouping, layer, lock or extras.
    Details,
}

/// One difference between a diagram `before` and a diagram `after`.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// The element exists only in `after`.
    Added(ElementId),
    /// The element exists only in `before`.
    Removed(ElementId),
    /// The element exists in both with these differences, in [`Aspect`] order.
    Changed(ElementId, Vec<Aspect>),
}

impl Aspect {
    /// The aspect as a comparison's change list names it.
    pub fn label(self) -> &'static str {
        match self {
            Aspect::Text => tr!("compare.aspect_text"),
            Aspect::Moved => tr!("compare.aspect_moved"),
            Aspect::Resized => tr!("compare.aspect_resized"),
            Aspect::Style => tr!("compare.aspect_style"),
            Aspect::Content => tr!("compare.aspect_content"),
            Aspect::Details => tr!("compare.aspect_details"),
        }
    }
}

impl Change {
    pub fn id(&self) -> ElementId {
        match self {
            Change::Added(id) | Change::Removed(id) | Change::Changed(id, _) => *id,
        }
    }

    /// The sign a change list marks the change with.
    pub fn mark(&self) -> &'static str {
        match self {
            Change::Added(_) => "+",
            Change::Removed(_) => "\u{2212}",
            Change::Changed(..) => "~",
        }
    }

    /// What happened to which element, as a change list says it: `before` and `now` are the two diagrams compared.
    pub fn describe(&self, before: &Diagram, now: &Diagram) -> String {
        let named = |diagram: &Diagram| diagram.get(self.id()).map(name).unwrap_or_default();
        match self {
            Change::Added(_) => tr!("compare.added", name = named(now)),
            Change::Removed(_) => tr!("compare.removed", name = named(before)),
            Change::Changed(_, aspects) => {
                let what: Vec<&str> = aspects.iter().map(|aspect| aspect.label()).collect();
                tr!("compare.changed", name = named(now), what = what.join(", "))
            }
        }
    }
}

/// How a change list names an element: its first line of text, at most 40 characters, else its kind.
pub fn name(element: &Element) -> String {
    let first = element.text.lines().next().unwrap_or_default().trim();
    if !first.is_empty() {
        return first.chars().take(40).collect();
    }
    match &element.kind {
        ElementKind::Line(_) => tr!("compare.a_line").to_string(),
        kind => kind.label().to_string(),
    }
}

/// The indexes into `fresh` of the changes that were `picked` (indexes into `old`), so choices survive a new diff
/// as long as they point at the same change.
pub fn kept_picks(old: &[Change], picked: &HashSet<usize>, fresh: &[Change]) -> HashSet<usize> {
    let chosen: Vec<&Change> = picked.iter().filter_map(|i| old.get(*i)).collect();
    fresh
        .iter()
        .enumerate()
        .filter(|(_, change)| chosen.contains(change))
        .map(|(i, _)| i)
        .collect()
}

/// The names of the table fields that differ between two versions of an element, matched by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FieldChanges {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
}

/// The field differences between two versions of a table; empty for any other element.
pub fn field_changes(before: &Element, after: &Element) -> FieldChanges {
    let mut out = FieldChanges::default();
    let (ElementKind::Table(before), ElementKind::Table(after)) = (&before.kind, &after.kind)
    else {
        return out;
    };
    let mut left: Vec<_> = before.fields.iter().collect();
    for field in &after.fields {
        let Some(at) = left.iter().position(|was| was.name == field.name) else {
            out.added.push(field.name.clone());
            continue;
        };
        if left.remove(at) != field {
            out.changed.push(field.name.clone());
        }
    }
    out.removed = left.iter().map(|field| field.name.clone()).collect();
    out
}

/// Whether a model of a project is new, gone or different.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Added,
    Removed,
    Changed,
}

/// What differs in one model of a project.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelDiff {
    pub id: ModelId,
    pub name: String,
    pub status: Status,
    /// The diagram's own data differs: name, kind, notes, layers, settings, views or the stacking order.
    pub properties: bool,
    pub changes: Vec<Change>,
}

/// What differs between two versions of a project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProjectDiff {
    /// Removed models first, then the added and changed ones in the order of the new project.
    pub models: Vec<ModelDiff>,
    /// The other parts that differ: `project`, `papers`, `presentations`, `links`, `comments`, `snapshots` or
    /// `icons`.
    pub sections: Vec<&'static str>,
}

impl ProjectDiff {
    pub fn is_empty(&self) -> bool {
        self.models.is_empty() && self.sections.is_empty()
    }
}

/// The differences that turn the project `before` into `after`, matching models and elements by id.
pub fn diff_projects(before: &Project, after: &Project) -> ProjectDiff {
    let empty = Diagram::new(DiagramKind::Conceptual, "");
    let mut models: Vec<ModelDiff> = before
        .models
        .iter()
        .filter(|model| after.model(&model.id).is_none())
        .map(|model| ModelDiff {
            id: model.id.clone(),
            name: model.diagram.name.clone(),
            status: Status::Removed,
            properties: false,
            changes: diff(&model.diagram, &empty),
        })
        .collect();
    for model in &after.models {
        let (status, properties, changes) = match before.model(&model.id) {
            None => (Status::Added, false, diff(&empty, &model.diagram)),
            Some(was) => {
                let changes = diff(&was.diagram, &model.diagram);
                let properties = was.views != model.views
                    || properties(&was.diagram, &model.diagram)
                    || reordered(&was.diagram, &model.diagram);
                if changes.is_empty() && !properties {
                    continue;
                }
                (Status::Changed, properties, changes)
            }
        };
        models.push(ModelDiff {
            id: model.id.clone(),
            name: model.diagram.name.clone(),
            status,
            properties,
            changes,
        });
    }
    let sections = [
        (
            "project",
            (&before.name, &before.author, &before.notes)
                != (&after.name, &after.author, &after.notes)
                || before.settings != after.settings,
        ),
        ("papers", before.papers != after.papers),
        ("presentations", before.presentations != after.presentations),
        ("links", before.links != after.links),
        ("comments", before.comments != after.comments),
        ("snapshots", before.snapshots != after.snapshots),
        ("icons", before.icons != after.icons),
    ]
    .into_iter()
    .filter_map(|(name, differs)| differs.then_some(name))
    .collect();
    ProjectDiff { models, sections }
}

fn properties(before: &Diagram, after: &Diagram) -> bool {
    before.kind != after.kind
        || before.name != after.name
        || before.author != after.author
        || before.notes != after.notes
        || before.layers != after.layers
        || before.extra != after.extra
}

/// Whether the elements both versions have are stacked in a different order.
fn reordered(before: &Diagram, after: &Diagram) -> bool {
    let shared = |diagram: &Diagram, other: &Diagram| -> Vec<ElementId> {
        let known: BTreeSet<ElementId> = other.elements.iter().map(|e| e.id).collect();
        diagram
            .elements
            .iter()
            .map(|e| e.id)
            .filter(|id| known.contains(id))
            .collect()
    };
    shared(before, after) != shared(after, before)
}

/// Bounds closer than this many units count as unchanged, so float noise is not a move.
const EPS: f32 = 0.5;

/// The differences that turn `before` into `after`, matching elements by id: removals first, then additions
/// and changes in the order of `after`.
///
/// Lines whose route is computed are compared without their stored points, which follow the shapes they join.
pub fn diff(before: &Diagram, after: &Diagram) -> Vec<Change> {
    let old: HashMap<ElementId, &Element> = before.elements.iter().map(|e| (e.id, e)).collect();
    let new: HashMap<ElementId, &Element> = after.elements.iter().map(|e| (e.id, e)).collect();
    let mut out: Vec<Change> = before
        .elements
        .iter()
        .filter(|e| !new.contains_key(&e.id))
        .map(|e| Change::Removed(e.id))
        .collect();
    for element in &after.elements {
        let Some(was) = old.get(&element.id) else {
            out.push(Change::Added(element.id));
            continue;
        };
        let aspects = compare(was, element);
        if !aspects.is_empty() {
            out.push(Change::Changed(element.id, aspects));
        }
    }
    out
}

fn compare(before: &Element, after: &Element) -> Vec<Aspect> {
    let mut out = BTreeSet::new();
    if before.text != after.text || json(&before.rich) != json(&after.rich) {
        out.insert(Aspect::Text);
    }
    let (ra, rb) = (before.bounds, after.bounds);
    if (ra.w - rb.w).abs() > EPS || (ra.h - rb.h).abs() > EPS {
        out.insert(Aspect::Resized);
    }
    let shape = !before.kind.is_line();
    if shape && ((ra.x - rb.x).abs() > EPS || (ra.y - rb.y).abs() > EPS) {
        out.insert(Aspect::Moved);
    }
    if json(&before.style) != json(&after.style) {
        out.insert(Aspect::Style);
    }
    if content(&before.kind) != content(&after.kind) {
        out.insert(Aspect::Content);
    }
    if details(before) != details(after) {
        out.insert(Aspect::Details);
    }
    if !shape {
        out.remove(&Aspect::Resized);
    }
    out.into_iter().collect()
}

fn json<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// The kind as JSON, without the points of a routed line.
fn content(kind: &ElementKind) -> Value {
    match kind {
        ElementKind::Line(routed) if routed.smart => {
            let mut line = routed.clone();
            line.points.clear();
            json(&ElementKind::Line(line))
        }
        _ => json(kind),
    }
}

/// Everything about `element` the other aspects leave out, so a field added to [`Element`] counts as a detail without
/// being listed here.
fn details(element: &Element) -> Value {
    let rest = Element {
        id: ElementId(0),
        kind: ElementKind::Entity,
        bounds: Rect::default(),
        text: String::new(),
        rich: None,
        style: Default::default(),
        ..element.clone()
    };
    json(&rest)
}

/// `current` with the chosen `picks` undone toward `before`: added elements are deleted, removed ones come back
/// and changed ones return to their old version. Picks that no longer apply are skipped.
pub fn revert(current: &Diagram, before: &Diagram, picks: &[Change]) -> Diagram {
    let mut diagram = current.clone();
    for change in picks {
        let old = before.get(change.id());
        match (change, old) {
            (Change::Removed(id), Some(element)) if diagram.get(*id).is_none() => {
                diagram.elements.push(element.clone())
            }
            (Change::Changed(id, _), Some(element)) => {
                if let Some(slot) = diagram.get_mut(*id) {
                    *slot = element.clone();
                }
            }
            _ => {}
        }
    }
    let added: Vec<ElementId> = picks
        .iter()
        .filter_map(|c| match c {
            Change::Added(id) => Some(*id),
            _ => None,
        })
        .collect();
    if !added.is_empty() {
        crate::edit::delete(&mut diagram, &added);
    }
    diagram
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DiagramKind, Point};

    fn sample() -> Diagram {
        let mut diagram = Diagram::new(DiagramKind::Free, "t");
        let def = crate::shapes::def("free_rectangle").unwrap();
        let first = crate::edit::create_shape(&mut diagram, def, Point::new(100.0, 100.0));
        let second = crate::edit::create_shape(&mut diagram, def, Point::new(400.0, 100.0));
        crate::edit::connect_shapes(&mut diagram, first, second).unwrap();
        diagram
    }

    #[test]
    fn picks_follow_their_change_into_a_new_diff() {
        let before = sample();
        let mut now = before.clone();
        now.elements.retain(|e| e.kind.is_line());
        let old = diff(&before, &now);
        let picked: HashSet<usize> = [old.len() - 1].into_iter().collect();
        let mut fresh = old.clone();
        fresh.insert(0, Change::Added(ElementId(999)));
        let kept = kept_picks(&old, &picked, &fresh);
        assert_eq!(kept, [old.len()].into_iter().collect());
    }

    #[test]
    fn a_change_is_described_by_the_element_name_and_what_differs() {
        let before = sample();
        let mut now = before.clone();
        let id = now.elements[0].id;
        now.elements[0].text = "Customer\nmore".to_string();
        now.elements[0].bounds.x += 40.0;
        let changes = diff(&before, &now);
        let change = changes.iter().find(|c| c.id() == id).unwrap();
        let line = change.describe(&before, &now);
        assert!(line.contains("Customer"), "{line}");
        assert!(!line.contains("more"), "{line}");
        assert!(line.contains(Aspect::Moved.label()), "{line}");
        assert_eq!(change.mark(), "~");
        assert_eq!(Change::Removed(id).mark(), "\u{2212}");
    }

    #[test]
    fn edits_show_up_as_changes_and_revert_back() {
        let before = sample();
        let mut after = before.clone();
        let (renamed, removed) = (after.elements[0].id, after.elements[1].id);
        after.get_mut(renamed).unwrap().set_text("Renamed".into());
        after.get_mut(renamed).unwrap().bounds.x += 40.0;
        let def = crate::shapes::def("free_circle").unwrap();
        let added = crate::edit::create_shape(&mut after, def, Point::new(0.0, 300.0));
        crate::edit::delete(&mut after, &[removed]);

        let changes = diff(&before, &after);
        assert!(changes.contains(&Change::Changed(renamed, vec![Aspect::Text, Aspect::Moved])));
        assert!(changes.contains(&Change::Removed(removed)));
        assert!(changes.contains(&Change::Added(added)));

        let back = revert(&after, &before, &changes);
        assert!(
            diff(&before, &back).is_empty(),
            "{:?}",
            diff(&before, &back)
        );
        let only_text = revert(&after, &before, &[Change::Added(added)]);
        assert!(only_text.get(added).is_none());
        assert!(only_text.get(removed).is_none());
    }

    #[test]
    fn a_line_following_a_moved_shape_is_not_a_change() {
        let before = sample();
        let mut after = before.clone();
        let element_id = after.elements[0].id;
        crate::layout::move_elements(&mut after, &[element_id], 30.0, 0.0);
        let changes = diff(&before, &after);
        assert_eq!(
            changes,
            vec![Change::Changed(element_id, vec![Aspect::Moved])]
        );
    }

    #[test]
    fn a_project_diff_names_the_models_and_sections_that_differ() {
        let before = Project::single(sample());
        assert!(diff_projects(&before, &before.clone()).is_empty());
        let mut after = before.clone();
        after.name = "Other".into();
        after.models[0].diagram.elements.swap(0, 1);
        let added = after.add_model(sample());
        let found = diff_projects(&before, &after);
        assert_eq!(found.sections, ["project"]);
        assert_eq!(found.models.len(), 2);
        assert!(found.models[0].properties && found.models[0].changes.is_empty());
        assert_eq!(
            (&found.models[1].id, found.models[1].status),
            (&added, Status::Added)
        );
        assert_eq!(found.models[1].changes.len(), 3);
    }

    #[test]
    fn table_fields_are_compared_by_name() {
        use crate::model::{Field, Table};
        let field = |name: &str, data_type: &str| Field {
            name: name.into(),
            data_type: data_type.into(),
            ..Field::default()
        };
        let mut diagram = Diagram::new(DiagramKind::Logical, "t");
        let id = diagram.add(
            ElementKind::Table(Table {
                fields: vec![
                    field("id", "int"),
                    field("phone", "text"),
                    field("name", "text"),
                ],
                ..Table::default()
            }),
            Rect::default(),
            "Student",
        );
        let before = diagram.get(id).unwrap().clone();
        let mut after = before.clone();
        after.kind = ElementKind::Table(Table {
            fields: vec![
                field("id", "bigint"),
                field("name", "text"),
                field("email", "text"),
            ],
            ..Table::default()
        });
        assert_eq!(
            field_changes(&before, &after),
            FieldChanges {
                added: vec!["email".into()],
                removed: vec!["phone".into()],
                changed: vec!["id".into()],
            }
        );
    }

    #[test]
    fn a_turned_shape_is_a_change() {
        let before = sample();
        let mut after = before.clone();
        let element_id = after.elements[0].id;
        after.get_mut(element_id).unwrap().rotation = 90.0;
        assert_eq!(
            diff(&before, &after),
            vec![Change::Changed(element_id, vec![Aspect::Details])]
        );
    }
}
