//! Foreign-key reconciliation after tables and fields have been merged.
//!
//! Foreign keys are compared by signature (table key, sorted column names, parent key)
//! instead of by index, which survives field reordering.

use std::collections::{BTreeMap, HashMap};

use cardinal_i18n::tr;

use super::*;
use crate::edit;

pub(super) fn reconcile_fks(
    base: &Diagram,
    theirs: &Diagram,
    result: &mut Diagram,
    kb: &BTreeMap<String, ElementId>,
    kt: &BTreeMap<String, ElementId>,
    result_key: &HashMap<ElementId, String>,
    changes: &mut Vec<SyncChange>,
) {
    let inv = |m: &BTreeMap<String, ElementId>| -> HashMap<ElementId, String> {
        m.iter().map(|(k, v)| (*v, k.clone())).collect()
    };
    let sb = fk_sigs(base, &inv(kb));
    let st = fk_sigs(theirs, &inv(kt));
    let sr = fk_sigs(result, result_key);
    let table_of_key: HashMap<&String, ElementId> =
        result_key.iter().map(|(id, k)| (k, *id)).collect();

    for (sig, _) in sb.iter().filter(|(s, _)| !st.contains_key(*s)) {
        let Some(&(tid, ci)) = sr.get(sig) else {
            continue;
        };
        let line = result
            .get(tid)
            .and_then(|e| e.table())
            .and_then(|t| t.constraints.get(ci))
            .and_then(|c| c.line);
        if let Some(ElementKind::Table(table)) = result.get_mut(tid).map(|e| &mut e.kind) {
            let constraint = table.constraints.remove(ci);
            for i in constraint.fields {
                if let Some(field) = table.fields.get_mut(i) {
                    field.foreign_key = false;
                }
            }
        }
        if let Some(element_id) = line {
            result.remove(&[element_id]);
        }
        let name = result.get(tid).map(|e| e.text.clone()).unwrap_or_default();
        changes.push(SyncChange {
            kind: ChangeKind::Removed,
            table: Some(tid),
            message: tr!(
                "sync.fk_removed",
                table = name,
                fields = sig.fields.join(", ")
            ),
        });
    }

    for (sig, &(ttid, tci)) in st
        .iter()
        .filter(|(s, _)| !sb.contains_key(*s) && !sr.contains_key(*s))
    {
        let (Some(&child), Some(&parent)) = (
            table_of_key.get(&sig.table_key),
            table_of_key.get(&sig.parent_key),
        ) else {
            continue;
        };
        let Some(tc) = theirs
            .get(ttid)
            .and_then(|e| e.table())
            .and_then(|t| t.constraints.get(tci))
            .cloned()
        else {
            continue;
        };
        let tt = theirs
            .get(ttid)
            .and_then(|e| e.table())
            .cloned()
            .unwrap_or_default();
        let tparent = tc
            .references
            .and_then(|p| theirs.get(p))
            .and_then(|e| e.table())
            .cloned()
            .unwrap_or_default();
        let find = |d: &Diagram, table: ElementId, name: &str| {
            d.get(table)
                .and_then(|e| e.table())
                .and_then(|t| t.fields.iter().position(|f| norm(&f.name) == norm(name)))
        };
        let local: Option<Vec<usize>> = tc
            .fields
            .iter()
            .map(|&i| tt.fields.get(i).and_then(|f| find(result, child, &f.name)))
            .collect();
        let remote: Option<Vec<usize>> = tc
            .referenced_fields
            .iter()
            .map(|&i| {
                tparent
                    .fields
                    .get(i)
                    .and_then(|f| find(result, parent, &f.name))
            })
            .collect();
        let (Some(local), Some(remote)) = (local, remote) else {
            continue;
        };
        let tline = tc.line.and_then(|l| theirs.get(l));
        let (ca, cb) = tline
            .map(|line| {
                let card = |at_b: bool| {
                    theirs.elements.iter().find_map(|e| match &e.kind {
                        ElementKind::Cardinality(card_label)
                            if card_label.line == Some(line.id) && card_label.at_b == at_b =>
                        {
                            Some(card_label.card)
                        }
                        _ => None,
                    })
                };
                (
                    card(false).unwrap_or(Card::ZeroMany),
                    card(true).unwrap_or(Card::OneOne),
                )
            })
            .unwrap_or((Card::ZeroMany, Card::OneOne));
        let fk = Constraint {
            fields: local,
            referenced_fields: remote,
            on_update: tc.on_update.clone(),
            on_delete: tc.on_delete,
            ..Default::default()
        };
        edit::add_foreign_key(result, child, parent, fk, Some((ca, cb)));
        let name = result
            .get(child)
            .map(|e| e.text.clone())
            .unwrap_or_default();
        let pname = result
            .get(parent)
            .map(|e| e.text.clone())
            .unwrap_or_default();
        changes.push(SyncChange {
            kind: ChangeKind::Added,
            table: Some(child),
            message: tr!("sync.fk_added", table = name, target = pname),
        });
    }
}
