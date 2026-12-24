//! Prisma schema export of the logical model.
//!
//! [`prisma_for`] runs a pipeline over the tables: `models` builds one model per table and adds keys,
//! uniques and defaults; `relations` turns foreign keys into relation pairs and enforces what
//! Prisma requires of them; `render` prints the result. `types` maps SQL type names to Prisma scalars and
//! native types, `naming` derives identifiers, and `schema` holds the intermediate structs.

use cardinal_core::Diagram;

mod models;
mod naming;
mod next;
mod relations;
mod render;
mod schema;
#[cfg(test)]
mod tests;
mod types;

/// Database provider written in the Prisma `datasource` block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PrismaProvider {
    Postgresql,
    Mysql,
    Sqlserver,
    Sqlite,
}

impl PrismaProvider {
    /// Every provider, in the order a picker should list them.
    pub const ALL: [PrismaProvider; 4] = [
        PrismaProvider::Postgresql,
        PrismaProvider::Mysql,
        PrismaProvider::Sqlserver,
        PrismaProvider::Sqlite,
    ];

    /// The identifier Prisma expects in `provider = "..."`.
    pub fn name(self) -> &'static str {
        match self {
            PrismaProvider::Postgresql => "postgresql",
            PrismaProvider::Mysql => "mysql",
            PrismaProvider::Sqlserver => "sqlserver",
            PrismaProvider::Sqlite => "sqlite",
        }
    }
    /// Human-readable product name for menus.
    pub fn label(self) -> &'static str {
        match self {
            PrismaProvider::Postgresql => "PostgreSQL",
            PrismaProvider::Mysql => "MySQL",
            PrismaProvider::Sqlserver => "SQL Server",
            PrismaProvider::Sqlite => "SQLite",
        }
    }

    /// Whether the provider supports `@db.*` native type attributes (all but SQLite).
    fn native(self) -> bool {
        self != PrismaProvider::Sqlite
    }
}

/// Prisma release to target.
///
/// The two versions differ in the `datasource` and `generator` blocks.
// Prisma 7 rejects `url` in the datasource block (https://www.prisma.io/docs/orm/reference/prisma-config-reference); Prisma 6 requires it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PrismaVersion {
    V6,
    #[default]
    V7,
}

/// Exports the logical tables of `diagram` as a Prisma 8 schema, which names no database: types are PostgreSQL's.
pub fn prisma8(diagram: &Diagram) -> String {
    next::render(diagram)
}

/// Exports the logical tables of `diagram` as a Prisma schema for `provider`, targeting the current Prisma version ([`PrismaVersion::V7`]).
pub fn prisma(diagram: &Diagram, provider: PrismaProvider) -> String {
    prisma_for(diagram, provider, PrismaVersion::V7)
}

/// Exports the logical tables of `diagram` as a Prisma schema for `provider` and `version`.
///
/// The result aims to be valid for `prisma validate`, so it adjusts the model where Prisma is stricter than SQL:
/// tables without any unique criterion are marked `@@ignore`, referenced parent columns that are not unique get a
/// `@unique`, foreign-key columns take the referenced column's type, and on SQL Server cascades that would form
/// cycles or multiple paths are downgraded to `NoAction`. Tables with only separator rows are skipped and listed in a comment.
pub fn prisma_for(diagram: &Diagram, provider: PrismaProvider, version: PrismaVersion) -> String {
    let native_names = matches!(
        provider,
        PrismaProvider::Postgresql | PrismaProvider::Sqlserver
    );
    let (mut models, skipped, index_of) = models::build_models(diagram, provider, &[]);
    models::add_keys_and_defaults(&mut models, native_names);
    let mut rels = relations::collect(&models, &index_of, provider);
    relations::require_unique_parents(&mut models, &rels);
    relations::align_fk_types(&mut models, &rels);
    for model in models.iter_mut() {
        if !model.has_unique {
            model.ignored = true;
        }
    }
    relations::name_relations(&models, &mut rels);
    if provider == PrismaProvider::Sqlserver {
        relations::limit_sqlserver_cascades(&mut rels);
    }
    render::render(diagram, provider, version, &models, &rels, &skipped)
}
