//! `ALTER COLUMN` statements per dialect.

use cardinal_core::model::*;
use cardinal_i18n::tr;

use super::script::Out;
use crate::render::{problem, Ctx};
use crate::types::Complement;
use crate::{Dialect, Severity};

/// Appends the statements that change column `of` into `nf` in table `t` of element `e`.
///
/// `type_changed` and `comp_changed` say which aspects the diff found. MySQL restates
/// the whole column with `MODIFY COLUMN`. PostgreSQL alters type, nullability and default
/// separately; SQL Server restates type and nullability together and can only add a
/// default, and Oracle uses one `MODIFY`. Changes that no `ALTER` can express, such as
/// toggling auto-increment or editing an unrecognised clause, are reported as manual steps.
pub(super) fn alter_column(
    cn: &Ctx,
    e: &Element,
    t: &Table,
    of: &Field,
    nf: &Field,
    type_changed: bool,
    comp_changed: bool,
    out: &mut Out,
) {
    let idx = t.fields.iter().position(|f| std::ptr::eq(f, nf));
    let in_pk = idx.is_some_and(|i| {
        t.constraints
            .iter()
            .any(|c| c.kind == ConstraintKind::PrimaryKey && c.fields.contains(&i))
    });
    let tref = cn.table(&e.text);
    let c = cn.col(&nf.name);
    let (ot, nt) = (Ctx::canonical(of), Ctx::canonical(nf));
    let (oc, nc) = (
        Complement::parse(&of.complement),
        Complement::parse(&nf.complement),
    );
    let nn_changed = comp_changed && oc.not_null.unwrap_or(false) != nc.not_null.unwrap_or(false);
    let def_changed = comp_changed && oc.default != nc.default;
    let rest_changed = comp_changed && oc.rest_key() != nc.rest_key();
    let auto_changed = ot.is_auto() != nt.is_auto();
    let base_type = if cn.generic() {
        nf.data_type.trim().to_string()
    } else {
        nt.base().render(cn.d)
    };
    let manual = |out: &mut Out, what: &str| {
        problem(
            &mut out.problems,
            e.id,
            Severity::Warning,
            tr!(
                "sql.problem.manual_change",
                what = what,
                table = e.text,
                column = nf.name
            ),
        );
    };
    if cn.d == Dialect::MySql {
        let def = cn.column_def(e, nf, None, None, &mut Vec::new());
        out.push(format!("ALTER TABLE {tref} MODIFY COLUMN {def}"));
        return;
    }
    if auto_changed && !cn.generic() {
        manual(out, tr!("sql.manual.auto_increment"));
    }
    if rest_changed {
        manual(out, tr!("sql.manual.complement_part"));
    }
    match cn.d {
        Dialect::PostgreSql | Dialect::Generic => {
            if type_changed {
                let kw = if cn.generic() {
                    "SET DATA TYPE"
                } else {
                    "TYPE"
                };
                out.push(format!(
                    "ALTER TABLE {tref} ALTER COLUMN {c} {kw} {base_type}"
                ));
            }
            if nn_changed {
                let v = if nc.not_null == Some(true) {
                    "SET NOT NULL"
                } else {
                    "DROP NOT NULL"
                };
                out.push(format!("ALTER TABLE {tref} ALTER COLUMN {c} {v}"));
            }
            if def_changed {
                match &nc.default {
                    Some(x) => out.push(format!(
                        "ALTER TABLE {tref} ALTER COLUMN {c} SET DEFAULT {x}"
                    )),
                    None => out.push(format!("ALTER TABLE {tref} ALTER COLUMN {c} DROP DEFAULT")),
                }
            }
        }
        Dialect::SqlServer => {
            if type_changed || nn_changed {
                let n = if nc.not_null == Some(true) || in_pk {
                    "NOT NULL"
                } else {
                    "NULL"
                };
                out.push(format!(
                    "ALTER TABLE {tref} ALTER COLUMN {c} {base_type} {n}"
                ));
            }
            if def_changed {
                match (&oc.default, &nc.default) {
                    (None, Some(x)) => {
                        out.push(format!("ALTER TABLE {tref} ADD DEFAULT {x} FOR {c}"))
                    }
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
                out.push(format!(
                    "ALTER TABLE {tref} MODIFY ({c} {})",
                    parts.join(" ")
                ));
            }
        }
        Dialect::MySql | Dialect::Sqlite => {}
    }
}
