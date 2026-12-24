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

const NEXT: &str = r#"// use prisma-8
generator client {
  provider = "prisma-client"
}

datasource db {
  provider = "mysql"
}

extension citext {}

enum Role { ADMIN USER }

enum Level {
  LOW = "low"
  HIGH = "high"
}

native_enum Mood {
  HAPPY = "HAPPY"
  @@map("mood")
}

/// Registered people
model User {
  id        Uuid                                  @id @default(sql`gen_random_uuid()`)
  serial    Int(storage: int2)                    @default(autoincrement())
  email     citext.Citext                         @unique
  name      String(storage: varchar, length: 255)
  short     VarChar(191)?
  bio       String?
  ratio     Float(storage: float4)                @default(1.50)
  score     Float
  price     Decimal(precision: 10, scale: 2)
  extra     Jsonb                                 @default(json`{"a": "b // c"}`)
  raw       Json
  at        DateTime                              @default(now())
  local     DateTime(storage: timestamp)
  micro     DateTime(precision: 6)                @default(timestamptz`2024-01-01T00:00:00Z`)
  blob      Bytes                                 @default(bytea`\x68`)
  doc       Xml
  cost      Money
  key       String                                @onCreate(uuid(7))
  slug      String                                @onCreate(nanoid()) @map("url_slug")
  changed   temporal.UpdatedAt
  made      temporal.CreatedAt
  touched   DateTime(storage: timestamp)          @onUpdate(now())
  role      Role                                  @default(ADMIN)
  level     Level                                 @default(HIGH)
  mood      pg.enum(Mood)
  tags      String[]
  posts     billing.Post[]

  @@index(expression: "lower(email)", name: "users_email_lower", type: "btree")
  @@fullTextIndex([name], name: "users_name")
}

namespace billing {
  model Post {
    id       BigInt @id @default(autoincrement())
    author   User   @relation(fields: [authorId], references: [id], onDelete: Cascade)
    authorId Uuid

    @@map("posts")
  }
}
"#;

#[test]
fn prisma8_constructs() {
    assert!(is_prisma8(NEXT));
    assert!(is_prisma8("\u{feff}// use prisma-next\n"));
    assert!(!is_prisma8(SCHEMA));
    let imp = import_prisma(NEXT).unwrap();
    let (element, users) = table(&imp.diagram, "User");
    assert_eq!(element.dictionary, "Registered people");
    for (name, data_type) in [
        ("id", "UUID"),
        ("serial", "SMALLSERIAL"),
        ("email", "CITEXT"),
        ("name", "VARCHAR(255)"),
        ("short", "VARCHAR(191)"),
        ("bio", "TEXT"),
        ("ratio", "REAL"),
        ("score", "DOUBLE PRECISION"),
        ("price", "DECIMAL(10,2)"),
        ("extra", "JSONB"),
        ("raw", "JSON"),
        ("at", "TIMESTAMPTZ(3)"),
        ("local", "TIMESTAMP(3)"),
        ("micro", "TIMESTAMPTZ(6)"),
        ("blob", "BYTEA"),
        ("doc", "XML"),
        ("cost", "MONEY"),
        ("changed", "TIMESTAMPTZ(3)"),
        ("made", "TIMESTAMPTZ(3)"),
        ("role", "VARCHAR(5)"),
        ("level", "VARCHAR(4)"),
        ("mood", "VARCHAR(5)"),
        ("tags", "TEXT[]"),
    ] {
        assert_eq!(column(users, name).data_type, data_type, "{name}");
    }
    for (name, default) in [
        ("id", "gen_random_uuid()"),
        ("ratio", "1.50"),
        ("extra", "'{\"a\": \"b // c\"}'"),
        ("at", "CURRENT_TIMESTAMP"),
        ("micro", "'2024-01-01T00:00:00Z'"),
        ("blob", "'\\x68'"),
        ("made", "CURRENT_TIMESTAMP"),
        ("role", "'ADMIN'"),
        ("level", "'high'"),
    ] {
        let complement = column(users, name).complement;
        assert_eq!(
            Complement::parse(&complement).default.as_deref(),
            Some(default),
            "{name}"
        );
    }
    assert!(column(users, "key").dictionary.contains("uuid(7)"));
    assert!(column(users, "url_slug").dictionary.contains("nanoid()"));
    assert!(column(users, "changed").dictionary.contains("@updatedAt"));
    assert!(column(users, "touched").dictionary.contains("@updatedAt"));

    let (_, post) = table(&imp.diagram, "posts");
    let fk = fk_to(&imp.diagram, post, "User");
    assert_eq!(fk.len(), 1);
    assert_eq!(fk[0].on_delete, "CASCADE");
    assert_eq!(column(post, "id").data_type, "BIGSERIAL");
    assert!(
        imp.warnings.iter().any(|w| w.contains("billing")),
        "{:?}",
        imp.warnings
    );
    assert!(
        !imp.warnings.iter().any(|w| w.contains("_PostTo")),
        "{:?}",
        imp.warnings
    );
}

#[test]
fn prisma8_errors_have_lines() {
    for (body, line) in [
        ("model A {\n  id Int @id\n", 2),
        ("model A\nid Int\n", 2),
        ("bogus thing", 2),
        ("model A {\n  id\n}", 3),
        ("model A {\n  id Int(storage: int2 @id\n}", 3),
        ("model A {\n  id Int @id\n  x String @default(sql`a)\n}", 4),
        ("model A {\n  id Int @id\n} x", 4),
        ("namespace n {\n  model {\n  }\n}", 3),
    ] {
        let text = format!("// use prisma-8\n{body}");
        let error = import_prisma(&text).unwrap_err();
        assert!(
            matches!(error, ReverseError::Syntax { line: at, .. } if at == line),
            "{body:?}: {error:?}"
        );
    }
    assert!(matches!(
        import_prisma("// use prisma-8\n").unwrap_err(),
        ReverseError::NoTables
    ));
}

/// Writing what was read from a Prisma 8 export gives the same export.
fn assert_stable(diagram: &Diagram) {
    let first = cardinal_interop::prisma8(diagram);
    let read = import_prisma(&first).unwrap_or_else(|e| panic!("{e}\n{first}"));
    let second = cardinal_interop::prisma8(&read.diagram);
    assert_eq!(first, second);
}

#[test]
fn prisma8_export_round_trips() {
    for text in [SCHEMA, NEXT] {
        assert_stable(&import_prisma(text).unwrap().diagram);
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cardinal-brmodelo/fixtures");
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
            DiagramKind::Conceptual => {
                cardinal_core::convert::convert(&diagram, &Default::default()).logical
            }
            DiagramKind::Logical => diagram,
            _ => continue,
        };
        if logical.elements.iter().any(|e| e.table().is_some()) {
            assert_stable(&logical);
        }
    }
}

#[test]
fn prisma8_export_follows_the_new_syntax() {
    let text = cardinal_interop::prisma8(&import_prisma(SCHEMA).unwrap().diagram);
    assert!(text.starts_with("// use prisma-8\n"), "{text}");
    for gone in ["datasource", "generator", "@db.", "@ignore", "@updatedAt"] {
        assert!(!text.contains(gone), "{gone} in\n{text}");
    }
    for want in [
        "@@map(\"users\")",
        "@@id([a, b]",
        "String(storage: varchar, length: 120)",
        "@onCreate(uuid())",
    ] {
        assert!(text.contains(want), "missing {want:?} in\n{text}");
    }
    let next = cardinal_interop::prisma8(&import_prisma(NEXT).unwrap().diagram);
    for want in [
        "extension citext {}",
        "temporal.UpdatedAt",
        "@default(sql`gen_random_uuid()`)",
        "@default(bytea`\\x68`)",
        "@default(timestamptz`2024-01-01T00:00:00Z`)",
        "@onUpdate(now())",
    ] {
        assert!(next.contains(want), "missing {want:?} in\n{next}");
    }
    println!("{next}");
}

#[test]
fn prisma_exports_name_models_and_fields_the_prisma_way() {
    let schema = r#"model users {
  id Int @id
  authored posts[] @relation("a")
  edited posts[] @relation("e")
}

model posts {
  id        Int   @id
  author_id Int
  editor_id Int
  author    users @relation("a", fields: [author_id], references: [id])
  editor    users @relation("e", fields: [editor_id], references: [id])
  order_items order_items[]
}

model order_items {
  id      Int   @id
  post_id Int
  post    posts @relation(fields: [post_id], references: [id])
}
"#;
    let diagram = import_prisma(schema).unwrap().diagram;
    let seven = cardinal_interop::prisma(&diagram, cardinal_interop::PrismaProvider::Postgresql);
    for text in [seven, cardinal_interop::prisma8(&diagram)] {
        let squeezed = text.split(' ').filter(|w| !w.is_empty());
        let squeezed = squeezed.collect::<Vec<_>>().join(" ");
        for want in [
            "model User {",
            "model Post {",
            "model OrderItem {",
            "@@map(\"order_items\")",
            "authorId Int @map(\"author_id\")",
            "author User @relation(",
            "editor User @relation(",
            "authorPosts Post[] @relation(",
            "editorPosts Post[] @relation(",
            "post Post @relation(",
            "orderItems OrderItem[]",
        ] {
            assert!(squeezed.contains(want), "missing {want:?} in\n{text}");
        }
        let back = import_prisma(&text).unwrap().diagram;
        let (_, posts) = table(&back, "posts");
        assert_eq!(column(posts, "author_id").data_type, "INTEGER");
        assert_eq!(fk_to(&back, posts, "users").len(), 2);
    }
    assert_stable(&diagram);
}
