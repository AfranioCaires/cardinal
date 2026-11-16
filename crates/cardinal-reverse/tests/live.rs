#![cfg(feature = "native")]
// Integration tests may unwrap like unit tests; clippy only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use cardinal_core::*;
use cardinal_reverse::live::{import_live, read_schema, Backend, ConnectParams};
use cardinal_reverse::ReverseError;

const DDL_PG: &str = "
    DROP TABLE IF EXISTS item, purchase, customer CASCADE;
    CREATE TABLE customer (id serial PRIMARY KEY, email varchar(80) NOT NULL UNIQUE, name text);
    COMMENT ON TABLE customer IS 'Shop customers';
    COMMENT ON COLUMN customer.email IS 'Contact e-mail';
    CREATE TABLE purchase (number int PRIMARY KEY, customer_id int REFERENCES customer(id) ON DELETE SET NULL, created timestamp DEFAULT now());
    CREATE TABLE item (purchase int NOT NULL, line int NOT NULL, qty numeric(10,2) NOT NULL DEFAULT 1,
        CONSTRAINT item_pk PRIMARY KEY (purchase, line),
        CONSTRAINT item_purchase_fk FOREIGN KEY (purchase) REFERENCES purchase(number) ON DELETE CASCADE);
";

const DDL_MY: [&str; 4] = [
    "DROP TABLE IF EXISTS item, purchase, customer",
    "CREATE TABLE customer (id int AUTO_INCREMENT PRIMARY KEY, email varchar(80) NOT NULL UNIQUE COMMENT 'Contact e-mail', name text) COMMENT 'Shop customers'",
    "CREATE TABLE purchase (number int PRIMARY KEY, customer_id int, created datetime DEFAULT CURRENT_TIMESTAMP, CONSTRAINT fk_pur_cus FOREIGN KEY (customer_id) REFERENCES customer(id) ON DELETE SET NULL)",
    "CREATE TABLE item (purchase int NOT NULL, line int NOT NULL, qty decimal(10,2) NOT NULL DEFAULT 1, PRIMARY KEY (purchase, line), CONSTRAINT item_purchase_fk FOREIGN KEY (purchase) REFERENCES purchase(number) ON DELETE CASCADE)",
];

/// The port in `var`; the live tests are run on purpose (`--ignored`), so a missing one is an error.
fn port(var: &str) -> u16 {
    std::env::var(var)
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| panic!("set {var} to the port of the test server"))
}

fn params(backend: Backend, port: u16, user: &str) -> ConnectParams {
    ConnectParams {
        backend,
        host: "127.0.0.1".into(),
        port: Some(port),
        user: user.into(),
        password: "secret".into(),
        database: "shop".into(),
        schema: None,
        timeout_secs: Some(5),
    }
}

fn check(diagram: &Diagram) {
    let element_named = |name: &str| {
        diagram
            .elements
            .iter()
            .find(|e| e.text == name)
            .unwrap_or_else(|| panic!("missing {name}"))
    };
    let cust = element_named("customer");
    assert_eq!(cust.dictionary, "Shop customers");
    let ct = cust.table().unwrap();
    let email = ct.fields.iter().find(|f| f.name == "email").unwrap();
    assert!(
        email.unique && email.complement.contains("NOT NULL"),
        "{email:?}"
    );
    assert_eq!(email.dictionary, "Contact e-mail");
    assert!(ct.fields[0].primary_key);
    let ord = element_named("purchase").table().unwrap();
    let fk = ord
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey)
        .unwrap();
    assert_eq!(fk.on_delete, "SET NULL");
    assert_eq!(fk.references, Some(cust.id));
    assert!(ord
        .fields
        .iter()
        .find(|f| f.name == "created")
        .unwrap()
        .complement
        .contains("DEFAULT"));
    let item = element_named("item").table().unwrap();
    let pk = item
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::PrimaryKey)
        .unwrap();
    assert_eq!(pk.fields, vec![0, 1]);
    let fk = item
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey)
        .unwrap();
    assert_eq!(
        (fk.name.as_str(), fk.on_delete.as_str()),
        ("item_purchase_fk", "CASCADE")
    );
    assert!(item.fields[0].primary_key && item.fields[0].foreign_key);
}

#[test]
#[ignore = "needs a live PostgreSQL server; set TEST_PG_PORT"]
fn postgresql() {
    let port = port("TEST_PG_PORT");
    let mut client = postgres::Client::connect(
        &format!("host=127.0.0.1 port={port} user=postgres password=secret dbname=shop"),
        postgres::NoTls,
    )
    .unwrap();
    client.batch_execute(DDL_PG).unwrap();
    let imp = import_live(&params(Backend::PostgreSql, port, "postgres")).unwrap();
    assert!(imp.warnings.is_empty(), "{:?}", imp.warnings);
    check(&imp.diagram);
    let pk = imp
        .diagram
        .elements
        .iter()
        .find(|e| e.text == "purchase")
        .unwrap()
        .table()
        .unwrap()
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::PrimaryKey)
        .unwrap()
        .name
        .clone();
    assert_eq!(pk, "", "default PostgreSQL names are dropped");
    let schema = read_schema(&params(Backend::PostgreSql, port, "postgres")).unwrap();
    assert_eq!(
        schema
            .tables
            .iter()
            .find(|t| t.name == "customer")
            .unwrap()
            .columns[0]
            .data_type,
        "integer"
    );

    let mut bad = params(Backend::PostgreSql, port, "postgres");
    bad.password = "wrong".into();
    let error = read_schema(&bad).unwrap_err();
    assert!(matches!(error, ReverseError::Auth { .. }), "{error:?}");
    eprintln!("{error}");
    let mut bad = params(Backend::PostgreSql, port, "postgres");
    bad.database = "missing".into();
    let reverse_error = read_schema(&bad).unwrap_err();
    assert!(
        matches!(reverse_error, ReverseError::NoDatabase(_)),
        "{reverse_error:?}"
    );
    eprintln!("{reverse_error}");
    let mut other = params(Backend::PostgreSql, port, "postgres");
    other.schema = Some("empty".into());
    assert!(matches!(
        import_live(&other).unwrap_err(),
        ReverseError::NoTables
    ));
}

#[test]
#[ignore = "needs a live MySQL server; set TEST_MY_PORT"]
fn mysql() {
    use mysql::prelude::Queryable;
    let port = port("TEST_MY_PORT");
    let opts = mysql::OptsBuilder::new()
        .ip_or_hostname(Some("127.0.0.1"))
        .tcp_port(port)
        .user(Some("root"))
        .pass(Some("secret"))
        .db_name(Some("shop"));
    let mut conn = mysql::Conn::new(opts).unwrap();
    for statement in DDL_MY {
        conn.query_drop(statement).unwrap();
    }
    let imp = import_live(&params(Backend::MySql, port, "root")).unwrap();
    assert!(imp.warnings.is_empty(), "{:?}", imp.warnings);
    check(&imp.diagram);
    let cust = imp
        .diagram
        .elements
        .iter()
        .find(|e| e.text == "customer")
        .unwrap()
        .table()
        .unwrap();
    assert!(
        cust.fields[0].complement.contains("auto_increment"),
        "{:?}",
        cust.fields[0]
    );
    assert_eq!(
        cust.constraints
            .iter()
            .find(|c| c.kind == ConstraintKind::PrimaryKey)
            .unwrap()
            .name,
        ""
    );
    let ord = imp
        .diagram
        .elements
        .iter()
        .find(|e| e.text == "purchase")
        .unwrap()
        .table()
        .unwrap();
    assert_eq!(ord.fields[2].complement, "DEFAULT CURRENT_TIMESTAMP");

    let mut bad = params(Backend::MySql, port, "root");
    bad.password = "wrong".into();
    let error = read_schema(&bad).unwrap_err();
    assert!(matches!(error, ReverseError::Auth { .. }), "{error:?}");
    eprintln!("{error}");
    let mut bad = params(Backend::MySql, port, "root");
    bad.database = "missing".into();
    let reverse_error = read_schema(&bad).unwrap_err();
    assert!(
        matches!(reverse_error, ReverseError::NoDatabase(_)),
        "{reverse_error:?}"
    );
    eprintln!("{reverse_error}");
}
