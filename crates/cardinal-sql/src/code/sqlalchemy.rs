//! SQLAlchemy 2.0 declarative models.

use std::collections::BTreeSet;

use cardinal_i18n::tr;

use super::{
    default_value, pascal, plural, quoted, snake, without_id, Column, DefaultValue, ForeignKey,
    Names, Schema, Table,
};
use crate::types::SqlType;

/// Names a class cannot take because the module imports them.
const IMPORTS: &[&str] = &[
    "Base",
    "BigInteger",
    "Boolean",
    "CHAR",
    "Date",
    "DateTime",
    "DeclarativeBase",
    "Double",
    "Float",
    "ForeignKey",
    "ForeignKeyConstraint",
    "Integer",
    "LargeBinary",
    "Mapped",
    "Numeric",
    "Optional",
    "SmallInteger",
    "String",
    "Text",
    "Time",
    "UniqueConstraint",
    "Uuid",
];

/// Attribute names that would shadow a keyword, the declarative base or a type in an annotation.
const TAKEN: &[&str] = &[
    "and",
    "as",
    "assert",
    "async",
    "await",
    "break",
    "class",
    "continue",
    "def",
    "del",
    "elif",
    "else",
    "except",
    "finally",
    "for",
    "from",
    "global",
    "if",
    "import",
    "in",
    "is",
    "lambda",
    "nonlocal",
    "not",
    "or",
    "pass",
    "raise",
    "return",
    "try",
    "while",
    "with",
    "yield",
    "metadata",
    "registry",
    "datetime",
    "decimal",
    "uuid",
    "list",
    "int",
    "str",
    "float",
    "bool",
    "bytes",
    "text",
    "relationship",
    "mapped_column",
];

#[derive(Default)]
struct Imports {
    sqlalchemy: BTreeSet<&'static str>,
    modules: BTreeSet<&'static str>,
}

impl Imports {
    fn sql(&mut self, name: &'static str) -> String {
        self.sqlalchemy.insert(name);
        name.to_string()
    }

    /// The column type and the Python type its values have.
    fn types(&mut self, column: &Column) -> (String, &'static str) {
        match &column.kind {
            SqlType::SmallInt => (self.sql("SmallInteger"), "int"),
            SqlType::Integer | SqlType::Serial => (self.sql("Integer"), "int"),
            SqlType::BigInt | SqlType::BigSerial => (self.sql("BigInteger"), "int"),
            SqlType::Decimal { precision, scale } => {
                self.modules.insert("decimal");
                let name = self.sql("Numeric");
                let of = match (precision, scale) {
                    (Some(p), Some(s)) => format!("{name}({p}, {s})"),
                    (Some(p), None) => format!("{name}({p})"),
                    _ => name,
                };
                (of, "decimal.Decimal")
            }
            SqlType::Money => {
                self.modules.insert("decimal");
                (format!("{}(19, 4)", self.sql("Numeric")), "decimal.Decimal")
            }
            SqlType::Real => (self.sql("Float"), "float"),
            SqlType::Double => (self.sql("Double"), "float"),
            SqlType::Char(n) => (format!("{}({})", self.sql("CHAR"), n.unwrap_or(1)), "str"),
            SqlType::Varchar(Some(n)) => (format!("{}({n})", self.sql("String")), "str"),
            SqlType::Varchar(None) => (self.sql("String"), "str"),
            SqlType::Text | SqlType::Unknown(_) | SqlType::Missing => (self.sql("Text"), "str"),
            SqlType::Date => {
                self.modules.insert("datetime");
                (self.sql("Date"), "datetime.date")
            }
            SqlType::Time => {
                self.modules.insert("datetime");
                (self.sql("Time"), "datetime.time")
            }
            SqlType::Timestamp => {
                self.modules.insert("datetime");
                (self.sql("DateTime"), "datetime.datetime")
            }
            SqlType::TimestampTz => {
                self.modules.insert("datetime");
                (
                    format!("{}(timezone=True)", self.sql("DateTime")),
                    "datetime.datetime",
                )
            }
            SqlType::Boolean => (self.sql("Boolean"), "bool"),
            SqlType::Blob => (self.sql("LargeBinary"), "bytes"),
            SqlType::Uuid => {
                self.modules.insert("uuid");
                (self.sql("Uuid"), "uuid.UUID")
            }
        }
    }
}

/// `table.column`, with the schema when there is one.
fn path(schema: &Schema, table: &Table, column: &str) -> String {
    match &schema.namespace {
        Some(namespace) => format!("{namespace}.{}.{column}", table.name),
        None => format!("{}.{column}", table.name),
    }
}

fn actions(key: &ForeignKey) -> Vec<String> {
    [("ondelete", &key.on_delete), ("onupdate", &key.on_update)]
        .into_iter()
        .filter(|(_, action)| !action.is_empty())
        .map(|(name, action)| format!("{name}={}", quoted(action)))
        .collect()
}

struct Relation {
    child: usize,
    key: usize,
    /// Attribute on the referencing class.
    forward: String,
    /// Attribute on the referenced class.
    back: String,
}

fn relations(schema: &Schema, classes: &[String], scopes: &mut [Names]) -> Vec<Relation> {
    let mut out: Vec<Relation> = Vec::new();
    for (t, table) in schema.tables.iter().enumerate() {
        for (k, key) in table.foreign_keys.iter().enumerate() {
            let class = classes.get(key.target).map(String::as_str).unwrap_or("x");
            let stem = match table.column_names(&key.columns).as_slice() {
                [one] => without_id(one),
                _ => None,
            };
            let mut forward = stem.map(|s| snake(&s)).unwrap_or_else(|| snake(class));
            let Some(scope) = scopes.get_mut(t) else {
                continue;
            };
            if scope.0.contains(&forward) || TAKEN.contains(&forward.as_str()) {
                forward.push_str("_ref");
            }
            let forward = scope.unique(&forward);
            let child = snake(classes.get(t).map(String::as_str).unwrap_or("x"));
            let mut back = if table.is_key(&key.columns) {
                child
            } else {
                plural(&child)
            };
            let siblings = table
                .foreign_keys
                .iter()
                .filter(|other| other.target == key.target)
                .count();
            if siblings > 1 {
                back = format!("{back}_as_{forward}");
            }
            let Some(scope) = scopes.get_mut(key.target) else {
                continue;
            };
            if TAKEN.contains(&back.as_str()) {
                back.push_str("_ref");
            }
            let back = scope.unique(&back);
            out.push(Relation {
                child: t,
                key: k,
                forward,
                back,
            });
        }
    }
    out
}

/// The two ends of the relationship, as lines of `(table, line)`.
fn relation_lines(
    schema: &Schema,
    classes: &[String],
    columns: &[Vec<String>],
    relation: &Relation,
) -> Option<[(usize, String); 2]> {
    let table = schema.tables.get(relation.child)?;
    let key = table.foreign_keys.get(relation.key)?;
    let child = classes.get(relation.child)?;
    let parent = classes.get(key.target)?;
    let links = |a: usize, b: usize| {
        schema.tables.get(a).map_or(0, |t| {
            t.foreign_keys.iter().filter(|k| k.target == b).count()
        })
    };
    let several = if relation.child == key.target {
        links(relation.child, key.target) > 1
    } else {
        links(relation.child, key.target) + links(key.target, relation.child) > 1
    };
    let attribute = |t: usize, c: usize| columns.get(t).and_then(|a| a.get(c)).cloned();
    let list = |t: usize, class: &str, of: &[usize]| {
        let parts: Vec<String> = of
            .iter()
            .filter_map(|&c| attribute(t, c))
            .map(|a| format!("{class}.{a}"))
            .collect();
        quoted(&format!("[{}]", parts.join(", ")))
    };
    let mut forward = vec![format!("back_populates={}", quoted(&relation.back))];
    let mut back = vec![format!("back_populates={}", quoted(&relation.forward))];
    if several {
        let keys = format!("foreign_keys={}", list(relation.child, child, &key.columns));
        forward.push(keys.clone());
        back.push(keys);
    }
    if relation.child == key.target {
        forward.push(format!(
            "remote_side={}",
            list(key.target, parent, &key.target_columns)
        ));
    }
    let single = table.is_key(&key.columns);
    let one = if table.nullable(&key.columns) {
        format!("Optional[{parent}]")
    } else {
        parent.clone()
    };
    let many = if single {
        format!("Optional[{child}]")
    } else {
        format!("list[{child}]")
    };
    Some([
        (
            relation.child,
            format!(
                "    {}: Mapped[{one}] = relationship({})\n",
                relation.forward,
                forward.join(", ")
            ),
        ),
        (
            key.target,
            format!(
                "    {}: Mapped[{many}] = relationship({})\n",
                relation.back,
                back.join(", ")
            ),
        ),
    ])
}

pub(super) fn generate(schema: &Schema) -> String {
    let mut class_names = Names::reserving(IMPORTS);
    let classes: Vec<String> = schema
        .tables
        .iter()
        .map(|t| class_names.unique(&pascal(&t.label)))
        .collect();
    let mut scopes: Vec<Names> = Vec::new();
    let columns: Vec<Vec<String>> = schema
        .tables
        .iter()
        .map(|table| {
            let mut names = Names::default();
            let attributes = table
                .columns
                .iter()
                .map(|c| {
                    let mut base = snake(&c.name);
                    if TAKEN.contains(&base.as_str()) {
                        base.push('_');
                    }
                    // A name that is already a Python identifier keeps its spelling.
                    if identifier(&c.name) && !TAKEN.contains(&c.name.as_str()) {
                        base = c.name.clone();
                    }
                    names.unique(&base)
                })
                .collect();
            scopes.push(names);
            attributes
        })
        .collect();
    let relations = relations(schema, &classes, &mut scopes);
    let mut links: Vec<Vec<String>> = vec![Vec::new(); schema.tables.len()];
    for relation in &relations {
        for (t, line) in relation_lines(schema, &classes, &columns, relation)
            .into_iter()
            .flatten()
        {
            if let Some(lines) = links.get_mut(t) {
                lines.push(line);
            }
        }
    }
    let order = schema.order();
    let mut imports = Imports::default();
    let mut optional = false;
    let mut body = String::new();
    for (t, (table, class)) in schema.tables.iter().zip(&classes).enumerate() {
        let attribute = |c: usize| {
            columns
                .get(t)
                .and_then(|a| a.get(c))
                .cloned()
                .unwrap_or_default()
        };
        body.push_str(&format!("\n\nclass {class}(Base):\n"));
        if !table.doc.is_empty() {
            body.push_str(&format!("    # {}\n", table.doc));
        }
        body.push_str(&format!("    __tablename__ = {}\n", quoted(&table.name)));
        let mut constraints = Vec::new();
        for unique in &table.uniques {
            let mut parts: Vec<String> = table
                .column_names(&unique.columns)
                .into_iter()
                .map(quoted)
                .collect();
            if !unique.name.is_empty() {
                parts.push(format!("name={}", quoted(&unique.name)));
            }
            constraints.push(format!(
                "{}({})",
                imports.sql("UniqueConstraint"),
                parts.join(", ")
            ));
        }
        // Single-column keys go on their column; the others are table constraints.
        let mut inline: Vec<(usize, String)> = Vec::new();
        for (k, key) in table.foreign_keys.iter().enumerate() {
            let Some(target) = schema.tables.get(key.target) else {
                continue;
            };
            let mut extra = actions(key);
            let deferred = order.deferred.contains(&(t, k));
            if deferred {
                extra.push("use_alter=True".into());
                extra.push(format!("name={}", quoted(&key.name)));
            }
            let targets: Vec<String> = target
                .column_names(&key.target_columns)
                .into_iter()
                .map(|c| quoted(&path(schema, target, c)))
                .collect();
            match key.columns.as_slice() {
                [c] if !inline.iter().any(|(at, _)| at == c) => {
                    let mut parts = targets;
                    parts.extend(extra);
                    inline.push((
                        *c,
                        format!("{}({})", imports.sql("ForeignKey"), parts.join(", ")),
                    ));
                }
                _ => {
                    let own: Vec<String> = table
                        .column_names(&key.columns)
                        .into_iter()
                        .map(quoted)
                        .collect();
                    let mut parts = vec![
                        format!("[{}]", own.join(", ")),
                        format!("[{}]", targets.join(", ")),
                    ];
                    parts.extend(extra);
                    constraints.push(format!(
                        "{}({})",
                        imports.sql("ForeignKeyConstraint"),
                        parts.join(", ")
                    ));
                }
            }
        }
        if let Some(namespace) = &schema.namespace {
            constraints.push(format!("{{\"schema\": {}}}", quoted(namespace)));
        }
        if !constraints.is_empty() {
            body.push_str("    __table_args__ = (\n");
            for constraint in &constraints {
                body.push_str(&format!("        {constraint},\n"));
            }
            body.push_str("    )\n");
        }
        body.push('\n');
        for (c, column) in table.columns.iter().enumerate() {
            let name = attribute(c);
            let (column_type, python) = imports.types(column);
            let key = table.primary_key.contains(&c);
            let mut arguments = Vec::new();
            if name != column.name {
                arguments.push(quoted(&column.name));
            }
            arguments.push(column_type);
            arguments.extend(
                inline
                    .iter()
                    .filter(|(at, _)| *at == c)
                    .map(|(_, f)| f.clone()),
            );
            if key {
                arguments.push("primary_key=True".into());
            }
            // SQLAlchemy numbers a lone integer key unless told otherwise.
            if table.primary_key == [c] && python == "int" && !column.kind.is_auto() {
                arguments.push("autoincrement=False".into());
            }
            if column.unique {
                arguments.push("unique=True".into());
            }
            let expression = match default_value(column) {
                Some(DefaultValue::Number(n)) => Some(n),
                Some(DefaultValue::Text(s)) => Some(format!("'{}'", s.replace('\'', "''"))),
                Some(DefaultValue::Bool(b)) => Some(if b { "TRUE" } else { "FALSE" }.to_string()),
                Some(DefaultValue::Now) => Some("CURRENT_TIMESTAMP".into()),
                Some(DefaultValue::Expression(e)) => Some(e),
                None => None,
            };
            if let Some(expression) = expression {
                imports.sql("text");
                arguments.push(format!("server_default=text({})", quoted(&expression)));
            }
            if !column.doc.is_empty() {
                arguments.push(format!("comment={}", quoted(&column.doc)));
            }
            let python = if column.not_null {
                python.to_string()
            } else {
                optional = true;
                format!("Optional[{python}]")
            };
            if matches!(column.kind, SqlType::Unknown(_)) {
                body.push_str(&format!(
                    "    # {}\n",
                    tr!("sql.code.original_type", ty = column.raw_type)
                ));
            }
            body.push_str(&format!(
                "    {name}: Mapped[{python}] = mapped_column({})\n",
                arguments.join(", ")
            ));
        }
        if table.primary_key.is_empty() {
            let all: Vec<String> = (0..table.columns.len()).map(attribute).collect();
            body.push_str(&format!(
                "\n    __mapper_args__ = {{\"primary_key\": [{}]}}\n",
                all.join(", ")
            ));
        }
        if let Some(lines) = links.get(t).filter(|l| !l.is_empty()) {
            body.push('\n');
            for line in lines {
                optional |= line.contains("Optional[");
                body.push_str(line);
            }
        }
    }
    let mut head = format!(
        "# {}\nfrom __future__ import annotations\n\n",
        schema.header()
    );
    for module in &imports.modules {
        head.push_str(&format!("import {module}\n"));
    }
    if optional {
        head.push_str("from typing import Optional\n");
    }
    if !imports.modules.is_empty() || optional {
        head.push('\n');
    }
    if !imports.sqlalchemy.is_empty() {
        let names: Vec<&str> = imports.sqlalchemy.iter().copied().collect();
        head.push_str(&format!("from sqlalchemy import {}\n", names.join(", ")));
    }
    let relationship = if relations.is_empty() {
        ""
    } else {
        ", relationship"
    };
    head.push_str(&format!(
        "from sqlalchemy.orm import DeclarativeBase, Mapped, mapped_column{relationship}\n"
    ));
    head.push_str("\n\nclass Base(DeclarativeBase):\n    pass\n");
    head + &body
}

fn identifier(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
