//! SQL DDL importer.
//!
//! [`import_sql`] splits the script into statements with `split` (which understands
//! quotes, comments, dollar quoting and SQL Server's `GO` batches and records each
//! statement's line), parses each with `sqlparser`, and folds the supported ones into a
//! [`Schema`] through `statements`. A statement that fails to parse or is not supported
//! becomes a warning and the rest of the script is still read. The first parse error is
//! kept so that a script with no usable tables can report why.

mod changes;
mod split;
mod statements;

use cardinal_sql::Dialect;
use sqlparser::dialect::{
    GenericDialect, MsSqlDialect, MySqlDialect, PostgreSqlDialect, SQLiteDialect,
};
use sqlparser::parser::Parser;

use crate::schema::{schema_to_imported, Schema};
use cardinal_i18n::tr;
use split::{keyword_of, split};
use statements::apply;

use crate::{Imported, ReverseError};

/// The `sqlparser` dialect that reads scripts written for `dialect`. Oracle has none of its own and is read as generic
/// SQL.
fn parser(dialect: Dialect) -> Box<dyn sqlparser::dialect::Dialect> {
    match dialect {
        Dialect::Generic | Dialect::Oracle => Box::new(GenericDialect {}),
        Dialect::PostgreSql => Box::new(PostgreSqlDialect {}),
        Dialect::MySql => Box::new(MySqlDialect {}),
        Dialect::SqlServer => Box::new(MsSqlDialect {}),
        Dialect::Sqlite => Box::new(SQLiteDialect {}),
    }
}

/// Imports the tables defined in `text` as a logical diagram.
///
/// Returns [`ReverseError::NoTables`], or the first syntax error when there was one,
/// if the script defines no table. Warnings carry the 1-based line of the offending
/// statement; unsupported statements and `ALTER` operations are skipped with a warning.
pub fn import_sql(text: &str, dialect: Dialect) -> Result<Imported, ReverseError> {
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
    dialect: Dialect,
) -> (Schema, Vec<String>, Option<ReverseError>) {
    let mut schema = Schema {
        name: tr!("reverse.imported_model").into(),
        tables: Vec::new(),
    };
    let mut warnings = Vec::new();
    let first_error = read_script(&mut schema, text, dialect, &mut warnings);
    (schema, warnings, first_error)
}

/// Folds the statements of `text` into `schema`, which may already hold the tables of earlier scripts, and returns the
/// first parse error.
pub(crate) fn read_script(
    schema: &mut Schema,
    text: &str,
    dialect: Dialect,
    warnings: &mut Vec<String>,
) -> Option<ReverseError> {
    let dia = parser(dialect);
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
            Ok(parsed) => parsed,
            Err(error) => {
                let msg = error.to_string();
                let msg = msg.trim_start_matches("sql parser error: ").to_string();
                let (line, msg) = match msg.find(" at Line: ") {
                    Some(offset) => {
                        let rel: usize = msg[offset + 10..]
                            .split(',')
                            .next()
                            .and_then(|n| n.trim().parse().ok())
                            .unwrap_or(1);
                        (chunk.line + rel - 1, msg[..offset].to_string())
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
            apply(schema, st, chunk.line, warnings);
        }
    }
    first_error
}

#[cfg(test)]
mod tests;
