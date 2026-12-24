//! Scalar fields to columns.
//!
//! Chooses the SQL type of each field from, in order: a native `@db.*` attribute, an enum
//! (a `VARCHAR` with a `CHECK` over the values), a Prisma scalar for the provider, or
//! `Unsupported("...")`. `@default` is translated (`autoincrement()` becomes `SERIAL`,
//! `AUTO_INCREMENT` or `IDENTITY` by provider, `now()` becomes `CURRENT_TIMESTAMP`);
//! values that Prisma generates in the client (`uuid()`, `cuid()`, `@updatedAt`) have no SQL
//! default and are noted in the column comment instead.

use super::native::{native_type, scalar_type, SCALARS};
use super::next;
use super::parse::Parsed;
use super::syntax::{located, unquote, PField, PModel};
use crate::schema::{KeyDef, SchemaColumn, SchemaTable};
use cardinal_core::model::{PRISMA_GENERATED_NOTE, PRISMA_UPDATED_NOTE};
use cardinal_i18n::tr;
use cardinal_sql::Dialect;

/// Appends a column to `schema_table` for every non-relation field of `p_model`, and sets the field's `@id` and
/// `@unique` keys.
///
/// Enums that were used are recorded in `used_enums` for the caller to warn about.
pub(super) fn add_columns<'a>(
    parsed: &'a Parsed,
    p_model: &PModel,
    schema_table: &mut SchemaTable,
    used_enums: &mut Vec<&'a str>,
    warnings: &mut Vec<String>,
) {
    let pg = parsed.dialect() == Dialect::PostgreSql;
    let model = |name: &str| parsed.models.iter().find(|m| m.name == name);
    let enum_of = |name: &str| parsed.enums.iter().find(|e| e.name == name);
    for p_field in &p_model.fields {
        let is_relation = model(&p_field.ty).is_some();
        if is_relation {
            continue;
        }
        let mut extra: Vec<String> = Vec::new();
        if p_model.next {
            let (column, key_notes) = next::column(parsed, p_model, p_field, used_enums, warnings);
            push_column(schema_table, p_field, column, key_notes);
            continue;
        }
        let mut data_type = field_type(parsed, p_model, p_field, &mut extra, used_enums, warnings);
        let mut default = None;
        let mut notes: Vec<String> = Vec::new();
        if let Some(default_attr) = p_field.attr("default") {
            let text = default_attr
                .arg("value", Some(0))
                .unwrap_or("")
                .trim()
                .to_string();
            match text.as_str() {
                "autoincrement()" if pg => {
                    data_type = if p_field.ty == "BigInt" {
                        "BIGSERIAL".into()
                    } else {
                        "SERIAL".into()
                    };
                }
                "autoincrement()" => match parsed.dialect() {
                    Dialect::MySql => extra.push("AUTO_INCREMENT".into()),
                    Dialect::SqlServer => extra.push("IDENTITY(1,1)".into()),
                    _ => {}
                },
                "now()" => default = Some("CURRENT_TIMESTAMP".to_string()),
                "uuid()" | "cuid()" | "nanoid()" | "ulid()" => {
                    notes.push(format!("{PRISMA_GENERATED_NOTE}{text}"))
                }
                _ if text.starts_with("uuid(")
                    || text.starts_with("cuid(")
                    || text.starts_with("nanoid(") =>
                {
                    notes.push(format!("{PRISMA_GENERATED_NOTE}{text}"))
                }
                _ if text.starts_with("dbgenerated(") => {
                    let inner = text
                        .trim_start_matches("dbgenerated(")
                        .trim_end_matches(')');
                    let inner = unquote(inner);
                    if !inner.is_empty() {
                        default = Some(inner);
                    }
                }
                _ if text.starts_with('"') => {
                    default = Some(format!("'{}'", unquote(&text).replace('\'', "''")))
                }
                _ if text.starts_with('[') => {}
                _ if enum_of(&p_field.ty).is_some() => default = Some(format!("'{text}'")),
                _ => default = Some(text.clone()),
            }
        }
        if p_field.attr("updatedAt").is_some() {
            notes.push(PRISMA_UPDATED_NOTE.into());
        }
        if p_field.list {
            data_type.push_str("[]");
            if !pg {
                warnings.push(located(
                    &p_model.file,
                    tr!(
                        "reverse.prisma.scalar_list",
                        line = p_field.line,
                        model = p_model.name,
                        field = p_field.name
                    ),
                ));
            }
        }
        let column = SchemaColumn {
            name: p_field.db_name(),
            data_type,
            nullable: p_field.optional,
            default,
            extra: extra.join(" "),
            comment: String::new(),
        };
        push_column(schema_table, p_field, column, notes);
    }
}

/// Adds `column` with the field's docs and `notes` as its comment, and the field's `@id` and `@unique` keys.
fn push_column(
    schema_table: &mut SchemaTable,
    p_field: &PField,
    mut column: SchemaColumn,
    notes: Vec<String>,
) {
    let mut comment = p_field.doc.clone();
    if !notes.is_empty() {
        if !comment.is_empty() {
            comment.push('\n');
        }
        comment.push_str(&notes.join("; "));
    }
    column.comment = comment;
    schema_table.columns.push(column);
    if let Some(id_attr) = p_field.attr("id") {
        schema_table.primary_key = Some(KeyDef {
            name: id_attr.arg("map", None).map(unquote).unwrap_or_default(),
            columns: vec![p_field.db_name()],
        });
    }
    if let Some(attr) = p_field.attr("unique") {
        schema_table.uniques.push(KeyDef {
            name: attr.arg("map", None).map(unquote).unwrap_or_default(),
            columns: vec![p_field.db_name()],
        });
    }
}

/// SQL type of field `p_field`: native `@db.*` attribute, enum, Prisma scalar, `Unsupported(...)`, or the raw type with a warning.
///
/// An enum adds its `CHECK` constraint to `extra` and is recorded in `used_enums`.
fn field_type<'a>(
    parsed: &'a Parsed,
    p_model: &PModel,
    p_field: &PField,
    extra: &mut Vec<String>,
    used_enums: &mut Vec<&'a str>,
    warnings: &mut Vec<String>,
) -> String {
    if let Some(db) = p_field.attrs.iter().find(|a| a.name.starts_with("db.")) {
        return native_type(db);
    }
    if let Some(p_enum) = parsed.enums.iter().find(|e| e.name == p_field.ty) {
        if !used_enums.contains(&p_enum.name.as_str()) {
            used_enums.push(&p_enum.name);
        }
        let width = p_enum
            .values
            .iter()
            .map(|v| v.chars().count())
            .max()
            .unwrap_or(1)
            .max(1);
        let vals: Vec<String> = p_enum
            .values
            .iter()
            .map(|v| format!("'{}'", v.replace('\'', "''")))
            .collect();
        extra.push(format!(
            "CHECK ({} IN ({}))",
            p_field.db_name(),
            vals.join(", ")
        ));
        return format!("VARCHAR({width})");
    }
    if SCALARS.contains(&p_field.ty.as_str()) {
        return scalar_type(&p_field.ty, parsed.dialect());
    }
    if let Some(inner) = p_field
        .ty
        .strip_prefix("Unsupported(")
        .and_then(|s| s.strip_suffix(')'))
    {
        return unquote(inner);
    }
    warnings.push(located(
        &p_model.file,
        tr!(
            "reverse.prisma.unknown_type",
            line = p_field.line,
            ty = p_field.ty,
            model = p_model.name,
            field = p_field.name
        ),
    ));
    p_field.ty.clone()
}
