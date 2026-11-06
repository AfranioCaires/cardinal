//! Reading a schema from a live database.
//!
//! [`ConnectParams`] describes the server and [`import_live`] returns the diagram. PostgreSQL
//! and MySQL/MariaDB are implemented in the private `pg` and `my` modules, which run three
//! catalogue queries each and hand the rows to [`crate::rows::schema_from_rows`]. Both
//! live behind the `native` feature (on by default) because they pull in the database drivers;
//! without it, [`read_schema`] returns [`ReverseError::Unsupported`]. SQL Server is not implemented.
//! Connections are blocking and short-lived, so callers should run them off the UI thread.

use std::time::Duration;

#[cfg(feature = "native")]
use crate::rows::{schema_from_rows, ColumnRow, ConstraintRow, KeyKind, TableRow};
use crate::schema::{schema_to_imported, Schema};
use cardinal_i18n::tr;

use crate::{Imported, ReverseError};

/// Database server family.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backend {
    #[default]
    PostgreSql,
    MySql,
    SqlServer,
}

impl Backend {
    /// The port the server listens on by default.
    pub fn default_port(self) -> u16 {
        match self {
            Backend::PostgreSql => 5432,
            Backend::MySql => 3306,
            Backend::SqlServer => 1433,
        }
    }
}

/// Where and how to connect.
#[derive(Clone, Debug, Default)]
pub struct ConnectParams {
    pub backend: Backend,
    /// Server name; blank means `localhost`.
    pub host: String,
    /// TCP port; `None` uses [`Backend::default_port`].
    pub port: Option<u16>,
    pub user: String,
    pub password: String,
    pub database: String,
    /// PostgreSQL schema to read; `None` or blank means `public`. Ignored by MySQL, where the database is the schema.
    pub schema: Option<String>,
    /// Connection timeout in seconds; `None` means 10, and 0 is raised to 1.
    pub timeout_secs: Option<u64>,
}

#[cfg_attr(not(feature = "native"), allow(dead_code))]
impl ConnectParams {
    fn port(&self) -> u16 {
        self.port.unwrap_or(self.backend.default_port())
    }
    fn timeout(&self) -> Duration {
        Duration::from_secs(self.timeout_secs.unwrap_or(10).max(1))
    }
    fn host(&self) -> &str {
        if self.host.trim().is_empty() {
            "localhost"
        } else {
            self.host.trim()
        }
    }
}

/// Connects and reads the catalogue as a [`Schema`], without building a diagram.
///
/// Fails with the matching [`ReverseError`] for unreachable servers, bad credentials, a
/// missing database or a failed query.
pub fn read_schema(p: &ConnectParams) -> Result<Schema, ReverseError> {
    match p.backend {
        #[cfg(feature = "native")]
        Backend::PostgreSql => pg::read(p),
        #[cfg(feature = "native")]
        Backend::MySql => my::read(p),
        #[cfg(not(feature = "native"))]
        Backend::PostgreSql | Backend::MySql => Err(ReverseError::Unsupported(
            tr!("reverse.live.native_only").into(),
        )),
        Backend::SqlServer => Err(ReverseError::Unsupported(
            tr!("reverse.live.sqlserver_unavailable").into(),
        )),
    }
}

/// Reads the database and converts it to a diagram. Returns [`ReverseError::NoTables`] when the schema is empty.
pub fn import_live(p: &ConnectParams) -> Result<Imported, ReverseError> {
    let s = read_schema(p)?;
    if s.tables.is_empty() {
        return Err(ReverseError::NoTables);
    }
    Ok(schema_to_imported(&s))
}

#[cfg(feature = "native")]
mod my;
#[cfg(feature = "native")]
mod pg;

#[cfg(all(test, feature = "native"))]
mod tests;
