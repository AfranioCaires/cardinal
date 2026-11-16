//! Field-level merge of one matched table.

use std::collections::BTreeMap;

use cardinal_i18n::tr;

use super::*;
use crate::edit;

pub(super) fn merge_table(
    result: &mut Diagram,
    element_id: ElementId,
    baseline: Option<&Element>,
    element: &Element,
    changes: &mut Vec<SyncChange>,
) {
    let Some(oe) = result.get(element_id).cloned() else {
        return;
    };
    let Some(ot) = oe.table() else { return };
    let tt = element.table().cloned().unwrap_or_default();
    let bt = baseline
        .and_then(|b| b.table())
        .cloned()
        .unwrap_or_default();
    let tname = oe.text.clone();

    if let Some(baseline) = baseline {
        if norm(&baseline.text) != norm(&element.text) {
            let untouched_here = norm(&oe.text) == norm(&baseline.text);
            if untouched_here {
                if let Some(renamed) = result.get_mut(element_id) {
                    renamed.text = element.text.clone();
                }
                changes.push(SyncChange {
                    kind: ChangeKind::Changed,
                    table: Some(element_id),
                    message: tr!(
                        "sync.table_renamed",
                        old = baseline.text,
                        new = element.text
                    ),
                });
            }
            if !untouched_here && norm(&tname) != norm(&element.text) {
                changes.push(SyncChange {
                    kind: ChangeKind::Conflict,
                    table: Some(element_id),
                    message: tr!(
                        "sync.table_rename_conflict",
                        conceptual = element.text,
                        logical = tname
                    ),
                });
            }
        }
    }

    let by_name = |fs: &[Field]| -> BTreeMap<String, (usize, Field)> {
        fs.iter()
            .enumerate()
            .filter(|(_, f)| !f.separator)
            .map(|(i, f)| (norm(&f.name), (i, f.clone())))
            .collect()
    };
    let bf = by_name(&bt.fields);
    let tf = by_name(&tt.fields);
    let mut added: Vec<(usize, Field)> = tf
        .iter()
        .filter(|(n, _)| !bf.contains_key(*n))
        .map(|(_, v)| v.clone())
        .collect();
    let mut removed: Vec<(usize, Field)> = bf
        .iter()
        .filter(|(n, _)| !tf.contains_key(*n))
        .map(|(_, v)| v.clone())
        .collect();
    added.sort_by_key(|x| x.0);
    removed.sort_by_key(|x| x.0);

    let mut renames = Vec::new();
    removed.retain(|(ri, rf)| {
        if let Some(pos) = added
            .iter()
            .position(|(ai, af)| ai == ri && af.data_type == rf.data_type)
        {
            renames.push((rf.clone(), added.remove(pos).1));
            false
        } else {
            true
        }
    });
    let cur_index = |d: &Diagram, name: &str| {
        d.get(element_id)
            .and_then(|e| e.table())
            .and_then(|t| t.fields.iter().position(|f| norm(&f.name) == norm(name)))
    };

    for (old, new) in renames {
        match cur_index(result, &old.name) {
            Some(i) => {
                if let Some(ElementKind::Table(table)) =
                    result.get_mut(element_id).map(|e| &mut e.kind)
                {
                    table.fields[i].name = new.name.clone();
                }
                changes.push(SyncChange {
                    kind: ChangeKind::Changed,
                    table: Some(element_id),
                    message: tr!(
                        "sync.field_renamed",
                        table = tname,
                        old = old.name,
                        new = new.name
                    ),
                });
            }
            None => changes.push(SyncChange {
                kind: ChangeKind::Conflict,
                table: Some(element_id),
                message: tr!(
                    "sync.field_rename_missing",
                    table = tname,
                    old = old.name,
                    new = new.name
                ),
            }),
        }
    }

    for (_, field) in removed {
        let Some(i) = cur_index(result, &field.name) else {
            continue;
        };
        let cur = result
            .get(element_id)
            .and_then(|e| e.table())
            .map(|t| t.fields[i].clone())
            .unwrap_or_default();
        if field_eq(&cur, &field) {
            edit::remove_field(result, element_id, i);
            changes.push(SyncChange {
                kind: ChangeKind::Removed,
                table: Some(element_id),
                message: tr!("sync.field_removed", table = tname, field = field.name),
            });
        } else {
            changes.push(SyncChange {
                kind: ChangeKind::Conflict,
                table: Some(element_id),
                message: tr!(
                    "sync.field_removed_edited",
                    table = tname,
                    field = field.name
                ),
            });
        }
    }

    for (_, field) in added {
        if cur_index(result, &field.name).is_some() {
            continue;
        }
        if let Some(ElementKind::Table(table)) = result.get_mut(element_id).map(|e| &mut e.kind) {
            table.fields.push(Field {
                foreign_key: false,
                ..field.clone()
            });
            let i = table.fields.len() - 1;
            if field.primary_key {
                table.fields[i].primary_key = false;
                edit::set_primary_key(result, element_id, i, true);
            }
        }
        changes.push(SyncChange {
            kind: ChangeKind::Added,
            table: Some(element_id),
            message: tr!("sync.field_added", table = tname, field = field.name),
        });
    }

    for (text, (_, tfield)) in &tf {
        let Some((_, bfield)) = bf.get(text) else {
            continue;
        };
        if field_eq(bfield, tfield) {
            continue;
        }
        let Some(i) = cur_index(result, &tfield.name) else {
            continue;
        };
        let cur = result
            .get(element_id)
            .and_then(|e| e.table())
            .map(|t| t.fields[i].clone())
            .unwrap_or_default();
        let untouched_here = field_eq(&cur, bfield);
        if untouched_here {
            if let Some(ElementKind::Table(table)) = result.get_mut(element_id).map(|e| &mut e.kind)
            {
                let field = &mut table.fields[i];
                field.data_type = tfield.data_type.clone();
                field.complement = tfield.complement.clone();
            }
            if cur.primary_key != tfield.primary_key {
                edit::set_primary_key(result, element_id, i, tfield.primary_key);
            }
            if cur.unique != tfield.unique {
                edit::set_unique(result, element_id, i, tfield.unique);
            }
            changes.push(SyncChange {
                kind: ChangeKind::Changed,
                table: Some(element_id),
                message: tr!("sync.field_updated", table = tname, field = tfield.name),
            });
        }
        if !untouched_here && !field_eq(&cur, tfield) {
            changes.push(SyncChange {
                kind: ChangeKind::Conflict,
                table: Some(element_id),
                message: tr!("sync.field_conflict", table = tname, field = tfield.name),
            });
        }
    }
    let _ = ot;
}
