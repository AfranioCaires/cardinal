//! MySQL and MariaDB catalogue reader, over `information_schema`.

use super::*;
use mysql::prelude::Queryable;
use mysql::{Conn, OptsBuilder, Row, Value};

const TABLES: &str = "SELECT TABLE_NAME, TABLE_COMMENT FROM information_schema.TABLES
    WHERE TABLE_SCHEMA = ? AND TABLE_TYPE = 'BASE TABLE' ORDER BY TABLE_NAME";

const COLUMNS: &str = "SELECT TABLE_NAME, COLUMN_NAME, COLUMN_TYPE, IS_NULLABLE, COLUMN_DEFAULT, EXTRA, COLUMN_COMMENT, ORDINAL_POSITION
    FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = ? ORDER BY TABLE_NAME, ORDINAL_POSITION";

const CONSTRAINTS: &str = "SELECT k.TABLE_NAME, k.CONSTRAINT_NAME, t.CONSTRAINT_TYPE, k.COLUMN_NAME, k.ORDINAL_POSITION,
        k.REFERENCED_TABLE_NAME, k.REFERENCED_COLUMN_NAME, r.DELETE_RULE, r.UPDATE_RULE
    FROM information_schema.KEY_COLUMN_USAGE k
    JOIN information_schema.TABLE_CONSTRAINTS t
      ON t.CONSTRAINT_SCHEMA = k.CONSTRAINT_SCHEMA AND t.TABLE_NAME = k.TABLE_NAME AND t.CONSTRAINT_NAME = k.CONSTRAINT_NAME
    LEFT JOIN information_schema.REFERENTIAL_CONSTRAINTS r
      ON r.CONSTRAINT_SCHEMA = k.CONSTRAINT_SCHEMA AND r.CONSTRAINT_NAME = k.CONSTRAINT_NAME AND r.TABLE_NAME = k.TABLE_NAME
    WHERE k.TABLE_SCHEMA = ? AND t.CONSTRAINT_TYPE IN ('PRIMARY KEY', 'UNIQUE', 'FOREIGN KEY')
    ORDER BY k.TABLE_NAME, k.CONSTRAINT_NAME, k.ORDINAL_POSITION";

fn s(row: &Row, i: usize) -> Option<String> {
    match row.as_ref(i)? {
        Value::NULL => None,
        Value::Bytes(bytes) => Some(String::from_utf8_lossy(bytes).into_owned()),
        Value::Int(v) => Some(v.to_string()),
        Value::UInt(v) => Some(v.to_string()),
        v => Some(format!("{v:?}")),
    }
}
fn st(row: &Row, i: usize) -> String {
    s(row, i).unwrap_or_default()
}
fn int(row: &Row, i: usize) -> i64 {
    s(row, i).and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Quotes a literal default that `information_schema` reports bare.
///
/// MySQL 8 reports literal defaults unquoted while MariaDB quotes them. Text, date and binary
/// types get quotes (unless already quoted, an expression such as `CURRENT_TIMESTAMP`, or
/// flagged `DEFAULT_GENERATED`); numbers are left as they are.
pub(crate) fn quote_default(value: &str, data_type: &str, extra: &str) -> String {
    let ty = data_type.to_ascii_lowercase();
    let textual = [
        "char",
        "varchar",
        "text",
        "tinytext",
        "mediumtext",
        "longtext",
        "enum",
        "set",
        "date",
        "time",
        "datetime",
        "timestamp",
        "year",
        "binary",
        "varbinary",
    ]
    .iter()
    .any(|t| ty == *t || ty.starts_with(&format!("{t}(")));
    if textual
        && !extra.to_ascii_uppercase().contains("DEFAULT_GENERATED")
        && !value.starts_with('\'')
        && !value.to_ascii_uppercase().starts_with("CURRENT_TIMESTAMP")
    {
        format!("'{}'", value.replace('\'', "''"))
    } else {
        value.to_string()
    }
}

fn map_err(connect_params: &ConnectParams, error: mysql::Error) -> ReverseError {
    match &error {
        mysql::Error::MySqlError(m) if m.code == 1045 || m.code == 1044 => ReverseError::Auth {
            user: connect_params.user.clone(),
        },
        mysql::Error::MySqlError(m) if m.code == 1049 => {
            ReverseError::NoDatabase(connect_params.database.clone())
        }
        mysql::Error::MySqlError(_) => ReverseError::Query(error.to_string()),
        _ => ReverseError::Connect {
            host: connect_params.host().to_string(),
            port: connect_params.port(),
            detail: error.to_string(),
        },
    }
}

/// Reads tables, columns and key constraints of the connected database.
///
/// The `DEFAULT_GENERATED` marker is removed from the extra clauses of columns.
pub fn read(connect_params: &ConnectParams) -> Result<Schema, ReverseError> {
    let opts = OptsBuilder::new()
        .ip_or_hostname(Some(connect_params.host().to_string()))
        .tcp_port(connect_params.port())
        .user(Some(connect_params.user.clone()))
        .pass(Some(connect_params.password.clone()))
        .db_name(Some(connect_params.database.clone()))
        .tcp_connect_timeout(Some(connect_params.timeout()));
    let mut conn = Conn::new(opts).map_err(|e| map_err(connect_params, e))?;
    let db = connect_params.database.clone();
    let mut query = |sql: &str| -> Result<Vec<Row>, ReverseError> {
        conn.exec(sql, (db.clone(),))
            .map_err(|e| ReverseError::Query(e.to_string()))
    };
    let tables: Vec<TableRow> = query(TABLES)?
        .iter()
        .map(|r| TableRow {
            name: st(r, 0),
            comment: st(r, 1),
        })
        .collect();
    let columns: Vec<ColumnRow> = query(COLUMNS)?
        .iter()
        .map(|r| {
            let extra = st(r, 5);
            let data_type = st(r, 2);
            ColumnRow {
                table: st(r, 0),
                name: st(r, 1),
                default: s(r, 4).map(|d| quote_default(&d, &data_type, &extra)),
                data_type,
                nullable: st(r, 3).eq_ignore_ascii_case("YES"),
                extra: extra
                    .split_whitespace()
                    .filter(|w| !w.eq_ignore_ascii_case("DEFAULT_GENERATED"))
                    .collect::<Vec<_>>()
                    .join(" "),
                comment: st(r, 6),
                position: int(r, 7),
            }
        })
        .collect();
    let constraints: Vec<ConstraintRow> = query(CONSTRAINTS)?
        .iter()
        .map(|r| ConstraintRow {
            table: st(r, 0),
            name: st(r, 1),
            kind: match st(r, 2).as_str() {
                "PRIMARY KEY" => KeyKind::Primary,
                "UNIQUE" => KeyKind::Unique,
                _ => KeyKind::Foreign,
            },
            column: st(r, 3),
            position: int(r, 4),
            ref_table: s(r, 5),
            ref_column: s(r, 6),
            on_delete: st(r, 7),
            on_update: st(r, 8),
        })
        .collect();
    Ok(schema_from_rows(
        &connect_params.database,
        &tables,
        &columns,
        &constraints,
    ))
}
