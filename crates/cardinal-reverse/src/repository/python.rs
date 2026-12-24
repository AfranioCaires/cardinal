//! Django `models.py` and SQLAlchemy declarative classes, read from their text.

use cardinal_i18n::tr;

use super::scan::{
    call, code_chars, enclosed, is_word, leading_word, snake_case, split_pair, split_top, strings,
    strip_python, trailing_word, unquote,
};
use super::{junction, SourceFile};
use crate::schema::{ForeignKeyDef, KeyDef, Schema, SchemaColumn, SchemaTable};

/// A logical line: its indentation and its text, with bracketed continuations joined.
struct Line {
    indent: usize,
    text: String,
}

struct Class {
    file: String,
    /// The Django app the file belongs to.
    app: String,
    name: String,
    bases: Vec<String>,
    body: Vec<Line>,
}

impl Class {
    /// The statements written directly in the class.
    fn members(&self) -> impl Iterator<Item = &Line> {
        let indent = self.body.first().map_or(0, |line| line.indent);
        self.body.iter().filter(move |line| line.indent == indent)
    }

    /// The statements of the nested class called `name`.
    fn nested(&self, name: &str) -> Vec<&Line> {
        let header = format!("class {name}");
        let mut lines = self.body.iter().skip_while(|line| {
            line.text
                .strip_prefix(&header)
                .is_none_or(|rest| rest.chars().next().is_some_and(is_word))
        });
        let Some(outer) = lines.next() else {
            return Vec::new();
        };
        lines
            .take_while(|line| line.indent > outer.indent)
            .collect()
    }
}

fn logical_lines(text: &str) -> Vec<Line> {
    let text = strip_python(text);
    let mut lines: Vec<Line> = Vec::new();
    let mut depth = 0usize;
    let mut continued = false;
    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let part = trimmed.strip_suffix('\\').unwrap_or(trimmed);
        match lines.last_mut() {
            Some(last) if depth > 0 || continued => {
                last.text.push(' ');
                last.text.push_str(part);
            }
            _ => lines.push(Line {
                indent: raw.len() - raw.trim_start().len(),
                text: part.to_string(),
            }),
        }
        continued = trimmed.ends_with('\\');
        for (_, current, _) in code_chars(part) {
            match current {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    lines
}

fn app_of(path: &str) -> String {
    let mut folders: Vec<&str> = path.split('/').collect();
    folders.pop();
    if folders.last() == Some(&"models") {
        folders.pop();
    }
    folders.last().copied().unwrap_or("app").to_string()
}

fn classes(files: &[SourceFile]) -> Vec<Class> {
    let mut found = Vec::new();
    for file in files {
        let mut lines = logical_lines(&file.text).into_iter().peekable();
        while let Some(line) = lines.next() {
            let Some(header) = line.text.strip_prefix("class ") else {
                continue;
            };
            let name = leading_word(header).to_string();
            let bases = header
                .find('(')
                .and_then(|open| enclosed(header, open))
                .map(|(inner, _)| split_top(inner).into_iter().map(str::to_string).collect())
                .unwrap_or_default();
            let mut body = Vec::new();
            while let Some(next) = lines.next_if(|next| next.indent > line.indent) {
                body.push(next);
            }
            found.push(Class {
                file: file.path.clone(),
                app: app_of(&file.path),
                name,
                bases,
                body,
            });
        }
    }
    found
}

/// `name = value` or `name: annotation = value`, as `(name, annotation, value)`.
fn assignment(text: &str) -> Option<(&str, &str, &str)> {
    let name = leading_word(text);
    let rest = text.get(name.len()..)?.trim_start();
    if name.is_empty() {
        return None;
    }
    if let Some(value) = rest.strip_prefix('=') {
        return (!value.starts_with('=')).then_some((name, "", value.trim()));
    }
    let declared = rest.strip_prefix(':')?.trim();
    match split_pair(declared, '=') {
        Some((annotation, value)) => Some((name, annotation, value)),
        None => Some((name, declared, "")),
    }
}

/// The positional and keyword arguments of a call.
struct Arguments<'a> {
    positional: Vec<&'a str>,
    named: Vec<(&'a str, &'a str)>,
}

impl<'a> Arguments<'a> {
    fn new(text: &'a str) -> Self {
        let mut arguments = Arguments {
            positional: Vec::new(),
            named: Vec::new(),
        };
        for part in split_top(text) {
            match split_pair(part, '=') {
                Some((name, value))
                    if !name.is_empty() && name.chars().all(is_word) && !value.starts_with('=') =>
                {
                    arguments.named.push((name, value))
                }
                _ => arguments.positional.push(part),
            }
        }
        arguments
    }

    fn get(&self, name: &str) -> Option<&'a str> {
        self.named
            .iter()
            .find_map(|(key, value)| (*key == name).then_some(*value))
    }

    fn flag(&self, name: &str) -> Option<bool> {
        match self.get(name)? {
            "True" => Some(true),
            "False" => Some(false),
            _ => None,
        }
    }
}

/// The last part of a dotted name.
fn last(name: &str) -> &str {
    trailing_word(name.trim())
}

const DJANGO_TYPES: &[(&str, &str)] = &[
    ("AutoField", "integer"),
    ("BigAutoField", "bigint"),
    ("SmallAutoField", "smallint"),
    ("BigIntegerField", "bigint"),
    ("PositiveBigIntegerField", "bigint"),
    ("IntegerField", "integer"),
    ("PositiveIntegerField", "integer"),
    ("SmallIntegerField", "smallint"),
    ("PositiveSmallIntegerField", "smallint"),
    ("BooleanField", "boolean"),
    ("NullBooleanField", "boolean"),
    ("DateField", "date"),
    ("DateTimeField", "timestamp"),
    ("TimeField", "time"),
    ("DurationField", "interval"),
    ("FloatField", "double precision"),
    ("TextField", "text"),
    ("UUIDField", "uuid"),
    ("JSONField", "json"),
    ("BinaryField", "bytea"),
    ("GenericIPAddressField", "varchar(39)"),
    ("IPAddressField", "varchar(15)"),
];

/// Field classes stored as text with a default length.
const DJANGO_TEXT: &[(&str, u32)] = &[
    ("CharField", 255),
    ("EmailField", 254),
    ("SlugField", 50),
    ("URLField", 200),
    ("FileField", 100),
    ("ImageField", 100),
    ("FilePathField", 100),
];

struct DjangoField<'a> {
    name: &'a str,
    class: &'a str,
    arguments: Arguments<'a>,
}

fn django_fields(class: &Class) -> Vec<DjangoField<'_>> {
    class
        .members()
        .filter_map(|line| {
            let (name, _, value) = assignment(&line.text)?;
            let (callee, arguments) = call(value)?;
            let kind = last(callee);
            // Forms and serializers declare fields of the same names.
            let foreign = ["forms.", "serializers.", "filters."]
                .iter()
                .any(|module| callee.contains(module));
            (!foreign && (kind.ends_with("Field") || kind == "ForeignKey")).then_some(DjangoField {
                name,
                class: kind,
                arguments: Arguments::new(arguments),
            })
        })
        .collect()
}

fn meta_value<'a>(meta: &[&'a Line], name: &str) -> Option<&'a str> {
    meta.iter().find_map(|line| {
        let (key, _, value) = assignment(&line.text)?;
        (key == name).then_some(value)
    })
}

/// The class a base or relation name stands for, preferring one of the same app.
fn resolve<'a>(classes: &'a [Class], app: &str, reference: &str) -> Option<&'a Class> {
    let (wanted_app, name) = match reference.rsplit_once('.') {
        Some((app, name)) => (Some(last(app)), name),
        None => (None, reference),
    };
    let named = |class: &&Class| class.name == name;
    classes
        .iter()
        .find(|class| named(class) && class.app == wanted_app.unwrap_or(app))
        .or_else(|| classes.iter().find(named))
}

/// The class with its local ancestors, the farthest first.
fn lineage<'a>(classes: &'a [Class], class: &'a Class, depth: u8) -> Vec<&'a Class> {
    let mut found = Vec::new();
    if depth < 8 {
        for base in &class.bases {
            if let Some(parent) = resolve(classes, &class.app, base) {
                if !std::ptr::eq(parent, class) {
                    found.extend(lineage(classes, parent, depth + 1));
                }
            }
        }
    }
    found.push(class);
    found
}

fn is_abstract(class: &Class) -> bool {
    meta_value(&class.nested("Meta"), "abstract") == Some("True")
}

fn is_django_model(classes: &[Class], class: &Class) -> bool {
    lineage(classes, class, 0).iter().any(|ancestor| {
        ancestor
            .bases
            .iter()
            .any(|base| base == "Model" || base == "models.Model")
            || !django_fields(ancestor).is_empty()
    }) && !class.bases.is_empty()
}

fn django_table_name(class: &Class) -> String {
    meta_value(&class.nested("Meta"), "db_table")
        .and_then(unquote)
        .map(str::to_string)
        .unwrap_or_else(|| format!("{}_{}", class.app, class.name.to_lowercase()))
}

/// The table and class name a relation points to. An unknown target keeps its name, which the converter reports.
fn django_target(classes: &[Class], class: &Class, field: &DjangoField) -> (String, String) {
    let written = field
        .arguments
        .get("to")
        .or_else(|| field.arguments.positional.first().copied())
        .unwrap_or_default();
    let mut name = unquote(written).unwrap_or(written);
    if name.ends_with("AUTH_USER_MODEL") || name == "get_user_model()" {
        name = "User";
    }
    let target = if name == "self" {
        Some(class)
    } else {
        resolve(classes, &class.app, name)
    };
    match target {
        Some(target) => (django_table_name(target), target.name.to_lowercase()),
        None => (name.to_string(), last(name).to_lowercase()),
    }
}

fn django_type(field: &DjangoField, file: &str, warnings: &mut Vec<String>) -> String {
    if let Some((_, data_type)) = DJANGO_TYPES.iter().find(|(name, _)| *name == field.class) {
        return data_type.to_string();
    }
    if let Some((_, length)) = DJANGO_TEXT.iter().find(|(name, _)| *name == field.class) {
        let length = field
            .arguments
            .get("max_length")
            .map_or_else(|| length.to_string(), str::to_string);
        return format!("varchar({length})");
    }
    if field.class == "DecimalField" {
        let digits = field.arguments.get("max_digits").unwrap_or("10");
        let places = field.arguments.get("decimal_places").unwrap_or("2");
        return format!("decimal({digits},{places})");
    }
    warnings.push(tr!(
        "reverse.repository.unknown_type",
        file = file,
        column = field.name,
        name = field.class
    ));
    field.class.trim_end_matches("Field").to_lowercase()
}

pub(super) fn django(files: &[SourceFile], warnings: &mut Vec<String>) -> Schema {
    let classes = classes(files);
    let mut schema = Schema::default();
    let mut junctions = Vec::new();
    for class in &classes {
        if !is_django_model(&classes, class)
            || is_abstract(class)
            || meta_value(&class.nested("Meta"), "proxy") == Some("True")
        {
            continue;
        }
        let mut table = SchemaTable {
            name: django_table_name(class),
            ..Default::default()
        };
        let lineage = lineage(&classes, class, 0);
        for ancestor in &lineage {
            let inherited = !std::ptr::eq(*ancestor, class);
            if inherited && !is_abstract(ancestor) && is_django_model(&classes, ancestor) {
                let parent = django_table_name(ancestor);
                let column = format!("{}_ptr_id", ancestor.name.to_lowercase());
                add_key_column(&mut table, &column, &parent);
                table.primary_key = Some(KeyDef {
                    name: String::new(),
                    columns: vec![column],
                });
                continue;
            }
            // Fields of a concrete grandparent stay in its own table.
            let lifted = inherited
                && lineage.iter().any(|other| {
                    !std::ptr::eq(*other, class)
                        && !is_abstract(other)
                        && is_django_model(&classes, other)
                        && other.bases.iter().any(|base| last(base) == ancestor.name)
                });
            if lifted {
                continue;
            }
            for field in django_fields(ancestor) {
                django_field(
                    &classes,
                    class,
                    &field,
                    &mut table,
                    &mut junctions,
                    warnings,
                );
            }
        }
        if table.primary_key.is_none() {
            let mut id = SchemaColumn::new("id", "bigint");
            id.nullable = false;
            table.columns.insert(0, id);
            table.primary_key = Some(KeyDef {
                name: String::new(),
                columns: vec!["id".into()],
            });
        }
        django_meta(class, &mut table);
        if schema.tables.iter().any(|other| other.name == table.name) {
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

fn add_key_column(table: &mut SchemaTable, column: &str, referenced: &str) {
    let mut key = SchemaColumn::new(column, "");
    key.nullable = false;
    table.columns.push(key);
    table.foreign_keys.push(ForeignKeyDef {
        columns: vec![column.to_string()],
        ref_table: referenced.to_string(),
        ..Default::default()
    });
}

fn django_field(
    classes: &[Class],
    class: &Class,
    field: &DjangoField,
    table: &mut SchemaTable,
    junctions: &mut Vec<SchemaTable>,
    warnings: &mut Vec<String>,
) {
    let arguments = &field.arguments;
    let column_name = arguments
        .get("db_column")
        .and_then(unquote)
        .map(str::to_string);
    if field.class == "ManyToManyField" {
        if arguments.get("through").is_none() {
            let (target, target_name) = django_target(classes, class, field);
            junctions.push(junction(
                &format!("{}_{}", table.name, field.name),
                (&class.name.to_lowercase(), &table.name),
                (&target_name, &target),
            ));
        }
        return;
    }
    let relation = matches!(field.class, "ForeignKey" | "OneToOneField");
    let name = column_name.unwrap_or_else(|| {
        if relation {
            format!("{}_id", field.name)
        } else {
            field.name.to_string()
        }
    });
    let data_type = if relation {
        String::new()
    } else {
        django_type(field, &class.file, warnings)
    };
    let mut column = SchemaColumn::new(name.clone(), data_type);
    column.nullable = arguments.flag("null") == Some(true);
    let key = KeyDef {
        name: String::new(),
        columns: vec![name.clone()],
    };
    if arguments.flag("primary_key") == Some(true) {
        table.primary_key = Some(key);
    } else if arguments.flag("unique") == Some(true) || field.class == "OneToOneField" {
        table.uniques.push(key);
    }
    if relation {
        let on_delete = match arguments
            .get("on_delete")
            .or_else(|| arguments.positional.get(1).copied())
            .map(last)
        {
            Some("CASCADE") => "CASCADE",
            Some("SET_NULL") => "SET NULL",
            Some("SET_DEFAULT") => "SET DEFAULT",
            Some("PROTECT" | "RESTRICT") => "RESTRICT",
            _ => "",
        };
        table.foreign_keys.push(ForeignKeyDef {
            columns: vec![name],
            ref_table: django_target(classes, class, field).0,
            ref_columns: arguments
                .get("to_field")
                .and_then(unquote)
                .map(|field| vec![field.to_string()])
                .unwrap_or_default(),
            on_delete: on_delete.to_string(),
            ..Default::default()
        });
    }
    table.columns.push(column);
}

/// `unique_together` and `UniqueConstraint`, whose field names may be relations.
fn django_meta(class: &Class, table: &mut SchemaTable) {
    let meta = class.nested("Meta");
    let mut groups: Vec<Vec<String>> = Vec::new();
    if let Some(value) = meta_value(&meta, "unique_together") {
        let inner = value.get(1..value.len().saturating_sub(1)).unwrap_or("");
        if split_top(inner)
            .first()
            .is_some_and(|part| unquote(part).is_some())
        {
            groups.push(strings(value));
        } else {
            groups.extend(split_top(inner).into_iter().map(strings));
        }
    }
    if let Some(value) = meta_value(&meta, "constraints") {
        let inner = value.get(1..value.len().saturating_sub(1)).unwrap_or("");
        for constraint in split_top(inner) {
            let Some((callee, arguments)) = call(constraint) else {
                continue;
            };
            let arguments = Arguments::new(arguments);
            if last(callee) == "UniqueConstraint" && arguments.get("condition").is_none() {
                groups.extend(arguments.get("fields").map(strings));
            }
        }
    }
    for group in groups {
        let columns: Vec<String> = group
            .iter()
            .map(|field| match table.column(field) {
                Some(_) => field.clone(),
                None => format!("{field}_id"),
            })
            .collect();
        if !columns.is_empty() {
            table.uniques.push(KeyDef {
                name: String::new(),
                columns,
            });
        }
    }
}

const PYTHON_TYPES: &[(&str, &str)] = &[
    ("int", "integer"),
    ("str", "varchar"),
    ("bool", "boolean"),
    ("float", "double precision"),
    ("datetime", "timestamp"),
    ("date", "date"),
    ("time", "time"),
    ("timedelta", "interval"),
    ("Decimal", "decimal"),
    ("UUID", "uuid"),
    ("bytes", "bytea"),
    ("dict", "json"),
];

const SQLALCHEMY_TYPES: &[(&str, &str)] = &[
    ("Integer", "integer"),
    ("BigInteger", "bigint"),
    ("SmallInteger", "smallint"),
    ("String", "varchar"),
    ("Unicode", "varchar"),
    ("Text", "text"),
    ("UnicodeText", "text"),
    ("Boolean", "boolean"),
    ("Date", "date"),
    ("DateTime", "timestamp"),
    ("TIMESTAMP", "timestamp"),
    ("Time", "time"),
    ("Interval", "interval"),
    ("Float", "double precision"),
    ("Numeric", "decimal"),
    ("DECIMAL", "decimal"),
    ("Uuid", "uuid"),
    ("UUID", "uuid"),
    ("JSON", "json"),
    ("JSONB", "jsonb"),
    ("LargeBinary", "bytea"),
    ("Enum", "varchar"),
];

/// The SQL spelling of a type such as `String(50)` or `sa.Numeric(10, 2)`; `None` for anything else.
fn sqlalchemy_type(expression: &str) -> Option<String> {
    let (callee, arguments) = match call(expression) {
        Some((callee, arguments)) => (callee, Some(arguments)),
        None => (expression.trim(), None),
    };
    let (_, data_type) = SQLALCHEMY_TYPES
        .iter()
        .find(|(name, _)| *name == last(callee))?;
    let sizes: Vec<&str> = arguments
        .map(split_top)
        .unwrap_or_default()
        .into_iter()
        .map(|part| part.strip_prefix("length=").unwrap_or(part))
        .filter(|part| part.chars().all(|c| c.is_ascii_digit()))
        .collect();
    Some(if sizes.is_empty() {
        data_type.to_string()
    } else {
        format!("{data_type}({})", sizes.join(","))
    })
}

/// What `Mapped[...]` says of a column: its SQL type, when it is a scalar, and whether it may be null.
fn mapped(annotation: &str) -> Option<(Option<&'static str>, bool)> {
    let open = annotation.strip_prefix("Mapped")?;
    let (mut inner, _) = enclosed(open, open.find('[')?)?;
    let mut nullable = false;
    if let Some(optional) = inner.strip_prefix("Optional") {
        nullable = true;
        inner = enclosed(optional, optional.find('[')?)?.0;
    }
    for part in inner.split('|').map(str::trim) {
        if part == "None" {
            nullable = true;
        }
    }
    let scalar = inner
        .split('|')
        .map(str::trim)
        .find(|part| *part != "None")
        .unwrap_or_default();
    let data_type = PYTHON_TYPES
        .iter()
        .find(|(name, _)| *name == last(scalar) && !scalar.contains('['))
        .map(|(_, data_type)| *data_type);
    Some((data_type, nullable))
}

fn foreign_key(column: &str, expression: &str) -> Option<ForeignKeyDef> {
    let (callee, arguments) = call(expression)?;
    if last(callee) != "ForeignKey" {
        return None;
    }
    let arguments = Arguments::new(arguments);
    let target = unquote(arguments.positional.first()?)?;
    let (table, referenced) = target.rsplit_once('.')?;
    Some(ForeignKeyDef {
        columns: vec![column.to_string()],
        ref_table: table.to_string(),
        ref_columns: vec![referenced.to_string()],
        on_delete: action(&arguments, "ondelete"),
        on_update: action(&arguments, "onupdate"),
        ..Default::default()
    })
}

fn action(arguments: &Arguments, name: &str) -> String {
    arguments
        .get(name)
        .and_then(unquote)
        .map(str::to_uppercase)
        .unwrap_or_default()
}

/// Adds the column declared by the arguments of `Column(...)` or `mapped_column(...)`.
fn sqlalchemy_column(
    table: &mut SchemaTable,
    attribute: &str,
    arguments: &str,
    annotated: Option<(Option<&'static str>, bool)>,
    file: &str,
    warnings: &mut Vec<String>,
) {
    let arguments = Arguments::new(arguments);
    let mut positional = arguments.positional.iter().peekable();
    let name = arguments
        .get("name")
        .and_then(unquote)
        .or_else(|| {
            let first = unquote(positional.peek()?)?;
            positional.next();
            Some(first)
        })
        .unwrap_or(attribute)
        .to_string();
    let mut data_type = arguments.get("type_").and_then(sqlalchemy_type);
    let mut keys = Vec::new();
    for part in positional {
        if let Some(key) = foreign_key(&name, part) {
            keys.push(key);
        } else if data_type.is_none() {
            data_type = sqlalchemy_type(part);
        }
    }
    let data_type = data_type
        .or_else(|| annotated.and_then(|(data_type, _)| data_type.map(str::to_string)))
        .unwrap_or_default();
    if data_type.is_empty() && keys.is_empty() {
        warnings.push(tr!(
            "reverse.repository.no_type",
            file = file,
            column = format!("{}.{name}", table.name)
        ));
    }
    let primary = arguments.flag("primary_key") == Some(true);
    let mut column = SchemaColumn::new(name.clone(), data_type);
    column.nullable = arguments
        .flag("nullable")
        .unwrap_or_else(|| !primary && annotated.is_none_or(|(_, nullable)| nullable));
    if primary {
        match &mut table.primary_key {
            Some(key) => key.columns.push(name.clone()),
            None => {
                table.primary_key = Some(KeyDef {
                    name: String::new(),
                    columns: vec![name.clone()],
                })
            }
        }
    }
    if arguments.flag("unique") == Some(true) {
        table.uniques.push(KeyDef {
            name: String::new(),
            columns: vec![name],
        });
    }
    table.foreign_keys.append(&mut keys);
    table.columns.push(column);
}

/// `UniqueConstraint`, `PrimaryKeyConstraint` and `ForeignKeyConstraint` of `__table_args__` or a `Table(...)`.
fn sqlalchemy_constraint(table: &mut SchemaTable, expression: &str) {
    let Some((callee, arguments)) = call(expression) else {
        return;
    };
    let arguments = Arguments::new(arguments);
    let columns = || {
        arguments
            .positional
            .iter()
            .filter_map(|part| unquote(part))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let name = arguments
        .get("name")
        .and_then(unquote)
        .unwrap_or_default()
        .to_string();
    match last(callee) {
        "UniqueConstraint" => table.uniques.push(KeyDef {
            name,
            columns: columns(),
        }),
        "PrimaryKeyConstraint" => {
            table.primary_key = Some(KeyDef {
                name,
                columns: columns(),
            })
        }
        "ForeignKeyConstraint" => {
            let (Some(local), Some(referenced)) =
                (arguments.positional.first(), arguments.positional.get(1))
            else {
                return;
            };
            let referenced = strings(referenced);
            let targets: Vec<(&str, &str)> = referenced
                .iter()
                .filter_map(|target| target.rsplit_once('.'))
                .collect();
            let Some((ref_table, _)) = targets.first() else {
                return;
            };
            table.foreign_keys.push(ForeignKeyDef {
                name,
                columns: strings(local),
                ref_table: ref_table.to_string(),
                ref_columns: targets.iter().map(|(_, c)| c.to_string()).collect(),
                on_delete: action(&arguments, "ondelete"),
                on_update: action(&arguments, "onupdate"),
            });
        }
        _ => {}
    }
}

/// `Table("name", metadata, Column(...), ...)`, the usual form of an association table.
fn core_table(expression: &str, file: &str, warnings: &mut Vec<String>) -> Option<SchemaTable> {
    let (callee, arguments) = call(expression)?;
    if last(callee) != "Table" {
        return None;
    }
    let parts = split_top(arguments);
    let mut table = SchemaTable {
        name: unquote(parts.first()?)?.to_string(),
        ..Default::default()
    };
    for part in parts.iter().skip(2) {
        match call(part) {
            Some((callee, arguments)) if last(callee) == "Column" => {
                sqlalchemy_column(&mut table, "", arguments, None, file, warnings)
            }
            _ => sqlalchemy_constraint(&mut table, part),
        }
    }
    Some(table)
}

/// The members of `class` and its local bases without a table of their own, such as mixins.
fn sqlalchemy_members<'a>(classes: &'a [Class], class: &'a Class, depth: u8) -> Vec<&'a Line> {
    let mut members = Vec::new();
    if depth < 8 {
        for base in &class.bases {
            let parent = resolve(classes, &class.app, base);
            if let Some(parent) = parent.filter(|p| !std::ptr::eq(*p, class) && !has_table(p)) {
                members.extend(sqlalchemy_members(classes, parent, depth + 1));
            }
        }
    }
    members.extend(class.members());
    members
}

fn has_table(class: &Class) -> bool {
    class
        .members()
        .any(|line| assignment(&line.text).is_some_and(|(name, ..)| name == "__tablename__"))
}

pub(super) fn sqlalchemy(files: &[SourceFile], warnings: &mut Vec<String>) -> Schema {
    let classes = classes(files);
    let mut schema = Schema::default();
    for class in &classes {
        // Flask-SQLAlchemy names the table after a `db.Model` class that has no `__tablename__`.
        let flask = class.bases.iter().any(|base| base == "db.Model");
        if !flask && !has_table(class) {
            continue;
        }
        let members = sqlalchemy_members(&classes, class, 0);
        let written = members.iter().rev().find_map(|line| {
            let (name, _, value) = assignment(&line.text)?;
            (name == "__tablename__").then(|| unquote(value))?
        });
        let mut table = SchemaTable {
            name: written.map_or_else(|| snake_case(&class.name), str::to_string),
            ..Default::default()
        };
        for line in members {
            let Some((attribute, annotation, value)) = assignment(&line.text) else {
                continue;
            };
            if attribute == "__table_args__" {
                let inner = value.get(1..value.len().saturating_sub(1)).unwrap_or("");
                for part in split_top(inner) {
                    sqlalchemy_constraint(&mut table, part);
                }
                continue;
            }
            let annotated = mapped(annotation);
            match call(value) {
                Some((callee, arguments)) if matches!(last(callee), "Column" | "mapped_column") => {
                    sqlalchemy_column(
                        &mut table,
                        attribute,
                        arguments,
                        annotated,
                        &class.file,
                        warnings,
                    )
                }
                None if value.is_empty() && annotated.is_some_and(|(t, _)| t.is_some()) => {
                    sqlalchemy_column(&mut table, attribute, "", annotated, &class.file, warnings)
                }
                _ => {}
            }
        }
        if !table.columns.is_empty() && !schema.tables.iter().any(|t| t.name == table.name) {
            schema.tables.push(table);
        }
    }
    for file in files {
        for line in logical_lines(&file.text) {
            let Some((_, _, value)) = assignment(&line.text) else {
                continue;
            };
            if let Some(table) = core_table(value, &file.path, warnings) {
                if !schema.tables.iter().any(|t| t.name == table.name) {
                    schema.tables.push(table);
                }
            }
        }
    }
    schema
}
