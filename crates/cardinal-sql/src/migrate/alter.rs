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
        .flat_map(|(table_pair, cc)| {
            let nt = new.get(table_pair.new).and_then(|e| e.table());
            cc.alters
                .iter()
                .filter(|(_, v)| v.0)
                .filter_map(move |(name, _)| {
                    nt.and_then(|t| field_named(t, name))
                        .map(|(i, _)| (table_pair.new, i))
                })
        })
        .collect();
    let mut temp: Vec<(TablePair, usize, usize)> = Vec::new();
    for pair in &analysis.pairs {
        for &(oi, ni) in &pair.cons {
            let constraint = &pair.nt.constraints[ni];
            let own = constraint
                .fields
                .iter()
                .any(|&i| changed_cols.contains(&(pair.new.id, i)));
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
                temp.push((pair.ids(), oi, ni));
            }
        }
    }
    let old_cons = |table_pair: &TablePair, oi: usize| {
        old.get(table_pair.old).and_then(|element| {
            element
                .table()
                .and_then(|t| t.constraints.get(oi))
                .map(|c| (element, element.table(), c))
        })
    };
    let new_cons = |table_pair: &TablePair, ni: usize| {
        new.get(table_pair.new).and_then(|element| {
            element
                .table()
                .and_then(|t| t.constraints.get(ni))
                .map(|c| (element, element.table(), c))
        })
    };
    let is_fk = |c: &Constraint| c.kind == ConstraintKind::ForeignKey;

    for (table_pair, cc) in &per {
        for &oi in &cc.removed_cons {
            if let Some((element, _, constraint)) = old_cons(table_pair, oi).filter(|x| is_fk(x.2))
            {
                out.stmts.push(drop_fk(co, element, oi, constraint));
            }
        }
    }
    for (table_pair, oi, _) in &temp {
        if let Some((element, _, constraint)) = old_cons(table_pair, *oi).filter(|x| is_fk(x.2)) {
            out.stmts.push(drop_fk(co, element, *oi, constraint));
        }
    }
    let mut key_drops: Vec<(TablePair, usize)> = per
        .iter()
        .flat_map(|(p, cc)| cc.removed_cons.iter().map(move |&oi| (*p, oi)))
        .collect();
    key_drops.extend(temp.iter().map(|(p, oi, _)| (*p, *oi)));
    for (table_pair, oi) in key_drops {
        if let Some((element, Some(table), constraint)) =
            old_cons(&table_pair, oi).filter(|x| !is_fk(x.2))
        {
            let statement = drop_key(co, element, table, constraint, &mut out.problems);
            out.stmts.push(statement);
        }
    }
    for id in &removed {
        if let Some(element) = old.get(*id) {
            out.stmts
                .push(format!("DROP TABLE {}", co.table(&element.text)));
        }
    }
    for (_, from, to) in &renamed {
        out.stmts.push(rename_table(co, cn, from, to));
    }
    let table_of = |p: &TablePair| new.get(p.new).and_then(|e| e.table().map(|t| (e, t)));
    for (table_pair, cc) in &per {
        let Some((element, _)) = table_of(table_pair) else {
            continue;
        };
        for (from, to) in &cc.renames {
            out.stmts.push(rename_column(cn, &element.text, from, to));
        }
    }
    for (table_pair, cc) in &per {
        let Some((element, table)) = table_of(table_pair) else {
            continue;
        };
        for name in &cc.adds {
            if let Some((_, field)) = field_named(table, name) {
                let text = add_column(cn, element, field, &mut out.problems);
                out.stmts.push(text);
            }
        }
    }
    for (table_pair, cc) in &per {
        let Some((element, table)) = table_of(table_pair) else {
            continue;
        };
        let pair = analysis.pair_by_new(table_pair.new);
        for (name, (ty, comp)) in &cc.alters {
            let Some((j, nf)) = field_named(table, name) else {
                continue;
            };
            let Some(of) = pair.and_then(|pi| pi.cols.old_of(j).and_then(|i| pi.ot.fields.get(i)))
            else {
                continue;
            };
            alter_column(cn, element, table, of, nf, *ty, *comp, out);
        }
    }
    for (table_pair, cc) in &per {
        let Some((element, _)) = table_of(table_pair) else {
            continue;
        };
        for name in &cc.drops {
            out.stmts.push(format!(
                "ALTER TABLE {} DROP COLUMN {}",
                cn.table(&element.text),
                cn.col(name)
            ));
        }
    }
    let mut new_fks: Vec<String> = Vec::new();
    for id in &added {
        let Some(element) = new.get(*id) else {
            continue;
        };
        let Some(table) = element.table() else {
            continue;
        };
        let (create, td) = create_added_table(cn, element, table, &mut out.problems);
        out.stmts.push(create);
        out.stmts.extend(td.after);
        out.stmts.extend(td.indexes);
        let tref = cn.table(&element.text);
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
    for (table_pair, ni) in &key_adds {
        if let Some((element, Some(table), constraint)) =
            new_cons(table_pair, *ni).filter(|x| !is_fk(x.2))
        {
            out.stmts.push(add_key(cn, element, table, constraint));
        }
    }
    for (table_pair, ni) in &key_adds {
        if let Some((element, Some(table), constraint)) =
            new_cons(table_pair, *ni).filter(|x| is_fk(x.2))
        {
            let statements = add_fk(cn, element, table, *ni, constraint, &mut out.problems);
            out.stmts.extend(statements);
        }
    }
    out.stmts.extend(new_fks);
}
