//! Guessing the SQL dialect of a script.

use cardinal_sql::Dialect;

const DIALECT_HINTS: &[(Dialect, &[&str])] = &[
    (Dialect::MySql, &["AUTO_INCREMENT", "ENGINE=", "`"]),
    (Dialect::SqlServer, &["IDENTITY(", "\nGO", "["]),
    (Dialect::PostgreSql, &["SERIAL", "::", "COMMENT ON"]),
    (Dialect::Sqlite, &["AUTOINCREMENT"]),
];

/// The dialect whose spellings `text` uses, generic SQL when none shows.
pub fn sniff_dialect(text: &str) -> Dialect {
    let upper = text.to_uppercase();
    DIALECT_HINTS
        .iter()
        .find(|(_, hints)| hints.iter().any(|hint| upper.contains(hint)))
        .map_or(Dialect::Generic, |(dialect, _)| *dialect)
}
