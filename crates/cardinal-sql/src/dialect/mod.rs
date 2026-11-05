//! SQL dialects and their identifier rules.
//!
//! [`Dialect`] is the switch every renderer in this crate matches on. This module
//! owns the parts that depend only on the dialect: how identifiers are quoted,
//! which words are reserved (lists in the private `reserved` module) and how string
//! literals are escaped. Type spelling lives in [`crate::SqlType`] and statement
//! layout in the renderers.

mod reserved;

use reserved::{COMMON, MSSQL, MYSQL, ORACLE, PG, SQLITE};
use serde::{Deserialize, Serialize};

/// Target SQL flavour of a generated script.
///
/// `Generic` is the neutral default: it never quotes names and leaves types exactly as
/// the user typed them. The serde names (for example `sql_server`) are stable and
/// used in saved projects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Dialect {
    #[default]
    #[serde(rename = "generic")]
    Generic,
    #[serde(rename = "postgresql")]
    PostgreSql,
    #[serde(rename = "mysql")]
    MySql,
    #[serde(rename = "sql_server")]
    SqlServer,
    #[serde(rename = "sqlite")]
    Sqlite,
    #[serde(rename = "oracle")]
    Oracle,
}

impl Dialect {
    /// Every dialect, in the order the UI lists them.
    pub const ALL: [Dialect; 6] = [
        Dialect::Generic,
        Dialect::PostgreSql,
        Dialect::MySql,
        Dialect::SqlServer,
        Dialect::Sqlite,
        Dialect::Oracle,
    ];
    /// Name shown to the user. Only `Generic` is translated; product names are not.
    pub fn label(self) -> &'static str {
        match self {
            Dialect::Generic => cardinal_i18n::tr!("sql.dialect.generic"),
            Dialect::PostgreSql => "PostgreSQL",
            Dialect::MySql => "MySQL",
            Dialect::SqlServer => "SQL Server",
            Dialect::Sqlite => "SQLite",
            Dialect::Oracle => "Oracle",
        }
    }

    /// Stable identifier used in files and on the command line. Inverse of [`Dialect::from_name`].
    pub fn name(self) -> &'static str {
        match self {
            Dialect::Generic => "generic",
            Dialect::PostgreSql => "postgresql",
            Dialect::MySql => "mysql",
            Dialect::SqlServer => "sql_server",
            Dialect::Sqlite => "sqlite",
            Dialect::Oracle => "oracle",
        }
    }

    /// Finds a dialect by its [`name`](Dialect::name), ignoring case and surrounding whitespace.
    ///
    /// # Examples
    ///
    /// ```
    /// use cardinal_sql::Dialect;
    ///
    /// assert_eq!(Dialect::from_name(" MySQL "), Some(Dialect::MySql));
    /// assert_eq!(Dialect::from_name("db2"), None);
    /// ```
    pub fn from_name(s: &str) -> Option<Dialect> {
        Self::ALL
            .into_iter()
            .find(|d| d.name().eq_ignore_ascii_case(s.trim()))
    }

    /// Whether `name` must be quoted to be a valid identifier.
    ///
    /// True for the empty string, names that do not match `[letter_][letter digit _]*`,
    /// and reserved words. `Generic` never quotes.
    pub fn needs_quote(self, name: &str) -> bool {
        if self == Dialect::Generic {
            return false;
        }
        let mut chars = name.chars();
        let Some(first) = chars.next() else {
            return true;
        };
        if !(first.is_alphabetic() || first == '_')
            || !chars.all(|c| c.is_alphanumeric() || c == '_')
        {
            return true;
        }
        self.is_reserved(name)
    }

    /// Whether `word` (compared ignoring case) is a reserved word in this dialect.
    ///
    /// The lists are conservative: they include words that some versions of the
    /// product merely warn about, so that generated names stay portable. `Generic` has no reserved words.
    pub fn is_reserved(self, word: &str) -> bool {
        let w = word.to_ascii_uppercase();
        let extra: &[&str] = match self {
            Dialect::Generic => return false,
            Dialect::PostgreSql => PG,
            Dialect::MySql => MYSQL,
            Dialect::SqlServer => MSSQL,
            Dialect::Sqlite => SQLITE,
            Dialect::Oracle => ORACLE,
        };
        COMMON.contains(&w.as_str()) || extra.contains(&w.as_str())
    }

    /// Wraps `name` in this dialect's identifier quotes, doubling any quote character inside it.
    ///
    /// # Examples
    ///
    /// ```
    /// use cardinal_sql::Dialect;
    ///
    /// assert_eq!(Dialect::MySql.quote("a`b"), "`a``b`");
    /// assert_eq!(Dialect::SqlServer.quote("a]b"), "[a]]b]");
    /// assert_eq!(Dialect::PostgreSql.quote("a\"b"), "\"a\"\"b\"");
    /// ```
    pub fn quote(self, name: &str) -> String {
        match self {
            Dialect::Generic => name.to_string(),
            Dialect::MySql => format!("`{}`", name.replace('`', "``")),
            Dialect::SqlServer => format!("[{}]", name.replace(']', "]]")),
            _ => format!("\"{}\"", name.replace('"', "\"\"")),
        }
    }

    /// Quotes `name` only when [`needs_quote`](Dialect::needs_quote) says it is required.
    pub fn ident(self, name: &str) -> String {
        if self.needs_quote(name) {
            self.quote(name)
        } else {
            name.to_string()
        }
    }

    /// Renders `s` as a quoted SQL string literal.
    ///
    /// Single quotes are doubled. MySQL also doubles backslashes because it treats them
    /// as escapes by default, and SQL Server prefixes `N` to keep Unicode text intact.
    pub fn string_literal(self, s: &str) -> String {
        let mut v = s.replace('\'', "''");
        if self == Dialect::MySql {
            v = v.replace('\\', "\\\\");
        }
        let n = if self == Dialect::SqlServer { "N" } else { "" };
        format!("{n}'{v}'")
    }
}

#[cfg(test)]
mod tests;
