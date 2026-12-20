use super::*;
use cardinal_core::model::*;

const SCHEMA: &str = r#"
// Example shop
datasource db {
  provider = "postgresql"
  url      = env("DATABASE_URL")
}

generator client {
  provider = "prisma-client-js"
}

enum Role {
  USER
  ADMIN @map("admin")
}

/// Registered people
model User {
  id        Int      @id @default(autoincrement())
  /// Login e-mail
  email     String   @unique @db.VarChar(120)
  name      String?
  role      Role     @default(USER)
  createdAt DateTime @default(now()) @map("created_at")
  posts     Post[]
  profile   Profile?
  managerId Int?     @map("manager_id")
  manager   User?    @relation("Management", fields: [managerId], references: [id], onDelete: SetNull)
  reports   User[]   @relation("Management")

  @@map("users")
}

model Profile {
  id     Int    @id @default(autoincrement())
  bio    String
  userId Int    @unique @map("user_id")
  user   User   @relation(fields: [userId], references: [id], onDelete: Cascade)
}

model Post {
  id       String @id @default(uuid())
  title    String
  author   User   @relation(fields: [authorId], references: [id])
  authorId Int
  tags     Tag[]
}

model Tag {
  id    Int    @id @default(autoincrement())
  name  String @unique
  posts Post[]
}

model Enrollment {
  studentId Int
  courseId  Int
  grade     Decimal? @db.Decimal(4, 2)
  @@id([studentId, courseId], map: "enrollment_pk")
  @@unique([courseId,
        studentId])
}
"#;

fn table<'a>(diagram: &'a Diagram, text: &str) -> (&'a Element, &'a Table) {
    let element = diagram
        .elements
        .iter()
        .find(|e| e.text == text)
        .unwrap_or_else(|| panic!("no table {text}"));
    (element, element.table().unwrap())
}

fn fk_to<'a>(diagram: &Diagram, table: &'a Table, target: &str) -> Vec<&'a Constraint> {
    table
        .constraints
        .iter()
        .filter(|c| {
            c.kind == ConstraintKind::ForeignKey
                && c.references
                    .and_then(|r| diagram.get(r))
                    .is_some_and(|e| e.text == target)
        })
        .collect()
}

#[test]
fn realistic_schema() {
    let imp = import_prisma(SCHEMA).unwrap();
    let diagram = &imp.diagram;
    let mut names: Vec<&str> = diagram
        .elements
        .iter()
        .filter(|e| e.table().is_some())
        .map(|e| e.text.as_str())
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            "Enrollment",
            "Post",
            "Profile",
            "Tag",
            "_PostToTag",
            "users"
        ]
    );

    let (ue, users) = table(diagram, "users");
    assert_eq!(ue.dictionary, "Registered people");
    let field = |table: &'_ Table, name: &str| {
        table
            .fields
            .iter()
            .find(|f| f.name == name)
            .cloned()
            .unwrap_or_else(|| panic!("no field {name}"))
    };
    assert_eq!(field(users, "id").data_type, "SERIAL");
    assert!(field(users, "id").primary_key);
    assert_eq!(field(users, "email").data_type, "VARCHAR(120)");
    assert!(field(users, "email").unique);
    assert_eq!(field(users, "email").dictionary, "Login e-mail");
    assert_eq!(field(users, "role").data_type, "VARCHAR(5)");
    assert!(
        field(users, "role")
            .complement
            .contains("CHECK (role IN ('USER', 'admin'))"),
        "{}",
        field(users, "role").complement
    );
    assert!(field(users, "created_at")
        .complement
        .contains("DEFAULT CURRENT_TIMESTAMP"));
    assert_eq!(field(users, "name").complement, "");
    assert!(field(users, "email").complement.contains("NOT NULL"));
    assert!(users
        .fields
        .iter()
        .all(|x| x.name != "posts" && x.name != "manager"));
    let selff = fk_to(diagram, users, "users");
    assert_eq!(selff.len(), 1);
    assert_eq!(selff[0].on_delete, "SET NULL");
    assert!(field(users, "manager_id").foreign_key);

    let (_, profile) = table(diagram, "Profile");
    let fk = fk_to(diagram, profile, "users");
    assert_eq!(fk.len(), 1);
    assert_eq!(fk[0].on_delete, "CASCADE");
    assert!(field(profile, "user_id").unique && field(profile, "user_id").foreign_key);
    let card = |line: ElementId, at_b: bool| {
        diagram.elements.iter().find_map(|e| match &e.kind {
            ElementKind::Cardinality(cardinality)
                if cardinality.line == Some(line) && cardinality.at_b == at_b =>
            {
                Some(cardinality.card)
            }
            _ => None,
        })
    };
    assert_eq!(
        card(fk[0].line.unwrap(), false),
        Some(Card::ZeroOne),
        "1:1 child end"
    );

    let (_, post) = table(diagram, "Post");
    assert_eq!(fk_to(diagram, post, "users").len(), 1);
    assert!(field(post, "id").dictionary.contains("uuid()"));
    assert_eq!(field(post, "id").data_type, "TEXT");

    let (_, join) = table(diagram, "_PostToTag");
    assert_eq!(
        join.fields
            .iter()
            .map(|f| f.name.as_str())
            .collect::<Vec<_>>(),
        vec!["A", "B"]
    );
    assert_eq!(field(join, "A").data_type, "TEXT");
    assert_eq!(field(join, "B").data_type, "INTEGER");
    assert_eq!(fk_to(diagram, join, "Post").len(), 1);
    assert_eq!(fk_to(diagram, join, "Tag").len(), 1);
    assert!(
        imp.warnings.iter().any(|w| w.contains("_PostToTag")),
        "{:?}",
        imp.warnings
    );
    assert!(imp.warnings.iter().any(|w| w.contains("enum \"Role\"")));

    let (_, en) = table(diagram, "Enrollment");
    let pk = en
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::PrimaryKey)
        .unwrap();
    assert_eq!(pk.fields, vec![0, 1]);
    assert_eq!(pk.name, "enrollment_pk");
    assert!(en
        .constraints
        .iter()
        .any(|c| c.kind == ConstraintKind::Unique && c.fields == vec![1, 0]));
    assert_eq!(field(en, "grade").data_type, "DECIMAL(4,2)");

    let suggestion = crate::suggest_conceptual(diagram);
    assert!(suggestion
        .diagram
        .elements
        .iter()
        .any(|e| matches!(e.kind, ElementKind::Relationship) && e.text == "_PostToTag"));
}

#[test]
fn errors_have_lines() {
    let error = import_prisma("model A {\n  id Int @id\n").unwrap_err();
    assert!(
        matches!(error, ReverseError::Syntax { line: 1, .. }),
        "{error}"
    );
    let error = import_prisma("datasource db {\n provider = \"sqlite\"\n}\nmodel A {\n  id\n}")
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "Line 5: field \"id\" without a type in model \"A\"."
    );
    let reverse_error = import_prisma("\n\nbogus thing").unwrap_err();
    assert!(
        reverse_error.to_string().starts_with("Line 3:"),
        "{reverse_error}"
    );
    assert!(matches!(
        import_prisma("// nothing").unwrap_err(),
        ReverseError::NoTables
    ));
}

#[test]
fn mysql_provider_types() {
    let imp = import_prisma("datasource db {\n provider = \"mysql\"\n url = \"x\"\n}\nmodel A {\n id Int @id @default(autoincrement())\n s String\n b Boolean @default(true)\n}").unwrap();
    let (_, table_a) = table(&imp.diagram, "A");
    assert_eq!(table_a.fields[0].data_type, "INT");
    assert_eq!(table_a.fields[0].complement, "AUTO_INCREMENT");
    assert_eq!(table_a.fields[1].data_type, "VARCHAR(191)");
    assert_eq!(table_a.fields[2].complement, "NOT NULL DEFAULT true");
}

fn column(table: &Table, name: &str) -> Field {
    table
        .fields
        .iter()
        .find(|f| f.name == name)
        .cloned()
        .unwrap_or_else(|| panic!("no field {name}"))
}

fn files(parts: &[(&str, &str)]) -> Vec<(String, String)> {
    parts
        .iter()
        .map(|(name, text)| (name.to_string(), text.to_string()))
        .collect()
}

const BASE_FILE: &str = "datasource db {\n  provider = \"postgresql\"\n}\n\ngenerator client {\n  provider = \"prisma-client\"\n  output   = \"../generated\"\n}\n";

#[test]
fn relation_and_enum_declared_in_other_files_resolve() {
    let imp = import_prisma_files(&files(&[
        ("base.prisma", BASE_FILE),
        (
            "post/post.prisma",
            "model Post {\n  id Int @id\n  status Status @default(DRAFT)\n  authorId Int\n  author User @relation(fields: [authorId], references: [id], onDelete: Cascade)\n}\n",
        ),
        ("user.prisma", "model User {\n  id Int @id\n  posts Post[]\n}\n"),
        ("status.prisma", "enum Status {\n  DRAFT\n  LIVE\n}\n"),
    ]))
    .unwrap();
    let (_, post) = table(&imp.diagram, "Post");
    assert_eq!(fk_to(&imp.diagram, post, "User").len(), 1);
    assert_eq!(column(post, "status").data_type, "VARCHAR(5)");
    assert!(imp.warnings.iter().any(|w| w.contains("Status")));
}

#[test]
fn second_datasource_is_reported_and_the_first_provider_wins() {
    let imp = import_prisma_files(&files(&[
        (
            "a.prisma",
            "datasource db {\n  provider = \"mysql\"\n}\nmodel A {\n  id Int @id\n}\n",
        ),
        (
            "b.prisma",
            "datasource other {\n  provider = \"postgresql\"\n}\nmodel B {\n  id Int @id\n}\n",
        ),
    ]))
    .unwrap();
    let (_, table_b) = table(&imp.diagram, "B");
    assert_eq!(column(table_b, "id").data_type, "INT");
    assert!(
        imp.warnings
            .iter()
            .any(|w| w.starts_with("b.prisma: Line 1:") && w.contains("datasource")),
        "{:?}",
        imp.warnings
    );
}

#[test]
fn syntax_error_names_the_file_and_line() {
    let error = import_prisma_files(&files(&[
        ("ok.prisma", "model A {\n  id Int @id\n}\n"),
        ("sub/bad.prisma", "\nmodel B {\n  id Int @id\n"),
    ]))
    .unwrap_err();
    assert!(
        matches!(&error, ReverseError::SyntaxIn { file, line: 2, .. } if file == "sub/bad.prisma"),
        "{error:?}"
    );
    assert!(
        error.to_string().starts_with("sub/bad.prisma, line 2:"),
        "{error}"
    );
}

#[test]
fn model_declared_in_two_files_is_an_error_pointing_at_the_first() {
    let error = import_prisma_files(&files(&[
        ("a.prisma", "model A {\n  id Int @id\n}\n"),
        ("b.prisma", "\n\nmodel A {\n  id Int @id\n}\n"),
    ]))
    .unwrap_err();
    let text = error.to_string();
    assert!(text.starts_with("b.prisma, line 3:"), "{text}");
    assert!(text.contains("a.prisma:1"), "{text}");
}

#[test]
fn enum_declared_in_two_files_is_an_error() {
    let error = import_prisma_files(&files(&[
        ("a.prisma", "enum E {\n  X\n}\n"),
        ("b.prisma", "enum E {\n  Y\n}\nmodel A {\n  id Int @id\n}\n"),
    ]))
    .unwrap_err();
    assert!(
        matches!(error, ReverseError::SyntaxIn { line: 1, .. }),
        "{error:?}"
    );
}

#[test]
fn unknown_type_warning_names_its_file() {
    let imp = import_prisma_files(&files(&[
        ("a.prisma", "model A {\n  id Int @id\n}\n"),
        ("b.prisma", "model B {\n  id Int @id\n  x Mystery\n}\n"),
    ]))
    .unwrap();
    assert!(
        imp.warnings
            .iter()
            .any(|w| w.starts_with("b.prisma: Line 3:")),
        "{:?}",
        imp.warnings
    );
}

#[test]
fn implicit_many_to_many_across_files_gets_its_join_table() {
    let imp = import_prisma_files(&files(&[
        (
            "post.prisma",
            "model Post {\n  id Int @id\n  tags Tag[]\n}\n",
        ),
        (
            "tag.prisma",
            "model Tag {\n  id Int @id\n  posts Post[]\n}\n",
        ),
    ]))
    .unwrap();
    let (_, join) = table(&imp.diagram, "_PostToTag");
    assert_eq!(fk_to(&imp.diagram, join, "Post").len(), 1);
    assert_eq!(fk_to(&imp.diagram, join, "Tag").len(), 1);
}

#[test]
fn single_text_import_has_no_file_prefix() {
    let imp = import_prisma("model B {\n  id Int @id\n  x Mystery\n}\n").unwrap();
    assert!(imp.warnings.iter().any(|w| w.starts_with("Line 3:")));
}

#[test]
fn directory_import_finds_nested_prisma_files_and_skips_node_modules() {
    let root = std::env::temp_dir().join(format!("cardinal-prisma-dir-{}", std::process::id()));
    // A process id can repeat across runs, so a folder an interrupted run left behind is cleared first.
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    let nested = root.join("models/deep");
    let ignored = root.join("node_modules/pkg");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::create_dir_all(&ignored).unwrap();
    std::fs::write(root.join("schema.prisma"), BASE_FILE).unwrap();
    std::fs::write(
        nested.join("a.prisma"),
        "model A {\n  id Int @id\n  bId Int\n  b B @relation(fields: [bId], references: [id])\n}\n",
    )
    .unwrap();
    std::fs::write(root.join("models/b.prisma"), "model B {\n  id Int @id\n}\n").unwrap();
    std::fs::write(ignored.join("x.prisma"), "model B {\n  id Int @id\n}\n").unwrap();
    std::fs::write(root.join("notes.txt"), "not a schema").unwrap();

    let imp = import_prisma_dir(&root).unwrap();
    let empty = root.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let none = import_prisma_dir(&empty);
    std::fs::remove_dir_all(&root).unwrap();

    let (_, a) = table(&imp.diagram, "A");
    assert_eq!(fk_to(&imp.diagram, a, "B").len(), 1);
    assert!(matches!(none, Err(ReverseError::Unsupported(_))));
}

#[test]
fn enum_and_implicit_join_warnings_name_their_file() {
    let imp = import_prisma_files(&files(&[
        (
            "post.prisma",
            "model Post {\n  id Int @id\n  tags Tag[]\n  kind Kind\n}\n",
        ),
        (
            "tag.prisma",
            "model Tag {\n  id Int @id\n  posts Post[]\n}\n",
        ),
        ("kind.prisma", "enum Kind {\n  A\n  B\n}\n"),
    ]))
    .unwrap();
    let from = |file: &str| {
        imp.warnings
            .iter()
            .filter(|w| w.starts_with(&format!("{file}: ")))
            .count()
    };
    assert_eq!(from("kind.prisma"), 1, "{:?}", imp.warnings);
    assert_eq!(from("post.prisma"), 1, "{:?}", imp.warnings);
}

#[cfg(unix)]
#[test]
fn a_symlink_cycle_in_the_directory_does_not_fail_the_import() {
    let root = std::env::temp_dir().join(format!("cardinal-prisma-loop-{}", std::process::id()));
    std::fs::create_dir_all(root.join("a")).unwrap();
    let schema = format!("{BASE_FILE}\nmodel A {{\n  id Int @id\n}}\n");
    std::fs::write(root.join("schema.prisma"), schema).unwrap();
    std::os::unix::fs::symlink(&root, root.join("a/back")).unwrap();

    let imported = import_prisma_dir(&root);
    std::fs::remove_dir_all(&root).unwrap();
    assert!(imported.is_ok(), "{:?}", imported.err());
}
