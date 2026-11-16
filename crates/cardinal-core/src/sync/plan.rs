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
        Some(baseline) => (baseline.clone(), &link.baseline_trace),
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
        let base_table = kb.get(k).and_then(|id| base.get(*id));
        let their_table = kt.get(k).and_then(|id| theirs.get(*id));
        let our_table = ko.get(k).copied();
        match (base_table, their_table, our_table) {
            (_, Some(their_table), None) if base_table.is_none() => {
                let id = copy_table(&mut result, their_table);
                result_key.insert(id, k.clone());
                if let Some(src) = theirs_trace.get(&their_table.id) {
                    new_trace.insert(id, src.clone());
                }
                changes.push(SyncChange {
                    kind: ChangeKind::Added,
                    table: Some(id),
                    message: tr!("sync.table_added", table = their_table.text),
                });
            }
            (Some(_), Some(_), None) => {}
            (Some(base_table), None, Some(our_table)) => {
                let oe = result.get(our_table).cloned();
                match oe {
                    Some(oe) if table_eq(base_table, &oe) => {
                        edit::delete(&mut result, &[our_table]);
                        new_trace.remove(&our_table);
                        changes.push(SyncChange {
                            kind: ChangeKind::Removed,
                            table: None,
                            message: tr!("sync.table_removed", table = oe.text),
                        });
                    }
                    Some(oe) => changes.push(SyncChange {
                        kind: ChangeKind::Conflict,
                        table: Some(our_table),
                        message: tr!("sync.table_removed_edited", table = oe.text),
                    }),
                    None => {}
                }
            }
            (base_table, Some(their_table), Some(our_table)) => {
                if let Some(src) = theirs_trace.get(&their_table.id) {
                    new_trace.insert(our_table, src.clone());
                }
                merge_table(
                    &mut result,
                    our_table,
                    base_table,
                    their_table,
                    &mut changes,
                );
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
    if let Some(copy) = diagram.get_mut(id) {
        copy.notes = element.notes.clone();
        copy.dictionary = element.dictionary.clone();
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
    let mut tries = 0;
    while overlaps(&rect) && tries < 200 {
        rect.x += 40.0;
        tries += 1;
    }
    rect
}
