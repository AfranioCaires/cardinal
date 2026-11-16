use super::*;

#[test]
fn mysql_defaults_are_quoted_like_sql() {
    assert_eq!(my::quote_default("abc", "varchar(10)", ""), "'abc'");
    assert_eq!(my::quote_default("1.00", "decimal(10,2)", ""), "1.00");
    assert_eq!(
        my::quote_default("CURRENT_TIMESTAMP", "datetime", "DEFAULT_GENERATED"),
        "CURRENT_TIMESTAMP"
    );
    assert_eq!(my::quote_default("'x'", "text", ""), "'x'");
}

#[test]
fn pg_default_key_names_are_dropped_but_foreign_key_names_kept() {
    use crate::schema::*;
    let mut schema = Schema {
        name: "x".into(),
        tables: vec![SchemaTable {
            name: "t".into(),
            primary_key: Some(KeyDef {
                name: "t_pkey".into(),
                columns: vec!["id".into()],
            }),
            uniques: vec![
                KeyDef {
                    name: "t_a_b_key".into(),
                    columns: vec!["a".into(), "b".into()],
                },
                KeyDef {
                    name: "custom".into(),
                    columns: vec!["c".into()],
                },
            ],
            foreign_keys: vec![ForeignKeyDef {
                name: "t_p_fkey".into(),
                columns: vec!["p".into()],
                ..Default::default()
            }],
            ..Default::default()
        }],
    };
    pg::drop_default_names(&mut schema);
    let schema_table = &schema.tables[0];
    assert_eq!(schema_table.primary_key.as_ref().unwrap().name, "");
    assert_eq!(
        (
            schema_table.uniques[0].name.as_str(),
            schema_table.uniques[1].name.as_str()
        ),
        ("", "custom")
    );
    assert_eq!(schema_table.foreign_keys[0].name, "t_p_fkey");
}

#[test]
fn unreachable_server_gives_connect_error() {
    let postgres_params = ConnectParams {
        backend: Backend::PostgreSql,
        host: "127.0.0.1".into(),
        port: Some(1),
        user: "u".into(),
        database: "d".into(),
        timeout_secs: Some(2),
        ..Default::default()
    };
    let reverse_error = read_schema(&postgres_params).unwrap_err();
    assert!(
        matches!(reverse_error, ReverseError::Connect { .. }),
        "{reverse_error:?}"
    );
    assert!(reverse_error.to_string().starts_with("Could not connect"));
    let connect_params = ConnectParams {
        backend: Backend::MySql,
        ..postgres_params
    };
    assert!(matches!(
        read_schema(&connect_params).unwrap_err(),
        ReverseError::Connect { .. }
    ));
}
