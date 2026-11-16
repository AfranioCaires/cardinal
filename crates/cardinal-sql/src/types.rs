//! Neutral SQL types parsed from the free text of a field.
//!
//! A field's `data_type` is whatever the user typed (`varchar(30)`, `INT4`,
//! `datetime2`). [`SqlType::parse`] maps the many dialect spellings onto one enum,
//! keeping unrecognised text as [`SqlType::Unknown`] so that nothing is lost. Each
//! dialect then spells the type its own way (`render` sub-module), and `narrowing`
//! decides whether changing from one type to another can lose data.

mod narrowing;
mod render;

use cardinal_core::model::{Complement, Field};

/// A column type independent of any dialect.
///
/// `Serial` and `BigSerial` stand for auto-incrementing integers; [`SqlType::base`] and
/// [`SqlType::with_auto`] convert between them and the plain integers. `Missing` is an
/// empty type, which the generators report as an error, and `Unknown` carries text
/// that could not be understood and is emitted untouched.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SqlType {
    SmallInt,
    Integer,
    BigInt,
    Serial,
    BigSerial,
    /// Fixed-point number. Both parts are `None` when the user gave no arguments.
    Decimal {
        precision: Option<u32>,
        scale: Option<u32>,
    },
    Real,
    Double,
    Money,
    /// Fixed-length text; `None` means no length was given.
    Char(Option<u32>),
    /// Variable-length text; `None` means no length was given. `VARCHAR(MAX)` parses as [`SqlType::Text`].
    Varchar(Option<u32>),
    Text,
    Date,
    Time,
    Timestamp,
    /// Timestamp with time zone.
    TimestampTz,
    Boolean,
    Blob,
    Uuid,
    /// Original text, trimmed, of a type that could not be mapped.
    Unknown(String),
    Missing,
}

impl SqlType {
    /// Parses user text into a [`SqlType`], ignoring case and extra whitespace.
    ///
    /// Accepts the common spellings of PostgreSQL, MySQL, SQL Server, SQLite and Oracle
    /// (`INT4`, `NVARCHAR2`, `DATETIME2`, `BYTEA`, ...). Text that is empty yields
    /// [`SqlType::Missing`]; anything unrecognised, or with arguments the type does not
    /// take, yields [`SqlType::Unknown`]. `FLOAT(n)` is `Real` up to 24 bits and `Double`
    /// beyond, and `BIT` or `BIT(1)` is `Boolean`.
    pub fn parse(raw: &str) -> SqlType {
        let text = raw.trim();
        if text.is_empty() {
            return SqlType::Missing;
        }
        let unknown = || SqlType::Unknown(text.to_string());
        let up = text.to_uppercase();
        let (base, args, tail) = match up.find('(') {
            Some(open) => {
                let Some(close) = up[open..].find(')').map(|c| c + open) else {
                    return unknown();
                };
                let args: Vec<String> = up[open + 1..close]
                    .split(',')
                    .map(|a| a.trim().to_string())
                    .collect();
                (
                    up[..open].to_string(),
                    args,
                    up[close + 1..].trim().to_string(),
                )
            }
            None => (up.clone(), Vec::new(), String::new()),
        };
        let base = base.split_whitespace().collect::<Vec<_>>().join(" ");
        let base = if tail.is_empty() {
            base
        } else {
            format!("{base} {tail}")
        };
        let nums: Option<Vec<u32>> = args.iter().map(|a| a.parse::<u32>().ok()).collect();
        let n1 = |nums: &Option<Vec<u32>>| -> Result<Option<u32>, ()> {
            match nums.as_deref() {
                _ if args.is_empty() => Ok(None),
                Some([value]) => Ok(Some(*value)),
                _ => Err(()),
            }
        };
        let is_max = args.len() == 1 && args[0] == "MAX";
        let sql_type = match base.as_str() {
            "SMALLINT" | "INT2" | "TINYINT" => SqlType::SmallInt,
            "INT" | "INTEGER" | "INT4" | "MEDIUMINT" => SqlType::Integer,
            "BIGINT" | "INT8" => SqlType::BigInt,
            "SERIAL" | "SERIAL4" | "SMALLSERIAL" | "SERIAL2" => SqlType::Serial,
            "BIGSERIAL" | "SERIAL8" => SqlType::BigSerial,
            "DECIMAL" | "NUMERIC" | "DEC" | "NUMBER" => match nums.as_deref() {
                _ if args.is_empty() => SqlType::Decimal {
                    precision: None,
                    scale: None,
                },
                Some([precision]) => SqlType::Decimal {
                    precision: Some(*precision),
                    scale: None,
                },
                Some([precision, scale]) => SqlType::Decimal {
                    precision: Some(*precision),
                    scale: Some(*scale),
                },
                _ => return unknown(),
            },
            "REAL" | "FLOAT4" | "BINARY_FLOAT" => SqlType::Real,
            "FLOAT" => match n1(&nums) {
                Ok(Some(precision)) if precision <= 24 => SqlType::Real,
                Ok(_) => SqlType::Double,
                Err(()) => return unknown(),
            },
            "DOUBLE" | "DOUBLE PRECISION" | "FLOAT8" | "BINARY_DOUBLE" => SqlType::Double,
            "MONEY" | "SMALLMONEY" => SqlType::Money,
            "CHAR" | "CHARACTER" | "NCHAR" => match n1(&nums) {
                Ok(length) => SqlType::Char(length),
                Err(()) => return unknown(),
            },
            "VARCHAR" | "CHARACTER VARYING" | "CHAR VARYING" | "NVARCHAR" | "VARCHAR2"
            | "NVARCHAR2" => {
                if is_max {
                    SqlType::Text
                } else {
                    match n1(&nums) {
                        Ok(length) => SqlType::Varchar(length),
                        Err(()) => return unknown(),
                    }
                }
            }
            "TEXT" | "CLOB" | "NCLOB" | "LONGTEXT" | "MEDIUMTEXT" | "TINYTEXT" | "NTEXT"
            | "STRING" => SqlType::Text,
            "DATE" => SqlType::Date,
            "TIME" | "TIME WITHOUT TIME ZONE" => SqlType::Time,
            "DATETIME"
            | "DATETIME2"
            | "SMALLDATETIME"
            | "TIMESTAMP"
            | "TIMESTAMP WITHOUT TIME ZONE" => SqlType::Timestamp,
            "TIMESTAMPTZ" | "TIMESTAMP WITH TIME ZONE" | "DATETIMEOFFSET" => SqlType::TimestampTz,
            "BOOLEAN" | "BOOL" => SqlType::Boolean,
            "BIT" if matches!(n1(&nums), Ok(None) | Ok(Some(1))) => SqlType::Boolean,
            "BLOB" | "BYTEA" | "LONGBLOB" | "MEDIUMBLOB" | "TINYBLOB" | "VARBINARY" | "BINARY"
            | "IMAGE" | "RAW" | "LONG RAW" => SqlType::Blob,
            "UUID" | "UNIQUEIDENTIFIER" | "GUID" => SqlType::Uuid,
            _ => return unknown(),
        };
        let takes_args = matches!(
            sql_type,
            SqlType::Decimal { .. }
                | SqlType::Char(_)
                | SqlType::Varchar(_)
                | SqlType::Real
                | SqlType::Double
                | SqlType::Text
                | SqlType::Boolean
                | SqlType::Blob
        ) || matches!(
            sql_type,
            SqlType::SmallInt
                | SqlType::Integer
                | SqlType::BigInt
                | SqlType::Timestamp
                | SqlType::Time
        );
        if !args.is_empty() && !takes_args {
            return unknown();
        }
        sql_type
    }

    /// Dialect-independent type of `field`, with an auto-increment clause in its complement folded into the type.
    pub fn of(field: &Field) -> SqlType {
        let sql_type = SqlType::parse(&field.data_type);
        if Complement::parse(&field.complement).auto_increment {
            sql_type.with_auto()
        } else {
            sql_type
        }
    }

    /// Whether the type is an auto-incrementing integer (`Serial` or `BigSerial`).
    pub fn is_auto(&self) -> bool {
        matches!(self, SqlType::Serial | SqlType::BigSerial)
    }

    /// The plain type under an auto-incrementing one (`Serial` gives `Integer`); other types are returned unchanged.
    pub fn base(&self) -> SqlType {
        match self {
            SqlType::Serial => SqlType::Integer,
            SqlType::BigSerial => SqlType::BigInt,
            t => t.clone(),
        }
    }

    /// The auto-incrementing form of an integer type; types that cannot auto-increment are returned unchanged.
    pub fn with_auto(&self) -> SqlType {
        match self {
            SqlType::SmallInt | SqlType::Integer => SqlType::Serial,
            SqlType::BigInt => SqlType::BigSerial,
            t => t.clone(),
        }
    }

    /// Whether a foreign key column of this type may reference a column of type `other`.
    ///
    /// Auto-incrementing types compare as their base integers, so `SERIAL` and `INTEGER`
    /// match. Unknown types match when their text is equal ignoring case.
    pub fn fk_compatible(&self, other: &SqlType) -> bool {
        match (self.base(), other.base()) {
            (SqlType::Unknown(a), SqlType::Unknown(b)) => a.eq_ignore_ascii_case(&b),
            (a, b) => a == b,
        }
    }
}

#[cfg(test)]
mod tests;
