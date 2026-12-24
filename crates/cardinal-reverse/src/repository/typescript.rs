//! TypeORM entities, Drizzle table declarations and Sequelize model definitions, read from their text.

use cardinal_i18n::tr;

use super::scan::{
    call, enclosed, entries, entry, leading_word, snake_case, split_top, strings, strip_js,
    trailing_word, unquote,
};
use super::{junction, SourceFile};
use crate::schema::{ForeignKeyDef, KeyDef, Schema, SchemaColumn, SchemaTable};

struct Decorator<'a> {
    name: &'a str,
    arguments: Vec<&'a str>,
}

impl<'a> Decorator<'a> {
    /// The object literal among the arguments, where the options are.
    fn options(&self) -> &'a str {
        self.arguments
            .iter()
            .copied()
            .find(|argument| argument.starts_with('{'))
            .unwrap_or_default()
    }

    /// The class named by an argument such as `() => User`.
    fn target(&self) -> Option<&'a str> {
        let (_, body) = self.arguments.first()?.split_once("=>")?;
        Some(leading_word(body.trim()))
    }
}

struct Member<'a> {
    decorators: Vec<Decorator<'a>>,
    name: &'a str,
    declared: &'a str,
}

struct Class<'a> {
    file: &'a str,
    name: &'a str,
    base: &'a str,
    decorators: Vec<Decorator<'a>>,
    body: &'a str,
}

/// Skips the string literal that starts `text`, returning what follows it.
fn after_string(text: &str) -> &str {
    let mut chars = text.char_indices();
    let Some((_, quote)) = chars.next() else {
        return "";
    };
    let mut escaped = false;
    for (at, current) in chars {
        if escaped {
            escaped = false;
        } else if current == '\\' {
            escaped = true;
        } else if current == quote {
            return text.get(at + 1..).unwrap_or_default();
        }
    }
    ""
}

/// Reads `@Name(...)` at the start of `text`, returning it and what follows.
fn decorator(text: &str) -> Option<(Decorator<'_>, &str)> {
    let rest = text.strip_prefix('@')?;
    let name = leading_word(rest);
    let after = rest.get(name.len()..)?;
    let trimmed = after.trim_start();
    if trimmed.starts_with('(') {
        let (inner, end) = enclosed(trimmed, 0)?;
        let arguments = split_top(inner);
        return Some((Decorator { name, arguments }, trimmed.get(end..)?));
    }
    Some((
        Decorator {
            name,
            arguments: Vec::new(),
        },
        after,
    ))
}

fn classes<'a>(file: &'a str, text: &'a str) -> Vec<Class<'a>> {
    let mut found = Vec::new();
    let mut pending = Vec::new();
    let mut rest = text;
    while let Some(current) = rest.chars().next() {
        if matches!(current, '"' | '\'' | '`') {
            rest = after_string(rest);
            continue;
        }
        if let Some((read, after)) = decorator(rest) {
            pending.push(read);
            rest = after;
            continue;
        }
        let word = leading_word(rest);
        if word.is_empty() {
            if !current.is_whitespace() {
                pending.clear();
            }
            rest = rest.get(current.len_utf8()..).unwrap_or_default();
            continue;
        }
        rest = rest.get(word.len()..).unwrap_or_default();
        if word != "class" {
            if !matches!(word, "export" | "default" | "abstract") {
                pending.clear();
            }
            continue;
        }
        let header = rest.trim_start();
        let name = leading_word(header);
        let Some(open) = header.find('{') else {
            break;
        };
        let Some((body, end)) = enclosed(header, open) else {
            break;
        };
        let base = header
            .get(..open)
            .and_then(|h| h.split_once("extends "))
            .map_or("", |(_, base)| leading_word(base.trim()));
        found.push(Class {
            file,
            name,
            base,
            decorators: std::mem::take(&mut pending),
            body,
        });
        rest = header.get(end..).unwrap_or_default();
    }
    found
}

/// The decorated properties of a class body.
fn members(body: &str) -> Vec<Member<'_>> {
    let mut found = Vec::new();
    let mut pending = Vec::new();
    let mut rest = body;
    while let Some(current) = rest.chars().next() {
        if matches!(current, '"' | '\'' | '`') {
            rest = after_string(rest);
            continue;
        }
        if let Some((read, after)) = decorator(rest) {
            pending.push(read);
            rest = after;
            continue;
        }
        if matches!(current, '(' | '{' | '[') {
            pending.clear();
            let end = enclosed(rest, 0).map_or(rest.len(), |(_, end)| end);
            rest = rest.get(end..).unwrap_or_default();
            continue;
        }
        let word = leading_word(rest);
        if word.is_empty() {
            rest = rest.get(current.len_utf8()..).unwrap_or_default();
            continue;
        }
        rest = rest.get(word.len()..).unwrap_or_default();
        let modifier = matches!(
            word,
            "public" | "private" | "protected" | "readonly" | "declare" | "override" | "static"
        );
        if modifier || pending.is_empty() {
            continue;
        }
        let after = rest.trim_start_matches(['?', '!', ' ']);
        let declared = after.strip_prefix(':').map_or("", |declared| {
            let end = declared.find([';', '\n', '=']).unwrap_or(declared.len());
            declared.get(..end).unwrap_or_default().trim()
        });
        found.push(Member {
            decorators: std::mem::take(&mut pending),
            name: word,
            declared,
        });
    }
    found
}

fn is_entity(class: &Class) -> bool {
    class
        .decorators
        .iter()
        .any(|d| matches!(d.name, "Entity" | "ChildEntity"))
}

fn table_name(class: &Class) -> String {
    class
        .decorators
        .iter()
        .find(|d| d.name == "Entity")
        .and_then(|d| {
            d.arguments
                .first()
                .copied()
                .and_then(unquote)
                .or_else(|| entry(d.options(), "name").and_then(unquote))
        })
        .map_or_else(|| snake_case(class.name), str::to_string)
}

/// The class and its local base classes, the farthest first.
fn lineage<'a>(classes: &'a [Class<'a>], class: &'a Class<'a>) -> Vec<&'a Class<'a>> {
    let mut found = vec![class];
    let mut current = class;
    while let Some(parent) = classes.iter().find(|c| c.name == current.base) {
        if found.len() > 8 {
            break;
        }
        found.push(parent);
        current = parent;
    }
    found.reverse();
    found
}

fn typeorm_type(written: Option<&str>, declared: &str) -> String {
    if let Some(written) = written {
        return written.to_string();
    }
    match declared.split('|').next().unwrap_or_default().trim() {
        "number" => "integer",
        "string" => "varchar",
        "boolean" => "boolean",
        "Date" => "timestamp",
        _ => "json",
    }
    .to_string()
}

fn sized(data_type: String, options: &str) -> String {
    if let Some(length) = entry(options, "length") {
        return format!("{data_type}({})", unquote(length).unwrap_or(length));
    }
    match (entry(options, "precision"), entry(options, "scale")) {
        (Some(precision), Some(scale)) => format!("{data_type}({precision},{scale})"),
        (Some(precision), None) => format!("{data_type}({precision})"),
        _ => data_type,
    }
}

fn single(column: &str) -> KeyDef {
    KeyDef {
        name: String::new(),
        columns: vec![column.to_string()],
    }
}

fn add_primary(table: &mut SchemaTable, column: &str) {
    match &mut table.primary_key {
        Some(key) => key.columns.push(column.to_string()),
        None => table.primary_key = Some(single(column)),
    }
}

fn typeorm_column(table: &mut SchemaTable, member: &Member, decorator: &Decorator) {
    let options = decorator.options();
    let name = entry(options, "name")
        .and_then(unquote)
        .unwrap_or(member.name);
    let written = decorator
        .arguments
        .first()
        .copied()
        .and_then(unquote)
        .or_else(|| entry(options, "type").and_then(|t| unquote(t).or(Some(t))));
    let data_type = match decorator.name {
        "PrimaryGeneratedColumn" if written == Some("uuid") => "uuid".to_string(),
        "PrimaryGeneratedColumn" => "integer".to_string(),
        "CreateDateColumn" | "UpdateDateColumn" | "DeleteDateColumn" => "timestamp".to_string(),
        "VersionColumn" => "integer".to_string(),
        _ => sized(typeorm_type(written, member.declared), options),
    };
    let primary = matches!(
        decorator.name,
        "PrimaryColumn" | "PrimaryGeneratedColumn" | "ObjectIdColumn"
    ) || entry(options, "primary") == Some("true");
    let mut column = SchemaColumn::new(name, data_type);
    column.nullable = !primary
        && (entry(options, "nullable") == Some("true") || decorator.name == "DeleteDateColumn");
    if primary {
        add_primary(table, name);
    }
    if entry(options, "unique") == Some("true") || member.decorators.iter().any(is_unique) {
        table.uniques.push(single(name));
    }
    table.columns.push(column);
}

fn is_unique(decorator: &Decorator) -> bool {
    decorator.name == "Unique"
}

fn typeorm_relation(table: &mut SchemaTable, member: &Member, referenced: &str, unique: bool) {
    let relation = member
        .decorators
        .iter()
        .find(|d| matches!(d.name, "ManyToOne" | "OneToOne"));
    let options = relation.map_or("", Decorator::options);
    let join = member
        .decorators
        .iter()
        .find(|d| d.name == "JoinColumn")
        .map_or("", Decorator::options);
    let name = entry(join, "name")
        .and_then(unquote)
        .map_or_else(|| format!("{}Id", member.name), str::to_string);
    let primary = entry(options, "primary") == Some("true");
    // An explicit `@Column` may already declare the key column.
    if table.column(&name).is_none() {
        let mut column = SchemaColumn::new(name.clone(), "");
        column.nullable = !primary && entry(options, "nullable") != Some("false");
        table.columns.push(column);
    }
    if primary {
        add_primary(table, &name);
    }
    if unique {
        table.uniques.push(single(&name));
    }
    let action = |key| {
        entry(options, key)
            .and_then(unquote)
            .map(str::to_uppercase)
            .unwrap_or_default()
    };
    table.foreign_keys.push(ForeignKeyDef {
        columns: vec![name],
        ref_table: referenced.to_string(),
        ref_columns: entry(join, "referencedColumnName")
            .and_then(unquote)
            .map(|column| vec![column.to_string()])
            .unwrap_or_default(),
        on_delete: action("onDelete"),
        on_update: action("onUpdate"),
        ..Default::default()
    });
}

pub(super) fn typeorm(files: &[SourceFile], warnings: &mut Vec<String>) -> Schema {
    let texts: Vec<(&str, String)> = files
        .iter()
        .map(|file| (file.path.as_str(), strip_js(&file.text)))
        .collect();
    let classes: Vec<Class> = texts
        .iter()
        .flat_map(|(path, text)| classes(path, text))
        .collect();
    let referenced = |name: &str| {
        classes
            .iter()
            .find(|c| c.name == name && is_entity(c))
            .map_or_else(|| name.to_string(), table_name)
    };
    let mut schema = Schema::default();
    let mut junctions = Vec::new();
    for class in classes.iter().filter(|c| is_entity(c)) {
        let mut table = SchemaTable {
            name: table_name(class),
            ..Default::default()
        };
        let lineage = lineage(&classes, class);
        let all: Vec<Member> = lineage.iter().flat_map(|c| members(c.body)).collect();
        // Columns first, so a relation finds the key column declared next to it.
        for member in &all {
            let column = member
                .decorators
                .iter()
                .find(|d| d.name.ends_with("Column") && d.name != "JoinColumn");
            if let Some(column) = column {
                typeorm_column(&mut table, member, column);
            }
        }
        for member in &all {
            for decorator in &member.decorators {
                let Some(target) = decorator.target() else {
                    continue;
                };
                let owns = |name| member.decorators.iter().any(|d| d.name == name);
                match decorator.name {
                    "ManyToOne" => typeorm_relation(&mut table, member, &referenced(target), false),
                    "OneToOne" if owns("JoinColumn") => {
                        typeorm_relation(&mut table, member, &referenced(target), true)
                    }
                    "ManyToMany" if owns("JoinTable") => {
                        let name = member
                            .decorators
                            .iter()
                            .find(|d| d.name == "JoinTable")
                            .and_then(|d| entry(d.options(), "name"))
                            .and_then(unquote)
                            .map_or_else(
                                || format!("{}_{}_{}", table.name, member.name, referenced(target)),
                                str::to_string,
                            );
                        junctions.push(junction(
                            &name,
                            (&snake_case(class.name), &table.name),
                            (&snake_case(target), &referenced(target)),
                        ));
                    }
                    _ => {}
                }
            }
        }
        for unique in lineage
            .iter()
            .flat_map(|c| &c.decorators)
            .filter(|d| is_unique(d))
        {
            let columns = unique.arguments.iter().find(|a| a.starts_with('['));
            let columns: Vec<String> = columns
                .map(|list| strings(list))
                .unwrap_or_default()
                .into_iter()
                .map(|name| match table.column(&name) {
                    Some(_) => name,
                    None => format!("{name}Id"),
                })
                .collect();
            if !columns.is_empty() {
                table.uniques.push(KeyDef {
                    name: String::new(),
                    columns,
                });
            }
        }
        if schema.tables.iter().any(|t| t.name == table.name) {
            warnings.push(tr!(
                "reverse.repository.duplicate_table",
                file = class.file,
                name = table.name
            ));
            continue;
        }
        schema.tables.push(table);
    }
    schema.tables.append(&mut junctions);
    schema
}

/// The calls chained on a column builder, such as `text("a").notNull().unique()`.
fn chain(expression: &str) -> Vec<(&str, &str)> {
    let mut calls = Vec::new();
    let mut rest = expression;
    while let Some(open) = rest.find('(') {
        let Some((arguments, end)) = enclosed(rest, open) else {
            break;
        };
        let Some(head) = rest.get(..open) else {
            break;
        };
        // A type argument, as in `$type<Data>()`, sits between the name and the bracket.
        let head = head.split('<').next().unwrap_or_default();
        calls.push((trailing_word(head.trim_end()), arguments));
        rest = rest.get(end..).unwrap_or_default();
    }
    calls
}

const DRIZZLE_TYPES: &[(&str, &str)] = &[
    ("int", "integer"),
    ("doublePrecision", "double precision"),
    ("datetime", "timestamp"),
    ("mysqlEnum", "varchar"),
    ("bytea", "bytea"),
];

const DRIZZLE_TABLES: [&str; 3] = ["pgTable(", "mysqlTable(", "sqliteTable("];

struct DrizzleTable<'a> {
    variable: &'a str,
    name: &'a str,
    /// `(property, column name)`.
    columns: Vec<(&'a str, &'a str)>,
    arguments: Vec<&'a str>,
}

fn drizzle_tables(text: &str) -> Vec<DrizzleTable<'_>> {
    let mut found = Vec::new();
    for marker in DRIZZLE_TABLES {
        for (at, _) in text.match_indices(marker) {
            let open = at + marker.len() - 1;
            let Some((inner, _)) = enclosed(text, open) else {
                continue;
            };
            let arguments = split_top(inner);
            let Some(name) = arguments.first().copied().and_then(unquote) else {
                continue;
            };
            let before = text.get(..at).unwrap_or_default().trim_end();
            let variable = before
                .strip_suffix('=')
                .map_or("", |before| trailing_word(before.trim_end()));
            let object = arguments.get(1).copied().unwrap_or_default();
            let object = object
                .find('{')
                .and_then(|open| {
                    let (_, end) = enclosed(object, open)?;
                    object.get(open..end)
                })
                .unwrap_or_default();
            let columns = entries(object)
                .into_iter()
                .map(|(property, value)| {
                    let written = call(value)
                        .and_then(|(_, arguments)| split_top(arguments).first().copied())
                        .and_then(unquote);
                    (property, written.unwrap_or(property))
                })
                .collect();
            found.push(DrizzleTable {
                variable,
                name,
                columns,
                arguments,
            });
        }
    }
    found
}

/// The table and column of a reference such as `users.id`.
fn drizzle_reference<'a>(tables: &[DrizzleTable<'a>], text: &'a str) -> Option<(&'a str, &'a str)> {
    let (variable, property) = text.trim().split_once('.')?;
    let property = leading_word(property);
    let Some(table) = tables.iter().find(|t| t.variable == variable) else {
        return Some((variable, property));
    };
    let column = table
        .columns
        .iter()
        .find_map(|(p, column)| (*p == property).then_some(*column));
    Some((table.name, column.unwrap_or(property)))
}

fn drizzle_action(options: &str, key: &str) -> String {
    entry(options, key)
        .and_then(unquote)
        .map(str::to_uppercase)
        .unwrap_or_default()
}

pub(super) fn drizzle(files: &[SourceFile], warnings: &mut Vec<String>) -> Schema {
    let texts: Vec<(&str, String)> = files
        .iter()
        .map(|file| (file.path.as_str(), strip_js(&file.text)))
        .collect();
    let mut tables = Vec::new();
    let mut paths = Vec::new();
    for (path, text) in &texts {
        for table in drizzle_tables(text) {
            tables.push(table);
            paths.push(*path);
        }
    }
    let mut schema = Schema::default();
    for (declared, path) in tables.iter().zip(paths) {
        let table = drizzle_table(&tables, declared);
        if schema.tables.iter().any(|t| t.name == table.name) {
            warnings.push(tr!(
                "reverse.repository.duplicate_table",
                file = path,
                name = table.name
            ));
            continue;
        }
        schema.tables.push(table);
    }
    schema
}

fn drizzle_table<'a>(tables: &[DrizzleTable<'a>], declared: &DrizzleTable<'a>) -> SchemaTable {
    let mut table = SchemaTable {
        name: declared.name.to_string(),
        ..Default::default()
    };
    let object = declared.arguments.get(1).copied().unwrap_or_default();
    let object = object
        .find('{')
        .and_then(|open| {
            let (_, end) = enclosed(object, open)?;
            object.get(open..end)
        })
        .unwrap_or_default();
    for ((_, value), (_, name)) in entries(object).into_iter().zip(&declared.columns) {
        let calls = chain(value);
        let Some((builder, arguments)) = calls.first().copied() else {
            continue;
        };
        let data_type = DRIZZLE_TYPES
            .iter()
            .find_map(|(from, to)| (*from == builder).then_some(*to))
            .unwrap_or(builder);
        let options = split_top(arguments)
            .into_iter()
            .find(|argument| argument.starts_with('{'))
            .unwrap_or_default();
        let mut column = SchemaColumn::new(*name, sized(data_type.to_string(), options));
        for (method, arguments) in calls.iter().skip(1) {
            match *method {
                "notNull" => column.nullable = false,
                "primaryKey" => {
                    column.nullable = false;
                    add_primary(&mut table, name);
                }
                "unique" => table.uniques.push(single(name)),
                "references" => {
                    let parts = split_top(arguments);
                    let target = parts.first().and_then(|p| p.split_once("=>"));
                    let Some((ref_table, ref_column)) =
                        target.and_then(|(_, body)| drizzle_reference(tables, body))
                    else {
                        continue;
                    };
                    let options = parts.get(1).copied().unwrap_or_default();
                    table.foreign_keys.push(ForeignKeyDef {
                        columns: vec![name.to_string()],
                        ref_table: ref_table.to_string(),
                        ref_columns: vec![ref_column.to_string()],
                        on_delete: drizzle_action(options, "onDelete"),
                        on_update: drizzle_action(options, "onUpdate"),
                        ..Default::default()
                    });
                }
                _ => {}
            }
        }
        table.columns.push(column);
    }
    for extra in declared.arguments.iter().skip(2) {
        drizzle_constraints(tables, declared, &mut table, extra);
    }
    table
}

/// `primaryKey`, `unique`, `uniqueIndex` and `foreignKey` in the third argument of a table.
fn drizzle_constraints<'a>(
    tables: &[DrizzleTable<'a>],
    declared: &DrizzleTable<'a>,
    table: &mut SchemaTable,
    text: &'a str,
) {
    // `t.authorId` names a column by its property.
    let local = |list: &str| -> Vec<String> {
        split_top(list.trim().trim_start_matches('[').trim_end_matches(']'))
            .into_iter()
            .map(|item| {
                let property = trailing_word(item);
                declared
                    .columns
                    .iter()
                    .find_map(|(p, column)| (*p == property).then_some(*column))
                    .unwrap_or(property)
                    .to_string()
            })
            .collect()
    };
    for (at, _) in text.match_indices('(') {
        let head = trailing_word(text.get(..at).unwrap_or_default());
        let Some((arguments, end)) = enclosed(text, at) else {
            continue;
        };
        let object = arguments.trim();
        match head {
            "primaryKey" => {
                let columns = match entry(object, "columns") {
                    Some(list) => local(list),
                    None => local(object),
                };
                table.primary_key = Some(KeyDef {
                    name: String::new(),
                    columns,
                });
            }
            "unique" | "uniqueIndex" => {
                let after = text.get(end..).unwrap_or_default();
                let columns = after
                    .trim_start()
                    .strip_prefix(".on")
                    .and_then(|on| call(on))
                    .map(|(_, columns)| local(columns));
                if let Some(columns) = columns {
                    table.uniques.push(KeyDef {
                        name: unquote(object).unwrap_or_default().to_string(),
                        columns,
                    });
                }
            }
            "foreignKey" => {
                let (Some(columns), Some(foreign)) =
                    (entry(object, "columns"), entry(object, "foreignColumns"))
                else {
                    continue;
                };
                let targets: Vec<(&str, &str)> =
                    split_top(foreign.trim_start_matches('[').trim_end_matches(']'))
                        .into_iter()
                        .filter_map(|item| drizzle_reference(tables, item))
                        .collect();
                let Some((ref_table, _)) = targets.first() else {
                    continue;
                };
                table.foreign_keys.push(ForeignKeyDef {
                    columns: local(columns),
                    ref_table: ref_table.to_string(),
                    ref_columns: targets.iter().map(|(_, c)| c.to_string()).collect(),
                    ..Default::default()
                });
            }
            _ => {}
        }
    }
}

const SEQUELIZE_TYPES: &[(&str, &str)] = &[
    ("STRING", "varchar"),
    ("CHAR", "char"),
    ("TEXT", "text"),
    ("INTEGER", "integer"),
    ("BIGINT", "bigint"),
    ("SMALLINT", "smallint"),
    ("FLOAT", "real"),
    ("DOUBLE", "double precision"),
    ("DECIMAL", "decimal"),
    ("BOOLEAN", "boolean"),
    ("DATE", "timestamp"),
    ("DATEONLY", "date"),
    ("TIME", "time"),
    ("UUID", "uuid"),
    ("JSON", "json"),
    ("JSONB", "jsonb"),
    ("BLOB", "bytea"),
    ("ENUM", "varchar"),
];

/// The SQL spelling of `DataTypes.STRING(50)`.
fn sequelize_type(expression: &str) -> String {
    let (callee, arguments) = call(expression).unwrap_or((expression, ""));
    let name = callee
        .split('.')
        .find(|part| SEQUELIZE_TYPES.iter().any(|(from, _)| from == part))
        .unwrap_or_else(|| trailing_word(callee));
    let data_type = SEQUELIZE_TYPES
        .iter()
        .find_map(|(from, to)| (*from == name).then_some(*to))
        .map_or_else(|| name.to_lowercase(), str::to_string);
    let sizes = split_top(arguments);
    let numeric = sizes
        .iter()
        .all(|size| size.chars().all(|c| c.is_ascii_digit()));
    if sizes.is_empty() || !numeric {
        data_type
    } else {
        format!("{data_type}({})", sizes.join(","))
    }
}

/// Sequelize's default table name. Only the regular English plurals are reproduced.
fn plural(name: &str) -> String {
    let lower = name.to_lowercase();
    if ["s", "x", "ch", "sh"]
        .iter()
        .any(|end| lower.ends_with(end))
    {
        return format!("{name}es");
    }
    let consonant_y = lower
        .strip_suffix('y')
        .filter(|stem| !stem.ends_with(['a', 'e', 'i', 'o', 'u']));
    match (consonant_y, name.get(..name.len().saturating_sub(1))) {
        (Some(_), Some(stem)) => format!("{stem}ies"),
        _ => format!("{name}s"),
    }
}

fn sequelize_table(model: &str, attributes: &str, options: &str) -> SchemaTable {
    let written = entry(options, "tableName").and_then(unquote);
    let name = written.map_or_else(
        || {
            if entry(options, "freezeTableName") == Some("true") {
                model.to_string()
            } else {
                plural(model)
            }
        },
        str::to_string,
    );
    let mut table = SchemaTable {
        name,
        ..Default::default()
    };
    for (attribute, value) in entries(attributes) {
        let described = value.starts_with('{');
        let of = |key| described.then(|| entry(value, key)).flatten();
        let Some(written_type) = (if described { of("type") } else { Some(value) }) else {
            continue;
        };
        let data_type = sequelize_type(written_type);
        if data_type == "virtual" {
            continue;
        }
        let name = of("field").and_then(unquote).unwrap_or(attribute);
        let primary = of("primaryKey") == Some("true");
        let mut column = SchemaColumn::new(name, data_type);
        column.nullable = !primary && of("allowNull") != Some("false");
        if primary {
            add_primary(&mut table, name);
        }
        if of("unique").is_some_and(|unique| unique != "false") {
            table.uniques.push(single(name));
        }
        if let Some(reference) = of("references") {
            let target = entry(reference, "model");
            let ref_table = target.and_then(|t| unquote(t).or(Some(t)));
            if let Some(ref_table) = ref_table {
                let action = |key| {
                    of(key)
                        .and_then(unquote)
                        .map(str::to_uppercase)
                        .unwrap_or_default()
                };
                table.foreign_keys.push(ForeignKeyDef {
                    columns: vec![name.to_string()],
                    ref_table: ref_table.to_string(),
                    ref_columns: entry(reference, "key")
                        .and_then(unquote)
                        .map(|key| vec![key.to_string()])
                        .unwrap_or_default(),
                    on_delete: action("onDelete"),
                    on_update: action("onUpdate"),
                    ..Default::default()
                });
            }
        }
        table.columns.push(column);
    }
    if table.primary_key.is_none() && table.column("id").is_none() {
        let mut id = SchemaColumn::new("id", "integer");
        id.nullable = false;
        table.columns.insert(0, id);
        table.primary_key = Some(single("id"));
    }
    table
}

pub(super) fn sequelize(files: &[SourceFile], warnings: &mut Vec<String>) -> Schema {
    let mut schema = Schema::default();
    // Models by the name other definitions refer to them.
    let mut models: Vec<(String, String)> = Vec::new();
    for file in files {
        let text = strip_js(&file.text);
        for marker in [".define(", ".init("] {
            for (at, _) in text.match_indices(marker) {
                let Some((inner, _)) = enclosed(&text, at + marker.len() - 1) else {
                    continue;
                };
                let arguments = split_top(inner);
                let argument = |i: usize| arguments.get(i).copied().unwrap_or_default();
                let (model, attributes, options) = if marker == ".define(" {
                    let Some(model) = unquote(argument(0)) else {
                        continue;
                    };
                    (model, argument(1), argument(2))
                } else {
                    let options = argument(1);
                    let model = entry(options, "modelName")
                        .and_then(unquote)
                        .unwrap_or_else(|| trailing_word(text.get(..at).unwrap_or_default()));
                    (model, argument(0), options)
                };
                if !attributes.starts_with('{')
                    || !attributes.contains("Types.") && !attributes.contains("Sequelize.")
                {
                    continue;
                }
                let table = sequelize_table(model, attributes, options);
                if schema.tables.iter().any(|t| t.name == table.name) {
                    warnings.push(tr!(
                        "reverse.repository.duplicate_table",
                        file = file.path,
                        name = table.name
                    ));
                    continue;
                }
                models.push((model.to_string(), table.name.clone()));
                schema.tables.push(table);
            }
        }
    }
    for table in &mut schema.tables {
        for key in &mut table.foreign_keys {
            if let Some((_, name)) = models.iter().find(|(model, _)| *model == key.ref_table) {
                key.ref_table.clone_from(name);
            }
        }
    }
    schema
}
