//! Tests for Prisma naming and type mapping.

use super::naming::{field_ident, pascal, plural, relation_stem, singular};
use super::types::map_type;
use super::PrismaProvider;

#[test]
fn names() {
    assert_eq!(pascal("Employé"), "Employe");
    assert_eq!(pascal("natural_person"), "NaturalPerson");
    assert_eq!(pascal("ORDER_ITEM"), "OrderItem");
    assert_eq!(pascal("1x"), "Table1x");
    assert_eq!(plural("invoice"), "invoices");
    assert_eq!(plural("item"), "items");
    assert_eq!(plural("category"), "categories");
    assert_eq!(plural("day"), "days");
    assert_eq!(plural("address"), "addresses");
    assert_eq!(plural("news"), "news");
    for (many, one) in [
        ("Posts", "Post"),
        ("OrderItems", "OrderItem"),
        ("Categories", "Category"),
        ("Addresses", "Address"),
        ("Address", "Address"),
        ("Statuses", "Status"),
        ("Status", "Status"),
        ("News", "News"),
        ("Series", "Series"),
        ("Courses", "Course"),
        ("Boxes", "Box"),
        ("UserMovies", "UserMovie"),
        ("Analysis", "Analysis"),
    ] {
        assert_eq!(singular(many), one, "{many}");
    }
    assert_eq!(field_ident("Customér code"), "customerCode");
    assert_eq!(field_ident("USER_ID"), "userId");
    assert_eq!(field_ident("createdAt"), "createdAt");
    assert_eq!(field_ident("1st"), "c1st");
    assert_eq!(relation_stem("authorId", "id"), Some("author"));
    assert_eq!(relation_stem("fkClienteCodigo", "codigo"), Some("Cliente"));
    assert_eq!(relation_stem("fkOwner", "id"), Some("Owner"));
    assert_eq!(relation_stem("id", "id"), None);
    assert_eq!(relation_stem("email", "id"), None);
}

#[test]
fn types() {
    let pg = PrismaProvider::Postgresql;
    assert_eq!(
        map_type("VARCHAR(80)", pg).native.as_deref(),
        Some("VarChar(80)")
    );
    assert_eq!(
        map_type("VACHAR2(80)", pg).native.as_deref(),
        Some("VarChar(80)")
    );
    assert_eq!(map_type("char(2)", pg).native.as_deref(), Some("Char(2)"));
    assert_eq!(
        map_type("DECIMAL(10,2)", pg).native.as_deref(),
        Some("Decimal(10, 2)")
    );
    assert_eq!(map_type("INT", pg).base, "Int");
    assert_eq!(map_type("NUMBER(5)", pg).base, "Int");
    assert_eq!(map_type("datetime", pg).base, "DateTime");
    assert_eq!(map_type("bool", pg).base, "Boolean");
    assert_eq!(map_type("BLOB", pg).base, "Bytes");
    assert!(map_type("GEOMETRY", pg).unknown);
    assert_eq!(map_type("VARCHAR(80)", PrismaProvider::Sqlite).native, None);
    assert_eq!(
        map_type("NVARCHAR(10)", PrismaProvider::Sqlserver)
            .native
            .as_deref(),
        Some("NVarChar(10)")
    );
}
