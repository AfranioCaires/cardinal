//! What the SQL panel generates: the output target saved in the project settings, and the script for it.

use std::borrow::Cow;

use cardinal_core::project::Snapshot;
use cardinal_core::{edit, Diagram, DiagramKind, ElementId, ElementKind};
use cardinal_i18n::tr;
use cardinal_sql::Dialect;

use crate::doc::Document;

pub const DIALECT_KEY: &str = cardinal_paper::SQL_TARGET_SETTING;
pub const PRISMA_VERSION_KEY: &str = "prisma_version";
pub const PRISMA_PROVIDER_KEY: &str = "prisma_provider";

pub fn setting<'a>(
    settings: &'a std::collections::BTreeMap<String, serde_json::Value>,
    key: &str,
) -> Option<&'a str> {
    settings.get(key).and_then(|v| v.as_str())
}

pub fn prisma_options(
    doc: &Document,
) -> (
    cardinal_interop::PrismaProvider,
    cardinal_interop::PrismaVersion,
) {
    let settings = &doc.project_ref().settings;
    let provider = setting(settings, PRISMA_PROVIDER_KEY)
        .and_then(|n| {
            cardinal_interop::PrismaProvider::ALL
                .into_iter()
                .find(|p| p.name() == n)
        })
        .unwrap_or(cardinal_interop::PrismaProvider::Postgresql);
    let version = match setting(settings, PRISMA_VERSION_KEY) {
        Some("6") => cardinal_interop::PrismaVersion::V6,
        _ => cardinal_interop::PrismaVersion::V7,
    };
    (provider, version)
}

/// The SQL dialect the project targets; a Prisma project answers with its provider's.
pub fn code_dialect(settings: &std::collections::BTreeMap<String, serde_json::Value>) -> Dialect {
    match setting(settings, DIALECT_KEY).and_then(Target::from_name) {
        Some(Target::Sql(dialect)) => dialect,
        Some(Target::Prisma) => match setting(settings, PRISMA_PROVIDER_KEY) {
            Some("mysql") => Dialect::MySql,
            Some("sqlserver") => Dialect::SqlServer,
            Some("sqlite") => Dialect::Sqlite,
            _ => Dialect::PostgreSql,
        },
        Some(Target::Prisma8) => Dialect::PostgreSql,
        None => Dialect::default(),
    }
}

/// The logical form of `diagram`: conceptual diagrams are converted with default options, other kinds are borrowed
/// unchanged.
pub fn as_logical(diagram: &Diagram) -> Cow<'_, Diagram> {
    match diagram.kind {
        DiagramKind::Conceptual => {
            Cow::Owned(cardinal_core::convert::convert(diagram, &Default::default()).logical)
        }
        _ => Cow::Borrowed(diagram),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// What the panel generates.
pub enum Target {
    Sql(Dialect),
    Prisma,
    Prisma8,
}

impl Target {
    pub fn all() -> impl Iterator<Item = Target> {
        Dialect::ALL
            .into_iter()
            .map(Target::Sql)
            .chain([Target::Prisma, Target::Prisma8])
    }

    pub fn name(self) -> &'static str {
        match self {
            Target::Sql(dialect) => dialect.name(),
            Target::Prisma => "prisma",
            Target::Prisma8 => "prisma8",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Target::Sql(dialect) => dialect.label(),
            Target::Prisma => "Prisma 7",
            Target::Prisma8 => "Prisma 8",
        }
    }

    pub fn from_name(text: &str) -> Option<Target> {
        Target::all().find(|t| t.name() == text)
    }

    pub fn ext(self) -> &'static str {
        match self {
            Target::Sql(_) => "sql",
            Target::Prisma | Target::Prisma8 => "prisma",
        }
    }
}

/// The target saved in the project, defaulting to the generic SQL dialect when missing or unknown.
pub fn target_of(doc: &Document) -> Target {
    setting(&doc.project_ref().settings, DIALECT_KEY)
        .and_then(Target::from_name)
        .unwrap_or(Target::Sql(Dialect::default()))
}

/// Whether a migration script can be made from `before` to `now`: both are data models.
pub fn migratable(before: &Diagram, now: &Diagram) -> bool {
    before.kind.is_relational() && now.kind.is_relational()
}

/// The SQL that takes a database built from `before` to the model `now`, in `dialect`.
pub fn migration(before: &Diagram, now: &Diagram, dialect: Dialect) -> cardinal_sql::Ddl {
    let (old, new) = (as_logical(before), as_logical(now));
    let changes = cardinal_sql::diff(&old, &new);
    cardinal_sql::migration_script(
        &changes,
        &old,
        &new,
        dialect,
        &cardinal_sql::Options::default(),
    )
}

/// The dialect a comparison's migration script starts in: the project's SQL target, PostgreSQL for Prisma.
pub fn migration_dialect(doc: &Document) -> Dialect {
    match target_of(doc) {
        Target::Sql(dialect) => dialect,
        Target::Prisma | Target::Prisma8 => Dialect::PostgreSql,
    }
}

/// Newest marked version of the active model, if any.
pub fn last_snapshot(doc: &Document) -> Option<&Snapshot> {
    doc.project_ref()
        .snapshots
        .iter()
        .rev()
        .find(|s| s.model == doc.active_model)
}

/// Generates the text for the active target.
/// With `migration` set and a snapshot of the active model available, returns the migration from that snapshot to the current model; otherwise the full script.
/// Prisma output has no migration form and never reports problems.
pub fn script(doc: &Document, migration: bool) -> cardinal_sql::Ddl {
    let opts = cardinal_sql::Options::default();
    let new = as_logical(&doc.diagram);
    let dialect = match target_of(doc) {
        Target::Sql(dialect) => dialect,
        Target::Prisma8 => {
            return cardinal_sql::Ddl {
                text: cardinal_interop::prisma8(&new),
                problems: Vec::new(),
            };
        }
        Target::Prisma => {
            let (provider, version) = prisma_options(doc);
            let text = cardinal_interop::prisma_for(&new, provider, version);
            return cardinal_sql::Ddl {
                text,
                problems: Vec::new(),
            };
        }
    };
    match last_snapshot(doc).filter(|_| migration) {
        Some(snapshot) => {
            let old = as_logical(&snapshot.diagram);
            let changes = cardinal_sql::diff(&old, &new);
            cardinal_sql::migration_script(&changes, &old, &new, dialect, &opts)
        }
        None => cardinal_sql::generate(&new, dialect, &opts),
    }
}

/// Marks the active model as it is now as the version later migrations start from, and answers its label.
pub fn mark_version(doc: &mut Document) -> String {
    let diagram = doc.diagram.clone();
    let model = doc.active_model.clone();
    let mut label = String::new();
    doc.edit_project(|project| {
        let id = project.next_snapshot_id();
        label = tr!("sql_panel.version_label", id = id);
        project.snapshots.push(Snapshot {
            id,
            model,
            label: label.clone(),
            created: String::new(),
            diagram,
        });
    });
    label
}

/// Gives field `field` of table `table` the data type `data_type`, as a problem's fix does.
pub fn set_field_type(doc: &mut Document, table: ElementId, field: &str, data_type: &str) {
    doc.edit(tr!("sql_panel.edit_set_type"), |diagram| {
        let Some(ElementKind::Table(target)) = diagram.get_mut(table).map(|e| &mut e.kind) else {
            return;
        };
        if let Some(column) = target.fields.iter_mut().find(|f| f.name == field) {
            column.data_type = data_type.to_string();
        }
    });
}

/// Adds a key field `id` to table `table`, as the fix of a table without a primary key does.
pub fn add_key(doc: &mut Document, table: ElementId) {
    doc.edit(tr!("sql_panel.edit_create_pk"), |diagram| {
        edit::add_field(diagram, table, true, false);
    });
}

/// Adds a first field to table `table` and selects it with that field picked, as the fix of an empty table does.
pub fn add_first_field(doc: &mut Document, table: ElementId) {
    let mut added = None;
    doc.edit(tr!("sql_panel.add_field"), |diagram| {
        added = edit::add_field(diagram, table, false, false);
    });
    doc.select(vec![table]);
    doc.field = added.map(|i| (table, i));
}

/// Selects table `table` with field `field` picked, for the fix that lets the person type a data type of their own.
pub fn show_field(doc: &mut Document, table: ElementId, field: &str) {
    let index = doc
        .diagram
        .get(table)
        .and_then(|e| e.table())
        .and_then(|target| target.fields.iter().position(|f| f.name == field));
    doc.select(vec![table]);
    doc.field = index.map(|i| (table, i));
}

#[cfg(test)]
mod tests;
