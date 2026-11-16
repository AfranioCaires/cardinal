//! SQL dialects and their identifier rules.
//!
//! [`Dialect`] is the switch every renderer in this crate matches on. This module
//! owns the parts that depend only on the dialect: how identifiers are quoted,
//! which words are reserved (lists in the private `reserved` module), how string
//! literals are escaped and how PostgreSQL names keys nobody named. Type spelling lives
//! in the `types` module and statement layout in the renderers.

mod reserved;

use reserved::{COMMON, MSSQL, MYSQL, ORACLE, PG, SQLITE, WIDELY};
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
    pub fn from_name(text: &str) -> Option<Dialect> {
        Self::ALL
            .into_iter()
            .find(|d| d.name().eq_ignore_ascii_case(text.trim()))
    }

    /// Whether `name` must be quoted to be a valid identifier.
    ///
    /// True for the empty string, names that do not match `[letter_][letter digit _]*`,
    /// and reserved words. `Generic` never quotes.
    pub fn needs_quote(self, name: &str) -> bool {
        if self == Dialect::Generic {
            return false;
        }
        !plain_identifier(name, false) || self.is_reserved(name)
    }

    /// Whether `word` (compared ignoring case) is a reserved word in this dialect.
    ///
    /// The lists are conservative: they include words that some versions of the
    /// product merely warn about, so that generated names stay portable. `Generic` has no reserved words.
    pub fn is_reserved(self, word: &str) -> bool {
        let text = word.to_ascii_uppercase();
        let extra: &[&str] = match self {
            Dialect::Generic => return false,
            Dialect::PostgreSql => PG,
            Dialect::MySql => MYSQL,
            Dialect::SqlServer => MSSQL,
            Dialect::Sqlite => SQLITE,
            Dialect::Oracle => ORACLE,
        };
        COMMON.contains(&text.as_str()) || extra.contains(&text.as_str())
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

    /// Renders `value` as a quoted SQL string literal.
    ///
    /// Single quotes are doubled. MySQL also doubles backslashes because it treats them
    /// as escapes by default, and SQL Server prefixes `N` to keep Unicode text intact.
    pub fn string_literal(self, value: &str) -> String {
        let mut v = value.replace('\'', "''");
        if self == Dialect::MySql {
            v = v.replace('\\', "\\\\");
        }
        let text = if self == Dialect::SqlServer { "N" } else { "" };
        format!("{text}'{v}'")
    }
}

/// Whether `name` is a letter or `_` followed by letters, digits and `_`; with `ascii`, only ASCII ones count.
fn plain_identifier(name: &str, ascii: bool) -> bool {
    let letter = |c: char| [c.is_alphabetic(), c.is_ascii_alphabetic()][ascii as usize];
    let digit = |c: char| [c.is_numeric(), c.is_ascii_digit()][ascii as usize];
    let mut chars = name.chars();
    chars.next().is_some_and(|c| letter(c) || c == '_')
        && chars.all(|c| letter(c) || digit(c) || c == '_')
}

/// Whether `word` (compared ignoring case) is reserved in every supported dialect, which makes it a poor name
/// for anything that may become a table or column.
pub fn reserved_everywhere(word: &str) -> bool {
    COMMON.contains(&word.to_ascii_uppercase().as_str())
}

/// Whether `word` (compared ignoring case) is reserved in every supported dialect or is one of the type names, date
/// parts and keywords several dialects reserve, which makes it a poor name for a table or column even where it works.
///
/// # Examples
///
/// ```
/// assert!(cardinal_sql::reserved_widely("order"));
/// assert!(cardinal_sql::reserved_widely("Year"));
/// assert!(!cardinal_sql::reserved_widely("customer"));
/// ```
pub fn reserved_widely(word: &str) -> bool {
    let text = word.to_ascii_uppercase();
    COMMON.contains(&text.as_str()) || WIDELY.binary_search(&text.as_str()).is_ok()
}

/// Whether `name` is a plain identifier every dialect accepts without quoting: ASCII letters, digits and `_`,
/// not starting with a digit. Stricter than [`Dialect::needs_quote`], which accepts any Unicode letter.
///
/// # Examples
///
/// ```
/// use cardinal_sql::is_portable;
///
/// assert!(is_portable("birth_date"));
/// assert!(!is_portable("birth date"));
/// assert!(!is_portable("Employé"));
/// ```
pub fn is_portable(name: &str) -> bool {
    plain_identifier(name.trim(), true)
}

/// The name PostgreSQL gives a key created without one: `<table>_pkey` for a primary key, `<table>_<columns>_key`
/// for a unique key and `<table>_<columns>_fkey` for a foreign key.
///
/// Names are joined as given; PostgreSQL itself folds unquoted names to lower case first and truncates the result
/// to 63 bytes.
pub fn postgres_key_name(
    table: &str,
    kind: cardinal_core::model::ConstraintKind,
    columns: &[&str],
) -> String {
    use cardinal_core::model::ConstraintKind;
    match kind {
        ConstraintKind::PrimaryKey => format!("{table}_pkey"),
        ConstraintKind::Unique => format!("{table}_{}_key", columns.join("_")),
        ConstraintKind::ForeignKey => format!("{table}_{}_fkey", columns.join("_")),
    }
}

#[cfg(test)]
mod tests;
