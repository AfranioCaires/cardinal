//! Conversion rule tests.

use super::*;

#[test]
fn sanitizes_like_legacy() {
    assert_eq!(sanitize("Customer Addréss"), "Customer_Address");
    assert_eq!(sanitize("Price (USD)"), "Price_USD_");
    assert_eq!(sanitize("Attention!"), "Attention");
}

#[test]
fn referential_actions() {
    assert_eq!(on_delete(Card::OneOne, false), "RESTRICT");
    assert_eq!(on_delete(Card::ZeroOne, true), "SET NULL");
    assert_eq!(on_delete(Card::ZeroMany, true), "NO ACTION");
}

#[test]
fn sql_hints_reach_the_logical_field() {
    use crate::edit;
    let mut d = Diagram::new(DiagramKind::Conceptual, "t");
    let e = edit::create(&mut d, ElementKind::Entity, Point::new(300.0, 300.0));
    d.get_mut(e).unwrap().text = "Customer".into();
    let id = edit::add_attribute(&mut d, e, "*id: INT")[0];
    let email = edit::add_attribute(&mut d, e, "email: VARCHAR(80)")[0];
    let hint = |d: &mut Diagram, at, f: fn(&mut SqlHints)| {
        if let Some(ElementKind::Attribute(a)) = d.get_mut(at).map(|x| &mut x.kind) {
            f(&mut a.sql);
        }
    };
    hint(&mut d, id, |h| h.auto_increment = true);
    hint(&mut d, email, |h| {
        h.not_null = true;
        h.unique = true;
    });
    let logical = convert(&d, &Options::default()).logical;
    let t = logical.elements.iter().find_map(|e| e.table()).unwrap();
    let field = |n: &str| t.fields.iter().position(|f| f.name == n).unwrap();
    assert_eq!(t.fields[field("id")].complement, "AUTO_INCREMENT");
    assert_eq!(t.fields[field("email")].complement, "NOT NULL");
    assert_eq!(t.fields[field("email")].data_type, "VARCHAR(80)");
    assert!(t
        .constraints
        .iter()
        .any(|c| c.kind == ConstraintKind::Unique && c.fields == [field("email")]));
}
