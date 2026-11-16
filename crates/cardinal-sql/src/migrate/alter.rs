//! Migration script for dialects that support `ALTER TABLE`.
//!
//! Statements are ordered so that nothing is referenced after it is dropped:
//! foreign keys that are removed or that touch altered columns go first, then other
//! keys, then dropped tables, renames, new columns, altered columns, dropped
//! columns, new tables, and finally the keys and foreign keys that were removed
//! temporarily or added. New tables' own foreign keys come last of all because
//! they may reference one another.

use std::collections::BTreeSet;

use cardinal_core::model::*;

use super::analysis::Analysis;
use super::change::{Change, TablePair};
use super::column::alter_column;
use super::grouping::group;
use super::script::Out;
use super::statements::*;
use crate::render::Ctx;
use crate::Dialect;

/// Appends the `ALTER` statements for `changes` to `out`.
///
/// `co` renders names of the old diagram and `cn` those of the new one. A foreign key,
/// and on SQL Server also a primary or unique key, that involves a column whose type or
/// complement changes is dropped before the alteration and re-created after it,
/// because the databases refuse to alter such columns in place.
pub(super) fn alter_script(
    changes: &[Change],
    analysis: &Analysis,
    co: &Ctx,
    cn: &Ctx,
    out: &mut Out,
) {
    let (removed, added, renamed, per) = group(changes);
    let (old, new) = (co.diagram, cn.diagram);

    let changed_cols: BTreeSet<(ElementId, usize)> = per
        .iter()
        .flat_map(|(p, cc)| {
            let nt = new.get(p.new).and_then(|e| e.table());
            cc.alters
                .iter()
                .filter(|(_, v)| v.0)
                .filter_map(move |(name, _)| {
                    nt.and_then(|t| field_named(t, name))
                        .map(|(i, _)| (p.new, i))
                })
        })
        .collect();
    let mut temp: Vec<(TablePair, usize, usize)> = Vec::new();
    for p in &analysis.pairs {
        for &(oi, ni) in &p.cons {
            let constraint = &p.nt.constraints[ni];
            let own = constraint
                .fields
                .iter()
                .any(|&i| changed_cols.contains(&(p.new.id, i)));
            let referenced = constraint.kind == ConstraintKind::ForeignKey
                && constraint.references.is_some_and(|r| {
                    constraint
                        .referenced_fields
                        .iter()
                        .any(|&i| changed_cols.contains(&(r, i)))
                });
            let keys_too =
                cn.dialect == Dialect::SqlServer && constraint.kind != ConstraintKind::ForeignKey;
            if (constraint.kind == ConstraintKind::ForeignKey || keys_too) && (own || referenced) {
                temp.push((p.ids(), oi, ni));
            }
        }
    }
    let old_cons = |p: &TablePair, oi: usize| {
        old.get(p.old).and_then(|e| {
            e.table()
                .and_then(|t| t.constraints.get(oi))
                .map(|c| (e, e.table(), c))
        })
    };
    let new_cons = |p: &TablePair, ni: usize| {
        new.get(p.new).and_then(|e| {
            e.table()
                .and_then(|t| t.constraints.get(ni))
                .map(|c| (e, e.table(), c))
        })
    };
    let is_fk = |c: &Constraint| c.kind == ConstraintKind::ForeignKey;

    for (p, cc) in &per {
        for &oi in &cc.removed_cons {
            if let Some((e, _, c)) = old_cons(p, oi).filter(|x| is_fk(x.2)) {
                out.stmts.push(drop_fk(co, e, oi, c));
            }
        }
    }
    for (p, oi, _) in &temp {
        if let Some((e, _, c)) = old_cons(p, *oi).filter(|x| is_fk(x.2)) {
            out.stmts.push(drop_fk(co, e, *oi, c));
        }
    }
    let mut key_drops: Vec<(TablePair, usize)> = per
        .iter()
        .flat_map(|(p, cc)| cc.removed_cons.iter().map(move |&oi| (*p, oi)))
        .collect();
    key_drops.extend(temp.iter().map(|(p, oi, _)| (*p, *oi)));
    for (p, oi) in key_drops {
        if let Some((e, Some(t), c)) = old_cons(&p, oi).filter(|x| !is_fk(x.2)) {
            let s = drop_key(co, e, t, c, &mut out.problems);
            out.stmts.push(s);
        }
    }
    for id in &removed {
        if let Some(e) = old.get(*id) {
            out.stmts.push(format!("DROP TABLE {}", co.table(&e.text)));
        }
    }
    for (_, from, to) in &renamed {
        out.stmts.push(rename_table(co, cn, from, to));
    }
    let table_of = |p: &TablePair| new.get(p.new).and_then(|e| e.table().map(|t| (e, t)));
    for (p, cc) in &per {
        let Some((e, _)) = table_of(p) else { continue };
        for (from, to) in &cc.renames {
            out.stmts.push(rename_column(cn, &e.text, from, to));
        }
    }
    for (p, cc) in &per {
        let Some((e, t)) = table_of(p) else { continue };
        for name in &cc.adds {
            if let Some((_, field)) = field_named(t, name) {
                let text = add_column(cn, e, field, &mut out.problems);
                out.stmts.push(text);
            }
        }
    }
    for (p, cc) in &per {
        let Some((e, t)) = table_of(p) else { continue };
        let pair = analysis.pair_by_new(p.new);
        for (name, (ty, comp)) in &cc.alters {
            let Some((j, nf)) = field_named(t, name) else {
                continue;
            };
            let Some(of) = pair.and_then(|pi| pi.cols.old_of(j).and_then(|i| pi.ot.fields.get(i)))
            else {
                continue;
            };
            alter_column(cn, e, t, of, nf, *ty, *comp, out);
        }
    }
    for (p, cc) in &per {
        let Some((e, _)) = table_of(p) else { continue };
        for name in &cc.drops {
            out.stmts.push(format!(
                "ALTER TABLE {} DROP COLUMN {}",
                cn.table(&e.text),
                cn.col(name)
            ));
        }
    }
    let mut new_fks: Vec<String> = Vec::new();
    for id in &added {
        let Some(e) = new.get(*id) else { continue };
        let Some(t) = e.table() else { continue };
        let (create, td) = create_added_table(cn, e, t, &mut out.problems);
        out.stmts.push(create);
        out.stmts.extend(td.after);
        out.stmts.extend(td.indexes);
        let tref = cn.table(&e.text);
        new_fks.extend(
            td.fks
                .iter()
                .filter(|f| !f.dangling)
                .map(|f| f.alter(&tref, " ")),
        );
    }
    let mut key_adds: Vec<(TablePair, usize)> = per
        .iter()
        .flat_map(|(p, cc)| cc.added_cons.iter().map(move |&ni| (*p, ni)))
        .collect();
    key_adds.extend(temp.iter().map(|(p, _, ni)| (*p, *ni)));
    for (p, ni) in &key_adds {
        if let Some((e, Some(t), c)) = new_cons(p, *ni).filter(|x| !is_fk(x.2)) {
            out.stmts.push(add_key(cn, e, t, c));
        }
    }
    for (table_pair, ni) in &key_adds {
        if let Some((element, Some(table), constraint)) =
            new_cons(table_pair, *ni).filter(|x| is_fk(x.2))
        {
            let s = add_fk(cn, element, table, *ni, constraint, &mut out.problems);
            out.stmts.extend(s);
        }
    }
    out.stmts.extend(new_fks);
}
