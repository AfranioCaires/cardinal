//! Maps SQL column types to Prisma scalar types and native `@db` types.

pub(super) use super::PrismaProvider;

/// A Prisma scalar type with the optional native database type.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PType {
    /// Prisma scalar: `String`, `Int`, `BigInt`, `Float`, `Decimal`, `Boolean`, `DateTime`, `Json` or `Bytes`.
    pub(super) base: &'static str,
    /// Argument of `@db.`, such as `VarChar(80)`. Always `None` on SQLite.
    pub(super) native: Option<String>,
    /// True when the source type was not recognized and fell back to `String`.
    pub(super) unknown: bool,
    /// True for `SERIAL`-like types, which imply `autoincrement()`.
    pub(super) serial: bool,
}

/// Numeric arguments inside the first parentheses, such as `[10, 2]` for `DECIMAL(10,2)`. Non-numbers are skipped.
pub(super) fn args(text: &str) -> Vec<u32> {
    match (text.find('('), text.rfind(')')) {
        (Some(open), Some(close)) if close > open => text[open + 1..close]
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect(),
        _ => Vec::new(),
    }
}

/// Largest length a character column may declare on the provider flagged by `ms` (SQL Server) or `my` (MySQL); anything else is treated as PostgreSQL-like.
fn char_limit(ms: bool, my: bool, national: bool, var: bool) -> u32 {
    if ms {
        return if national { 4000 } else { 8000 };
    }
    if my {
        return if var { 65535 } else { 255 };
    }
    10_485_760
}

/// Maps a SQL type name to a [`PType`] for `prisma_provider`.
///
/// Matching is case-insensitive and covers common spellings across PostgreSQL, MySQL, SQL Server and Oracle. Lengths are clamped to what the provider allows.
/// `NUMBER(p)` and `NUMBER(p,0)` with `p <= 9` map to `Int`; other `NUMBER`s are `Decimal`.
pub(super) fn map_type(raw: &str, prisma_provider: PrismaProvider) -> PType {
    let up = raw.trim().to_uppercase();
    let base_word: String = up
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == ' ')
        .collect::<String>()
        .trim()
        .to_string();
    let arguments = args(&up);
    let prisma_type = |base: &'static str, native: Option<String>| PType {
        base,
        native: native.filter(|_| prisma_provider.native()),
        unknown: false,
        serial: false,
    };
    let pg = prisma_provider == PrismaProvider::Postgresql;
    let ms = prisma_provider == PrismaProvider::Sqlserver;
    let my = prisma_provider == PrismaProvider::Mysql;
    let text = base_word.as_str();
    match text {
        "" => PType {
            base: "String",
            native: None,
            unknown: !raw.trim().is_empty(),
            serial: false,
        },
        "INT" | "INTEGER" | "INT4" | "MEDIUMINT" | "NUMBER"
            if text != "NUMBER"
                || (arguments.len() == 1 && arguments[0] <= 9)
                || (arguments.len() == 2 && arguments[1] == 0 && arguments[0] <= 9) =>
        {
            prisma_type("Int", None)
        }
        "SMALLINT" | "INT2" => prisma_type("Int", Some("SmallInt".into())),
        "TINYINT" => prisma_type("Int", Some(if pg { "SmallInt" } else { "TinyInt" }.into())),
        "BIGINT" | "INT8" => prisma_type("BigInt", None),
        "SERIAL" | "SERIAL4" => PType {
            serial: true,
            ..prisma_type("Int", None)
        },
        "BIGSERIAL" | "SERIAL8" => PType {
            serial: true,
            ..prisma_type("BigInt", None)
        },
        "SMALLSERIAL" | "SERIAL2" => PType {
            serial: true,
            ..prisma_type("Int", Some("SmallInt".into()))
        },
        "BOOLEAN" | "BOOL" | "BIT" => prisma_type("Boolean", None),
        "DATE" => prisma_type("DateTime", Some("Date".into())),
        "TIME" => prisma_type("DateTime", Some("Time".into())),
        "DATETIME"
        | "DATETIME2"
        | "TIMESTAMP"
        | "TIMESTAMPTZ"
        | "SMALLDATETIME"
        | "TIMESTAMP WITH TIME ZONE"
        | "TIMESTAMP WITHOUT TIME ZONE" => prisma_type("DateTime", None),
        "FLOAT" | "DOUBLE" | "DOUBLE PRECISION" | "FLOAT8" | "BINARY_DOUBLE" => {
            prisma_type("Float", None)
        }
        "REAL" | "FLOAT4" | "BINARY_FLOAT" => {
            prisma_type("Float", if pg || ms { Some("Real".into()) } else { None })
        }
        "DECIMAL" | "NUMERIC" | "NUMBER" | "DEC" | "MONEY" | "SMALLMONEY" => {
            let native = match arguments.as_slice() {
                [precision, scale] => Some(format!(
                    "Decimal({}, {})",
                    (*precision).clamp(1, 38),
                    (*scale).min((*precision).clamp(1, 38))
                )),
                [precision] => Some(format!("Decimal({}, 0)", (*precision).clamp(1, 38))),
                _ => None,
            };
            prisma_type("Decimal", native)
        }
        "BLOB" | "LONGBLOB" | "MEDIUMBLOB" | "TINYBLOB" | "BYTEA" | "BINARY" | "VARBINARY"
        | "IMAGE" | "RAW" | "LONG RAW" => prisma_type("Bytes", None),
        "TEXT" | "CLOB" | "NCLOB" | "LONGTEXT" | "MEDIUMTEXT" | "TINYTEXT" | "NTEXT" | "STRING" => {
            prisma_type("String", if pg || my { Some("Text".into()) } else { None })
        }
        "UUID" | "UNIQUEIDENTIFIER" => prisma_type(
            "String",
            pg.then(|| "Uuid".to_string())
                .or_else(|| ms.then(|| "UniqueIdentifier".to_string())),
        ),
        "JSON" | "JSONB" => prisma_type(
            if prisma_provider == PrismaProvider::Sqlite || ms {
                "String"
            } else {
                "Json"
            },
            None,
        ),
        _ if text.contains("CHAR") => {
            let length = arguments.first().copied();
            let national = text.starts_with('N');
            let var = text.contains("VAR") || text.contains("VACHAR") || text.contains("VARYING");
            let native = length.map(|length| {
                let length = length.clamp(1, char_limit(ms, my, national, var));
                let prefix = if national && ms { "N" } else { "" };
                let width = if var { "Var" } else { "" };
                format!("{prefix}{width}Char({length})")
            });
            prisma_type("String", native)
        }
        _ => PType {
            base: "String",
            native: None,
            unknown: true,
            serial: false,
        },
    }
}
