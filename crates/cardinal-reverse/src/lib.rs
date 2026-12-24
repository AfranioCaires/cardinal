//! Reverse engineering: turns existing schemas into Cardinal diagrams.
//!
//! Every importer produces an [`Imported`], a logical [`Diagram`] with the warnings
//! collected on the way, or a [`ReverseError`]:
//!
//! - [`import_sql`] parses DDL text (`CREATE TABLE`, `ALTER TABLE ... ADD`, unique
//!   indexes and `COMMENT ON`) for one [`cardinal_sql::Dialect`];
//! - [`import_dbml`] reads a DBML file;
//! - [`import_prisma`] reads a Prisma schema file; [`import_prisma_files`] and [`import_prisma_dir`] read one split
//!   across several;
//! - [`live::import_live`] connects to a running PostgreSQL or MySQL server and reads
//!   its catalogue (needs the default `native` feature);
//! - `import_repository` (not on the web) walks a folder and reads its SQL migrations, ORM models, schema files and
//!   OpenAPI documents into a project with one model per source;
//! - [`schema_to_imported`] converts a hand-built [`Schema`], which is the common
//!   intermediate form of all of them.
//!
//! [`Schema`] is a flat, dialect-neutral description (tables, columns, keys). Each source
//! is first reduced to a `Schema`; one converter then builds the diagram, resolving
//! keys and foreign keys and reporting what could not be
//! resolved. The [`rows`] module offers the same reduction for catalogue rows
//! fetched elsewhere.
//!
//! [`suggest_conceptual`] goes one step further and proposes a conceptual (ER)
//! diagram from a logical one, following the usual Heuser mapping rules backwards. The
//! SQL produced from diagrams lives in `cardinal-sql`; this crate only reads.

mod dbml;
mod ddl;
pub mod live;
mod prisma;
#[cfg(not(target_family = "wasm"))]
mod repository;
pub mod rows;
mod schema;
mod sniff;
mod suggest;

use cardinal_core::model::Diagram;
use cardinal_i18n::tr;

pub use dbml::{dbml_dialect, import_dbml};
pub use ddl::import_sql;
pub use prisma::{
    import_prisma, import_prisma8, import_prisma_dir, import_prisma_files, is_prisma8,
};
#[cfg(not(target_family = "wasm"))]
pub use repository::{import_repository, RepositoryImport};
pub use schema::{schema_to_imported, ForeignKeyDef, KeyDef, Schema, SchemaColumn, SchemaTable};
pub use sniff::sniff_dialect;
pub use suggest::{suggest_conceptual, Suggestion};

/// Result of an import: the diagram and everything the importer had to skip or guess.
#[derive(Clone, Debug)]
pub struct Imported {
    /// Logical diagram. Tables are not arranged yet; callers lay it out (for example with `cardinal_layout::arrange`).
    pub diagram: Diagram,
    /// Translated, human-readable notes: ignored statements, unresolved references, lossy type mappings.
    pub warnings: Vec<String>,
}

/// Why an import failed. Warnings that still let an import succeed are reported in [`Imported::warnings`] instead.
#[derive(Debug)]
pub enum ReverseError {
    /// The text could not be parsed; `line` is 1-based in the input.
    Syntax { line: usize, message: String },
    /// Like [`ReverseError::Syntax`], for text that came from the named file of a multi-file import.
    SyntaxIn {
        file: String,
        line: usize,
        message: String,
    },
    /// The input parsed but defines no tables.
    NoTables,
    /// The server could not be reached.
    Connect {
        host: String,
        port: u16,
        detail: String,
    },
    /// The server rejected the credentials of `user`.
    Auth { user: String },
    /// The named database does not exist on the server.
    NoDatabase(String),
    /// The server returned an error for a catalogue query.
    Query(String),
    /// The requested source is not available in this build or backend; the text is already translated.
    Unsupported(String),
}

impl std::fmt::Display for ReverseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReverseError::Syntax { line, message } => {
                f.write_str(&tr!("reverse.error.syntax", line = line, message = message))
            }
            ReverseError::SyntaxIn {
                file,
                line,
                message,
            } => f.write_str(&tr!(
                "reverse.error.syntax_in",
                file = file,
                line = line,
                message = message
            )),
            ReverseError::NoTables => f.write_str(tr!("reverse.error.no_tables")),
            ReverseError::Connect { host, port, detail } => f.write_str(&tr!(
                "reverse.error.connect",
                host = host,
                port = port,
                detail = detail
            )),
            ReverseError::Auth { user } => f.write_str(&tr!("reverse.error.auth", user = user)),
            ReverseError::NoDatabase(name) => {
                f.write_str(&tr!("reverse.error.no_database", name = name))
            }
            ReverseError::Query(detail) => {
                f.write_str(&tr!("reverse.error.query", detail = detail))
            }
            ReverseError::Unsupported(text) => f.write_str(text),
        }
    }
}

impl std::error::Error for ReverseError {}
