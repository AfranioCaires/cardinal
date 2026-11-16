//! Schema migrations: from a diff of two diagrams to `ALTER` scripts.
//!
//! The work happens in three stages. `analysis` pairs tables, columns and constraints
//! of the old and new diagram (by id and name, falling back to position for renames)
//! and [`diff`] reports the result as [`Change`] values, which are plain data and
//! serialisable. `grouping` indexes those changes per table, and
//! [`migration_script`] turns them into statements: `alter` for most dialects and
//! `sqlite` for SQLite, which cannot alter columns or constraints in place and
//! rebuilds the table instead. `statements` and `column` hold the dialect-specific
//! statement builders shared by both paths.
//!
//! Changes can be filtered between [`diff`] and [`migration_script`], so the script
//! must only rely on the changes it receives, never on re-diffing.

mod alter;
mod analysis;
mod change;
mod column;
mod diff;
mod grouping;
mod script;
mod sqlite;
mod statements;

pub use change::{Change, TablePair};
pub use diff::diff;
pub use script::migration_script;
