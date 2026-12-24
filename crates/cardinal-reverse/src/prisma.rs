//! Prisma schema importer.
//!
//! [`import_prisma`] parses the `.prisma` text with a small hand-written parser (`parse`
//! and `syntax`; no Prisma engine is involved), then builds a [`Schema`](crate::Schema): `columns`
//! maps scalar fields and defaults to SQL types for the datasource provider, `relations`
//! turns `@relation(fields: ...)` into foreign keys and `@@id` / `@@unique` into keys, `joins`
//! adds the hidden join tables of implicit many-to-many relations, and `native` holds the
//! type and action tables. Constructs without an SQL equivalent (enums, scalar lists on
//! databases that lack them, MongoDB) are approximated and reported as warnings.
//!
//! A file whose first line is `// use prisma-8` or `// use prisma-next` is Prisma 8, which `next` parses instead.

mod columns;
mod joins;
mod native;
mod next;
mod parse;
mod relations;
mod syntax;

use crate::schema::{schema_to_imported, Schema, SchemaTable};
use crate::{Imported, ReverseError};
use cardinal_i18n::tr;
use std::path::{Path, PathBuf};
use syntax::located;

/// Imports the models of a Prisma schema as a logical diagram.
///
/// Fails with [`ReverseError::Syntax`] for text that is not a valid block structure and
/// [`ReverseError::NoTables`] when there is no `model`. Names follow `@map` and `@@map`.
pub fn import_prisma(text: &str) -> Result<Imported, ReverseError> {
    let mut warnings = Vec::new();
    let mut parsed = parse::Parsed::new();
    parse_any(text, "", &mut parsed, &mut warnings)?;
    build(parsed, warnings)
}

/// Imports `text` as Prisma 8 syntax, whether or not it starts with the `// use prisma-8` line.
pub fn import_prisma8(text: &str) -> Result<Imported, ReverseError> {
    let mut warnings = Vec::new();
    let mut parsed = parse::Parsed::new();
    next::parse(text, "", &mut parsed, &mut warnings)?;
    build(parsed, warnings)
}

/// Whether `text` says it is Prisma 8 on its first line.
pub fn is_prisma8(text: &str) -> bool {
    let first = text.trim_start_matches('\u{feff}').lines().next();
    let marker = first.and_then(|line| line.trim().strip_prefix("//"));
    matches!(
        marker.map(str::trim),
        Some("use prisma-8" | "use prisma-next")
    )
}

fn parse_any(
    text: &str,
    file: &str,
    parsed: &mut parse::Parsed,
    warnings: &mut Vec<String>,
) -> Result<(), ReverseError> {
    let text = text.trim_start_matches('\u{feff}');
    if is_prisma8(text) {
        next::parse(text, file, parsed, warnings)
    } else {
        parse::parse(text, file, parsed, warnings)
    }
}

/// Imports a schema split across several files, given as `(name, text)` pairs, as one logical diagram.
///
/// Models, enums and relations may be declared in different files and refer to each other freely; the datasource
/// is read once (a second one is reported and ignored). Warnings start with the name of the file they come from, and
/// a syntax error is [`ReverseError::SyntaxIn`] with the file and line. A model, view or enum declared twice is a
/// syntax error. Files are read in the order given.
pub fn import_prisma_files(files: &[(String, String)]) -> Result<Imported, ReverseError> {
    let mut warnings = Vec::new();
    let mut parsed = parse::Parsed::new();
    for (name, text) in files {
        parse_any(text, name, &mut parsed, &mut warnings).map_err(|error| match error {
            ReverseError::Syntax { line, message } => ReverseError::SyntaxIn {
                file: name.clone(),
                line,
                message,
            },
            other => other,
        })?;
    }
    build(parsed, warnings)
}

/// Imports every `*.prisma` file under `dir`, searching subfolders, as one schema (see [`import_prisma_files`]).
///
/// Files are read in path order and named by their path relative to `dir`, with `/` as the separator. Hidden
/// folders and `node_modules` are skipped. Fails with [`ReverseError::Unsupported`] when a folder or file cannot be
/// read or when there is no `.prisma` file.
pub fn import_prisma_dir(dir: &Path) -> Result<Imported, ReverseError> {
    let mut paths = Vec::new();
    collect_prisma_files(dir, &mut paths)?;
    if paths.is_empty() {
        return Err(ReverseError::Unsupported(tr!(
            "reverse.prisma.no_files",
            dir = dir.display()
        )));
    }
    paths.sort();
    let mut files = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(&path).map_err(|error| read_failed(&path, &error))?;
        let relative = path.strip_prefix(dir).unwrap_or(&path);
        let name = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        files.push((name, text));
    }
    import_prisma_files(&files)
}

fn read_failed(path: &Path, error: &std::io::Error) -> ReverseError {
    ReverseError::Unsupported(tr!(
        "reverse.prisma.read_failed",
        path = path.display(),
        error = error
    ))
}

fn collect_prisma_files(dir: &Path, found: &mut Vec<PathBuf>) -> Result<(), ReverseError> {
    let entries = std::fs::read_dir(dir).map_err(|error| read_failed(dir, &error))?;
    for entry in entries {
        let entry = entry.map_err(|error| read_failed(dir, &error))?;
        let path = entry.path();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        let name = name.unwrap_or_default();
        // file_type() does not follow symlinks, so a link cycle cannot fail the import.
        let is_dir = entry
            .file_type()
            .map_err(|error| read_failed(&path, &error))?
            .is_dir();
        if is_dir {
            if !name.starts_with('.') && name != "node_modules" {
                collect_prisma_files(&path, found)?;
            }
        } else if path.extension().is_some_and(|ext| ext == "prisma") {
            found.push(path);
        }
    }
    Ok(())
}

fn build(parsed: parse::Parsed, mut warnings: Vec<String>) -> Result<Imported, ReverseError> {
    if parsed.models.is_empty() {
        return Err(ReverseError::NoTables);
    }
    if parsed.provider == "mongodb" {
        warnings.push(tr!("reverse.prisma.mongodb").into());
    }
    let mut used_enums: Vec<&str> = Vec::new();

    let mut schema = Schema {
        name: tr!("reverse.prisma.model_name").into(),
        tables: Vec::new(),
    };
    for p_model in &parsed.models {
        let mut schema_table = SchemaTable {
            name: p_model.db_name(),
            comment: p_model.doc.clone(),
            ..Default::default()
        };
        columns::add_columns(
            &parsed,
            p_model,
            &mut schema_table,
            &mut used_enums,
            &mut warnings,
        );
        relations::add_keys_and_relations(&parsed, p_model, &mut schema_table);
        schema.tables.push(schema_table);
    }
    for enum_name in used_enums {
        let file = parsed
            .enums
            .iter()
            .find(|p_enum| p_enum.name == enum_name)
            .map_or("", |p_enum| p_enum.file.as_str());
        warnings.push(located(
            file,
            tr!("reverse.prisma.enum_as_varchar", name = enum_name),
        ));
    }

    joins::add_implicit_joins(&parsed, &mut schema, &mut warnings);

    let mut imp = schema_to_imported(&schema);
    warnings.append(&mut imp.warnings);
    imp.warnings = warnings;
    Ok(imp)
}

#[cfg(test)]
mod tests;
