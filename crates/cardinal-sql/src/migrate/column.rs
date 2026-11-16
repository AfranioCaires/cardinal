//! `ALTER COLUMN` statements per dialect.

use cardinal_core::model::*;
use cardinal_i18n::tr;

use super::script::Out;
use crate::render::{problem, Ctx, Inline};
use crate::types::SqlType;
use crate::{Dialect, Severity};

/// Appends the statements that change column `of` into `nf` in table `table` of element `element`.
///
/// `type_changed` and `comp_changed` say which aspects the diff found. MySQL restates
/// the whole column with `MODIFY COLUMN`. PostgreSQL alters type, nullability and default
/// separately; SQL Server restates type and nullability together and can only add a
/// default, and Oracle uses one `MODIFY`. Changes that no `ALTER` can express, such as
/// toggling auto-increment or editing an unrecognised clause, are reported as manual steps.
pub(super) fn alter_column(
    cn: &Ctx,
    element: &Element,
    table: &Table,
    of: &Field,
    nf: &Field,
    type_changed: bool,
    comp_changed: bool,
    out: &mut Out,
) {
    let in_pk = table
        .fields
        .iter()
        .position(|f| std::ptr::eq(f, nf))
        .is_some_and(|i| table.primary_key().contains(&i));
    let tref = cn.table(&element.text);
    let column = cn.col(&nf.name);
    let (ot, nt) = (SqlType::of(of), SqlType::of(nf));
    let (oc, nc) = (
        Complement::parse(&of.complement),
        Complement::parse(&nf.complement),
    );
    let nn_changed = comp_changed && oc.not_null.unwrap_or(false) != nc.not_null.unwrap_or(false);
    let def_changed = comp_changed && oc.default != nc.default;
    let rest_changed =
        comp_changed && oc.rest.join(" ").to_uppercase() != nc.rest.join(" ").to_uppercase();
    let auto_changed = ot.is_auto() != nt.is_auto();
    let base_type = if cn.generic() {
        nf.data_type.trim().to_string()
    } else {
        nt.base().render(cn.dialect)
    };
    let manual = |out: &mut Out, what: &str| {
        problem(
            &mut out.problems,
            element.id,
            Severity::Warning,
            tr!(
                "sql.problem.manual_change",
                what = what,
                table = element.text,
                column = nf.name
            ),
        );
    };
    if cn.dialect == Dialect::MySql {
        let def = cn.column_def(element, nf, Inline::No, Inline::No, &mut out.problems);
        out.stmts
            .push(format!("ALTER TABLE {tref} MODIFY COLUMN {def}"));
        return;
    }
    if auto_changed && !cn.generic() {
        manual(out, tr!("sql.manual.auto_increment"));
    }
    if rest_changed {
        manual(out, tr!("sql.manual.complement_part"));
    }
    match cn.dialect {
        Dialect::PostgreSql | Dialect::Generic => {
            if type_changed {
                let kw = if cn.generic() {
                    "SET DATA TYPE"
                } else {
                    "TYPE"
                };
                out.stmts.push(format!(
                    "ALTER TABLE {tref} ALTER COLUMN {column} {kw} {base_type}"
                ));
            }
            if nn_changed {
                let v = if nc.not_null == Some(true) {
                    "SET NOT NULL"
                } else {
                    "DROP NOT NULL"
                };
                out.stmts
                    .push(format!("ALTER TABLE {tref} ALTER COLUMN {column} {v}"));
            }
            if def_changed {
                match &nc.default {
                    Some(x) => out.stmts.push(format!(
                        "ALTER TABLE {tref} ALTER COLUMN {column} SET DEFAULT {x}"
                    )),
                    None => out.stmts.push(format!(
                        "ALTER TABLE {tref} ALTER COLUMN {column} DROP DEFAULT"
                    )),
                }
            }
        }
        Dialect::SqlServer => {
            if type_changed || nn_changed {
                let text = if nc.not_null == Some(true) || in_pk {
                    "NOT NULL"
                } else {
                    "NULL"
                };
                out.stmts.push(format!(
                    "ALTER TABLE {tref} ALTER COLUMN {column} {base_type} {text}"
                ));
            }
            if def_changed {
                match (&oc.default, &nc.default) {
                    (None, Some(x)) => out
                        .stmts
                        .push(format!("ALTER TABLE {tref} ADD DEFAULT {x} FOR {column}")),
                    _ => manual(out, tr!("sql.manual.default")),
                }
            }
        }
        Dialect::Oracle => {
            let mut parts = Vec::new();
            if type_changed {
                parts.push(base_type);
            }
            if def_changed {
                parts.push(format!(
                    "DEFAULT {}",
                    nc.default.clone().unwrap_or_else(|| "NULL".into())
                ));
            }
            if nn_changed {
                parts.push(if nc.not_null == Some(true) {
                    "NOT NULL".into()
                } else {
                    "NULL".into()
                });
            }
            if !parts.is_empty() {
                out.stmts.push(format!(
                    "ALTER TABLE {tref} MODIFY ({column} {})",
                    parts.join(" ")
                ));
            }
        }
        Dialect::MySql | Dialect::Sqlite => {}
    }
}
