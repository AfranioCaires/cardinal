//! The three-way merge driver behind [`plan`].

use std::collections::{BTreeSet, HashMap};

use cardinal_i18n::tr;

use super::*;
use crate::convert::{self};
use crate::edit;
use crate::project::ModelLink;

/// Computes the merge of a fresh conversion of `conceptual` into the edited logical model `ours`.
///
/// New tables are added in a free spot, tables removed upstream are deleted only
/// when `ours` still equals the baseline (otherwise it is a conflict), and tables on
/// both sides are merged field by field. Foreign keys are reconciled last. A link without
/// a baseline (older projects) uses `ours` as the baseline. Nothing is mutated; the
/// returned plan holds the result.
pub fn plan(conceptual: &Diagram, ours: &Diagram, link: &ModelLink) -> SyncPlan {
    let opts = options_of(link);
    let conv = convert::convert(conceptual, &opts);
    let theirs = &conv.logical;
    let theirs_trace = trace_of(&conv);
    let (base, base_trace) = match &link.baseline {
        Some(b) => (b.clone(), &link.baseline_trace),
        None => (ours.clone(), &link.trace),
    };

    let kb = keys(&base, base_trace);
    let kt = keys(theirs, &theirs_trace);
    let ko = keys(ours, &link.trace);

    let mut result = ours.clone();
    let mut changes = Vec::new();
    let mut new_trace = link.trace.clone();
    let mut result_key: HashMap<ElementId, String> =
        ko.iter().map(|(k, id)| (*id, k.clone())).collect();

    let all: BTreeSet<&String> = kb.keys().chain(kt.keys()).collect();
    for k in all {
        let b = kb.get(k).and_then(|id| base.get(*id));
        let t = kt.get(k).and_then(|id| theirs.get(*id));
        let o = ko.get(k).copied();
        match (b, t, o) {
            (_, Some(t), None) if b.is_none() => {
                let id = copy_table(&mut result, t);
                result_key.insert(id, k.clone());
                if let Some(src) = theirs_trace.get(&t.id) {
                    new_trace.insert(id, src.clone());
                }
                changes.push(SyncChange {
                    kind: ChangeKind::Added,
                    table: Some(id),
                    message: tr!("sync.table_added", table = t.text),
                });
            }
            (Some(_), Some(_), None) => {}
            (Some(b), None, Some(o)) => {
                let oe = result.get(o).cloned();
                match oe {
                    Some(oe) if table_eq(b, &oe) => {
                        edit::delete(&mut result, &[o]);
                        new_trace.remove(&o);
                        changes.push(SyncChange {
                            kind: ChangeKind::Removed,
                            table: None,
                            message: tr!("sync.table_removed", table = oe.text),
                        });
                    }
                    Some(oe) => changes.push(SyncChange {
                        kind: ChangeKind::Conflict,
                        table: Some(o),
                        message: tr!("sync.table_removed_edited", table = oe.text),
                    }),
                    None => {}
                }
            }
            (b, Some(t), Some(o)) => {
                if let Some(src) = theirs_trace.get(&t.id) {
                    new_trace.insert(o, src.clone());
                }
                merge_table(&mut result, o, b, t, &mut changes);
            }
            _ => {}
        }
    }

    reconcile_fks(
        &base,
        theirs,
        &mut result,
        &kb,
        &kt,
        &result_key,
        &mut changes,
    );

    let link = ModelLink {
        from: link.from.clone(),
        to: link.to.clone(),
        choices: link.choices.clone(),
        trace: new_trace,
        baseline: Some(theirs.clone()),
        baseline_trace: theirs_trace,
    };
    SyncPlan {
        result,
        changes,
        conversion: conv,
        link,
    }
}

pub(super) fn copy_table(diagram: &mut Diagram, element: &Element) -> ElementId {
    let mut table = element.table().cloned().unwrap_or_default();
    table
        .constraints
        .retain(|c| c.kind != ConstraintKind::ForeignKey);
    let bounds = free_spot(diagram, element.bounds);
    let id = diagram.add(ElementKind::Table(table), bounds, element.text.clone());
    if let Some(e) = diagram.get_mut(id) {
        e.notes = element.notes.clone();
        e.dictionary = element.dictionary.clone();
    }
    id
}

pub(super) fn free_spot(diagram: &Diagram, mut rect: crate::geom::Rect) -> crate::geom::Rect {
    let overlaps = |r: &crate::geom::Rect| {
        diagram
            .elements
            .iter()
            .any(|e| e.table().is_some() && e.bounds.intersects(r))
    };
    let mut n = 0;
    while overlaps(&rect) && n < 200 {
        rect.x += 40.0;
        n += 1;
    }
    rect
}
