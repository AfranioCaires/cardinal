#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
//! Whole-repository import, one fixture folder per kind of source.

use std::path::Path;

use cardinal_core::{ConstraintKind, Diagram, DiagramKind, ElementKind, Field};
use cardinal_reverse::{import_repository, RepositoryImport};

fn import(fixture: &str) -> RepositoryImport {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    import_repository(&dir).expect("imports")
}

fn model<'a>(import: &'a RepositoryImport, name: &str) -> &'a Diagram {
    let names: Vec<&str> = import
        .project
        .models
        .iter()
        .map(|m| m.diagram.name.as_str())
        .collect();
    &import
        .project
        .models
        .iter()
        .find(|m| m.diagram.name == name)
        .unwrap_or_else(|| panic!("no model {name} in {names:?}"))
        .diagram
}

fn tables(diagram: &Diagram) -> Vec<&str> {
    let mut names: Vec<&str> = diagram
        .elements
        .iter()
        .filter(|e| e.table().is_some())
        .map(|e| e.text.as_str())
        .collect();
    names.sort_unstable();
    names
}

fn fields<'a>(diagram: &'a Diagram, table: &str) -> &'a [Field] {
    diagram
        .elements
        .iter()
        .find(|e| e.text == table)
        .and_then(|e| e.table())
        .map(|t| t.fields.as_slice())
        .expect("table")
}

fn field<'a>(diagram: &'a Diagram, table: &str, name: &str) -> &'a Field {
    fields(diagram, table)
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no column {table}.{name}"))
}

/// `(column, referenced table)` of every foreign key of `table`.
fn references(diagram: &Diagram, table: &str) -> Vec<(String, String)> {
    let element = diagram.elements.iter().find(|e| e.text == table).unwrap();
    let ElementKind::Table(found) = &element.kind else {
        panic!("not a table");
    };
    found
        .constraints
        .iter()
        .filter(|c| c.kind == ConstraintKind::ForeignKey)
        .map(|c| {
            let column = found.fields[c.fields[0]].name.clone();
            let parent = diagram.get(c.references.unwrap()).unwrap().text.clone();
            (column, parent)
        })
        .collect()
}

fn pair(column: &str, table: &str) -> (String, String) {
    (column.to_string(), table.to_string())
}

#[test]
fn migrations_replay_in_version_order_without_undo_scripts() {
    let import = import("repo-migrations");
    assert_eq!(import.project.models.len(), 2, "{:?}", import.warnings);
    let replayed = model(&import, "db/migrate");
    assert_eq!(tables(replayed), ["accounts", "posts"]);
    let columns: Vec<&str> = fields(replayed, "accounts")
        .iter()
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(columns, ["id", "name", "tags", "email"]);
    assert!(field(replayed, "accounts", "email").unique);
    assert!(field(replayed, "posts", "title")
        .complement
        .contains("NOT NULL"));
    assert_eq!(
        references(replayed, "posts"),
        [pair("author_id", "accounts")]
    );
    assert_eq!(tables(model(&import, "supabase/migrations")), ["profile"]);
}

#[test]
fn prisma_and_dbml_files_each_become_a_model() {
    let import = import("repo-schemas");
    assert_eq!(import.project.models.len(), 2);
    assert_eq!(tables(model(&import, "prisma/schema.prisma")), ["User"]);
    assert_eq!(tables(model(&import, "docs/shop.dbml")), ["item"]);
}

#[test]
fn django_apps_of_one_project_make_one_model() {
    let import = import("repo-django");
    assert_eq!(import.project.models.len(), 1);
    let django = model(&import, "shop (Django)");
    assert_eq!(
        tables(django),
        ["accounts_user", "blog_tag", "posts", "posts_tags"],
        "{:?}",
        import.warnings
    );
    assert!(field(django, "accounts_user", "id").primary_key);
    assert!(field(django, "accounts_user", "email").unique);
    assert_eq!(
        field(django, "accounts_user", "created").data_type,
        "timestamp"
    );
    assert_eq!(field(django, "blog_tag", "name").data_type, "varchar(30)");
    assert_eq!(field(django, "posts", "price").data_type, "decimal(8,2)");
    assert_eq!(field(django, "posts", "author_id").data_type, "bigint");
    assert!(!field(django, "posts", "body")
        .complement
        .contains("NOT NULL"));
    assert_eq!(
        references(django, "posts"),
        [pair("author_id", "accounts_user")]
    );
    assert_eq!(
        references(django, "posts_tags"),
        [pair("post_id", "posts"), pair("tag_id", "blog_tag")]
    );
}

#[test]
fn sqlalchemy_classes_mixins_and_association_tables_are_read() {
    let import = import("repo-sqlalchemy");
    let read = model(&import, "app/models.py");
    assert_eq!(
        tables(read),
        ["address", "membership", "users"],
        "{:?}",
        import.warnings
    );
    assert!(field(read, "users", "id").primary_key);
    assert!(field(read, "users", "name").unique);
    assert_eq!(field(read, "users", "name").data_type, "varchar(50)");
    assert!(!field(read, "users", "bio").complement.contains("NOT NULL"));
    assert_eq!(fields(read, "users").len(), 3);
    assert_eq!(field(read, "address", "user_id").data_type, "integer");
    assert_eq!(references(read, "address"), [pair("user_id", "users")]);
    assert_eq!(references(read, "membership"), [pair("user_id", "users")]);
}

#[test]
fn typeorm_entities_across_folders_resolve_each_other() {
    let import = import("repo-typeorm");
    let read = model(&import, "src (TypeORM)");
    assert_eq!(
        tables(read),
        ["label", "post", "post_labels", "users"],
        "{:?}",
        import.warnings
    );
    assert_eq!(field(read, "users", "id").data_type, "uuid");
    assert_eq!(field(read, "users", "email").data_type, "varchar(80)");
    assert_eq!(fields(read, "users").len(), 3);
    assert_eq!(field(read, "post", "authorId").data_type, "uuid");
    assert_eq!(references(read, "post"), [pair("authorId", "users")]);
    assert_eq!(references(read, "post_labels").len(), 2);
}

#[test]
fn drizzle_tables_follow_references_and_table_constraints() {
    let import = import("repo-drizzle");
    let read = model(&import, "src/db/schema.ts");
    assert_eq!(tables(read), ["follows", "posts", "users"]);
    assert_eq!(field(read, "users", "full_name").data_type, "varchar(80)");
    assert!(field(read, "posts", "slug").unique);
    assert_eq!(references(read, "posts"), [pair("author_id", "users")]);
    assert!(field(read, "follows", "follower").primary_key);
    assert!(field(read, "follows", "followed").primary_key);
}

#[test]
fn sequelize_define_and_init_are_read() {
    let import = import("repo-sequelize");
    let read = model(&import, "models/index.js");
    assert_eq!(tables(read), ["Players", "teams"], "{:?}", import.warnings);
    assert!(field(read, "teams", "name").unique);
    assert!(field(read, "Players", "id").primary_key);
    assert_eq!(references(read, "Players"), [pair("team_id", "teams")]);
}

#[test]
fn openapi_schemas_become_collections_with_embedded_references() {
    let import = import("repo-openapi");
    assert_eq!(import.project.models.len(), 1);
    let read = model(&import, "api/openapi.yaml");
    assert_eq!(read.kind, DiagramKind::Document);
    assert_eq!(tables(read), ["Customer", "Order"], "{:?}", import.warnings);
    let order: Vec<(&str, &str, u8)> = fields(read, "Order")
        .iter()
        .map(|f| (f.name.as_str(), f.data_type.as_str(), f.depth))
        .collect();
    assert_eq!(
        order,
        [
            ("id", "Int64", 0),
            ("customer", "Object", 0),
            ("status", "String", 0),
            ("lines", "Array", 0),
            ("quantity", "Int32", 1),
            ("watchers", "Array<Object>", 0),
        ]
    );
    assert_eq!(
        references(read, "Order"),
        [pair("customer", "Customer"), pair("watchers", "Customer")]
    );
}

#[test]
fn a_folder_without_models_is_an_error() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert!(import_repository(&dir).is_err());
    assert!(import_repository(Path::new("does/not/exist")).is_err());
}

#[test]
fn every_imported_project_saves_and_reopens() {
    for fixture in [
        "repo-migrations",
        "repo-schemas",
        "repo-django",
        "repo-sqlalchemy",
        "repo-typeorm",
        "repo-drizzle",
        "repo-sequelize",
        "repo-openapi",
    ] {
        let project = import(fixture).project;
        let text = cardinal_core::format::write(&project).expect("writes");
        let reopened = cardinal_core::format::read(&text).expect("reads");
        assert_eq!(reopened.models.len(), project.models.len(), "{fixture}");
    }
}
