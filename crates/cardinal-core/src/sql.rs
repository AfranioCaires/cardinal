//! SQL DDL generation from a logical diagram.
//!
//! [`generate`] emits a `CREATE TABLE` per table, then every `ALTER TABLE ... ADD
//! CONSTRAINT` for named keys and foreign keys. Unnamed single-column primary and
//! unique keys are written inline. Foreign keys come last so table order never matters.
//! Instead of failing on incomplete models it writes placeholders (`???`) and records a
//! [`Problem`] per issue, so the preview is always shown with its warnings. The
//! statement terminator and a name prefix are read from the diagram's
//! [`extra`](crate::extra) map.

use crate::model::*;
use cardinal_i18n::tr;

/// A defect found while generating SQL; the output still contains a best-effort statement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub table: ElementId,
    pub message: String,
}

/// Generated script plus its warnings.
pub struct Ddl {
    /// The full script, starting with a comment header with the diagram name.
    pub text: String,
    pub problems: Vec<Problem>,
}

fn cols(t: &Table, idx: &[usize]) -> String {
    let names: Vec<&str> = idx
        .iter()
        .map(|&i| {
            t.fields
                .get(i)
                .map(|f| {
                    if f.name.trim().is_empty() {
                        "?"
                    } else {
                        f.name.as_str()
                    }
                })
                .unwrap_or("???")
        })
        .collect();
    format!("({})", names.join(", "))
}

/// Generates the DDL of every table in `d`, in element order.
///
/// Flags tables with no columns or no primary key, columns with no type, foreign keys without
/// a valid target, and foreign keys whose column counts or types do not match. Type
/// comparison ignores case and surrounding whitespace.
pub fn generate(d: &Diagram) -> Ddl {
    let sep = d
        .extra
        .get(extra::STATEMENT_SEPARATOR)
        .cloned()
        .unwrap_or_else(|| ";".into());
    let pre = d
        .extra
        .get(extra::SCHEMA_PREFIX)
        .cloned()
        .unwrap_or_default();
    let mut out = format!("/* {}: */\n", d.name);
    let mut fks = String::new();
    let mut problems = Vec::new();

    for e in &d.elements {
        let Some(t) = e.table() else { continue };
        let tname = format!("{pre}{}", e.text);
        let columns: Vec<(usize, &Field)> = t
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.separator)
            .collect();
        if columns.is_empty() {
            problems.push(Problem {
                table: e.id,
                message: tr!("core.sql.no_fields", table = e.text),
            });
        }
        let pk = t
            .constraints
            .iter()
            .find(|c| c.kind == ConstraintKind::PrimaryKey && !c.fields.is_empty());
        let inline_pk = pk
            .filter(|c| c.name.is_empty() && c.fields.len() == 1)
            .map(|c| c.fields[0]);
        let inline_uniques: Vec<usize> = t
            .constraints
            .iter()
            .filter(|c| {
                c.kind == ConstraintKind::Unique && c.name.is_empty() && c.fields.len() == 1
            })
            .map(|c| c.fields[0])
            .collect();

        let mut lines: Vec<String> = Vec::new();
        for (i, f) in &columns {
            if f.data_type.trim().is_empty() {
                problems.push(Problem {
                    table: e.id,
                    message: tr!("core.sql.no_type", table = e.text, field = f.name),
                });
            }
            let mut l = format!("    {}", f.name);
            for part in [f.data_type.trim(), f.complement.trim()] {
                if !part.is_empty() {
                    l.push(' ');
                    l.push_str(part);
                }
            }
            if inline_pk == Some(*i) {
                l.push_str(" PRIMARY KEY");
            }
            if inline_uniques.contains(i) {
                l.push_str(" UNIQUE");
            }
            lines.push(l);
        }
        if pk.is_none() {
            problems.push(Problem {
                table: e.id,
                message: tr!("core.sql.no_pk", table = e.text),
            });
        }
        if let Some(c) = pk.filter(|c| c.name.is_empty() && c.fields.len() > 1) {
            lines.push(format!("    PRIMARY KEY {}", cols(t, &c.fields)));
        }
        for c in t
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::Unique && c.name.is_empty() && c.fields.len() > 1)
        {
            lines.push(format!("    UNIQUE {}", cols(t, &c.fields)));
        }
        out.push_str(&format!(
            "\nCREATE TABLE {tname} (\n{}\n){sep}\n",
            lines.join(",\n")
        ));

        for c in t
            .constraints
            .iter()
            .filter(|c| c.kind != ConstraintKind::ForeignKey && !c.name.is_empty())
        {
            let what = if c.kind == ConstraintKind::PrimaryKey {
                "PRIMARY KEY"
            } else {
                "UNIQUE"
            };
            out.push_str(&format!(
                " \nALTER TABLE {tname} ADD CONSTRAINT {pre}{} {what} {}{sep}\n",
                c.name,
                cols(t, &c.fields)
            ));
        }

        for (ci, c) in t
            .constraints
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == ConstraintKind::ForeignKey)
        {
            let name = if c.name.is_empty() {
                format!("{pre}FK_{}_{}", e.text, ci + 1)
            } else {
                format!("{pre}{}", c.name)
            };
            let reference = c
                .references
                .and_then(|r| d.get(r))
                .and_then(|r| r.table().map(|rt| (r, rt)));
            let refs = match reference {
                Some((r, rt)) => format!("{pre}{} {}", r.text, cols(rt, &c.referenced_fields)),
                None => {
                    problems.push(Problem {
                        table: e.id,
                        message: tr!("core.sql.fk_no_source", table = e.text),
                    });
                    "??? (???)".into()
                }
            };
            if let Some((r, rt)) = reference {
                if c.fields.len() != c.referenced_fields.len() {
                    problems.push(Problem {
                        table: e.id,
                        message: tr!(
                            "core.sql.fk_count_mismatch",
                            table = e.text,
                            referenced = r.text
                        ),
                    });
                }
                for (a, b) in c.fields.iter().zip(&c.referenced_fields) {
                    if let (Some(fa), Some(fb)) = (t.fields.get(*a), rt.fields.get(*b)) {
                        if !fa
                            .data_type
                            .trim()
                            .eq_ignore_ascii_case(fb.data_type.trim())
                        {
                            problems.push(Problem {
                                table: e.id,
                                message: tr!(
                                    "core.sql.fk_type_mismatch",
                                    table = e.text,
                                    field = fa.name,
                                    field_type = fa.data_type,
                                    referenced = r.text,
                                    referenced_field = fb.name,
                                    referenced_type = fb.data_type
                                ),
                            });
                        }
                    }
                }
            }
            let mut s = format!(" \nALTER TABLE {tname} ADD CONSTRAINT {name}\n    FOREIGN KEY {}\n    REFERENCES {refs}", cols(t, &c.fields));
            match (c.on_delete.trim(), c.on_update.trim()) {
                ("", "") => {}
                (del, "") => s.push_str(&format!("\n    ON DELETE {del}")),
                ("", upd) => s.push_str(&format!("\n    ON UPDATE {upd}")),
                (del, upd) => s.push_str(&format!("\n    ON DELETE {del} ON UPDATE {upd}")),
            }
            s.push_str(&sep);
            s.push('\n');
            fks.push_str(&s);
        }
    }
    out.push_str(&fks);
    Ddl {
        text: out,
        problems,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_extra(key: &str, value: &str) -> String {
        let mut d = Diagram::new(DiagramKind::Logical, "t");
        let table = d.add(
            ElementKind::Table(Table {
                fields: vec![Field {
                    name: "id".into(),
                    data_type: "INT".into(),
                    primary_key: true,
                    ..Field::default()
                }],
                ..Table::default()
            }),
            crate::geom::Rect::default(),
            "tbl",
        );
        let _ = table;
        d.extra.insert(key.into(), value.into());
        generate(&d).text
    }

    #[test]
    fn extra_keys_set_prefix_and_separator() {
        assert!(with_extra(extra::SCHEMA_PREFIX, "x_").contains("x_tbl"));
        assert!(with_extra(extra::STATEMENT_SEPARATOR, "\nGO").contains("GO"));
    }
}
