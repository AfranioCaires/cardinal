//! Drizzle ORM schema for PostgreSQL, MySQL or SQLite.

use std::collections::BTreeSet;

use cardinal_i18n::tr;

use super::{camel, default_value, quoted, Column, DefaultValue, ForeignKey, Names, Schema};
use crate::types::SqlType;
use crate::Dialect;

/// Identifiers the module imports or the language keeps for itself.
const TAKEN: &[&str] = &[
    "bigint",
    "bigserial",
    "blob",
    "boolean",
    "bytea",
    "char",
    "class",
    "const",
    "customType",
    "date",
    "datetime",
    "decimal",
    "default",
    "delete",
    "double",
    "doublePrecision",
    "enum",
    "export",
    "float",
    "for",
    "foreignKey",
    "function",
    "if",
    "import",
    "in",
    "int",
    "integer",
    "interface",
    "new",
    "numeric",
    "package",
    "primaryKey",
    "real",
    "return",
    "serial",
    "smallint",
    "sql",
    "switch",
    "table",
    "text",
    "this",
    "time",
    "timestamp",
    "unique",
    "uuid",
    "var",
    "varchar",
    "void",
    "with",
];

#[derive(Clone, Copy, PartialEq)]
enum Flavor {
    Postgres,
    Mysql,
    Sqlite,
}

#[derive(Default)]
struct Imports {
    core: BTreeSet<&'static str>,
    /// Column types Drizzle lacks, declared with `customType`.
    custom: BTreeSet<&'static str>,
    sql: bool,
}

impl Imports {
    fn call(&mut self, function: &'static str, name: &str, config: &str) -> String {
        self.core.insert(function);
        if config.is_empty() {
            format!("{function}({})", quoted(name))
        } else {
            format!("{function}({}, {{ {config} }})", quoted(name))
        }
    }

    fn custom(&mut self, kind: &'static str, name: &str) -> String {
        self.core.insert("customType");
        self.custom.insert(kind);
        format!("{kind}({})", quoted(name))
    }

    fn column(&mut self, flavor: Flavor, column: &Column) -> String {
        use Flavor::*;
        let name = column.name.as_str();
        let size = |n: &Option<u32>, fallback| format!("length: {}", n.unwrap_or(fallback));
        let digits = |p: &Option<u32>, s: &Option<u32>| match (p, s) {
            (Some(p), Some(s)) => format!("precision: {p}, scale: {s}"),
            (Some(p), None) => format!("precision: {p}"),
            _ => String::new(),
        };
        if flavor == Sqlite {
            return match &column.kind {
                SqlType::SmallInt
                | SqlType::Integer
                | SqlType::BigInt
                | SqlType::Serial
                | SqlType::BigSerial => self.call("integer", name, ""),
                SqlType::Decimal { .. } | SqlType::Money => self.call("numeric", name, ""),
                SqlType::Real | SqlType::Double => self.call("real", name, ""),
                SqlType::Boolean => self.call("integer", name, "mode: \"boolean\""),
                SqlType::Blob => self.call("blob", name, ""),
                _ => self.call("text", name, ""),
            };
        }
        let pg = flavor == Postgres;
        let integer = if pg { "integer" } else { "int" };
        let decimal = if pg { "numeric" } else { "decimal" };
        match &column.kind {
            SqlType::SmallInt => self.call("smallint", name, ""),
            SqlType::Integer => self.call(integer, name, ""),
            SqlType::BigInt => self.call("bigint", name, "mode: \"number\""),
            SqlType::Serial if pg => self.call("serial", name, ""),
            SqlType::BigSerial if pg => self.call("bigserial", name, "mode: \"number\""),
            SqlType::Serial => self.call("int", name, "") + ".autoincrement()",
            SqlType::BigSerial => {
                self.call("bigint", name, "mode: \"number\"") + ".autoincrement()"
            }
            SqlType::Decimal { precision, scale } => {
                self.call(decimal, name, &digits(precision, scale))
            }
            SqlType::Money => self.call(decimal, name, "precision: 19, scale: 4"),
            SqlType::Real => self.call(if pg { "real" } else { "float" }, name, ""),
            SqlType::Double => self.call(if pg { "doublePrecision" } else { "double" }, name, ""),
            SqlType::Char(n) => self.call("char", name, &size(n, 1)),
            SqlType::Varchar(Some(n)) => self.call("varchar", name, &format!("length: {n}")),
            SqlType::Varchar(None) if pg => self.call("varchar", name, ""),
            SqlType::Varchar(None) => self.call("varchar", name, "length: 255"),
            SqlType::Text | SqlType::Unknown(_) | SqlType::Missing => self.call("text", name, ""),
            SqlType::Date => self.call("date", name, ""),
            SqlType::Time => self.call("time", name, ""),
            SqlType::Timestamp if pg => self.call("timestamp", name, ""),
            SqlType::Timestamp => self.call("datetime", name, ""),
            SqlType::TimestampTz if pg => self.call("timestamp", name, "withTimezone: true"),
            SqlType::TimestampTz => self.call("timestamp", name, ""),
            SqlType::Boolean => self.call("boolean", name, ""),
            SqlType::Blob => self.custom(if pg { "bytea" } else { "blob" }, name),
            SqlType::Uuid if pg => self.call("uuid", name, ""),
            SqlType::Uuid => self.call("char", name, "length: 36"),
        }
    }
}

fn action_name(action: &str) -> Option<String> {
    (!action.is_empty()).then(|| quoted(&action.to_ascii_lowercase()))
}

fn action_options(key: &ForeignKey) -> String {
    let parts: Vec<String> = [("onDelete", &key.on_delete), ("onUpdate", &key.on_update)]
        .into_iter()
        .filter_map(|(name, action)| Some(format!("{name}: {}", action_name(action)?)))
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!(", {{ {} }}", parts.join(", "))
    }
}

pub(super) fn generate(schema: &Schema, dialect: Dialect) -> String {
    let flavor = match dialect {
        Dialect::MySql => Flavor::Mysql,
        Dialect::Sqlite => Flavor::Sqlite,
        _ => Flavor::Postgres,
    };
    let (core, table_function, schema_function) = match flavor {
        Flavor::Postgres => ("drizzle-orm/pg-core", "pgTable", Some("pgSchema")),
        Flavor::Mysql => ("drizzle-orm/mysql-core", "mysqlTable", Some("mysqlSchema")),
        Flavor::Sqlite => ("drizzle-orm/sqlite-core", "sqliteTable", None),
    };
    let mut names = Names::reserving(TAKEN);
    let constants: Vec<String> = schema
        .tables
        .iter()
        .map(|t| names.unique(&camel(&t.label)))
        .collect();
    let properties: Vec<Vec<String>> = schema
        .tables
        .iter()
        .map(|table| {
            let mut scope = Names::default();
            table
                .columns
                .iter()
                .map(|c| scope.unique(&camel(&c.name)))
                .collect()
        })
        .collect();
    let property = |t: usize, c: usize| {
        properties
            .get(t)
            .and_then(|p| p.get(c))
            .cloned()
            .unwrap_or_default()
    };
    let list = |prefix: &str, t: usize, columns: &[usize]| {
        columns
            .iter()
            .map(|&c| format!("{prefix}.{}", property(t, c)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut imports = Imports::default();
    let mut body = String::new();
    let namespace = schema.namespace.as_deref().zip(schema_function);
    let builder = if let Some((namespace, function)) = namespace {
        imports.core.insert(function);
        let constant = names.unique(&format!("{}Schema", camel(namespace)));
        body.push_str(&format!(
            "\nexport const {constant} = {function}({});\n",
            quoted(namespace)
        ));
        format!("{constant}.table")
    } else {
        imports.core.insert(table_function);
        table_function.to_string()
    };
    let order = schema.order();
    for t in order.tables.iter().copied() {
        let (Some(table), Some(constant)) = (schema.tables.get(t), constants.get(t)) else {
            continue;
        };
        body.push('\n');
        if !table.doc.is_empty() {
            body.push_str(&format!("// {}\n", table.doc));
        }
        body.push_str(&format!(
            "export const {constant} = {builder}({}, {{\n",
            quoted(&table.name)
        ));
        let mut extras = Vec::new();
        let single_key = |c: usize| table.primary_key == [c];
        for (c, column) in table.columns.iter().enumerate() {
            let mut text = imports.column(flavor, column);
            if single_key(c) {
                if flavor == Flavor::Sqlite && column.kind.is_auto() {
                    text.push_str(".primaryKey({ autoIncrement: true })");
                } else {
                    text.push_str(".primaryKey()");
                }
            } else if column.not_null {
                text.push_str(".notNull()");
            }
            if column.unique {
                text.push_str(".unique()");
            }
            let timestamp = matches!(column.kind, SqlType::Timestamp | SqlType::TimestampTz);
            match default_value(column) {
                // Exact decimals are strings to Drizzle.
                Some(DefaultValue::Number(n))
                    if matches!(column.kind, SqlType::Decimal { .. } | SqlType::Money)
                        && flavor != Flavor::Sqlite =>
                {
                    text.push_str(&format!(".default({})", quoted(&n)));
                }
                Some(DefaultValue::Number(n)) => text.push_str(&format!(".default({n})")),
                Some(DefaultValue::Text(s)) => text.push_str(&format!(".default({})", quoted(&s))),
                Some(DefaultValue::Bool(b)) => text.push_str(&format!(".default({b})")),
                Some(DefaultValue::Now)
                    if timestamp
                        && (flavor == Flavor::Postgres
                            || flavor == Flavor::Mysql && column.kind == SqlType::TimestampTz) =>
                {
                    text.push_str(".defaultNow()");
                }
                Some(DefaultValue::Now) => {
                    imports.sql = true;
                    text.push_str(".default(sql`CURRENT_TIMESTAMP`)");
                }
                Some(DefaultValue::Expression(e)) => {
                    imports.sql = true;
                    let escaped = e
                        .replace('\\', "\\\\")
                        .replace('`', "\\`")
                        .replace("${", "\\${");
                    text.push_str(&format!(".default(sql`{escaped}`)"));
                }
                None => {}
            }
            for (k, key) in table.foreign_keys.iter().enumerate() {
                let Some(target) = constants.get(key.target) else {
                    continue;
                };
                let (&[own], &[theirs]) = (key.columns.as_slice(), key.target_columns.as_slice())
                else {
                    continue;
                };
                if own != c {
                    continue;
                }
                // A table that refers back needs the return type, or TypeScript cannot infer either one.
                let back = key.target == t
                    || order.deferred.contains(&(t, k))
                    || schema.reaches(key.target, t, &Default::default());
                let annotation = if back {
                    let any = match flavor {
                        Flavor::Postgres => "AnyPgColumn",
                        Flavor::Mysql => "AnyMySqlColumn",
                        Flavor::Sqlite => "AnySQLiteColumn",
                    };
                    imports.core.insert(any);
                    format!(": {any}")
                } else {
                    String::new()
                };
                text.push_str(&format!(
                    ".references((){annotation} => {target}.{}{})",
                    property(key.target, theirs),
                    action_options(key)
                ));
            }
            if matches!(column.kind, SqlType::Unknown(_)) {
                body.push_str(&format!(
                    "  // {}\n",
                    tr!("sql.code.original_type", ty = column.raw_type)
                ));
            }
            body.push_str(&format!("  {}: {text},\n", property(t, c)));
        }
        if table.primary_key.len() > 1 {
            imports.core.insert("primaryKey");
            extras.push(format!(
                "primaryKey({{ columns: [{}] }})",
                list("table", t, &table.primary_key)
            ));
        }
        for unique in &table.uniques {
            imports.core.insert("unique");
            let name = if unique.name.is_empty() {
                String::new()
            } else {
                quoted(&unique.name)
            };
            extras.push(format!(
                "unique({name}).on({})",
                list("table", t, &unique.columns)
            ));
        }
        for key in table.foreign_keys.iter().filter(|k| k.columns.len() > 1) {
            let Some(target) = constants.get(key.target) else {
                continue;
            };
            imports.core.insert("foreignKey");
            let foreign = if key.target == t { "table" } else { target };
            let mut text = format!(
                "foreignKey({{ columns: [{}], foreignColumns: [{}], name: {} }})",
                list("table", t, &key.columns),
                list(foreign, key.target, &key.target_columns),
                quoted(&key.name)
            );
            if let Some(action) = action_name(&key.on_delete) {
                text.push_str(&format!(".onDelete({action})"));
            }
            if let Some(action) = action_name(&key.on_update) {
                text.push_str(&format!(".onUpdate({action})"));
            }
            extras.push(text);
        }
        if extras.is_empty() {
            body.push_str("});\n");
        } else {
            body.push_str("}, (table) => [\n");
            for extra in extras {
                body.push_str(&format!("  {extra},\n"));
            }
            body.push_str("]);\n");
        }
    }
    let core_names: Vec<String> = imports
        .core
        .iter()
        .map(|name| {
            if name.starts_with("Any") {
                format!("type {name}")
            } else {
                name.to_string()
            }
        })
        .collect();
    let mut head = format!("// {}\n", schema.header());
    if imports.sql {
        head.push_str("import { sql } from \"drizzle-orm\";\n");
    }
    head.push_str(&format!(
        "import {{ {} }} from \"{core}\";\n",
        core_names.join(", ")
    ));
    for kind in &imports.custom {
        head.push_str(&format!(
            "\nconst {kind} = customType<{{ data: Buffer }}>({{ dataType: () => \"{kind}\" }});\n"
        ));
    }
    head + &body
}
