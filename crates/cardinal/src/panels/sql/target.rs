//! Output targets of the SQL panel and the project settings that select them.

use super::*;

pub(crate) const DIALECT_KEY: &str = cardinal_paper::SQL_TARGET_SETTING;
pub(crate) const PRISMA_VERSION_KEY: &str = "prisma_version";
pub(crate) const PRISMA_PROVIDER_KEY: &str = "prisma_provider";

pub(super) fn setting<'a>(
    settings: &'a std::collections::BTreeMap<String, serde_json::Value>,
    key: &str,
) -> Option<&'a str> {
    settings.get(key).and_then(|v| v.as_str())
}

pub(super) fn prisma_options(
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
    pub(super) fn all() -> impl Iterator<Item = Target> {
        Dialect::ALL
            .into_iter()
            .map(Target::Sql)
            .chain([Target::Prisma, Target::Prisma8])
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Target::Sql(dialect) => dialect.name(),
            Target::Prisma => "prisma",
            Target::Prisma8 => "prisma8",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Target::Sql(dialect) => dialect.label(),
            Target::Prisma => "Prisma 7",
            Target::Prisma8 => "Prisma 8",
        }
    }

    pub(super) fn from_name(text: &str) -> Option<Target> {
        Target::all().find(|t| t.name() == text)
    }

    pub(super) fn icon(self) -> &'static str {
        match self {
            Target::Sql(Dialect::Generic) => "icons/database.svg",
            Target::Sql(Dialect::PostgreSql) => "brands/postgresql.svg",
            Target::Sql(Dialect::MySql) => "brands/mysql.svg",
            Target::Sql(Dialect::SqlServer) => "icons/server.svg",
            Target::Sql(Dialect::Sqlite) => "brands/sqlite.svg",
            Target::Sql(Dialect::Oracle) => "icons/cylinder.svg",
            Target::Prisma | Target::Prisma8 => "brands/prisma.svg",
        }
    }

    pub(super) fn ext(self) -> &'static str {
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

/// Newest marked version of the active model, if any.
pub(super) fn last_snapshot(doc: &Document) -> Option<&Snapshot> {
    doc.project_ref()
        .snapshots
        .iter()
        .rev()
        .find(|s| s.model == doc.active_model)
}

thread_local! {
    static SCRIPT: std::cell::RefCell<Option<(u64, std::rc::Rc<cardinal_sql::Ddl>)>> =
        const { std::cell::RefCell::new(None) };
}

/// [`script`], generated again only when the model, the project settings, the snapshots or `migration` changed.
pub(super) fn cached_script(doc: &Document, migration: bool) -> std::rc::Rc<cardinal_sql::Ddl> {
    use std::hash::{Hash, Hasher};
    let mut default_hasher = std::collections::hash_map::DefaultHasher::new();
    (doc.id, doc.rev, &doc.active_model, migration).hash(&mut default_hasher);
    let project = doc.project_ref();
    format!("{:?}", project.settings).hash(&mut default_hasher);
    project.snapshots.len().hash(&mut default_hasher);
    let key = default_hasher.finish();
    SCRIPT.with(|c| {
        if let Some((k, ddl)) = c.borrow().as_ref() {
            if *k == key {
                return ddl.clone();
            }
        }
        let ddl = std::rc::Rc::new(script(doc, migration));
        *c.borrow_mut() = Some((key, ddl.clone()));
        ddl
    })
}

/// Generates the text for the active target.
/// With `migration` set and a snapshot of the active model available, returns the migration from that snapshot to the current model; otherwise the full script.
/// Prisma output has no migration form and never reports problems.
pub(super) fn script(doc: &Document, migration: bool) -> cardinal_sql::Ddl {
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
