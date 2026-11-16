//! Migration script for SQLite.
//!
//! SQLite can rename tables and columns and add or drop plain columns, but cannot
//! change types, nullability, defaults or constraints in place. When a table needs
//! more than that, it is rebuilt following the procedure in the SQLite documentation
//! (<https://www.sqlite.org/lang_altertable.html#otheralter>): create `new_<table>`,
//! copy the rows of the surviving columns, drop the old table and rename the copy,
//! all inside a transaction with foreign-key enforcement off.

use std::collections::BTreeSet;

use cardinal_core::model::*;
use cardinal_i18n::tr;

use super::analysis::Analysis;
use super::change::{Change, TablePair};
use super::grouping::group;
use super::script::Out;
use super::statements::*;
use crate::render::{problem, Ctx};
use crate::types::SqlType;
use crate::{Dialect, Severity};

/// Appends the SQLite statements for `changes` to `out`.
///
/// First decides which tables need a rebuild: any constraint change, any column alteration
/// whose affinity or complement changes, and any added or dropped column that is a key,
/// is referenced, is `NOT NULL` without a default, or has a non-constant default.
/// Other changes use plain `ALTER`. The pragma, transaction and `foreign_key_check`
/// wrapper is emitted only when at least one table is rebuilt.
pub(super) fn sqlite_script(
    changes: &[Change],
    analysis: &Analysis,
    co: &Ctx,
    cn: &Ctx,
    out: &mut Out,
) {
    let (removed, added, renamed, per) = group(changes);
    let (old, new) = (co.diagram, cn.diagram);

    let mut rebuild: BTreeSet<TablePair> = BTreeSet::new();
    for (table_pair, cc) in &per {
        let ot = old.get(table_pair.old).and_then(|e| e.table());
        let nt = new.get(table_pair.new).and_then(|e| e.table());
        let (Some(ot), Some(nt)) = (ot, nt) else {
            continue;
        };
        let in_cons = |t: &Table, i: usize| {
            t.constraints.iter().any(|c| c.fields.contains(&i))
                || t.fields.get(i).is_some_and(|f| f.primary_key || f.unique)
        };
        let referenced_by_others = |id: ElementId, i: usize, diagram: &Diagram| {
            diagram.elements.iter().filter_map(|e| e.table()).any(|t| {
                t.constraints
                    .iter()
                    .any(|c| c.references == Some(id) && c.referenced_fields.contains(&i))
            })
        };
        let pair = analysis.pair_by_new(table_pair.new);
        let alter_needs_rebuild = cc.alters.iter().any(|(name, (ty, comp))| {
            let Some((j, nf)) = field_named(nt, name) else {
                return false;
            };
            let of = pair.and_then(|pi| pi.cols.old_of(j).and_then(|i| pi.ot.fields.get(i)));
            *comp
                || (*ty
                    && of.is_none_or(|of| {
                        SqlType::of(of).render(Dialect::Sqlite)
                            != SqlType::of(nf).render(Dialect::Sqlite)
                    }))
        });
        let needs = alter_needs_rebuild
            || !cc.removed_cons.is_empty()
            || !cc.added_cons.is_empty()
            || cc.drops.iter().any(|n| {
                field_named(ot, n).is_some_and(|(i, _)| {
                    in_cons(ot, i) || referenced_by_others(table_pair.old, i, old)
                })
            })
            || cc.adds.iter().any(|n| {
                field_named(nt, n).is_some_and(|(i, f)| {
                    let complement = Complement::parse(&f.complement);
                    in_cons(nt, i)
                        || (complement.not_null == Some(true) && complement.default.is_none())
                        || complement.default.as_deref().is_some_and(|d| {
                            d.starts_with('(') || d.to_uppercase().starts_with("CURRENT_")
                        })
                })
            });
        if needs {
            rebuild.insert(*table_pair);
        }
    }
    if !rebuild.is_empty() {
        out.stmts.push("PRAGMA foreign_keys = OFF".into());
        out.stmts.push("BEGIN TRANSACTION".into());
    }
    for id in &removed {
        if let Some(element) = old.get(*id) {
            out.stmts
                .push(format!("DROP TABLE {}", co.table(&element.text)));
        }
    }
    for (table_pair, from, to) in &renamed {
        if !rebuild.contains(table_pair) {
            out.stmts.push(rename_table(co, cn, from, to));
        }
    }
    let table_of = |p: &TablePair| new.get(p.new).and_then(|e| e.table().map(|t| (e, t)));
    for (table_pair, cc) in per.iter().filter(|(p, _)| !rebuild.contains(p)) {
        let Some((element, table)) = table_of(table_pair) else {
            continue;
        };
        for (from, to) in &cc.renames {
            out.stmts.push(rename_column(cn, &element.text, from, to));
        }
        for name in &cc.adds {
            if let Some((_, field)) = field_named(table, name) {
                let text = add_column(cn, element, field, &mut out.problems);
                out.stmts.push(text);
            }
        }
        for name in &cc.drops {
            out.stmts.push(format!(
                "ALTER TABLE {} DROP COLUMN {}",
                cn.table(&element.text),
                cn.col(name)
            ));
        }
        for name in cc.alters.keys() {
            problem(
                &mut out.problems,
                element.id,
                Severity::Info,
                tr!(
                    "sql.problem.sqlite_same_affinity",
                    table = element.text,
                    column = name
                ),
            );
        }
    }
    for table_pair in &rebuild {
        let (Some((element, table)), Some(oe)) = (table_of(table_pair), old.get(table_pair.old))
        else {
            continue;
        };
        problem(
            &mut out.problems,
            element.id,
            Severity::Info,
            tr!("sql.problem.sqlite_rebuild", table = element.text),
        );
        let tmp_raw = format!("new_{}", cn.raw_table(&element.text));
        let tmp = match cn.schema() {
            Some(schema) => format!(
                "{}.{}",
                cn.dialect.ident(schema),
                cn.dialect.ident(&tmp_raw)
            ),
            None => cn.dialect.ident(&tmp_raw),
        };
        let td = cn.table_ddl_as(element, table, &tmp, &mut out.problems);
        out.stmts.push(td.create);
        let pair = analysis.pair_by_old(table_pair.old);
        let copied: Vec<(String, String)> = table
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.separator)
            .filter_map(|(j, f)| {
                let of = pair.and_then(|pi| pi.cols.old_of(j).and_then(|i| pi.ot.fields.get(i)))?;
                Some((cn.col(&f.name), cn.col(&of.name)))
            })
            .collect();
        if !copied.is_empty() {
            let (new_columns, old_columns): (Vec<String>, Vec<String>) = copied.into_iter().unzip();
            out.stmts.push(format!(
                "INSERT INTO {tmp} ({}) SELECT {} FROM {}",
                new_columns.join(", "),
                old_columns.join(", "),
                co.table(&oe.text)
            ));
        }
        out.stmts.push(format!("DROP TABLE {}", co.table(&oe.text)));
        out.stmts.push(format!(
            "ALTER TABLE {tmp} RENAME TO {}",
            cn.bare_table(&element.text)
        ));
        out.stmts.extend(cn.fk_indexes(element, table));
    }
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
    }
    if !rebuild.is_empty() {
        out.stmts.push("PRAGMA foreign_key_check".into());
        out.stmts.push("COMMIT".into());
        out.stmts.push("PRAGMA foreign_keys = ON".into());
    }
}
