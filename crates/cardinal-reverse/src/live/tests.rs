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
fn pg_default_constraint_names_are_dropped() {
    use crate::schema::*;
    let mut s = Schema {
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
    pg::drop_default_names(&mut s);
    let t = &s.tables[0];
    assert_eq!(t.primary_key.as_ref().unwrap().name, "");
    assert_eq!(
        (t.uniques[0].name.as_str(), t.uniques[1].name.as_str()),
        ("", "custom")
    );
    assert_eq!(t.foreign_keys[0].name, "");
}

#[test]
fn pg_action_codes() {
    assert_eq!(pg::action_code("c"), "CASCADE");
    assert_eq!(pg::action_code("a"), "");
}

#[test]
fn unreachable_server_gives_connect_error() {
    let p = ConnectParams {
        backend: Backend::PostgreSql,
        host: "127.0.0.1".into(),
        port: Some(1),
        user: "u".into(),
        database: "d".into(),
        timeout_secs: Some(2),
        ..Default::default()
    };
    let e = read_schema(&p).unwrap_err();
    assert!(matches!(e, ReverseError::Connect { .. }), "{e:?}");
    assert!(e.to_string().starts_with("Could not connect"));
    let p = ConnectParams {
        backend: Backend::MySql,
        ..p
    };
    assert!(matches!(
        read_schema(&p).unwrap_err(),
        ReverseError::Connect { .. }
    ));
    let p = ConnectParams {
        backend: Backend::SqlServer,
        ..p
    };
    assert!(matches!(
        read_schema(&p).unwrap_err(),
        ReverseError::Unsupported(_)
    ));
}
