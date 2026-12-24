//! Code generated from the logical model: ORM models, an OpenAPI skeleton and sample rows.
//!
//! [`generate_code`] first reads the tables into a [`Schema`], which every generator shares, so they agree on keys,
//! foreign keys and the order tables depend on each other.

use std::collections::{BTreeSet, HashSet};

use cardinal_core::codec::{one_line, unique_name};
use cardinal_core::model::{referential_action, Complement, ConstraintKind, Diagram, ElementId};
use cardinal_i18n::tr;

use crate::render::Ctx;
use crate::types::SqlType;
use crate::{Dialect, Options};

mod django;
mod drizzle;
mod efcore;
mod openapi;
mod sample;
mod sqlalchemy;

/// What [`generate_code`] writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeTarget {
    Django,
    SqlAlchemy,
    Drizzle,
    EfCore,
    OpenApi,
    SampleData,
}

impl CodeTarget {
    pub const ALL: [CodeTarget; 6] = [
        CodeTarget::Django,
        CodeTarget::SqlAlchemy,
        CodeTarget::Drizzle,
        CodeTarget::EfCore,
        CodeTarget::OpenApi,
        CodeTarget::SampleData,
    ];

    /// Stable identifier used on the command line. Inverse of [`CodeTarget::from_name`].
    pub fn name(self) -> &'static str {
        match self {
            CodeTarget::Django => "django",
            CodeTarget::SqlAlchemy => "sqlalchemy",
            CodeTarget::Drizzle => "drizzle",
            CodeTarget::EfCore => "efcore",
            CodeTarget::OpenApi => "openapi",
            CodeTarget::SampleData => "sample-data",
        }
    }

    pub fn from_name(text: &str) -> Option<CodeTarget> {
        Self::ALL.into_iter().find(|t| t.name() == text)
    }

    /// File extension of the generated text.
    pub fn extension(self) -> &'static str {
        match self {
            CodeTarget::Django | CodeTarget::SqlAlchemy => "py",
            CodeTarget::Drizzle => "ts",
            CodeTarget::EfCore => "cs",
            CodeTarget::OpenApi => "yaml",
            CodeTarget::SampleData => "sql",
        }
    }
}

/// Settings of [`generate_code`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeOptions {
    /// Read by the Drizzle schema (PostgreSQL unless MySQL or SQLite) and by the sample data.
    pub dialect: Dialect,
    /// Sample rows per table.
    pub rows: usize,
    /// The same seed and model give the same sample rows.
    pub seed: u64,
}

impl Default for CodeOptions {
    fn default() -> Self {
        Self {
            dialect: Dialect::default(),
            rows: 10,
            seed: 1,
        }
    }
}

/// Writes the logical tables of `diagram` as `target`.
pub fn generate_code(diagram: &Diagram, target: CodeTarget, options: &CodeOptions) -> String {
    let schema = Schema::read(diagram);
    match target {
        CodeTarget::Django => django::generate(&schema),
        CodeTarget::SqlAlchemy => sqlalchemy::generate(&schema),
        CodeTarget::Drizzle => drizzle::generate(&schema, options.dialect),
        CodeTarget::EfCore => efcore::generate(&schema),
        CodeTarget::OpenApi => openapi::generate(&schema),
        CodeTarget::SampleData => sample::generate(diagram, &schema, options),
    }
}

struct Column {
    name: String,
    raw_type: String,
    kind: SqlType,
    not_null: bool,
    /// Unique on its own, and not merely by being the whole primary key.
    unique: bool,
    default: Option<String>,
    doc: String,
}

struct UniqueKey {
    name: String,
    columns: Vec<usize>,
}

struct ForeignKey {
    name: String,
    columns: Vec<usize>,
    target: usize,
    target_columns: Vec<usize>,
    /// As [`referential_action`] spells it; empty is the database default.
    on_delete: String,
    on_update: String,
}

struct Table {
    /// Name in the database, without the schema.
    name: String,
    /// Name in the diagram, before any prefix.
    label: String,
    doc: String,
    columns: Vec<Column>,
    primary_key: Vec<usize>,
    /// Unique keys over several columns.
    uniques: Vec<UniqueKey>,
    foreign_keys: Vec<ForeignKey>,
}

impl Table {
    /// Whether `columns`, in any order, are exactly the primary key or a unique key.
    fn is_key(&self, columns: &[usize]) -> bool {
        let want: BTreeSet<usize> = columns.iter().copied().collect();
        let same = |key: &[usize]| key.iter().copied().collect::<BTreeSet<_>>() == want;
        !want.is_empty()
            && (same(&self.primary_key)
                || self.uniques.iter().any(|u| same(&u.columns))
                || matches!(columns, [i] if self.columns.get(*i).is_some_and(|c| c.unique)))
    }

    fn nullable(&self, columns: &[usize]) -> bool {
        columns
            .iter()
            .all(|&i| self.columns.get(i).is_some_and(|c| !c.not_null))
    }

    fn column_names(&self, columns: &[usize]) -> Vec<&str> {
        columns
            .iter()
            .filter_map(|&i| self.columns.get(i))
            .map(|c| c.name.as_str())
            .collect()
    }
}

struct Schema {
    /// Name of the diagram.
    name: String,
    namespace: Option<String>,
    tables: Vec<Table>,
}

/// The order rows can be inserted in.
struct Order {
    tables: Vec<usize>,
    /// Foreign keys, as `(table, position)`, that close a cycle and accept `NULL`: filled in after the inserts.
    deferred: HashSet<(usize, usize)>,
    /// A cycle is left whose columns all reject `NULL`.
    unbreakable: bool,
}

impl Schema {
    fn read(diagram: &Diagram) -> Schema {
        let options = Options::default();
        let ctx = Ctx::new(diagram, Dialect::PostgreSql, &options);
        let elements: Vec<_> = diagram
            .elements
            .iter()
            .filter_map(|e| Some((e, e.table()?)))
            .filter(|(_, t)| t.columns().next().is_some())
            .collect();
        // Field indexes of each table, in column order.
        let fields: Vec<Vec<usize>> = elements
            .iter()
            .map(|(_, t)| t.columns().map(|(i, _)| i).collect())
            .collect();
        let position = |table: usize, field: usize| -> Option<usize> {
            fields.get(table)?.iter().position(|&i| i == field)
        };
        let positions = |table: usize, list: &[usize]| -> Vec<usize> {
            list.iter().filter_map(|&i| position(table, i)).collect()
        };
        let index_of = |id: ElementId| elements.iter().position(|(e, _)| e.id == id);
        let tables = elements
            .iter()
            .enumerate()
            .map(|(t, (element, table))| {
                let mut primary_key = table
                    .primary_key_constraint()
                    .map(|c| positions(t, &c.fields))
                    .unwrap_or_default();
                for field in table.primary_key() {
                    if let Some(at) = position(t, field) {
                        if !primary_key.contains(&at) {
                            primary_key.push(at);
                        }
                    }
                }
                let mut columns: Vec<Column> = table
                    .columns()
                    .enumerate()
                    .map(|(at, (_, field))| Column {
                        name: match field.name.trim() {
                            "" => format!("column_{}", at + 1),
                            name => name.to_string(),
                        },
                        raw_type: field.data_type.trim().to_string(),
                        kind: SqlType::of(field),
                        not_null: field.not_null() || primary_key.contains(&at),
                        unique: false,
                        default: Complement::parse(&field.complement).default,
                        doc: one_line(&field.dictionary).trim().to_string(),
                    })
                    .collect();
                // A field's own `unique` flag counts only when no key lists the field, since a composite key may flag
                // each of its columns.
                for (column, (i, field)) in columns.iter_mut().zip(table.columns()) {
                    let listed = table
                        .constraints
                        .iter()
                        .any(|c| c.kind == ConstraintKind::Unique && c.fields.contains(&i));
                    column.unique = field.unique && !listed;
                }
                let mut uniques = Vec::new();
                for constraint in table
                    .constraints
                    .iter()
                    .filter(|c| c.kind == ConstraintKind::Unique)
                {
                    let list = positions(t, &constraint.fields);
                    match list.as_slice() {
                        [] => {}
                        [one] => {
                            if let Some(column) = columns.get_mut(*one) {
                                column.unique = true;
                            }
                        }
                        _ => uniques.push(UniqueKey {
                            name: constraint.name.clone(),
                            columns: list,
                        }),
                    }
                }
                // The primary key is unique already.
                if let [only] = primary_key.as_slice() {
                    if let Some(column) = columns.get_mut(*only) {
                        column.unique = false;
                    }
                }
                let foreign_keys = table
                    .constraints
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.kind == ConstraintKind::ForeignKey)
                    .filter_map(|(ci, constraint)| {
                        let target = index_of(constraint.references?)?;
                        let list = positions(t, &constraint.fields);
                        let target_columns = positions(target, &constraint.referenced_fields);
                        if list.is_empty() || list.len() != target_columns.len() {
                            return None;
                        }
                        let name = match constraint.name.as_str() {
                            "" => format!("FK_{}_{}", element.text, ci + 1),
                            name => name.to_string(),
                        };
                        Some(ForeignKey {
                            name,
                            columns: list,
                            target,
                            target_columns,
                            on_delete: referential_action(&constraint.on_delete),
                            on_update: referential_action(&constraint.on_update),
                        })
                    })
                    .collect();
                Table {
                    name: ctx.raw_table(&element.text),
                    label: element.text.clone(),
                    doc: one_line(&element.dictionary).trim().to_string(),
                    columns,
                    primary_key,
                    uniques,
                    foreign_keys,
                }
            })
            .collect();
        Schema {
            name: one_line(&diagram.name),
            namespace: ctx.schema().map(str::to_string),
            tables,
        }
    }

    /// Whether `from` depends on `to` through foreign keys that are not deferred.
    fn reaches(&self, from: usize, to: usize, deferred: &HashSet<(usize, usize)>) -> bool {
        let mut seen = HashSet::new();
        let mut waiting = vec![from];
        while let Some(at) = waiting.pop() {
            if at == to {
                return true;
            }
            if !seen.insert(at) {
                continue;
            }
            let keys = self.tables.get(at).map(|t| t.foreign_keys.as_slice());
            for (i, key) in keys.unwrap_or_default().iter().enumerate() {
                if key.target != at && !deferred.contains(&(at, i)) {
                    waiting.push(key.target);
                }
            }
        }
        false
    }

    fn order(&self) -> Order {
        let mut deferred = HashSet::new();
        for (t, table) in self.tables.iter().enumerate() {
            for (i, key) in table.foreign_keys.iter().enumerate() {
                if key.target != t
                    && table.nullable(&key.columns)
                    && self.reaches(key.target, t, &deferred)
                {
                    deferred.insert((t, i));
                }
            }
        }
        let mut done = vec![false; self.tables.len()];
        let mut tables = Vec::with_capacity(self.tables.len());
        let mut unbreakable = false;
        while tables.len() < self.tables.len() {
            let waiting = |t: usize| done.get(t) == Some(&false);
            let ready = self.tables.iter().enumerate().position(|(t, table)| {
                waiting(t)
                    && table.foreign_keys.iter().enumerate().all(|(i, key)| {
                        key.target == t || deferred.contains(&(t, i)) || !waiting(key.target)
                    })
            });
            let Some(next) = ready.or_else(|| {
                unbreakable = true;
                (0..done.len()).find(|&t| waiting(t))
            }) else {
                break;
            };
            if let Some(flag) = done.get_mut(next) {
                *flag = true;
            }
            tables.push(next);
        }
        Order {
            tables,
            deferred,
            unbreakable,
        }
    }

    /// The first line of a generated file, after the language's comment marker.
    fn header(&self) -> String {
        tr!("sql.code.generated", name = self.name)
    }
}

/// Splits a name into lower-case ASCII words, at separators and at camel-case boundaries.
fn words(text: &str) -> Vec<String> {
    let clean = cardinal_core::convert::sanitize(text);
    let mut words = Vec::new();
    for part in clean.split('_').filter(|p| !p.is_empty()) {
        let mut word = String::new();
        let mut chars = part.chars().peekable();
        let mut previous_lower = false;
        while let Some(c) = chars.next() {
            let next_lower = chars.peek().is_some_and(char::is_ascii_lowercase);
            let boundary = c.is_ascii_uppercase()
                && !word.is_empty()
                && (previous_lower
                    || (next_lower && word.chars().all(|w| !w.is_ascii_lowercase())));
            if boundary {
                words.push(std::mem::take(&mut word).to_ascii_lowercase());
            }
            previous_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
            word.push(c);
        }
        words.push(word.to_ascii_lowercase());
    }
    words
}

/// `snake_case`, never empty and never starting with a digit.
fn snake(text: &str) -> String {
    let out = words(text).join("_");
    match out.chars().next() {
        None => "x".into(),
        Some(c) if c.is_ascii_digit() => format!("n{out}"),
        Some(_) => out,
    }
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars
        .next()
        .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
        .unwrap_or_default()
}

fn pascal(text: &str) -> String {
    snake(text).split('_').map(capitalize).collect()
}

fn camel(text: &str) -> String {
    let name = snake(text);
    let mut parts = name.split('_');
    let first = parts.next().unwrap_or_default().to_string();
    first + &parts.map(capitalize).collect::<String>()
}

fn plural(text: &str) -> String {
    let low = text.to_ascii_lowercase();
    if let Some(stem) = text.get(..text.len().saturating_sub(1)) {
        if low.ends_with('y') && !["ay", "ey", "oy", "uy"].iter().any(|e| low.ends_with(e)) {
            return format!("{stem}ies");
        }
    }
    if ["s", "x", "z", "ch", "sh"].iter().any(|e| low.ends_with(e)) {
        return format!("{text}es");
    }
    format!("{text}s")
}

/// The column name without a trailing `_id` (or `Id`), or `None` when it has none.
fn without_id(column: &str) -> Option<String> {
    let mut parts = words(column);
    if parts.len() < 2 || parts.last().is_none_or(|w| w != "id") {
        return None;
    }
    parts.pop();
    Some(parts.join("_"))
}

/// Names already used in one scope.
#[derive(Clone, Default)]
struct Names(HashSet<String>);

impl Names {
    fn reserving(words: &[&str]) -> Names {
        Names(words.iter().map(|w| w.to_string()).collect())
    }

    fn unique(&mut self, base: &str) -> String {
        let name = unique_name(base, "", |n| self.0.contains(n));
        self.0.insert(name.clone());
        name
    }
}

/// What a column's `DEFAULT` says, as far as another language can repeat it.
enum DefaultValue {
    Number(String),
    Text(String),
    Bool(bool),
    Now,
    Expression(String),
}

fn default_value(column: &Column) -> Option<DefaultValue> {
    let mut text = column.default.as_deref()?.trim();
    while let Some(inner) = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        text = inner.trim();
    }
    let upper = text.to_ascii_uppercase();
    let quoted = text.strip_prefix('\'').and_then(|t| t.strip_suffix('\''));
    Some(match upper.as_str() {
        "" | "NULL" => return None,
        "TRUE" => DefaultValue::Bool(true),
        "FALSE" => DefaultValue::Bool(false),
        "0" if column.kind == SqlType::Boolean => DefaultValue::Bool(false),
        "1" if column.kind == SqlType::Boolean => DefaultValue::Bool(true),
        "CURRENT_TIMESTAMP" | "NOW()" | "GETDATE()" | "SYSDATE" | "SYSTIMESTAMP" => {
            DefaultValue::Now
        }
        _ => match quoted {
            Some(inner) => DefaultValue::Text(inner.replace("''", "'")),
            None if text.parse::<f64>().is_ok_and(f64::is_finite) => {
                DefaultValue::Number(text.to_string())
            }
            None => DefaultValue::Expression(text.to_string()),
        },
    })
}

/// A double-quoted literal that Python, TypeScript, C# and YAML all read the same way.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
