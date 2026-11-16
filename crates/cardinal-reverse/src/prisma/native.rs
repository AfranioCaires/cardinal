//! Prisma type, native-type and action names mapped to SQL.

use cardinal_sql::Dialect;

use super::syntax::Attr;

/// The Prisma scalar types the importer maps.
pub(super) const SCALARS: [&str; 9] = [
    "String", "Int", "BigInt", "Float", "Decimal", "Boolean", "DateTime", "Json", "Bytes",
];

/// SQL type of a Prisma scalar for the provider's dialect (PostgreSQL, MySQL and SQL Server have their own mapping; anything else gets generic types), using the types Prisma Migrate itself generates, such as `VARCHAR(191)` and `DECIMAL(65,30)` on MySQL. Unknown names are returned unchanged.
pub(super) fn scalar_type(ty: &str, dialect: Dialect) -> String {
    let pg = dialect == Dialect::PostgreSql;
    let my = dialect == Dialect::MySql;
    let ms = dialect == Dialect::SqlServer;
    match ty {
        "String" if my => "VARCHAR(191)",
        "String" if ms => "NVARCHAR(1000)",
        "String" => "TEXT",
        "Int" if pg => "INTEGER",
        "Int" if my || ms => "INT",
        "Int" => "INTEGER",
        "BigInt" => "BIGINT",
        "Float" if pg => "DOUBLE PRECISION",
        "Float" if my => "DOUBLE",
        "Float" if ms => "FLOAT",
        "Float" => "REAL",
        "Decimal" if ms => "DECIMAL(32,16)",
        "Decimal" if pg || my => "DECIMAL(65,30)",
        "Decimal" => "DECIMAL",
        "Boolean" if ms => "BIT",
        "Boolean" => "BOOLEAN",
        "DateTime" if pg => "TIMESTAMP(3)",
        "DateTime" if my => "DATETIME(3)",
        "DateTime" if ms => "DATETIME2",
        "DateTime" => "DATETIME",
        "Json" if pg => "JSONB",
        "Json" if ms => "NVARCHAR(MAX)",
        "Json" => "JSON",
        "Bytes" if pg => "BYTEA",
        "Bytes" if my => "LONGBLOB",
        "Bytes" if ms => "VARBINARY(MAX)",
        "Bytes" => "BLOB",
        other => other,
    }
    .to_string()
}

/// SQL type of a native attribute such as `@db.VarChar(50)`, giving `VARCHAR(50)`; unsigned variants become `INT UNSIGNED` and so on.
pub(super) fn native_type(attr: &Attr) -> String {
    let base = attr.name.trim_start_matches("db.");
    let up = match base {
        "DoublePrecision" => "DOUBLE PRECISION".to_string(),
        "UnsignedInt" => "INT UNSIGNED".to_string(),
        "UnsignedBigInt" => "BIGINT UNSIGNED".to_string(),
        "UnsignedSmallInt" => "SMALLINT UNSIGNED".to_string(),
        "UnsignedTinyInt" => "TINYINT UNSIGNED".to_string(),
        "UnsignedMediumInt" => "MEDIUMINT UNSIGNED".to_string(),
        other => other.to_uppercase(),
    };
    if attr.args.is_empty() {
        up
    } else {
        let args: Vec<String> = attr.args.iter().map(|x| x.value.clone()).collect();
        if let Some(rest) = up.strip_suffix(" UNSIGNED") {
            format!("{rest}({}) UNSIGNED", args.join(","))
        } else {
            format!("{up}({})", args.join(","))
        }
    }
}

/// SQL action for a Prisma `onDelete` / `onUpdate` value. `NoAction`, being the default, and anything unknown give an empty string.
pub(super) fn referential(text: &str) -> String {
    match text.trim() {
        "Cascade" => "CASCADE",
        "Restrict" => "RESTRICT",
        "NoAction" => "",
        "SetNull" => "SET NULL",
        "SetDefault" => "SET DEFAULT",
        _ => "",
    }
    .to_string()
}
