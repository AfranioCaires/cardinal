//! DBML export of the logical model (<https://dbml.dbdiagram.io/docs/>).
//!
//! [`dbml`] writes one `Table` block per logical table and `Ref` lines for foreign keys.
//! Names and types that are not plain identifiers are quoted. Defaults, increment, unique and
//! not-null are recovered from each field's free-text complement, which is how brModelo
//! files stored them. Composite keys and named constraints become an `indexes` block.

use cardinal_core::*;
use cardinal_i18n::tr;

use crate::graph;

/// True when `s` is a plain DBML identifier (ASCII letters, digits and `_`, not starting with a digit).
fn bare(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(chars.next(), Some(f) if f.is_ascii_alphabetic() || f == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Renders an identifier, quoting and escaping it unless it is bare.
fn name(text: &str) -> String {
    if bare(text) {
        text.to_string()
    } else {
        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// Renders a column type. An empty type becomes `varchar`; `NAME` or `NAME(1, 2)` stays bare with spaces removed;
/// anything else (such as `DOUBLE PRECISION`) is quoted.
fn ty(s: &str) -> String {
    let text = s.trim();
    if text.is_empty() {
        return "varchar".into();
    }
    let (base, args) = match text.find('(') {
        Some(i) if text.ends_with(')') => (&text[..i], Some(&text[i + 1..text.len() - 1])),
        _ => (text, None),
    };
    let args_ok = args.is_none_or(|a| {
        a.chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == ' ')
    });
    if bare(base) && args_ok {
        text.replace(' ', "")
    } else {
        format!("\"{}\"", text.replace('"', "\\\""))
    }
}

/// Renders a note literal, using triple quotes when the text spans several lines.
fn note(text: &str) -> String {
    if text.contains('\n') {
        format!(
            "'''{}'''",
            text.replace('\\', "\\\\").replace("'''", "\\'''")
        )
    } else {
        format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
    }
}

/// Maps an `ON DELETE` / `ON UPDATE` action to its DBML spelling, or `None` for unknown text.
fn action(text: &str) -> Option<&'static str> {
    match text.trim().to_uppercase().as_str() {
        "CASCADE" => Some("cascade"),
        "RESTRICT" => Some("restrict"),
        "SET NULL" => Some("set null"),
        "SET DEFAULT" => Some("set default"),
        "NO ACTION" => Some("no action"),
        _ => None,
    }
}

/// Extracts the value after `DEFAULT` in a field complement, or `None` when there is none.
///
/// A quoted value keeps its quotes; otherwise the token runs to the next whitespace or comma.
pub(crate) fn default_of(complement: &str) -> Option<String> {
    let up = complement.to_uppercase();
    let i = up.find("DEFAULT")?;
    let rest = complement[i + 7..].trim_start();
    if rest.is_empty() {
        return None;
    }
    if let Some(stripped) = rest.strip_prefix('\'') {
        let end = stripped.find('\'')?;
        return Some(format!("'{}'", &stripped[..end]));
    }
    let tok: String = rest
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != ',')
        .collect();
    Some(tok)
}

/// True when the field is auto-numbered: `AUTO_INCREMENT`, `AUTOINCREMENT` or `IDENTITY` in the complement, or a `SERIAL` / `IDENTITY` type.
pub(crate) fn is_increment(field: &Field) -> bool {
    let c = field.complement.to_uppercase();
    let text = field.data_type.to_uppercase();
    c.contains("AUTO_INCREMENT")
        || c.contains("AUTOINCREMENT")
        || c.contains("IDENTITY")
        || text.contains("SERIAL")
        || text.contains("IDENTITY")
}

/// Renders a column list for a `Ref`: bare for one column, parenthesized for several.
fn cols(table: &Table, idx: &[usize]) -> String {
    let v: Vec<String> = graph::col_names(table, idx)
        .iter()
        .map(|n| name(n))
        .collect();
    if v.len() == 1 {
        v[0].clone()
    } else {
        format!("({})", v.join(", "))
    }
}

/// Exports the logical tables of `d` as DBML.
///
/// Foreign keys whose parent is missing, or whose column counts differ, are skipped. A reference is
/// many-to-one (`>`) when either end allows many, else one-to-one (`-`).
pub fn dbml(diagram: &Diagram) -> String {
    let mut out = String::new();
    out.push_str(&tr!(
        "interop.generated_dbml",
        name = diagram.name.replace('\n', " ")
    ));
    if !diagram.notes.trim().is_empty() || !diagram.name.trim().is_empty() {
        out.push_str(&format!(
            "Project {} {{\n  database_type: 'Generic'\n",
            name(&diagram.name)
        ));
        if !diagram.notes.trim().is_empty() {
            out.push_str(&format!("  Note: {}\n", note(diagram.notes.trim())));
        }
        out.push_str("}\n");
    }
    for (e, t) in graph::tables(diagram) {
        out.push_str(&format!("\nTable {} {{\n", name(&e.text)));
        let pk = graph::pk_fields(t);
        let single_pk = (pk.len() == 1).then(|| pk[0]);
        for (i, field) in t.fields.iter().enumerate().filter(|(_, f)| !f.separator) {
            let mut s = Vec::new();
            if single_pk == Some(i) {
                s.push("pk".to_string());
            }
            if is_increment(field) {
                s.push("increment".into());
            }
            if graph::is_unique_col(t, i) && single_pk != Some(i) {
                s.push("unique".into());
            }
            if graph::not_null(t, i) && single_pk != Some(i) {
                s.push("not null".into());
            }
            if let Some(v) = default_of(&field.complement) {
                let v = if v.starts_with('\'')
                    || v.parse::<f64>().is_ok()
                    || matches!(v.to_lowercase().as_str(), "true" | "false" | "null")
                {
                    v
                } else {
                    format!("`{v}`")
                };
                s.push(format!("default: {v}"));
            }
            let desc = graph::describe(&field.dictionary, &field.notes);
            let extra = if field.complement.trim().is_empty() {
                String::new()
            } else {
                format!("complement: {}", field.complement.trim())
            };
            let text = [desc, extra]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            if !text.is_empty() {
                s.push(format!("note: {}", note(&text)));
            }
            let settings = if s.is_empty() {
                String::new()
            } else {
                format!(" [{}]", s.join(", "))
            };
            out.push_str(&format!(
                "  {} {}{}\n",
                name(&field.name),
                ty(&field.data_type),
                settings
            ));
        }
        let mut idx = Vec::new();
        for c in &t.constraints {
            let named = if c.name.trim().is_empty() {
                String::new()
            } else {
                format!(", name: {}", note(c.name.trim()))
            };
            match c.kind {
                ConstraintKind::PrimaryKey
                    if c.fields.len() > 1
                        || (!c.name.trim().is_empty() && !c.fields.is_empty()) =>
                {
                    if c.fields.len() > 1 {
                        idx.push(format!("    {} [pk{named}]", cols_paren(t, &c.fields)));
                    }
                }
                ConstraintKind::Unique if c.fields.len() > 1 || !c.name.trim().is_empty() => {
                    idx.push(format!("    {} [unique{named}]", cols_paren(t, &c.fields)));
                }
                _ => {}
            }
        }
        if !idx.is_empty() {
            out.push_str("\n  indexes {\n");
            for l in idx {
                out.push_str(&l);
                out.push('\n');
            }
            out.push_str("  }\n");
        }
        let desc = graph::describe(&e.dictionary, &e.notes);
        if !desc.is_empty() {
            out.push_str(&format!("\n  Note: {}\n", note(&desc)));
        }
        out.push_str("}\n");
    }
    let mut refs = String::new();
    for (e, table) in graph::tables(diagram) {
        for c in table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let Some(element) = c.references.and_then(|p| diagram.get(p)) else {
                continue;
            };
            let Some(pt) = element.table() else { continue };
            if c.fields.is_empty() || c.fields.len() != c.referenced_fields.len() {
                continue;
            }
            let (child_card, parent_card) = graph::fk_cards(diagram, e.id, c);
            let rel = if child_card.is_many() || parent_card.is_many() {
                ">"
            } else {
                "-"
            };
            let mut s = Vec::new();
            if let Some(a) = action(&c.on_delete) {
                s.push(format!("delete: {a}"));
            }
            if let Some(text) = action(&c.on_update) {
                s.push(format!("update: {text}"));
            }
            let settings = if s.is_empty() {
                String::new()
            } else {
                format!(" [{}]", s.join(", "))
            };
            let label = if c.name.trim().is_empty() {
                String::new()
            } else {
                format!(" {}", name(c.name.trim()))
            };
            refs.push_str(&format!(
                "Ref{label}: {}.{} {rel} {}.{}{settings}\n",
                name(&e.text),
                cols(table, &c.fields),
                name(&element.text),
                cols(pt, &c.referenced_fields)
            ));
        }
    }
    if !refs.is_empty() {
        out.push('\n');
        out.push_str(&refs);
    }
    out
}

/// Renders a column list always parenthesized, as DBML `indexes` require.
fn cols_paren(table: &Table, idx: &[usize]) -> String {
    let v: Vec<String> = graph::col_names(table, idx)
        .iter()
        .map(|n| name(n))
        .collect();
    format!("({})", v.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers() {
        assert_eq!(ty("VARCHAR(80)"), "VARCHAR(80)");
        assert_eq!(ty("DECIMAL(10, 2)"), "DECIMAL(10,2)");
        assert_eq!(ty("DOUBLE PRECISION"), "\"DOUBLE PRECISION\"");
        assert_eq!(name("Funcionário"), "\"Funcionário\"");
        assert_eq!(default_of("NOT NULL DEFAULT 0"), Some("0".into()));
        assert_eq!(default_of("DEFAULT 'a b'"), Some("'a b'".into()));
        assert_eq!(action("set null"), Some("set null"));
    }
}
