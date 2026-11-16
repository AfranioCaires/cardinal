use super::*;

#[test]
fn tables_fall_back_to_name_matching() {
    let start = base();
    let mut new = diagram();
    new.add(
        cardinal_core::ElementKind::Text,
        cardinal_core::Rect::default(),
        "note 1",
    );
    new.add(
        cardinal_core::ElementKind::Text,
        cardinal_core::Rect::default(),
        "note 2",
    );
    let order = table(
        &mut new,
        "Purchase",
        vec![f("number", "INT"), f("customer", "INT")],
        vec![pk(&[0])],
    );
    let customer = table(
        &mut new,
        "customer",
        vec![
            f("code", "INT"),
            f("name", "VARCHAR(80)"),
            f("email", "VARCHAR(100)"),
        ],
        vec![pk(&[0]), uq(&[2])],
    );
    table_mut(&mut new, order).constraints.push(fk_actions(
        fk(&[1], customer, &[0]),
        "CASCADE",
        "",
    ));
    assert_ne!(order, start.order);
    let changes = diff(&start.d, &new);
    assert_eq!(
        changes,
        vec![Change::TableRenamed {
            table: TablePair {
                old: start.customer,
                new: customer
            },
            from: "Customer".into(),
            to: "customer".into()
        }]
    );
}

#[test]
fn several_changes_in_safe_order() {
    let start = base();
    let mut new = start.d.clone();
    new.get_mut(start.customer).unwrap().text = "Customers".into();
    let customer = table_mut(&mut new, start.customer);
    customer.fields[2].name = "e_mail".into();
    customer.fields.push(f("phone", "VARCHAR(20)"));
    let table = table_mut(&mut new, start.order);
    table.constraints.remove(1);
    table.fields.remove(1);
    snapshot("mig_several", &scripts(&start.d, &new));
    let pg = migration_script(
        &diff(&start.d, &new),
        &start.d,
        &new,
        Dialect::PostgreSql,
        &Options::default(),
    )
    .text;
    assert_eq!(
        pg,
        "ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;\n\
         ALTER TABLE Customer RENAME TO Customers;\n\
         ALTER TABLE Customers RENAME COLUMN email TO e_mail;\n\
         ALTER TABLE Customers ADD COLUMN phone VARCHAR(20);\n\
         ALTER TABLE Purchase DROP COLUMN customer;\n"
    );
}

#[test]
fn describe_and_destructive() {
    let start = base();
    let mut new = start.d.clone();
    new.remove(&[start.order]);
    let ch = diff(&start.d, &new);
    assert_eq!(
        ch[0].describe(&start.d, &new),
        "Table \"Purchase\" dropped."
    );
    assert!(ch[0].is_destructive());
    let widen = Change::ColumnTypeChanged {
        table: pair(&start, start.customer),
        column: "name".into(),
        from: "VARCHAR(80)".into(),
        to: "TEXT".into(),
    };
    assert!(!widen.is_destructive());
    assert_eq!(
        widen.describe(&start.d, &start.d),
        "Type of \"Customer.name\" changed from VARCHAR(80) to TEXT."
    );
}

#[test]
fn changes_serialize() {
    let change = Change::TableAdded {
        table: ElementId(3),
    };
    assert_eq!(
        serde_json::to_string(&change).unwrap(),
        r#"{"change":"table_added","table":3}"#
    );
}

#[test]
fn quoting_and_schema_in_migrations() {
    let mut old = diagram();
    let element_id = table(
        &mut old,
        "Order",
        vec![f("id", "INT"), f("User", "INT")],
        vec![pk(&[0])],
    );
    let mut new = old.clone();
    table_mut(&mut new, element_id).fields[1].name = "Account".into();
    let ch = diff(&old, &new);
    let ms = migration_script(&ch, &old, &new, Dialect::SqlServer, &Options::default()).text;
    assert_eq!(
        ms,
        "EXEC sp_rename N'[Order].[User]', N'Account', N'COLUMN';\n"
    );
    new.extra
        .insert(cardinal_core::extra::SCHEMA_PREFIX.into(), "shop.".into());
    let opts = Options::default();
    let pg = migration_script(&ch, &old, &new, Dialect::PostgreSql, &opts).text;
    assert_eq!(
        pg,
        "ALTER TABLE shop.\"Order\" RENAME COLUMN \"User\" TO Account;\n"
    );
    new.get_mut(element_id).unwrap().text = "Purchase".into();
    let ch = diff(&old, &new);
    let pg = migration_script(&ch, &old, &new, Dialect::PostgreSql, &opts).text;
    assert!(
        pg.starts_with("ALTER TABLE shop.\"Order\" RENAME TO Purchase;\n"),
        "{pg}"
    );
    let my = migration_script(&ch, &old, &new, Dialect::MySql, &opts).text;
    assert!(
        my.starts_with("ALTER TABLE shop.`Order` RENAME TO shop.Purchase;\n"),
        "{my}"
    );
}

#[test]
fn migration_between_two_conversions_of_a_real_fixture() {
    use cardinal_core::convert::{convert, DecisionKey, Options as ConvOptions};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cardinal-brmodelo/fixtures/rich.brM3");
    let src = cardinal_brmodelo::open(&std::fs::read(path).unwrap(), "Shop")
        .unwrap()
        .diagram;
    let first = convert(&src, &ConvOptions::default());
    let sp = first
        .decisions
        .iter()
        .find(|d| matches!(d.key, DecisionKey::Specialization(_)))
        .unwrap();
    let mut opts = ConvOptions::default();
    opts.choices.insert(sp.key, 0);
    let second = convert(&src, &opts);
    let (old, new) = (&first.logical, &second.logical);
    assert!(diff(old, old).is_empty());
    let changes = diff(old, new);
    assert!(!changes.is_empty());
    let added: Vec<&str> = changes
        .iter()
        .filter_map(|c| match c {
            Change::TableAdded { table } => new.get(*table).map(|e| e.text.as_str()),
            _ => None,
        })
        .collect();
    assert!(added.contains(&"Pessoa_Fisica"), "{added:?}");
    for dialect in Dialect::ALL {
        let ddl = migration_script(&changes, old, new, dialect, &Options::default());
        assert!(
            ddl.text.contains("CREATE TABLE Pessoa_Fisica"),
            "{dialect:?}\n{}",
            ddl.text
        );
        assert!(!ddl.text.contains("???"), "{dialect:?}\n{}", ddl.text);
    }
}
