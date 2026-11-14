//! Dialect-aware SQL DDL generation and migrations for Cardinal logical diagrams.
//!
//! The crate turns the logical model of a [`cardinal_core::model::Diagram`] (tables,
//! fields and constraints) into SQL text. It has three entry points:
//!
//! - [`generate`] renders `CREATE TABLE` statements, plus optional `DROP`s and
//!   comments, for one [`Dialect`];
//! - [`diff`] compares two versions of a diagram and lists the [`Change`]s between them;
//! - [`migration_script`] turns those changes into `ALTER` statements.
//!
//! Both generators return a [`Ddl`]: the script text plus the [`Problem`]s found on
//! the way (missing types, tables without a primary key, destructive changes). A
//! problem points at the offending element and may carry a [`Fix`] that the editor
//! can apply.
//!
//! Field types are free text in the model. The crate parses that text into a neutral
//! type that each [`Dialect`] spells its own way; [`fk_types_match`] is the type rule
//! foreign keys follow. [`Dialect::Generic`] is the exception: it prints types and names
//! exactly as typed, with no quoting or type mapping. The crate also owns the identifier
//! rules ([`Dialect::is_reserved`], [`reserved_everywhere`], [`is_portable`]) and the
//! names PostgreSQL gives unnamed keys ([`postgres_key_name`]), which the validation
//! rules and the importers share.
//!
//! The crate depends only on `cardinal-core` (the model) and `cardinal-i18n`
//! (translated messages). The reverse direction, SQL to diagram, lives in
//! `cardinal-reverse`.

use cardinal_core::model::{ElementId, Field};
use cardinal_i18n::tr;
use serde::{Deserialize, Serialize};

pub mod checks;
mod dialect;
mod generate;
mod migrate;
mod render;
mod types;

pub use dialect::{is_portable, postgres_key_name, reserved_everywhere, reserved_widely, Dialect};
pub use generate::generate;
pub use migrate::{diff, migration_script, Change, TablePair};

/// Whether a foreign key column `from` may reference column `to`: their types are the same once parsed, so
/// `INT4` matches `INTEGER` and an auto-incrementing key matches its plain integer. Types that cannot be parsed
/// match when their text is equal ignoring case.
pub fn fk_types_match(from: &Field, to: &Field) -> bool {
    types::SqlType::of(from).fk_compatible(&types::SqlType::of(to))
}

/// How serious a [`Problem`] is. Ordered from least to most serious, so `Error` compares greatest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    /// Also accepted when reading under its Portuguese name, `aviso`.
    #[serde(alias = "aviso")]
    Warning,
    /// Also accepted under its Portuguese name, `erro`.
    #[serde(alias = "erro")]
    Error,
}

impl Severity {
    /// Translated, human-readable name of the severity.
    pub fn label(self) -> &'static str {
        match self {
            Severity::Info => tr!("sql.severity.info"),
            Severity::Warning => tr!("sql.severity.warning"),
            Severity::Error => tr!("sql.severity.error"),
        }
    }
}

/// An automatic repair the editor can offer for a [`Problem`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fix {
    /// Gives the named field a data type. Offered when a column has none.
    SetType { field: String },
    /// Adds a primary key to the table.
    AddPrimaryKey,
    /// Adds a first field to a table that has none.
    AddField,
}

/// An issue found while generating SQL, attached to the diagram element that causes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    /// Table the problem belongs to.
    pub element: ElementId,
    pub severity: Severity,
    pub message: String,
    /// Repair that resolves the problem, when one exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<Fix>,
}

/// Result of [`generate`] or [`migration_script`]: the script and everything worth warning about.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ddl {
    /// Script text with statements already terminated by the separator.
    pub text: String,
    /// Problems in the order they were found.
    pub problems: Vec<Problem>,
}

/// Optional parts of the generated script.
///
/// The schema or name prefix and the statement terminator are settings of the diagram itself
/// ([`cardinal_core::extra::SCHEMA_PREFIX`] and [`cardinal_core::extra::STATEMENT_SEPARATOR`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    /// Emits `DROP TABLE` statements (in reverse dependency order) before the `CREATE`s.
    #[serde(default)]
    pub include_drop: bool,
    /// Carries field and table dictionary text into the script, in each dialect's own comment syntax.
    #[serde(default)]
    pub include_comments: bool,
}
