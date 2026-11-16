// Integration tests may unwrap like unit tests; clippy only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use cardinal_core::*;
use cardinal_reverse::import_sql;
use cardinal_sql::Dialect;

fn table<'a>(diagram: &'a Diagram, text: &str) -> &'a Table {
    diagram
        .elements
        .iter()
        .find(|e| e.text == text)
        .and_then(|e| e.table())
        .unwrap_or_else(|| panic!("no table {text}"))
}

fn field<'a>(table: &'a Table, text: &str) -> &'a Field {
    table
        .fields
        .iter()
        .find(|f| f.name == text)
        .unwrap_or_else(|| panic!("no field {text}"))
}

type Fk = (String, Vec<String>, String, Vec<String>);

fn fks(diagram: &Diagram) -> Vec<Fk> {
    let mut out = Vec::new();
    for source in &diagram.elements {
        let Some(table) = source.table() else {
            continue;
        };
        for constraint in table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let target = constraint.references.and_then(|r| diagram.get(r)).unwrap();
            let rt = target.table().unwrap();
            out.push((
                source.text.clone(),
                constraint
                    .fields
                    .iter()
                    .map(|&i| table.fields[i].name.clone())
                    .collect(),
                target.text.clone(),
                constraint
                    .referenced_fields
                    .iter()
                    .map(|&i| rt.fields[i].name.clone())
                    .collect(),
            ));
        }
    }
    out.sort();
    out
}

fn fk(table: &str, columns: &[&str], ref_table: &str, ref_columns: &[&str]) -> Fk {
    (
        table.into(),
        columns.iter().map(|s| s.to_string()).collect(),
        ref_table.into(),
        ref_columns.iter().map(|s| s.to_string()).collect(),
    )
}

fn check_lines(diagram: &Diagram) {
    for element in &diagram.elements {
        let Some(table) = element.table() else {
            continue;
        };
        for constraint in table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            if constraint.references == Some(element.id) {
                assert!(constraint.line.is_none());
                continue;
            }
            let line = diagram
                .get(constraint.line.expect("FK line"))
                .unwrap()
                .line()
                .unwrap();
            assert_eq!(line.a.element, Some(element.id));
            assert_eq!(line.line_end.element, constraint.references);
            assert!(line.line_end.arrow);
            assert_eq!(
                diagram
                    .elements
                    .iter()
                    .filter(|x| matches!(&x.kind, ElementKind::Cardinality(k) if k.line == constraint.line))
                    .count(),
                2
            );
        }
        for (i, field) in table.fields.iter().enumerate() {
            let in_pk = table
                .constraints
                .iter()
                .any(|c| c.kind == ConstraintKind::PrimaryKey && c.fields.contains(&i));
            let in_fk = table
                .constraints
                .iter()
                .any(|c| c.kind == ConstraintKind::ForeignKey && c.fields.contains(&i));
            assert_eq!(field.primary_key, in_pk, "{}.{}", element.text, field.name);
            assert_eq!(field.foreign_key, in_fk, "{}.{}", element.text, field.name);
        }
    }
}

fn parent_card(diagram: &Diagram, line: Option<ElementId>) -> Option<Card> {
    diagram.elements.iter().find_map(|e| match &e.kind {
        ElementKind::Cardinality(cardinality) if cardinality.line == line && cardinality.at_b => {
            Some(cardinality.card)
        }
        _ => None,
    })
}

#[test]
fn generic() {
    let sql = "
        -- comment; with semicolon
        CREATE TABLE customer (
            id INT NOT NULL,
            name VARCHAR(100) NOT NULL DEFAULT 'no name',
            email VARCHAR(80) UNIQUE,
            CONSTRAINT pk_customer PRIMARY KEY (id)
        );
        CREATE TABLE purchase (
            number INT PRIMARY KEY,
            customer_id INT REFERENCES customer (id) ON DELETE CASCADE,
            created DATE
        );
        CREATE TABLE item (
            purchase INT, line INT, product INT,
            PRIMARY KEY (purchase, line)
        );
        CREATE TABLE product (code INT PRIMARY KEY);
        ALTER TABLE item ADD CONSTRAINT fk_item_purchase FOREIGN KEY (purchase) REFERENCES purchase (number);
        ALTER TABLE item ADD FOREIGN KEY (product) REFERENCES product;
        INSERT INTO customer VALUES (1, 'a', 'b');
        CREATE TABLE broken (x INT,,);
    ";
    let mut imp = import_sql(sql, Dialect::Generic).unwrap();
    cardinal_layout::arrange(&mut imp.diagram, &cardinal_layout::LayoutOptions::default());
    let diagram = &imp.diagram;
    assert_eq!(diagram.kind, DiagramKind::Logical);
    assert_eq!(imp.warnings.len(), 2, "{:?}", imp.warnings);
    assert!(
        imp.warnings[0].starts_with("Line 21:"),
        "{:?}",
        imp.warnings
    );
    assert!(
        imp.warnings[1].starts_with("Line 22:"),
        "{:?}",
        imp.warnings
    );
    let customer = table(diagram, "customer");
    assert_eq!(
        field(customer, "name").complement,
        "NOT NULL DEFAULT 'no name'"
    );
    assert_eq!(field(customer, "name").data_type, "VARCHAR(100)");
    assert!(field(customer, "email").unique);
    assert_eq!(customer.constraints[0].name, "pk_customer");
    let purchase = table(diagram, "purchase");
    assert_eq!(
        purchase
            .constraints
            .iter()
            .find(|c| c.kind == ConstraintKind::ForeignKey)
            .unwrap()
            .on_delete,
        "CASCADE"
    );
    let item = table(diagram, "item");
    assert!(field(item, "purchase").primary_key && field(item, "purchase").foreign_key);
    assert_eq!(
        fks(diagram),
        vec![
            fk("item", &["product"], "product", &["code"]),
            fk("item", &["purchase"], "purchase", &["number"]),
            fk("purchase", &["customer_id"], "customer", &["id"])
        ]
    );
    check_lines(diagram);
    // Layers run left to right: a referenced table sits left of the tables that point to it.
    let x = |n: &str| {
        diagram
            .elements
            .iter()
            .find(|e| e.text == n)
            .unwrap()
            .bounds
            .x
    };
    assert!(x("customer") < x("purchase") && x("purchase") < x("item"));
}

#[test]
fn postgresql() {
    let sql = r#"
        CREATE TABLE public.author (
            id SERIAL PRIMARY KEY,
            name text NOT NULL,
            created timestamptz DEFAULT now()
        );
        CREATE TABLE public.book (
            id bigint GENERATED ALWAYS AS IDENTITY,
            author_id integer NOT NULL,
            isbn varchar(13),
            "Café" text,
            CONSTRAINT livro_pkey PRIMARY KEY (id),
            CONSTRAINT book_author_fkey FOREIGN KEY (author_id) REFERENCES public.author(id) ON UPDATE CASCADE ON DELETE RESTRICT
        );
        CREATE UNIQUE INDEX livro_isbn_key ON public.book USING btree (isbn);
        CREATE INDEX livro_autor ON book (author_id);
        COMMENT ON TABLE public.book IS 'Library books';
        COMMENT ON COLUMN public.book.isbn IS 'ISBN code';
        CREATE FUNCTION f() RETURNS int AS $$ SELECT 1; $$ LANGUAGE sql;
    "#;
    let imp = import_sql(sql, Dialect::PostgreSql).unwrap();
    let diagram = &imp.diagram;
    let book = table(diagram, "book");
    assert!(field(book, "isbn").unique);
    assert_eq!(field(book, "isbn").dictionary, "ISBN code");
    assert!(field(book, "Café").data_type.eq_ignore_ascii_case("text"));
    assert!(
        field(book, "id")
            .complement
            .contains("GENERATED ALWAYS AS IDENTITY"),
        "{}",
        field(book, "id").complement
    );
    assert_eq!(
        diagram
            .elements
            .iter()
            .find(|e| e.text == "book")
            .unwrap()
            .dictionary,
        "Library books"
    );
    let constraint = book
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey)
        .unwrap();
    assert_eq!(
        (
            constraint.on_delete.as_str(),
            constraint.on_update.as_str(),
            constraint.name.as_str()
        ),
        ("RESTRICT", "CASCADE", "book_author_fkey")
    );
    assert_eq!(
        field(table(diagram, "author"), "created").complement,
        "DEFAULT now()"
    );
    assert_eq!(imp.warnings.len(), 1, "{:?}", imp.warnings);
    assert!(
        imp.warnings[0].contains("CREATE FUNCTION"),
        "{:?}",
        imp.warnings
    );
    assert_eq!(parent_card(diagram, constraint.line), Some(Card::OneOne));
    check_lines(diagram);
}

#[test]
fn mysql() {
    let sql = "
        CREATE TABLE `category` (
          `id` int(11) NOT NULL AUTO_INCREMENT,
          `name` varchar(50) NOT NULL COMMENT 'Display name',
          PRIMARY KEY (`id`),
          UNIQUE KEY `uk_name` (`name`)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
        CREATE TABLE `product` (
          `id` int NOT NULL AUTO_INCREMENT,
          `category_id` int DEFAULT NULL,
          `price` decimal(10,2) NOT NULL DEFAULT '0.00',
          PRIMARY KEY (`id`),
          KEY `fk_cat` (`category_id`),
          CONSTRAINT `fk_cat` FOREIGN KEY (`category_id`) REFERENCES `category` (`id`) ON DELETE SET NULL
        ) ENGINE=InnoDB;
        SET FOREIGN_KEY_CHECKS = 1;
    ";
    let imp = import_sql(sql, Dialect::MySql).unwrap();
    let diagram = &imp.diagram;
    let category = table(diagram, "category");
    assert!(
        field(category, "id")
            .complement
            .to_uppercase()
            .contains("AUTO_INCREMENT"),
        "{}",
        field(category, "id").complement
    );
    assert_eq!(field(category, "name").dictionary, "Display name");
    assert!(field(category, "name").unique);
    assert_eq!(
        category
            .constraints
            .iter()
            .find(|x| x.kind == ConstraintKind::Unique)
            .unwrap()
            .name,
        "uk_name"
    );
    let product = table(diagram, "product");
    assert_eq!(
        field(product, "price").complement,
        "NOT NULL DEFAULT '0.00'"
    );
    let constraint = product
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey)
        .unwrap();
    assert_eq!(constraint.on_delete, "SET NULL");
    assert_eq!(parent_card(diagram, constraint.line), Some(Card::ZeroOne));
    assert_eq!(imp.warnings.len(), 1, "{:?}", imp.warnings);
    check_lines(diagram);
}

#[test]
fn sql_server() {
    let sql = "
        CREATE TABLE [dbo].[Department] (
            [Id] INT IDENTITY(1,1) NOT NULL,
            [Nome] NVARCHAR(MAX) NOT NULL,
            CONSTRAINT [PK_Department] PRIMARY KEY CLUSTERED ([Id] ASC)
        )
        GO
        CREATE TABLE [dbo].[Employee] (
            [Id] INT NOT NULL PRIMARY KEY,
            [DepartmentId] INT NOT NULL,
            [ManagerId] INT NULL
        )
        GO
        ALTER TABLE [dbo].[Employee] ADD CONSTRAINT [FK_Emp_Dep] FOREIGN KEY ([DepartmentId]) REFERENCES [dbo].[Department] ([Id])
        GO
        ALTER TABLE [dbo].[Employee] ADD CONSTRAINT [FK_Emp_Manager] FOREIGN KEY ([ManagerId]) REFERENCES [dbo].[Employee] ([Id])
        GO
    ";
    let imp = import_sql(sql, Dialect::SqlServer).unwrap();
    let diagram = &imp.diagram;
    assert!(imp.warnings.is_empty(), "{:#?}", imp.warnings);
    let dep = table(diagram, "Department");
    assert!(
        field(dep, "Id").complement.contains("IDENTITY(1, 1)"),
        "{}",
        field(dep, "Id").complement
    );
    assert_eq!(dep.constraints[0].name, "PK_Department");
    assert_eq!(
        fks(diagram),
        vec![
            fk("Employee", &["DepartmentId"], "Department", &["Id"]),
            fk("Employee", &["ManagerId"], "Employee", &["Id"])
        ]
    );
    check_lines(diagram);
}

#[test]
fn sqlite() {
    let sql = "
        CREATE TABLE artist (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS album (
            id INTEGER PRIMARY KEY,
            artist INTEGER NOT NULL REFERENCES artist(id) ON DELETE CASCADE,
            title TEXT
        );
        CREATE TABLE track (album INTEGER, n INTEGER, name TEXT, PRIMARY KEY (album, n), FOREIGN KEY (album) REFERENCES album(id));
        PRAGMA foreign_keys = ON;
    ";
    let imp = import_sql(sql, Dialect::Sqlite).unwrap();
    let diagram = &imp.diagram;
    assert_eq!(fks(diagram).len(), 2);
    assert!(
        field(table(diagram, "artist"), "id")
            .complement
            .to_uppercase()
            .contains("AUTOINCREMENT"),
        "{}",
        field(table(diagram, "artist"), "id").complement
    );
    assert_eq!(imp.warnings.len(), 1, "{:?}", imp.warnings);
    check_lines(diagram);
}

#[test]
fn errors() {
    assert!(matches!(
        import_sql("", Dialect::Generic),
        Err(cardinal_reverse::ReverseError::NoTables)
    ));
    let reverse_error = import_sql("\n\nCREATE TABLE (x INT);", Dialect::Generic).unwrap_err();
    assert!(
        reverse_error.to_string().starts_with("Line 3:"),
        "{reverse_error}"
    );
}

fn brmodelo(name: &str) -> Diagram {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cardinal-brmodelo/fixtures")
        .join(name);
    cardinal_brmodelo::open(&std::fs::read(path).unwrap(), name)
        .unwrap()
        .diagram
}

type Summary = Vec<(String, Vec<(String, String, bool, bool)>)>;

fn summary(diagram: &Diagram) -> Summary {
    let mut v: Summary = diagram
        .elements
        .iter()
        .filter_map(|e| {
            let table = e.table()?;
            Some((
                e.text.clone(),
                table
                    .fields
                    .iter()
                    .filter(|f| !f.separator)
                    .map(|f| {
                        (
                            f.name.clone(),
                            f.data_type.clone(),
                            f.primary_key,
                            f.foreign_key,
                        )
                    })
                    .collect(),
            ))
        })
        .collect();
    v.sort();
    v
}

fn round_trip(original: &Diagram) {
    let mut prepared = original.clone();
    for element in prepared.elements.iter_mut() {
        if let ElementKind::Table(table) = &mut element.kind {
            for field in table
                .fields
                .iter_mut()
                .filter(|f| f.data_type.trim().is_empty())
            {
                field.data_type = "VARCHAR(50)".into();
            }
        }
    }
    let diagram = &prepared;
    let sql =
        cardinal_sql::generate(diagram, Dialect::Generic, &cardinal_sql::Options::default()).text;
    let imp = import_sql(&sql, Dialect::Generic).unwrap_or_else(|e| panic!("{e}\n{sql}"));
    assert!(imp.warnings.is_empty(), "{:?}\n{sql}", imp.warnings);
    assert_eq!(summary(&imp.diagram), summary(diagram), "{sql}");
    assert_eq!(fks(&imp.diagram), fks(diagram), "{sql}");
    check_lines(&imp.diagram);
}

#[test]
fn round_trip_converted_fixtures() {
    for fixture in [
        "rich.brM3",
        "conceitual_pessoa.brM3",
        "conceitual_relacionamento.brM3",
        "template3.xml",
    ] {
        let src = brmodelo(fixture);
        let logical = convert::convert(&src, &Default::default()).logical;
        round_trip(&logical);
    }
}

#[test]
fn round_trip_brmodelo_logical() {
    round_trip(&brmodelo("logico_funcionario.brM3"));
}
