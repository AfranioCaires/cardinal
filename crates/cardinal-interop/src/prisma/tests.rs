//! Tests for Prisma naming and type mapping.

use super::naming::{field_ident, pascal, plural};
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
    assert_eq!(field_ident("Customér code"), "Customer_code");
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
