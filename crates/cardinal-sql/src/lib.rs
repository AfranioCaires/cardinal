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
//! Field types are free text in the model. [`SqlType`] parses that text into a
//! neutral type that each [`Dialect`] renders in its own spelling, and
//! [`Complement`] parses the field's extra clauses (`NOT NULL`, `DEFAULT`,
//! auto-increment). [`Dialect::Generic`] is the exception: it prints types and
//! names exactly as typed, with no quoting or type mapping.
//!
//! The crate depends only on `cardinal-core` (the model) and `cardinal-i18n`
//! (translated messages). The reverse direction, SQL to diagram, lives in
//! `cardinal-reverse`.

use cardinal_core::model::ElementId;
use cardinal_i18n::tr;
use serde::{Deserialize, Serialize};

mod dialect;
mod generate;
mod migrate;
mod render;
mod types;

pub use dialect::Dialect;
pub use generate::generate;
pub use migrate::{diff, migration_script, Change, TablePair};
pub use types::{Complement, SqlType};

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

/// Switches that shape the generated script.
///
/// Unset text options fall back to the diagram's own `extra` entries
/// (`cardinal_core::extra`) and then to the defaults below.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    /// Text put before every table and constraint name. A prefix ending in a single `.` (such as `app.`) is treated as a schema name and quoted separately from the table. Defaults to empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_prefix: Option<String>,
    /// Terminator written after each statement. Defaults to `;`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statement_separator: Option<String>,
    /// Emits `DROP TABLE` statements (in reverse dependency order) before the `CREATE`s.
    #[serde(default)]
    pub include_drop: bool,
    /// Carries field and table dictionary text into the script, in each dialect's own comment syntax.
    #[serde(default)]
    pub include_comments: bool,
}
