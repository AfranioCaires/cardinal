//! SQL DDL importer.
//!
//! [`import_sql`] splits the script into statements with `split` (which understands
//! quotes, comments, dollar quoting and SQL Server's `GO` batches and records each
//! statement's line), parses each with `sqlparser`, and folds the supported ones into a
//! [`Schema`] through `statements`. A statement that fails to parse or is not supported
//! becomes a warning and the rest of the script is still read. The first parse error is
//! kept so that a script with no usable tables can report why.

mod split;
mod statements;

use sqlparser::dialect::{
    Dialect, GenericDialect, MsSqlDialect, MySqlDialect, PostgreSqlDialect, SQLiteDialect,
};
use sqlparser::parser::Parser;

use crate::schema::{schema_to_imported, Schema};
use cardinal_i18n::tr;
use split::{keyword_of, split};
use statements::apply;

use crate::{Imported, ReverseError};

/// Dialect used to parse the script, which changes the quoting and syntax the parser accepts. `Generic` is the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SqlDialect {
    #[default]
    Generic,
    PostgreSql,
    MySql,
    SqlServer,
    Sqlite,
}

impl SqlDialect {
    /// Every dialect, in UI order.
    pub const ALL: [SqlDialect; 5] = [
        SqlDialect::Generic,
        SqlDialect::PostgreSql,
        SqlDialect::MySql,
        SqlDialect::SqlServer,
        SqlDialect::Sqlite,
    ];

    /// Name shown to the user; only `Generic` is translated.
    pub fn label(self) -> &'static str {
        match self {
            SqlDialect::Generic => tr!("reverse.dialect.generic"),
            SqlDialect::PostgreSql => "PostgreSQL",
            SqlDialect::MySql => "MySQL / MariaDB",
            SqlDialect::SqlServer => "SQL Server",
            SqlDialect::Sqlite => "SQLite",
        }
    }

    /// The `sqlparser` dialect that matches.
    fn parser(self) -> Box<dyn Dialect> {
        match self {
            SqlDialect::Generic => Box::new(GenericDialect {}),
            SqlDialect::PostgreSql => Box::new(PostgreSqlDialect {}),
            SqlDialect::MySql => Box::new(MySqlDialect {}),
            SqlDialect::SqlServer => Box::new(MsSqlDialect {}),
            SqlDialect::Sqlite => Box::new(SQLiteDialect {}),
        }
    }
}

/// Imports the tables defined in `text` as a logical diagram.
///
/// Returns [`ReverseError::NoTables`], or the first syntax error when there was one,
/// if the script defines no table. Warnings carry the 1-based line of the offending
/// statement; unsupported statements and `ALTER` operations are skipped with a warning.
pub fn import_sql(text: &str, dialect: SqlDialect) -> Result<Imported, ReverseError> {
    let (schema, mut warnings, first_error) = parse_schema(text, dialect);
    if schema.tables.is_empty() {
        return Err(first_error.unwrap_or(ReverseError::NoTables));
    }
    let mut imp = schema_to_imported(&schema);
    warnings.append(&mut imp.warnings);
    imp.warnings = warnings;
    Ok(imp)
}

/// Parses `text` into a [`Schema`] without building a diagram.
///
/// Returns the schema, the warnings and the first parse error, if any. Chunks that are
/// only comments are skipped silently. Line numbers in errors are shifted to be relative
/// to the whole script, not to the chunk.
pub(crate) fn parse_schema(
    text: &str,
    dialect: SqlDialect,
) -> (Schema, Vec<String>, Option<ReverseError>) {
    let dia = dialect.parser();
    let mut schema = Schema {
        name: tr!("reverse.imported_model").into(),
        tables: Vec::new(),
    };
    let mut warnings = Vec::new();
    let mut first_error = None;
    for chunk in split(text) {
        let code: String = chunk
            .text
            .lines()
            .filter(|l| !l.trim_start().starts_with("--"))
            .collect::<Vec<_>>()
            .join("\n");
        let code_trim = code.trim();
        if code_trim.is_empty()
            || (code_trim.starts_with("/*")
                && code_trim.ends_with("*/")
                && !code_trim[2..code_trim.len() - 2].contains("*/"))
        {
            continue;
        }
        let stmts = match Parser::parse_sql(dia.as_ref(), &chunk.text) {
            Ok(s) => s,
            Err(e) => {
                let msg = e.to_string();
                let msg = msg.trim_start_matches("sql parser error: ").to_string();
                let (line, msg) = match msg.find(" at Line: ") {
                    Some(p) => {
                        let rel: usize = msg[p + 10..]
                            .split(',')
                            .next()
                            .and_then(|n| n.trim().parse().ok())
                            .unwrap_or(1);
                        (chunk.line + rel - 1, msg[..p].to_string())
                    }
                    None => (chunk.line, msg),
                };
                warnings.push(tr!(
                    "reverse.ddl.unrecognized",
                    line = line,
                    keyword = keyword_of(&chunk.text),
                    msg = msg
                ));
                first_error.get_or_insert(ReverseError::Syntax { line, message: msg });
                continue;
            }
        };
        for st in stmts {
            apply(&mut schema, st, chunk.line, &mut warnings);
        }
    }
    (schema, warnings, first_error)
}

#[cfg(test)]
mod tests;
