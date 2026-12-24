//! OpenAPI 3.1 skeleton in YAML: a schema per table and the CRUD paths over its primary key.

use super::{pascal, quoted, snake, Column, Names, Schema, Table};
use crate::types::SqlType;

/// `text` as a YAML scalar, quoted unless it is plainly a string.
fn scalar(text: &str) -> String {
    let special = ["true", "false", "null", "yes", "no", "on", "off", "y", "n"];
    let plain = text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !special.iter().any(|s| s.eq_ignore_ascii_case(text));
    if plain {
        text.to_string()
    } else {
        quoted(text)
    }
}

/// The JSON Schema type of a column, its format and its length limit.
fn json_type(column: &Column) -> (&'static str, Option<&'static str>, Option<u32>) {
    match &column.kind {
        SqlType::SmallInt | SqlType::Integer | SqlType::Serial => ("integer", Some("int32"), None),
        SqlType::BigInt | SqlType::BigSerial => ("integer", Some("int64"), None),
        SqlType::Decimal { .. } | SqlType::Money => ("number", None, None),
        SqlType::Real => ("number", Some("float"), None),
        SqlType::Double => ("number", Some("double"), None),
        SqlType::Char(n) | SqlType::Varchar(n) => ("string", None, *n),
        SqlType::Text | SqlType::Unknown(_) | SqlType::Missing => ("string", None, None),
        SqlType::Date => ("string", Some("date"), None),
        SqlType::Time => ("string", Some("time"), None),
        SqlType::Timestamp | SqlType::TimestampTz => ("string", Some("date-time"), None),
        SqlType::Boolean => ("boolean", None, None),
        SqlType::Blob => ("string", Some("byte"), None),
        SqlType::Uuid => ("string", Some("uuid"), None),
    }
}

/// The type keys of `column` at `indent`.
fn type_lines(column: &Column, indent: &str, nullable: bool) -> String {
    let (kind, format, length) = json_type(column);
    let mut out = if nullable {
        format!("{indent}type: [{kind}, \"null\"]\n")
    } else {
        format!("{indent}type: {kind}\n")
    };
    if let Some(format) = format {
        out.push_str(&format!("{indent}format: {format}\n"));
    }
    if let Some(length) = length {
        out.push_str(&format!("{indent}maxLength: {length}\n"));
    }
    out
}

/// The JSON content of a request or response, `indent` spaces deep.
fn body(class: &str, indent: usize) -> String {
    format!(
        "{:indent$}content:\n{:indent$}  application/json:\n{:indent$}    schema:\n{:indent$}      $ref: \"#/components/schemas/{class}\"\n",
        "", "", "", ""
    )
}

fn operation(method: &str, id: &str, class: &str) -> String {
    format!("    {method}:\n      operationId: {id}\n      tags: [{class}]\n")
}

fn paths(table: &Table, class: &str, segment: &str) -> String {
    let mut out = format!("  /{segment}:\n");
    out.push_str(&operation("get", &format!("list{class}"), class));
    out.push_str("      responses:\n        \"200\":\n          description: OK\n          content:\n            application/json:\n              schema:\n                type: array\n                items:\n");
    out.push_str(&format!(
        "                  $ref: \"#/components/schemas/{class}\"\n"
    ));
    out.push_str(&operation("post", &format!("create{class}"), class));
    out.push_str("      requestBody:\n        required: true\n");
    out.push_str(&body(class, 8));
    out.push_str("      responses:\n        \"201\":\n          description: Created\n");
    out.push_str(&body(class, 10));
    if table.primary_key.is_empty() {
        return out;
    }
    let mut parameters = String::new();
    let mut item = format!("  /{segment}");
    for column in table
        .primary_key
        .iter()
        .filter_map(|&c| table.columns.get(c))
    {
        let name = snake(&column.name);
        item.push_str(&format!("/{{{name}}}"));
        parameters.push_str(&format!(
            "      - name: {}\n        in: path\n        required: true\n        schema:\n",
            scalar(&name)
        ));
        parameters.push_str(&type_lines(column, "          ", false));
    }
    out.push_str(&format!("{item}:\n    parameters:\n{parameters}"));
    let missing = "        \"404\":\n          description: Not Found\n";
    out.push_str(&operation("get", &format!("get{class}"), class));
    out.push_str("      responses:\n        \"200\":\n          description: OK\n");
    out.push_str(&body(class, 10));
    out.push_str(missing);
    out.push_str(&operation("put", &format!("update{class}"), class));
    out.push_str("      requestBody:\n        required: true\n");
    out.push_str(&body(class, 8));
    out.push_str("      responses:\n        \"200\":\n          description: OK\n");
    out.push_str(&body(class, 10));
    out.push_str(missing);
    out.push_str(&operation("delete", &format!("delete{class}"), class));
    out.push_str("      responses:\n        \"204\":\n          description: No Content\n");
    out.push_str(missing);
    out
}

fn component(table: &Table, class: &str) -> String {
    let mut out = format!("    {class}:\n      type: object\n");
    if !table.doc.is_empty() {
        out.push_str(&format!("      description: {}\n", quoted(&table.doc)));
    }
    // The database fills these in, so a client need not send them.
    let required: Vec<String> = table
        .columns
        .iter()
        .filter(|c| c.not_null && c.default.is_none() && !c.kind.is_auto())
        .map(|c| scalar(&c.name))
        .collect();
    if !required.is_empty() {
        out.push_str(&format!("      required: [{}]\n", required.join(", ")));
    }
    out.push_str("      properties:\n");
    for column in &table.columns {
        out.push_str(&format!("        {}:\n", scalar(&column.name)));
        out.push_str(&type_lines(column, "          ", !column.not_null));
        if column.kind.is_auto() {
            out.push_str("          readOnly: true\n");
        }
        if !column.doc.is_empty() {
            out.push_str(&format!("          description: {}\n", quoted(&column.doc)));
        }
    }
    out
}

pub(super) fn generate(schema: &Schema) -> String {
    let mut class_names = Names::default();
    let mut segments = Names::default();
    let title = match schema.name.trim() {
        "" => "API",
        name => name,
    };
    let mut out = format!(
        "# {}\nopenapi: 3.1.0\ninfo:\n  title: {}\n  version: \"1.0.0\"\n",
        schema.header(),
        quoted(title)
    );
    let mut all_paths = String::new();
    let mut components = String::new();
    for table in &schema.tables {
        let class = class_names.unique(&pascal(&table.label));
        let segment = segments.unique(&snake(&table.label));
        all_paths.push_str(&paths(table, &class, &segment));
        components.push_str(&component(table, &class));
    }
    if schema.tables.is_empty() {
        out.push_str("paths: {}\n");
        return out;
    }
    out.push_str(&format!(
        "paths:\n{all_paths}components:\n  schemas:\n{components}"
    ));
    out
}
