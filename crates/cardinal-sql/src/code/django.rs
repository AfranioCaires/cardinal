//! Django `models.py`.

use std::collections::BTreeSet;

use cardinal_i18n::tr;

use super::{
    default_value, pascal, quoted, snake, without_id, Column, DefaultValue, ForeignKey, Names,
    Schema, Table,
};
use crate::types::SqlType;

const KEYWORDS: &[&str] = &[
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
    "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda",
    "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "none",
    "true", "false",
];

/// Attributes a model already has.
const TAKEN: &[&str] = &[
    "pk", "objects", "check", "clean", "save", "delete", "models",
];

/// Whether Django can express `key` as a relation: one column, pointing at a unique column of a model whose
/// primary key is not composite.
fn relation<'a>(schema: &'a Schema, key: &ForeignKey) -> Option<&'a Table> {
    let target = schema.tables.get(key.target)?;
    (key.columns.len() == 1 && target.primary_key.len() <= 1 && target.is_key(&key.target_columns))
        .then_some(target)
}

fn relation_of<'a>(table: &'a Table, column: usize, schema: &'a Schema) -> Option<&'a ForeignKey> {
    table
        .foreign_keys
        .iter()
        .find(|k| k.columns == [column] && relation(schema, k).is_some())
}

/// The attribute of each column; a relation drops the `_id` Django adds back.
fn attributes(table: &Table, schema: &Schema) -> Vec<String> {
    let mut names = Names::reserving(TAKEN);
    table
        .columns
        .iter()
        .enumerate()
        .map(|(i, column)| {
            let related = relation_of(table, i, schema).is_some();
            let mut base = match without_id(&column.name) {
                Some(stem) if related => snake(&stem),
                _ => snake(&column.name),
            };
            if KEYWORDS.contains(&base.as_str()) || TAKEN.contains(&base.as_str()) {
                base.push_str("_field");
            }
            names.unique(&base)
        })
        .collect()
}

fn field_type(column: &Column, key: bool) -> (&'static str, Vec<String>) {
    let length = |n: &Option<u32>, fallback| vec![format!("max_length={}", n.unwrap_or(fallback))];
    let decimal = |digits: u32, places: u32| {
        vec![
            format!("max_digits={digits}"),
            format!("decimal_places={places}"),
        ]
    };
    match &column.kind {
        SqlType::SmallInt => ("SmallIntegerField", vec![]),
        SqlType::Integer => ("IntegerField", vec![]),
        SqlType::BigInt => ("BigIntegerField", vec![]),
        // Django only numbers rows on the primary key.
        SqlType::Serial if key => ("AutoField", vec![]),
        SqlType::Serial => ("IntegerField", vec![]),
        SqlType::BigSerial if key => ("BigAutoField", vec![]),
        SqlType::BigSerial => ("BigIntegerField", vec![]),
        SqlType::Decimal { precision, scale } => (
            "DecimalField",
            match precision {
                Some(digits) => decimal(*digits, scale.unwrap_or(0)),
                None => decimal(19, 4),
            },
        ),
        SqlType::Money => ("DecimalField", decimal(19, 4)),
        SqlType::Real | SqlType::Double => ("FloatField", vec![]),
        SqlType::Char(n) => ("CharField", length(n, 1)),
        SqlType::Varchar(n) => ("CharField", length(n, 255)),
        SqlType::Text | SqlType::Unknown(_) | SqlType::Missing => ("TextField", vec![]),
        SqlType::Date => ("DateField", vec![]),
        SqlType::Time => ("TimeField", vec![]),
        SqlType::Timestamp | SqlType::TimestampTz => ("DateTimeField", vec![]),
        SqlType::Boolean => ("BooleanField", vec![]),
        SqlType::Blob => ("BinaryField", vec![]),
        SqlType::Uuid => ("UUIDField", vec![]),
    }
}

fn on_delete(key: &ForeignKey, column: &Column) -> &'static str {
    match key.on_delete.as_str() {
        "CASCADE" => "models.CASCADE",
        "SET NULL" if column.not_null => "models.PROTECT",
        "SET NULL" => "models.SET_NULL",
        "SET DEFAULT" if column.default.is_some() => "models.SET_DEFAULT",
        "RESTRICT" => "models.RESTRICT",
        _ => "models.DO_NOTHING",
    }
}

pub(super) fn generate(schema: &Schema) -> String {
    let mut class_names = Names::reserving(&["Meta", "Model", "Now"]);
    let classes: Vec<String> = schema
        .tables
        .iter()
        .map(|t| class_names.unique(&pascal(&t.label)))
        .collect();
    let attributes: Vec<Vec<String>> = schema
        .tables
        .iter()
        .map(|t| attributes(t, schema))
        .collect();
    let attribute = |t: usize, c: usize| {
        attributes
            .get(t)
            .and_then(|a| a.get(c))
            .cloned()
            .unwrap_or_default()
    };
    let mut uses_now = false;
    let mut body = String::new();
    for (t, (table, class)) in schema.tables.iter().zip(&classes).enumerate() {
        body.push_str(&format!("\n\nclass {class}(models.Model):\n"));
        if !table.doc.is_empty() {
            body.push_str(&format!("    # {}\n", table.doc));
        }
        // What a key list names a column by: a relation is stored as `<attribute>_id`.
        let stored = |c: usize| {
            let name = attribute(t, c);
            match relation_of(table, c, schema) {
                Some(_) => format!("{name}_id"),
                None => name,
            }
        };
        if table.primary_key.len() > 1 {
            let parts: Vec<String> = table
                .primary_key
                .iter()
                .map(|&c| quoted(&stored(c)))
                .collect();
            body.push_str(&format!(
                "    pk = models.CompositePrimaryKey({})\n",
                parts.join(", ")
            ));
        }
        let implicit = table.primary_key.is_empty();
        let id_column = table.columns.iter().position(|c| snake(&c.name) == "id");
        if implicit && id_column.is_none() {
            body.push_str(&format!("    # {}\n", tr!("sql.code.django_no_key")));
        }
        for key in table
            .foreign_keys
            .iter()
            .filter(|k| relation(schema, k).is_none())
        {
            let target = classes.get(key.target).cloned().unwrap_or_default();
            body.push_str(&format!(
                "    # {}\n",
                tr!(
                    "sql.code.django_plain_key",
                    columns = table.column_names(&key.columns).join(", "),
                    table = target
                )
            ));
        }
        for (c, column) in table.columns.iter().enumerate() {
            let name = attribute(t, c);
            let single_key = table.primary_key == [c] || (implicit && id_column == Some(c));
            let mut arguments = Vec::new();
            let mut stored_name = name.clone();
            let kind = if let Some(key) = relation_of(table, c, schema) {
                let to = if key.target == t {
                    "self".to_string()
                } else {
                    classes.get(key.target).cloned().unwrap_or_default()
                };
                arguments.push(quoted(&to));
                arguments.push(format!("on_delete={}", on_delete(key, column)));
                let siblings = table
                    .foreign_keys
                    .iter()
                    .filter(|k| k.target == key.target && relation(schema, k).is_some())
                    .count();
                if siblings > 1 {
                    let related = format!("{}_{name}_set", snake(class));
                    arguments.push(format!("related_name={}", quoted(&related)));
                }
                let target = schema.tables.get(key.target);
                if let (Some(target), [to_column]) = (target, key.target_columns.as_slice()) {
                    if target.primary_key != [*to_column] {
                        let field = attribute(key.target, *to_column);
                        arguments.push(format!("to_field={}", quoted(&field)));
                    }
                }
                stored_name = format!("{name}_id");
                if single_key || column.unique {
                    "OneToOneField"
                } else {
                    "ForeignKey"
                }
            } else {
                let (kind, type_arguments) = field_type(column, single_key);
                arguments.extend(type_arguments);
                kind
            };
            if stored_name != column.name {
                arguments.push(format!("db_column={}", quoted(&column.name)));
            }
            if single_key {
                arguments.push("primary_key=True".into());
            } else if column.unique {
                arguments.push("unique=True".into());
            }
            if !column.not_null && !single_key {
                arguments.push("null=True".into());
                arguments.push("blank=True".into());
            }
            match default_value(column) {
                Some(DefaultValue::Number(n)) => arguments.push(format!("default={n}")),
                Some(DefaultValue::Text(s)) => arguments.push(format!("default={}", quoted(&s))),
                Some(DefaultValue::Bool(b)) => {
                    arguments.push(format!("default={}", if b { "True" } else { "False" }))
                }
                Some(DefaultValue::Now) => {
                    uses_now = true;
                    arguments.push("db_default=Now()".into());
                }
                Some(DefaultValue::Expression(_)) | None => {}
            }
            if !column.doc.is_empty() {
                arguments.push(format!("help_text={}", quoted(&column.doc)));
            }
            if matches!(column.kind, SqlType::Unknown(_)) {
                body.push_str(&format!(
                    "    # {}\n",
                    tr!("sql.code.original_type", ty = column.raw_type)
                ));
            }
            body.push_str(&format!(
                "    {name} = models.{kind}({})\n",
                arguments.join(", ")
            ));
        }
        body.push_str("\n    class Meta:\n");
        let db_table = match &schema.namespace {
            // Django quotes the whole value, so the schema closes and reopens the quotes.
            Some(namespace) => format!("{namespace}\".\"{}", table.name),
            None => table.name.clone(),
        };
        body.push_str(&format!("        db_table = {}\n", quoted(&db_table)));
        if !table.uniques.is_empty() {
            body.push_str("        constraints = [\n");
            let mut taken = BTreeSet::new();
            for unique in &table.uniques {
                let fields: Vec<String> = unique
                    .columns
                    .iter()
                    .map(|&c| quoted(&attribute(t, c)))
                    .collect();
                let mut name = match unique.name.as_str() {
                    "" => format!(
                        "uq_{}_{}",
                        snake(&table.name),
                        snake(&table.column_names(&unique.columns).join("_"))
                    ),
                    name => name.to_string(),
                };
                while !taken.insert(name.clone()) {
                    name.push('_');
                }
                body.push_str(&format!(
                    "            models.UniqueConstraint(fields=[{}], name={}),\n",
                    fields.join(", "),
                    quoted(&name)
                ));
            }
            body.push_str("        ]\n");
        }
    }
    let now = if uses_now {
        "from django.db.models.functions import Now\n"
    } else {
        ""
    };
    format!(
        "# {}\nfrom django.db import models\n{now}{body}",
        schema.header()
    )
}
