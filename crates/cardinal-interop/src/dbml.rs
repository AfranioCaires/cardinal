//! DBML export of the logical model (<https://dbml.dbdiagram.io/docs/>).
//!
//! [`dbml`] writes one `Table` block per logical table and `Ref` lines for foreign keys.
//! Names and types that are not plain identifiers are quoted. Defaults, increment, unique and
//! not-null are recovered from each field's free-text complement, which is how brModelo
//! files stored them. Composite keys and named constraints become an `indexes` block. Table colors, named groups
//! and what the DBML reader kept in `extra` are written back.

use cardinal_core::extra::{
    DBML_ALIAS, DBML_BLOCKS, DBML_CHECKS, DBML_DATABASE_TYPE, DBML_INDEXES, DBML_PROJECT,
};
use cardinal_core::*;
use cardinal_i18n::tr;

use crate::graph;

/// True when `text` is a plain DBML identifier (ASCII letters, digits and `_`, not starting with a digit).
fn bare(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_alphabetic() || first == '_')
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
fn ty(data_type: &str) -> String {
    let text = data_type.trim();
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
        let mut body = text.replace('\\', "\\\\");
        // A run of quotes, or one at the end, would close the literal early.
        if body.contains("''") || body.ends_with('\'') {
            body = body.replace('\'', "\\'");
        }
        format!("'''{body}'''")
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

/// The `default:` value of a field: a string literal, a number or keyword, or else a backtick expression.
fn default_value(complement: &str) -> Option<String> {
    // A whole SQL string is read here, since it may hold doubled quotes.
    let string = Complement::parse(complement).default.and_then(|default| {
        let inner = default.strip_prefix('\'')?.strip_suffix('\'')?;
        Some(note(&inner.replace("''", "'")))
    });
    if string.is_some() {
        return string;
    }
    let default = default_of(complement)?;
    let literal = default.starts_with('\'')
        || default.parse::<f64>().is_ok()
        || matches!(default.to_lowercase().as_str(), "true" | "false" | "null");
    Some(if literal {
        default
    } else {
        format!("`{default}`")
    })
}

/// True when the field is auto-numbered: `AUTO_INCREMENT`, `AUTOINCREMENT` or `IDENTITY` in the complement, or a `SERIAL` / `IDENTITY` type.
pub(crate) fn is_increment(field: &Field) -> bool {
    let complement = field.complement.to_uppercase();
    let text = field.data_type.to_uppercase();
    complement.contains("AUTO_INCREMENT")
        || complement.contains("AUTOINCREMENT")
        || complement.contains("IDENTITY")
        || text.contains("SERIAL")
        || text.contains("IDENTITY")
}

/// Renders a column list for a `Ref`: bare for one column, parenthesized for several.
fn cols(table: &Table, idx: &[usize]) -> String {
    let names: Vec<String> = graph::col_names(table, idx)
        .iter()
        .map(|n| name(n))
        .collect();
    if names.len() == 1 {
        names[0].clone()
    } else {
        format!("({})", names.join(", "))
    }
}

/// Exports the logical tables of `diagram` as DBML.
///
/// Foreign keys whose parent is missing, or whose column counts differ, are skipped. A reference is
/// many-to-one (`>`) when either end allows many, else one-to-one (`-`).
pub fn dbml(diagram: &Diagram) -> String {
    let mut out = String::new();
    out.push_str(&tr!(
        "interop.generated_dbml",
        name = diagram.name.replace('\n', " ")
    ));
    let database = diagram.extra.get(DBML_DATABASE_TYPE);
    let project = diagram.extra.get(DBML_PROJECT);
    if !diagram.notes.trim().is_empty()
        || !diagram.name.trim().is_empty()
        || database.is_some()
        || project.is_some()
    {
        out.push_str(&format!(
            "Project {} {{\n  database_type: {}\n",
            name(&diagram.name),
            note(database.map_or("Generic", String::as_str))
        ));
        for line in project.iter().flat_map(|text| text.lines()) {
            out.push_str(&format!("  {line}\n"));
        }
        if !diagram.notes.trim().is_empty() {
            out.push_str(&format!("  Note: {}\n", note(diagram.notes.trim())));
        }
        out.push_str("}\n");
    }
    for (element, table) in graph::tables(diagram) {
        let alias = element
            .extra
            .get(DBML_ALIAS)
            .map(|alias| format!(" as {}", name(alias)))
            .unwrap_or_default();
        let color = element
            .style
            .fill
            .map(|color| format!(" [headercolor: {}]", color.to_hex()))
            .unwrap_or_default();
        out.push_str(&format!(
            "\nTable {}{alias}{color} {{\n",
            name(&element.text)
        ));
        let pk = graph::pk_fields(table);
        let single_pk = (pk.len() == 1).then(|| pk[0]);
        for (i, field) in table
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.separator)
        {
            let mut parts = Vec::new();
            if single_pk == Some(i) {
                parts.push("pk".to_string());
            }
            if is_increment(field) {
                parts.push("increment".into());
            }
            if graph::is_unique_col(table, i) && single_pk != Some(i) {
                parts.push("unique".into());
            }
            if graph::not_null(table, i) && single_pk != Some(i) {
                parts.push("not null".into());
            }
            if let Some(default) = default_value(&field.complement) {
                parts.push(format!("default: {default}"));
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
                parts.push(format!("note: {}", note(&text)));
            }
            let settings = if parts.is_empty() {
                String::new()
            } else {
                format!(" [{}]", parts.join(", "))
            };
            out.push_str(&format!(
                "  {} {}{}\n",
                name(&field.name),
                ty(&field.data_type),
                settings
            ));
        }
        let mut idx = Vec::new();
        for constraint in &table.constraints {
            let named = if constraint.name.trim().is_empty() {
                String::new()
            } else {
                format!(", name: {}", note(constraint.name.trim()))
            };
            match constraint.kind {
                ConstraintKind::PrimaryKey
                    if constraint.fields.len() > 1
                        || (!constraint.name.trim().is_empty()
                            && !constraint.fields.is_empty()) =>
                {
                    if constraint.fields.len() > 1 {
                        idx.push(format!(
                            "    {} [pk{named}]",
                            cols_paren(table, &constraint.fields)
                        ));
                    }
                }
                ConstraintKind::Unique
                    if constraint.fields.len() > 1 || !constraint.name.trim().is_empty() =>
                {
                    idx.push(format!(
                        "    {} [unique{named}]",
                        cols_paren(table, &constraint.fields)
                    ));
                }
                _ => {}
            }
        }
        if let Some(kept) = element.extra.get(DBML_INDEXES) {
            idx.extend(kept.lines().map(|line| format!("    {line}")));
        }
        if !idx.is_empty() {
            out.push_str("\n  indexes {\n");
            for line in idx {
                out.push_str(&line);
                out.push('\n');
            }
            out.push_str("  }\n");
        }
        if let Some(checks) = element.extra.get(DBML_CHECKS) {
            out.push_str(&format!("\n  checks {{\n{checks}\n  }}\n"));
        }
        let desc = graph::describe(&element.dictionary, &element.notes);
        if !desc.is_empty() {
            out.push_str(&format!("\n  Note: {}\n", note(&desc)));
        }
        out.push_str("}\n");
    }
    let mut refs = String::new();
    for (element, table) in graph::tables(diagram) {
        for constraint in table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let Some(parent) = constraint.references.and_then(|p| diagram.get(p)) else {
                continue;
            };
            let Some(pt) = parent.table() else { continue };
            if constraint.fields.is_empty()
                || constraint.fields.len() != constraint.referenced_fields.len()
            {
                continue;
            }
            let (child_card, parent_card) = graph::fk_cards(diagram, element.id, constraint);
            let rel = if child_card.is_many() || parent_card.is_many() {
                ">"
            } else {
                "-"
            };
            let mut parts = Vec::new();
            if let Some(on_delete) = action(&constraint.on_delete) {
                parts.push(format!("delete: {on_delete}"));
            }
            if let Some(on_update) = action(&constraint.on_update) {
                parts.push(format!("update: {on_update}"));
            }
            let settings = if parts.is_empty() {
                String::new()
            } else {
                format!(" [{}]", parts.join(", "))
            };
            let label = if constraint.name.trim().is_empty() {
                String::new()
            } else {
                format!(" {}", name(constraint.name.trim()))
            };
            refs.push_str(&format!(
                "Ref{label}: {}.{} {rel} {}.{}{settings}\n",
                name(&element.text),
                cols(table, &constraint.fields),
                name(&parent.text),
                cols(pt, &constraint.referenced_fields)
            ));
        }
    }
    if !refs.is_empty() {
        out.push('\n');
        out.push_str(&refs);
    }
    out.push_str(&groups(diagram));
    if let Some(blocks) = diagram.extra.get(DBML_BLOCKS) {
        out.push('\n');
        out.push_str(blocks);
        out.push('\n');
    }
    out
}

/// Renders a `TableGroup` for every named group that holds tables.
fn groups(diagram: &Diagram) -> String {
    let mut out = String::new();
    for group in &diagram.elements {
        if !matches!(group.kind, ElementKind::Group) || group.text.trim().is_empty() {
            continue;
        }
        let members: String = graph::tables(diagram)
            .filter(|(table, _)| table.owner == Some(group.id))
            .map(|(table, _)| format!("  {}\n", name(&table.text)))
            .collect();
        if members.is_empty() {
            continue;
        }
        let color = group
            .style
            .fill
            .map(|color| format!(" [color: {}]", color.to_hex()))
            .unwrap_or_default();
        out.push_str(&format!(
            "\nTableGroup {}{color} {{\n{members}",
            name(&group.text)
        ));
        if !group.notes.trim().is_empty() {
            out.push_str(&format!("  Note: {}\n", note(group.notes.trim())));
        }
        out.push_str("}\n");
    }
    out
}

/// Renders a column list always parenthesized, as DBML `indexes` require.
fn cols_paren(table: &Table, idx: &[usize]) -> String {
    let names: Vec<String> = graph::col_names(table, idx)
        .iter()
        .map(|n| name(n))
        .collect();
    format!("({})", names.join(", "))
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
