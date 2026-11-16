use super::*;

#[test]
fn names_and_labels() {
    for dialect in Dialect::ALL {
        assert_eq!(Dialect::from_name(dialect.name()), Some(dialect));
        assert!(!dialect.label().is_empty());
    }
    assert_eq!(
        serde_json::to_string(&Dialect::SqlServer).unwrap(),
        "\"sql_server\""
    );
    assert_eq!(
        serde_json::from_str::<Dialect>("\"postgresql\"").unwrap(),
        Dialect::PostgreSql
    );
}

#[test]
fn quoting() {
    assert_eq!(Dialect::PostgreSql.ident("Customer"), "Customer");
    assert_eq!(Dialect::PostgreSql.ident("Employee"), "Employee");
    assert_eq!(Dialect::PostgreSql.ident("order"), "\"order\"");
    assert_eq!(Dialect::MySql.ident("Full Name"), "`Full Name`");
    assert_eq!(Dialect::SqlServer.ident("User"), "[User]");
    assert_eq!(Dialect::SqlServer.ident("a]b"), "[a]]b]");
    assert_eq!(Dialect::Oracle.ident("Date"), "\"Date\"");
    assert_eq!(Dialect::PostgreSql.ident("Date"), "Date");
    assert_eq!(Dialect::Sqlite.ident("1a"), "\"1a\"");
    assert_eq!(Dialect::MySql.ident("key"), "`key`");
    assert_eq!(Dialect::Generic.ident("Full Name"), "Full Name");
    assert_eq!(Dialect::PostgreSql.ident("a\"b"), "\"a\"\"b\"");
}

#[test]
fn literals() {
    assert_eq!(Dialect::PostgreSql.string_literal("o'brien"), "'o''brien'");
    assert_eq!(Dialect::MySql.string_literal("a\\b"), "'a\\\\b'");
    assert_eq!(Dialect::SqlServer.string_literal("x"), "N'x'");
}

#[test]
fn widely_reserved_list_is_sorted() {
    let mut v = super::reserved::WIDELY.to_vec();
    v.sort_unstable();
    assert_eq!(v, super::reserved::WIDELY);
    assert!(crate::reserved_widely("TIMESTAMP"));
    assert!(crate::reserved_widely("select"));
}
