// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use cardinal_core::convert::{convert, Options};
use cardinal_core::extra::{DBML_ALIAS, DBML_BLOCKS, DBML_CHECKS, DBML_INDEXES};
use cardinal_core::*;
use cardinal_interop::dbml;
use cardinal_reverse::{dbml_dialect, import_dbml, import_sql, Imported, ReverseError};
use cardinal_sql::Dialect;

fn read(text: &str) -> Imported {
    import_dbml(text).unwrap_or_else(|error| panic!("{error}\n{text}"))
}

fn element<'a>(diagram: &'a Diagram, name: &str) -> &'a Element {
    diagram
        .elements
        .iter()
        .find(|e| e.table().is_some() && e.text == name)
        .unwrap_or_else(|| panic!("no table {name}"))
}

fn table<'a>(diagram: &'a Diagram, name: &str) -> &'a Table {
    element(diagram, name).table().unwrap()
}

fn field<'a>(table: &'a Table, name: &str) -> &'a Field {
    table.fields.iter().find(|f| f.name == name).unwrap()
}

fn keys(table: &Table, kind: ConstraintKind) -> Vec<(&str, Vec<usize>)> {
    table
        .constraints
        .iter()
        .filter(|c| c.kind == kind)
        .map(|c| (c.name.as_str(), c.fields.clone()))
        .collect()
}

/// Writing what was read from the writer's text gives that text again.
fn assert_round_trip(diagram: &Diagram, what: &str) {
    let first = dbml(diagram);
    let second = dbml(&read(&first).diagram);
    assert_eq!(first, second, "{what}");
}

#[test]
fn round_trips_every_brmodelo_fixture() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cardinal-brmodelo/fixtures");
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let diagram = cardinal_brmodelo::open(&std::fs::read(&path).unwrap(), &name)
            .unwrap()
            .diagram;
        let logical = match diagram.kind {
            DiagramKind::Logical => diagram,
            DiagramKind::Conceptual => convert(&diagram, &Options::default()).logical,
            _ => continue,
        };
        if logical.elements.iter().all(|e| e.table().is_none()) {
            continue;
        }
        assert_round_trip(&logical, &name);
        seen += 1;
    }
    assert!(seen > 0);
}

#[test]
fn round_trips_a_schema_with_every_kind_of_key() {
    let sql = r#"
        CREATE TABLE "order line" (
            order_id SERIAL, line INT, note VARCHAR(20) DEFAULT 'it''s', price DECIMAL(10, 2) NOT NULL DEFAULT 0,
            made TIMESTAMP DEFAULT now(), ratio DOUBLE PRECISION,
            CONSTRAINT pk_line PRIMARY KEY (order_id, line), CONSTRAINT uq_price UNIQUE (price),
            UNIQUE (line, note)
        );
        CREATE TABLE payment (
            id INT PRIMARY KEY, order_id INT, line INT, code CHAR(3) UNIQUE,
            CONSTRAINT fk_pay FOREIGN KEY (order_id, line) REFERENCES "order line" (order_id, line)
                ON DELETE SET NULL ON UPDATE CASCADE
        );
        COMMENT ON TABLE payment IS 'Money
received, it''s ''here''';
        COMMENT ON COLUMN payment.code IS 'ends with a quote''';
    "#;
    let mut diagram = import_sql(sql, Dialect::PostgreSql).unwrap().diagram;
    diagram.name = "Shop \"v2\"".into();
    diagram.notes = "First line\nsecond '''quoted''' \\ line'".into();
    let id = element(&diagram, "payment").id;
    diagram.get_mut(id).unwrap().style.fill = Some(Color(0x34, 0x98, 0xdb, 255));
    let group = diagram.group(&[id]).unwrap();
    diagram.get_mut(group).unwrap().text = "Money".into();
    assert_round_trip(&diagram, "sql");

    let back = read(&dbml(&diagram));
    assert!(back.warnings.is_empty(), "{:?}", back.warnings);
    let payment = element(&back.diagram, "payment");
    assert_eq!(payment.dictionary, element(&diagram, "payment").dictionary);
    assert_eq!(payment.style.fill, Some(Color(0x34, 0x98, 0xdb, 255)));
    let foreign = payment.table().unwrap().constraints.iter();
    let foreign: Vec<&Constraint> = foreign
        .filter(|c| c.kind == ConstraintKind::ForeignKey)
        .collect();
    assert_eq!(foreign.len(), 1);
    assert_eq!(foreign[0].on_delete, "SET NULL");
    assert_eq!(foreign[0].on_update, "CASCADE");
    assert_eq!(back.diagram.notes, diagram.notes);
}

#[test]
fn reads_project_tables_and_column_settings() {
    let imported = read(
        r#"
        // a comment
        /* and a
           block one */
        Project shop {
          database_type: 'PostgreSQL'
          Note: '''
            Multi-line
              project note
          '''
        }
        Table public.users as U [headercolor: #abc, note: 'People'] {
          id integer [pk, increment]
          email varchar(255) [not null, unique, note: 'Login'] // trailing
          nick text [null]
          age int [default: -1]
          state text [default: 'new']
          seen timestamp [default: `now()`]
          tags "text"[]
        }
        "#,
    );
    let diagram = &imported.diagram;
    assert_eq!(diagram.name, "shop");
    assert_eq!(diagram.notes, "Multi-line\n  project note");
    assert_eq!(dbml_dialect(diagram), Some(Dialect::PostgreSql));
    let users = element(diagram, "users");
    assert_eq!(users.dictionary, "People");
    assert_eq!(users.style.fill, Some(Color(0xaa, 0xbb, 0xcc, 255)));
    assert_eq!(users.extra[DBML_ALIAS], "U");
    let users = users.table().unwrap();
    assert!(field(users, "id").primary_key);
    assert_eq!(field(users, "id").complement, "AUTO_INCREMENT");
    assert_eq!(field(users, "email").data_type, "varchar(255)");
    assert_eq!(field(users, "email").complement, "NOT NULL");
    assert!(field(users, "email").unique);
    assert_eq!(field(users, "email").dictionary, "Login");
    assert_eq!(field(users, "nick").complement, "NULL");
    assert_eq!(field(users, "age").complement, "DEFAULT -1");
    assert_eq!(field(users, "state").complement, "DEFAULT 'new'");
    assert_eq!(field(users, "seen").complement, "DEFAULT now()");
    assert_eq!(field(users, "tags").data_type, "text[]");
    assert!(imported.warnings.is_empty(), "{:?}", imported.warnings);
}

#[test]
fn reads_indexes_and_keeps_the_plain_ones() {
    let imported = read(
        "Table t {\n a int\n b int\n c int\n indexes {\n  (a, b) [pk]\n  c [unique, name: 'uq_c']\n  \
         (b, c) [name: 'ix', type: btree]\n  (`lower(c)`)\n }\n Note { 'n' }\n}\n",
    );
    let t = table(&imported.diagram, "t");
    assert_eq!(keys(t, ConstraintKind::PrimaryKey), [("", vec![0, 1])]);
    assert_eq!(keys(t, ConstraintKind::Unique), [("uq_c", vec![2])]);
    assert!(field(t, "a").primary_key && field(t, "c").unique);
    let element = element(&imported.diagram, "t");
    assert_eq!(element.dictionary, "n");
    assert_eq!(
        element.extra[DBML_INDEXES],
        "(b, c) [name: 'ix', type: btree]\n(`lower(c)`)"
    );
    assert!(dbml(&imported.diagram).contains("    (`lower(c)`)\n"));
}

#[test]
fn reads_every_kind_of_reference() {
    let imported = read(
        r#"
        Table users as U { id int [pk] }
        Table posts {
          id int [pk]
          author int [not null, ref: > U.id]
          editor int
          profile int
        }
        Table profiles { id int [pk] }
        Table tags { id int [pk] }
        Ref fk_editor: users.id < posts.editor [delete: cascade, update: no action]
        Ref { posts.profile - profiles.id }
        Ref: posts.id <> tags.id
        "#,
    );
    let diagram = &imported.diagram;
    let posts = table(diagram, "posts");
    assert_eq!(keys(posts, ConstraintKind::ForeignKey).len(), 3);
    let editor = posts
        .constraints
        .iter()
        .find(|c| c.name == "fk_editor")
        .unwrap();
    assert_eq!(editor.fields, [2]);
    assert_eq!(editor.references, Some(element(diagram, "users").id));
    assert_eq!(editor.on_delete, "CASCADE");
    assert_eq!(editor.on_update, "");
    let written = dbml(diagram);
    assert!(
        written.contains("Ref: posts.author > users.id\n"),
        "{written}"
    );
    assert!(
        written.contains("Ref: posts.profile - profiles.id\n"),
        "{written}"
    );
    let junction = table(diagram, "posts_tags");
    assert_eq!(keys(junction, ConstraintKind::ForeignKey).len(), 2);
    assert_eq!(
        keys(junction, ConstraintKind::PrimaryKey),
        [("", vec![0, 1])]
    );
    assert_eq!(imported.warnings.len(), 1);
}

#[test]
fn keeps_enums_notes_checks_and_groups() {
    let imported = read(
        r#"
        Enum status { draft [note: 'Not yet'] "on hold" }
        Table a {
          id int [pk]
          state status
          checks {
            `id > 0` [name: 'positive']
          }
        }
        Table b { id int }
        TableGroup core [color: #000000] {
          a
          b
          missing
          Note: 'Both'
        }
        Note sticky { 'hello }' }
        "#,
    );
    let diagram = &imported.diagram;
    assert_eq!(field(table(diagram, "a"), "state").data_type, "status");
    assert!(diagram.extra[DBML_BLOCKS].contains("Enum status {"));
    assert!(diagram.extra[DBML_BLOCKS].contains("Note sticky { 'hello }' }"));
    assert!(element(diagram, "a").extra[DBML_CHECKS].contains("`id > 0`"));
    let group = diagram
        .elements
        .iter()
        .find(|e| matches!(e.kind, ElementKind::Group))
        .unwrap();
    assert_eq!(
        (group.text.as_str(), group.notes.as_str()),
        ("core", "Both")
    );
    assert_eq!(element(diagram, "a").owner, Some(group.id));
    assert_eq!(element(diagram, "b").owner, Some(group.id));
    assert_eq!(imported.warnings.len(), 4, "{:?}", imported.warnings);
    let written = dbml(diagram);
    let again = read(&written);
    assert_eq!(written, dbml(&again.diagram));
    assert!(written.contains("TableGroup core [color: #000000] {\n  a\n  b\n"));
}

#[test]
fn bad_references_are_warnings() {
    let imported = read(
        "Table a { id int }\nRef: a.id > gone.id\nRef: a.nope > a.id\nRef: a.(id, id) > a.id\n",
    );
    assert_eq!(imported.warnings.len(), 3, "{:?}", imported.warnings);
    assert!(imported.warnings[0].contains('2'));
}

#[test]
fn malformed_input_is_a_syntax_error_with_its_line() {
    let cases = [
        ("Table a {\n  id int\n", 2),
        ("Table a {\n  id\n  name text\n}", 2),
        ("Table a {\n  note 'x\n}", 2),
        ("/* open", 1),
        ("Table a {\n  id int [pk\n}", 3),
        ("Table a {\n  id int [default: ]\n}", 2),
        ("Table a {\n  id decimal(10\n}", 2),
        ("Ref: a > b\n", 1),
        ("Ref: a.id = b.id\n", 1),
        ("\nSomething {\n}", 2),
        ("Enum e {\n a\n", 1),
        ("Table a {\n indexes {\n (a b)\n }\n}", 3),
        ("}", 1),
    ];
    for (text, line) in cases {
        match import_dbml(text) {
            Err(ReverseError::Syntax { line: found, .. }) => assert_eq!(found, line, "{text:?}"),
            other => panic!("{text:?}: {other:?}"),
        }
    }
    assert!(matches!(
        import_dbml("// nothing"),
        Err(ReverseError::NoTables)
    ));
}

#[test]
fn never_panics_on_truncated_or_odd_text() {
    let text = "Project p { database_type: 'x' Note: '''a''' }\nTable s.t as x [headercolor: #é] {\n  \
                \"é\" decimal(1,2) [ref: <> s.t.\"é\", default: `a`]\n}\nRef n: x.é - x.é [delete: set null]\n\
                TableGroup g { x }";
    for (end, _) in text.char_indices() {
        // Only reaching the next iteration matters: most cuts are errors.
        drop(import_dbml(&text[..end]));
    }
    for (start, _) in text.char_indices() {
        drop(import_dbml(&text[start..]));
    }
}
