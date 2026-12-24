//! Prisma 8 schema export.
//!
//! Shares model names, keys and relations with the Prisma 7 export; types, defaults and the file layout are its own.
//! Prisma 8 keeps no `datasource` or `generator` block, so types are PostgreSQL's, and it has no `@ignore`.
// https://www.prisma.io/docs, "Coming from Prisma ORM 7" (v8.0.0-rc.12).

use cardinal_core::model::{Complement, PRISMA_GENERATED_NOTE, PRISMA_UPDATED_NOTE};
use cardinal_core::Diagram;
use cardinal_i18n::tr;

use super::models;
use super::naming::{doc_lines, quote};
use super::relations;
use super::render::{push_rows, relation_rows, Row};
use super::schema::{Model, Rel};
use super::PrismaProvider;
use crate::dbml::is_increment;
use crate::graph;

/// Type names a model cannot take, beyond the Prisma 7 ones.
const RESERVED: &[&str] = &[
    "Uuid", "Jsonb", "VarChar", "Char", "Text", "Xml", "Oid", "Money", "Inet", "Bit", "VarBit",
    "Date", "Time", "Timetz",
];

const CITEXT: &str = "citext.Citext";

/// A scalar field in Prisma 8 terms.
struct Column {
    /// Type expression without the `?` and `[]` markers.
    ty: String,
    list: bool,
    /// Argument of `@default`.
    default: Option<String>,
    /// Arguments of `@onCreate`.
    on_create: Vec<String>,
    /// Set by Prisma on every update.
    updated: bool,
    doc: String,
}

pub(super) fn render(diagram: &Diagram) -> String {
    let (mut models, skipped, index_of) =
        models::build_models(diagram, PrismaProvider::Postgresql, RESERVED);
    models::add_keys_and_defaults(&mut models, true);
    for scalar in models.iter_mut().flat_map(|m| m.scalars.iter_mut()) {
        scalar.attrs.retain(|a| !a.starts_with("@default"));
        // The notes on unknown types are Prisma 7's; `columns_of` writes its own.
        scalar.comment.clear();
    }
    let mut columns: Vec<Vec<Column>> = models.iter().map(columns_of).collect();
    let mut rels = relations::collect(&models, &index_of, PrismaProvider::Postgresql);
    relations::require_unique_parents(&mut models, &rels);
    align_types(&mut models, &mut columns, &rels);
    match_optionality(&mut models, &mut rels);
    relations::name_relations(&models, &mut rels);
    for rel in &mut rels {
        // NoAction is the default, and leaving it out reads back the same.
        rel.on_delete = rel.on_delete.filter(|a| *a != "NoAction");
        rel.on_update = rel.on_update.filter(|a| *a != "NoAction");
    }
    print(&models, &columns, &rels, &skipped)
}

fn columns_of(model: &Model) -> Vec<Column> {
    let fields = model.table.fields.iter().zip(&model.of_field);
    fields
        .filter_map(|(field, scalar)| Some((field, model.scalars.get((*scalar)?)?)))
        .map(|(field, scalar)| {
            let written = field.data_type.trim();
            let element = written.strip_suffix("[]");
            let (mut ty, serial, unknown) = map_type(element.unwrap_or(written));
            let mut doc = Vec::new();
            let mut on_create = Vec::new();
            let mut updated = false;
            for line in scalar.doc.lines() {
                match notes(line) {
                    Some((calls, update)) => {
                        on_create.extend(calls);
                        updated |= update;
                    }
                    None => doc.push(line.to_string()),
                }
            }
            if unknown {
                doc.push(tr!("interop.prisma_original_type", ty = written));
            }
            let default = if (serial || is_increment(field))
                && matches!(ty.as_str(), "Int" | "BigInt" | "Int(storage: int2)")
            {
                Some("autoincrement()".to_string())
            } else {
                Complement::parse(&field.complement)
                    .default
                    .and_then(|d| default_value(&ty, &d))
            };
            if updated && ty == "DateTime" && default.is_none() && on_create.is_empty() {
                ty = "temporal.UpdatedAt".into();
                updated = false;
            }
            Column {
                ty,
                list: element.is_some(),
                default,
                on_create,
                updated,
                doc: doc.join("\n"),
            }
        })
        .collect()
}

/// Reads a note line left by a Prisma import: the generator calls, and whether the column is set on update.
fn notes(line: &str) -> Option<(Vec<String>, bool)> {
    let mut calls = Vec::new();
    let mut updated = false;
    for part in line.split("; ") {
        if part == PRISMA_UPDATED_NOTE {
            updated = true;
            continue;
        }
        let call = part.strip_prefix(PRISMA_GENERATED_NOTE)?;
        // Prisma 8 only has the second version of cuid.
        calls.push(if call == "cuid()" { "cuid(2)" } else { call }.to_string());
    }
    Some((calls, updated))
}

/// The `@default` argument for the SQL default `text` on a column of type `ty`.
fn default_value(ty: &str, text: &str) -> Option<String> {
    let upper = text.to_ascii_uppercase();
    let date_time = ty.starts_with("DateTime");
    let numeric = ["Int", "BigInt", "Float", "Decimal"]
        .iter()
        .any(|base| head(ty) == *base);
    let now = ["CURRENT_TIMESTAMP", "NOW()", "GETDATE()", "SYSDATE"];
    if date_time && now.iter().any(|n| upper.starts_with(n)) {
        return Some("now()".into());
    }
    if upper == "NULL" || text.contains('`') {
        return None;
    }
    if ty == "Boolean" {
        match upper.as_str() {
            "TRUE" | "1" => return Some("true".into()),
            "FALSE" | "0" => return Some("false".into()),
            _ => {}
        }
    }
    let literal = text
        .strip_prefix('\'')
        .and_then(|t| t.strip_suffix('\''))
        .filter(|inner| !inner.replace("''", "").contains('\''))
        .map(|inner| inner.replace("''", "'"));
    let value = literal.as_deref().unwrap_or(text);
    if numeric && value.parse::<f64>().is_ok() {
        return Some(value.to_string());
    }
    let Some(literal) = literal else {
        return Some(format!("sql`{text}`"));
    };
    if matches!(ty, "Json" | "Jsonb") {
        return Some(format!("json`{literal}`"));
    }
    if date_time && !ty.contains("storage: timestamp") {
        return Some(format!("timestamptz`{literal}`"));
    }
    if ty == "Bytes" && literal.starts_with("\\x") {
        return Some(format!("bytea`{literal}`"));
    }
    if date_time || numeric || matches!(ty, "Bytes" | "Boolean") {
        return Some(format!("sql`{text}`"));
    }
    Some(quote(&literal))
}

/// The type name without its arguments.
fn head(ty: &str) -> &str {
    ty.split('(').next().unwrap_or(ty)
}

/// The Prisma 8 type of the SQL type `raw`, whether it numbers itself, and whether it was not recognized.
fn map_type(raw: &str) -> (String, bool, bool) {
    let upper = raw.to_ascii_uppercase();
    let (before, rest) = upper.split_once('(').unwrap_or((&upper, ""));
    let (inside, after) = rest.split_once(')').unwrap_or((rest, ""));
    let name = format!("{before} {after}");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let args: Vec<u32> = inside
        .split(',')
        .filter_map(|x| x.trim().parse().ok())
        .collect();
    let first = args.first().copied();
    let sized = |base: &str| match first {
        Some(length) => format!("{base}({length})"),
        None => base.to_string(),
    };
    let date_time = |storage: Option<&str>| {
        let mut parts: Vec<String> = storage
            .map(|s| format!("storage: {s}"))
            .into_iter()
            .collect();
        if let Some(precision) = first.filter(|p| *p != 3) {
            parts.push(format!("precision: {precision}"));
        }
        if parts.is_empty() {
            "DateTime".to_string()
        } else {
            format!("DateTime({})", parts.join(", "))
        }
    };
    let plain = |ty: &str| (ty.to_string(), false, false);
    let owned = |ty: String| (ty, false, false);
    let int2 = "Int(storage: int2)";
    match name.as_str() {
        "INT" | "INTEGER" | "INT4" | "MEDIUMINT" => plain("Int"),
        "NUMBER" if first.is_some_and(|p| p <= 9) && args.get(1).copied().unwrap_or(0) == 0 => {
            plain("Int")
        }
        "SMALLINT" | "INT2" | "TINYINT" => plain(int2),
        "BIGINT" | "INT8" => plain("BigInt"),
        "SERIAL" | "SERIAL4" => ("Int".into(), true, false),
        "BIGSERIAL" | "SERIAL8" => ("BigInt".into(), true, false),
        "SMALLSERIAL" | "SERIAL2" => (int2.into(), true, false),
        "BOOLEAN" | "BOOL" => plain("Boolean"),
        "BIT" if first.is_none() => plain("Boolean"),
        "BIT" => owned(sized("Bit")),
        "VARBIT" | "BIT VARYING" => owned(sized("VarBit")),
        "DATE" => plain("Date"),
        "TIME" | "TIME WITHOUT TIME ZONE" => owned(sized("Time")),
        "TIMETZ" | "TIME WITH TIME ZONE" => owned(sized("Timetz")),
        "TIMESTAMPTZ" | "TIMESTAMP WITH TIME ZONE" => owned(date_time(None)),
        "TIMESTAMP"
        | "TIMESTAMP WITHOUT TIME ZONE"
        | "DATETIME"
        | "DATETIME2"
        | "SMALLDATETIME" => owned(date_time(Some("timestamp"))),
        "FLOAT" | "DOUBLE" | "DOUBLE PRECISION" | "FLOAT8" | "BINARY_DOUBLE" => plain("Float"),
        "REAL" | "FLOAT4" | "BINARY_FLOAT" => plain("Float(storage: float4)"),
        "DECIMAL" | "NUMERIC" | "NUMBER" | "DEC" => owned(match args.as_slice() {
            [precision, scale, ..] => {
                format!("Decimal(precision: {precision}, scale: {scale})")
            }
            [precision] => format!("Decimal(precision: {precision})"),
            [] => "Decimal".into(),
        }),
        "MONEY" | "SMALLMONEY" => plain("Money"),
        "BLOB" | "LONGBLOB" | "MEDIUMBLOB" | "TINYBLOB" | "BYTEA" | "BINARY" | "VARBINARY"
        | "IMAGE" | "RAW" | "LONG RAW" => plain("Bytes"),
        "" if !raw.is_empty() => ("String".into(), false, true),
        "" | "TEXT" | "CLOB" | "NCLOB" | "LONGTEXT" | "MEDIUMTEXT" | "TINYTEXT" | "NTEXT"
        | "STRING" => plain("String"),
        "CITEXT" => plain(CITEXT),
        "UUID" | "UNIQUEIDENTIFIER" => plain("Uuid"),
        "JSON" => plain("Json"),
        "JSONB" => plain("Jsonb"),
        "XML" => plain("Xml"),
        "OID" => plain("Oid"),
        "INET" => plain("Inet"),
        text if text.contains("CHAR") => {
            let variable = text.contains("VAR") || text.contains("VACHAR");
            let storage = if variable { "varchar" } else { "char" };
            owned(match first {
                Some(length) => format!("String(storage: {storage}, length: {length})"),
                None => format!("String(storage: {storage})"),
            })
        }
        _ => ("String".into(), false, true),
    }
}

/// Gives each foreign-key column the type of the column it references when their scalar types differ.
fn align_types(models: &mut [Model], columns: &mut [Vec<Column>], rels: &[Rel]) {
    for rel in rels {
        for (&field, &reference) in rel.fields.iter().zip(&rel.refs) {
            let Some(wanted) = columns
                .get(rel.parent)
                .and_then(|c| c.get(reference))
                .map(|c| match c.ty.as_str() {
                    "temporal.UpdatedAt" => "DateTime".to_string(),
                    ty => ty.to_string(),
                })
            else {
                continue;
            };
            let Some(column) = columns.get_mut(rel.child).and_then(|c| c.get_mut(field)) else {
                continue;
            };
            if head(&column.ty) == head(&wanted) {
                continue;
            }
            column.ty = wanted;
            column.default = None;
            if let Some(scalar) = models
                .get_mut(rel.child)
                .and_then(|m| m.scalars.get_mut(field))
            {
                scalar.comment = tr!("interop.prisma_adjusted_type", was = scalar.column);
            }
        }
    }
}

/// Prisma 8 requires a relation field and all its foreign-key columns to be equally optional.
///
/// A relation with a primary-key column is required; otherwise one optional column makes all of them optional.
fn match_optionality(models: &mut [Model], rels: &mut [Rel]) {
    // A column shared by two relations can change the other one, so repeat until nothing moves.
    let mut changed = true;
    while changed {
        changed = false;
        for rel in rels.iter_mut() {
            let Some(model) = models.get_mut(rel.child) else {
                continue;
            };
            let key: Vec<usize> = graph::pk_fields(model.table)
                .into_iter()
                .filter_map(|i| model.of_field.get(i).copied().flatten())
                .collect();
            let required = rel.fields.iter().any(|f| key.contains(f));
            let optional = !required
                && rel
                    .fields
                    .iter()
                    .any(|&f| model.scalars.get(f).is_some_and(|s| s.optional));
            rel.optional = optional;
            for &field in &rel.fields {
                if let Some(scalar) = model.scalars.get_mut(field) {
                    changed |= scalar.optional != optional;
                    scalar.optional = optional;
                }
            }
        }
    }
    for rel in rels.iter_mut().filter(|r| !r.optional) {
        rel.on_delete = rel.on_delete.filter(|a| *a != "SetNull");
        rel.on_update = rel.on_update.filter(|a| *a != "SetNull");
    }
}

fn print(models: &[Model], columns: &[Vec<Column>], rels: &[Rel], skipped: &[String]) -> String {
    let mut out = String::from("// use prisma-8\n");
    for name in skipped {
        out.push_str(&tr!("interop.prisma_skipped_table", name = name));
    }
    if columns.iter().flatten().any(|c| c.ty == CITEXT) {
        out.push_str("\nextension citext {}\n");
    }
    for (mi, (model, columns)) in models.iter().zip(columns).enumerate() {
        out.push('\n');
        let doc = graph::describe(&model.el.dictionary, &model.el.notes);
        doc_lines(&mut out, "", &doc);
        out.push_str(&format!("model {} {{\n", model.name));
        let mut rows: Vec<Row> = Vec::new();
        for (scalar, column) in model.scalars.iter().zip(columns) {
            let mut attrs = scalar.attrs.clone();
            if let Some(value) = &column.default {
                attrs.push(format!("@default({value})"));
            }
            attrs.extend(column.on_create.iter().map(|c| format!("@onCreate({c})")));
            if column.updated {
                attrs.push("@onUpdate(now())".into());
            }
            if scalar.name != scalar.column {
                attrs.push(format!("@map({})", quote(&scalar.column)));
            }
            // Prisma has no optional lists.
            let marker = match (column.list, scalar.optional) {
                (true, _) => "[]",
                (false, true) => "?",
                (false, false) => "",
            };
            let doc = [column.doc.as_str(), scalar.comment.as_str()].join("\n");
            let ty = format!("{}{marker}", column.ty);
            rows.push((scalar.name.clone(), ty, attrs.join(" "), doc));
        }
        relation_rows(&mut rows, mi, models, rels);
        push_rows(&mut out, rows);
        let mut block = model.block.clone();
        if model.name != model.el.text {
            block.push(format!("@@map({})", quote(&model.el.text)));
        }
        if !block.is_empty() {
            out.push('\n');
            for attribute in block {
                out.push_str(&format!("  {attribute}\n"));
            }
        }
        out.push_str("}\n");
    }
    out
}
