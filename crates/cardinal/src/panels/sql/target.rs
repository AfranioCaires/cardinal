//! Output targets of the SQL panel and the project settings that select them.
//!
//! Settings written before the English rename (`dialeto_sql`, `prisma_versao`, `prisma_banco`) are still read through [`setting`] and removed when the new key is written.
use super::*;

pub(super) const DIALECT_KEY: &str = "sql_target";
pub(super) const LEGACY_DIALECT_KEY: &str = "dialeto_sql";

pub(super) const PRISMA_VERSION_KEY: &str = "prisma_version";
const LEGACY_PRISMA_VERSION_KEY: &str = "prisma_versao";

pub(super) const PRISMA_PROVIDER_KEY: &str = "prisma_provider";
const LEGACY_PRISMA_PROVIDER_KEY: &str = "prisma_banco";

pub(super) fn legacy_key(key: &str) -> Option<&'static str> {
    match key {
        DIALECT_KEY => Some(LEGACY_DIALECT_KEY),
        PRISMA_VERSION_KEY => Some(LEGACY_PRISMA_VERSION_KEY),
        PRISMA_PROVIDER_KEY => Some(LEGACY_PRISMA_PROVIDER_KEY),
        _ => None,
    }
}

pub(super) fn setting<'a>(
    settings: &'a std::collections::BTreeMap<String, serde_json::Value>,
    key: &str,
) -> Option<&'a str> {
    settings
        .get(key)
        .or_else(|| legacy_key(key).and_then(|k| settings.get(k)))
        .and_then(|v| v.as_str())
}

pub(super) fn prisma_options(
    doc: &Document,
) -> (
    cardinal_interop::PrismaProvider,
    cardinal_interop::PrismaVersion,
) {
    let s = &doc.project_ref().settings;
    let provider = setting(s, PRISMA_PROVIDER_KEY)
        .and_then(|n| {
            cardinal_interop::PrismaProvider::ALL
                .into_iter()
                .find(|p| p.name() == n)
        })
        .unwrap_or(cardinal_interop::PrismaProvider::Postgresql);
    let version = match setting(s, PRISMA_VERSION_KEY) {
        Some("6") => cardinal_interop::PrismaVersion::V6,
        _ => cardinal_interop::PrismaVersion::V7,
    };
    (provider, version)
}

/// The logical form of `d`: conceptual diagrams are converted with default options, other kinds are borrowed unchanged.
pub fn as_logical(d: &Diagram) -> Cow<'_, Diagram> {
    match d.kind {
        DiagramKind::Conceptual => {
            Cow::Owned(cardinal_core::convert::convert(d, &Default::default()).logical)
        }
        _ => Cow::Borrowed(d),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// What the panel generates.
pub enum Target {
    Sql(Dialect),
    Prisma,
}

impl Target {
    pub(super) fn all() -> impl Iterator<Item = Target> {
        Dialect::ALL
            .into_iter()
            .map(Target::Sql)
            .chain([Target::Prisma])
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Target::Sql(d) => d.name(),
            Target::Prisma => "prisma",
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Target::Sql(d) => d.label(),
            Target::Prisma => "Prisma",
        }
    }

    pub(super) fn from_name(s: &str) -> Option<Target> {
        Target::all().find(|t| t.name() == s)
    }

    pub(super) fn icon(self) -> &'static str {
        match self {
            Target::Sql(Dialect::Generic) => "icons/database.svg",
            Target::Sql(Dialect::PostgreSql) => "brands/postgresql.svg",
            Target::Sql(Dialect::MySql) => "brands/mysql.svg",
            Target::Sql(Dialect::SqlServer) => "icons/server.svg",
            Target::Sql(Dialect::Sqlite) => "brands/sqlite.svg",
            Target::Sql(Dialect::Oracle) => "icons/cylinder.svg",
            Target::Prisma => "brands/prisma.svg",
        }
    }

    pub(super) fn ext(self) -> &'static str {
        match self {
            Target::Sql(_) => "sql",
            Target::Prisma => "prisma",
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
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (doc.id, doc.rev, &doc.active_model, migration).hash(&mut h);
    let p = doc.project_ref();
    format!("{:?}", p.settings).hash(&mut h);
    p.snapshots.len().hash(&mut h);
    let key = h.finish();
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
        Target::Sql(d) => d,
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
        Some(s) => {
            let old = as_logical(&s.diagram);
            let changes = cardinal_sql::diff(&old, &new);
            cardinal_sql::migration_script(&changes, &old, &new, dialect, &opts)
        }
        None => cardinal_sql::generate(&new, dialect, &opts),
    }
}
