//! Reads a whole source repository: every place that describes data becomes one model of a project.
//!
//! The folder is walked once; files are grouped into sources (a migration folder, a schema file, the ORM models of
//! one package) and each source is read on its own, so two services of a monorepo do not mix.

mod migrations;
mod openapi;
mod python;
mod scan;
mod typescript;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use cardinal_core::project::Project;
use cardinal_i18n::tr;

use crate::schema::{schema_to_imported, ForeignKeyDef, KeyDef, Schema, SchemaColumn, SchemaTable};
use crate::{import_dbml, import_prisma_files, Imported, ReverseError};

/// Folders of dependencies and build output; hidden folders are skipped too.
const SKIPPED: [&str; 7] = [
    "node_modules",
    "target",
    "vendor",
    "venv",
    "dist",
    "build",
    "__pycache__",
];
/// Files whose presence makes a folder the root of a package.
const MANIFESTS: [&str; 6] = [
    "package.json",
    "pyproject.toml",
    "setup.py",
    "requirements.txt",
    "manage.py",
    "Pipfile",
];
const MAX_ENTRIES: usize = 100_000;
const MAX_DEPTH: usize = 32;
const MAX_FILE_BYTES: u64 = 4 << 20;
const MAX_TOTAL_BYTES: u64 = 64 << 20;
/// Warnings kept per model, so a long migration history does not bury its diagram.
const MAX_WARNINGS: usize = 100;

/// What [`import_repository`] found.
#[derive(Clone, Debug)]
pub struct RepositoryImport {
    /// One model per source, named after its path. Tables are not arranged yet; each model's notes hold its warnings.
    pub project: Project,
    /// Every warning, translated, starting with the file or folder it is about.
    pub warnings: Vec<String>,
}

struct SourceFile {
    /// Path relative to the repository, with `/` separators.
    path: String,
    text: String,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Migrations,
    Prisma,
    Dbml,
    Django,
    SqlAlchemy,
    TypeOrm,
    Drizzle,
    Sequelize,
    OpenApi,
}

impl Kind {
    /// The name that tells apart ORM sources, which may share a folder.
    fn label(self) -> &'static str {
        match self {
            Kind::Django => "Django",
            Kind::SqlAlchemy => "SQLAlchemy",
            Kind::TypeOrm => "TypeORM",
            Kind::Drizzle => "Drizzle",
            Kind::Sequelize => "Sequelize",
            Kind::Migrations | Kind::Prisma | Kind::Dbml | Kind::OpenApi => "",
        }
    }
}

#[derive(Default)]
struct Walk {
    candidates: Vec<(String, u64)>,
    packages: BTreeSet<String>,
    entries: usize,
    warnings: Vec<String>,
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn extension(path: &str) -> String {
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn walk(dir: &Path, relative: &str, depth: usize, found: &mut Walk) -> std::io::Result<()> {
    let mut entries = std::fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        if found.entries >= MAX_ENTRIES {
            return Ok(());
        }
        found.entries += 1;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if relative.is_empty() {
            name.clone()
        } else {
            format!("{relative}/{name}")
        };
        // file_type() does not follow symlinks, so a link cycle cannot trap the walk.
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if name.starts_with('.') || SKIPPED.contains(&name.as_str()) {
                continue;
            }
            if depth >= MAX_DEPTH {
                found
                    .warnings
                    .push(tr!("reverse.repository.too_deep", path = path));
                continue;
            }
            if let Err(error) = walk(&entry.path(), &path, depth + 1, found) {
                found.warnings.push(tr!(
                    "reverse.repository.read_failed",
                    path = path,
                    error = error
                ));
            }
        } else if kind.is_file() {
            if MANIFESTS.contains(&name.as_str()) {
                found.packages.insert(relative.to_string());
            }
            let wanted = matches!(
                extension(&name).as_str(),
                "sql"
                    | "prisma"
                    | "dbml"
                    | "py"
                    | "ts"
                    | "js"
                    | "mjs"
                    | "cjs"
                    | "yaml"
                    | "yml"
                    | "json"
            );
            if wanted && !name.ends_with(".d.ts") && !name.ends_with(".min.js") {
                found.candidates.push((path, entry.metadata()?.len()));
            }
        }
    }
    Ok(())
}

/// The folder whose migrations `path` belongs to: the outermost one named like a migration folder, or its own
/// folder for Flyway and Liquibase files.
fn migration_folder(path: &str, text: &str) -> Option<String> {
    let folders: Vec<&str> = parent(path).split('/').collect();
    let named = folders.iter().position(|folder| {
        matches!(
            folder.to_ascii_lowercase().as_str(),
            "migrations" | "migration" | "migrate" | "changelog"
        )
    });
    if let Some(at) = named {
        return folders.get(..=at).map(|folders| folders.join("/"));
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    let liquibase = text
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("--liquibase formatted sql");
    (migrations::is_flyway(name) || liquibase).then(|| parent(path).to_string())
}

fn package_of<'a>(path: &'a str, packages: &BTreeSet<String>) -> &'a str {
    let mut folder = parent(path);
    while !folder.is_empty() && !packages.contains(folder) {
        folder = parent(folder);
    }
    folder
}

/// What `file` holds and the key that groups it with the other files of its source.
fn classify(file: &SourceFile, packages: &BTreeSet<String>) -> Option<(Kind, String)> {
    let path = file.path.as_str();
    let text = file.text.as_str();
    let package = || package_of(path, packages).to_string();
    match extension(path).as_str() {
        "sql" => migration_folder(path, text).map(|folder| (Kind::Migrations, folder)),
        "prisma" => Some((Kind::Prisma, parent(path).to_string())),
        "dbml" => Some((Kind::Dbml, path.to_string())),
        "yaml" | "yml" | "json" => openapi::parse(text).map(|_| (Kind::OpenApi, path.to_string())),
        "py" => {
            if path.split('/').any(|folder| folder == "migrations") {
                return None;
            }
            if text.contains("django.db") {
                return text.contains("class ").then(|| (Kind::Django, package()));
            }
            let declares = ["Column(", "mapped_column(", "Mapped["]
                .iter()
                .any(|mark| text.contains(mark));
            let imports = text.contains("sqlalchemy") || text.contains("db.Model");
            let local_base = text.contains("__tablename__");
            (declares && (imports || local_base)).then(|| (Kind::SqlAlchemy, package()))
        }
        _ => {
            if path.contains(".test.") || path.contains(".spec.") {
                return None;
            }
            let lower = text.to_ascii_lowercase();
            if ["pgTable(", "mysqlTable(", "sqliteTable("]
                .iter()
                .any(|mark| text.contains(mark))
            {
                Some((Kind::Drizzle, package()))
            } else if lower.contains("sequelize")
                && (text.contains(".define(") || text.contains(".init("))
            {
                Some((Kind::Sequelize, package()))
            } else if text.contains("@Entity(")
                || text.contains("Column(") && text.contains("typeorm")
            {
                // Abstract base classes carry columns without `@Entity`.
                Some((Kind::TypeOrm, package()))
            } else {
                None
            }
        }
    }
}

/// The path that names a source: its only file, or the folder that holds all of them.
fn source_name(kind: Kind, files: &[SourceFile], key: &str, root: &str) -> String {
    if kind == Kind::Migrations {
        return if key.is_empty() { root } else { key }.to_string();
    }
    if let [only] = files {
        return only.path.clone();
    }
    let mut folder = files.first().map_or("", |file| parent(&file.path));
    while !folder.is_empty()
        && !files.iter().all(|file| {
            file.path
                .strip_prefix(folder)
                .is_some_and(|rest| rest.starts_with('/'))
        })
    {
        folder = parent(folder);
    }
    let folder = if folder.is_empty() { root } else { folder };
    match kind.label() {
        "" => folder.to_string(),
        label => format!("{folder} ({label})"),
    }
}

/// A two-column table joining two others, as ORMs create for many-to-many relations.
fn junction(name: &str, left: (&str, &str), right: (&str, &str)) -> SchemaTable {
    let mut table = SchemaTable {
        name: name.to_string(),
        ..Default::default()
    };
    let (first, mut second) = (format!("{}_id", left.0), format!("{}_id", right.0));
    if first == second {
        second = format!("related_{second}");
    }
    for (column, referenced) in [(&first, left.1), (&second, right.1)] {
        let mut key = SchemaColumn::new(column.clone(), "");
        key.nullable = false;
        table.columns.push(key);
        table.foreign_keys.push(ForeignKeyDef {
            columns: vec![column.clone()],
            ref_table: referenced.to_string(),
            on_delete: "CASCADE".to_string(),
            ..Default::default()
        });
    }
    table.primary_key = Some(KeyDef {
        name: String::new(),
        columns: vec![first, second],
    });
    table
}

/// Gives each key column that has no type the type of the column it refers to.
fn fill_key_types(schema: &mut Schema) {
    // A second pass reaches keys that refer to other keys.
    for _ in 0..2 {
        let mut found = Vec::new();
        for (t, table) in schema.tables.iter().enumerate() {
            for key in &table.foreign_keys {
                let Some(target) = schema
                    .find(&key.ref_table)
                    .and_then(|i| schema.tables.get(i))
                else {
                    continue;
                };
                let referenced = if key.ref_columns.is_empty() {
                    target.primary_key.as_ref().map(|k| &k.columns)
                } else {
                    Some(&key.ref_columns)
                };
                for (local, remote) in key.columns.iter().zip(referenced.into_iter().flatten()) {
                    let data_type = target
                        .column(remote)
                        .and_then(|i| target.columns.get(i))
                        .map(|column| match column.data_type.as_str() {
                            "serial" => "integer",
                            "bigserial" => "bigint",
                            other => other,
                        });
                    if let (Some(column), Some(data_type)) = (table.column(local), data_type) {
                        found.push((t, column, data_type.to_string()));
                    }
                }
            }
        }
        for (t, c, data_type) in found {
            let column = schema.tables.get_mut(t).and_then(|t| t.columns.get_mut(c));
            if let Some(column) = column.filter(|column| column.data_type.is_empty()) {
                column.data_type = data_type;
            }
        }
    }
}

/// Reads one source; `None` when it declares no table, which only some of its kinds treat as worth a warning.
fn read(
    kind: Kind,
    name: &str,
    files: Vec<SourceFile>,
    warnings: &mut Vec<String>,
) -> Option<Imported> {
    let mut found = Vec::new();
    let schema = match kind {
        Kind::Migrations => migrations::replay(&files, &mut found),
        Kind::Django => python::django(&files, &mut found),
        Kind::SqlAlchemy => python::sqlalchemy(&files, &mut found),
        Kind::TypeOrm => typescript::typeorm(&files, &mut found),
        Kind::Drizzle => typescript::drizzle(&files, &mut found),
        Kind::Sequelize => typescript::sequelize(&files, &mut found),
        Kind::Prisma | Kind::Dbml | Kind::OpenApi => {
            let result = match kind {
                Kind::Prisma => {
                    let texts: Vec<(String, String)> =
                        files.into_iter().map(|f| (f.path, f.text)).collect();
                    import_prisma_files(&texts)
                }
                Kind::Dbml => import_dbml(files.first().map_or("", |f| &f.text)),
                _ => match files.first().and_then(|f| openapi::parse(&f.text)) {
                    Some(Ok(document)) => openapi::import(&document, name),
                    Some(Err(error)) => Err(ReverseError::Unsupported(error)),
                    None => Err(ReverseError::NoTables),
                },
            };
            return match result {
                Ok(mut imported) => {
                    // Prisma's and OpenAPI's warnings already name their file.
                    if kind == Kind::Dbml {
                        for warning in &mut imported.warnings {
                            *warning = format!("{name}: {warning}");
                        }
                    }
                    Some(imported)
                }
                Err(error) => {
                    warnings.push(format!("{name}: {error}"));
                    None
                }
            };
        }
    };
    if schema.tables.is_empty() {
        // Code that only looks like an ORM model is not worth a warning; an empty migration folder is.
        if kind == Kind::Migrations || !found.is_empty() {
            warnings.append(&mut found);
            warnings.push(format!("{name}: {}", ReverseError::NoTables));
        }
        return None;
    }
    let mut schema = schema;
    fill_key_types(&mut schema);
    let mut imported = schema_to_imported(&schema);
    found.extend(
        imported
            .warnings
            .drain(..)
            .map(|warning| format!("{name}: {warning}")),
    );
    imported.warnings = found;
    Some(imported)
}

/// Imports every data description under `dir` as one project; see the module documentation for what is recognized.
///
/// Fails when `dir` cannot be read or nothing under it yields a model. Problems with single files are warnings.
pub fn import_repository(dir: &Path) -> Result<RepositoryImport, ReverseError> {
    let mut found = Walk::default();
    walk(dir, "", 0, &mut found).map_err(|error| {
        ReverseError::Unsupported(tr!(
            "reverse.repository.read_failed",
            path = dir.display(),
            error = error
        ))
    })?;
    // Warnings about no model in particular.
    let mut warnings = std::mem::take(&mut found.warnings);
    if found.entries >= MAX_ENTRIES {
        warnings.push(tr!("reverse.repository.too_many", count = MAX_ENTRIES));
    }
    // Canonical so that `.` still has a name.
    let root = dir
        .canonicalize()
        .ok()
        .and_then(|dir| Some(dir.file_name()?.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let mut sources: BTreeMap<(Kind, String), Vec<SourceFile>> = BTreeMap::new();
    let mut total = 0;
    for (path, size) in found.candidates {
        if size > MAX_FILE_BYTES {
            warnings.push(tr!("reverse.repository.too_large", path = path));
            continue;
        }
        total += size;
        if total > MAX_TOTAL_BYTES {
            warnings.push(tr!("reverse.repository.total_too_large", path = path));
            break;
        }
        let text = match std::fs::read(dir.join(&path)) {
            Ok(bytes) => String::from_utf8_lossy(&bytes)
                .trim_start_matches('\u{feff}')
                .to_string(),
            Err(error) => {
                warnings.push(tr!(
                    "reverse.repository.read_failed",
                    path = path,
                    error = error
                ));
                continue;
            }
        };
        let file = SourceFile { path, text };
        if let Some(key) = classify(&file, &found.packages) {
            sources.entry(key).or_default().push(file);
        }
    }

    let mut project = Project::new(root.clone());
    let mut attached = Vec::new();
    for ((kind, key), files) in sources {
        let name = source_name(kind, &files, &key, &root);
        let Some(imported) = read(kind, &name, files, &mut warnings) else {
            continue;
        };
        let Imported {
            mut diagram,
            warnings: mut own,
        } = imported;
        diagram.name = name.clone();
        let dropped = own.len().saturating_sub(MAX_WARNINGS);
        own.truncate(MAX_WARNINGS);
        if dropped > 0 {
            own.push(tr!(
                "reverse.repository.more_warnings",
                file = name,
                count = dropped
            ));
        }
        if !own.is_empty() {
            diagram.notes = tr!("workspace.import_warnings_note", list = own.join("\n- "));
        }
        attached.extend(own);
        project.add_model(diagram);
    }
    let Some(first) = project.models.first_mut() else {
        let mut message = tr!("reverse.repository.nothing_found").to_string();
        if let Some(warning) = warnings.first() {
            message = format!("{message} {warning}");
        }
        return Err(ReverseError::Unsupported(message));
    };
    // Saved in the first model, or they would be lost with the status bar.
    if !warnings.is_empty() {
        let list = warnings.join("\n- ");
        first.diagram.notes = if first.diagram.notes.is_empty() {
            tr!("workspace.import_warnings_note", list = list)
        } else {
            format!("{}\n- {list}", first.diagram.notes)
        };
    }
    warnings.append(&mut attached);
    Ok(RepositoryImport { project, warnings })
}
