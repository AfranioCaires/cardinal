//! Conversion rule tests.

use super::*;

#[test]
fn sanitizes_like_brmodelo() {
    assert_eq!(sanitize("Customer Addréss"), "Customer_Address");
    assert_eq!(sanitize("Price (USD)"), "Price_USD_");
    assert_eq!(sanitize("Attention!"), "Attention");
}

#[test]
fn foreign_keys_delete_by_how_optional_the_link_is() {
    use crate::edit;
    let on_delete = |customer: Card, order: Card| {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
        let customer_id = edit::create(&mut diagram, ElementKind::Entity, Point::new(0.0, 0.0));
        let order_id = edit::create(&mut diagram, ElementKind::Entity, Point::new(400.0, 0.0));
        diagram.get_mut(customer_id).unwrap().text = "Customer".into();
        diagram.get_mut(order_id).unwrap().text = "Order".into();
        edit::add_attribute(&mut diagram, customer_id, "*id: INT");
        edit::add_attribute(&mut diagram, order_id, "*number: INT");
        let made = edit::connect_conceptual(&mut diagram, customer_id, order_id).unwrap();
        for (label, card) in [(made[2], customer), (made[4], order)] {
            if let Some(ElementKind::Cardinality(card_label)) =
                diagram.get_mut(label).map(|e| &mut e.kind)
            {
                card_label.card = card;
            }
        }
        convert(&diagram, &Options::default())
            .logical
            .elements
            .iter()
            .filter_map(|e| e.table())
            .flat_map(|t| &t.constraints)
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
            .map(|c| c.on_delete.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(on_delete(Card::ZeroMany, Card::OneOne), ["CASCADE"]);
    assert_eq!(on_delete(Card::ZeroMany, Card::ZeroOne), ["SET NULL"]);
    assert_eq!(on_delete(Card::OneMany, Card::OneOne), ["RESTRICT"]);
}

#[test]
fn sql_hints_reach_the_logical_field() {
    use crate::edit;
    let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
    let element_id = edit::create(&mut diagram, ElementKind::Entity, Point::new(300.0, 300.0));
    diagram.get_mut(element_id).unwrap().text = "Customer".into();
    let id = edit::add_attribute(&mut diagram, element_id, "*id: INT")[0];
    let email = edit::add_attribute(&mut diagram, element_id, "email: VARCHAR(80)")[0];
    let hint = |diagram: &mut Diagram, at, apply: fn(&mut SqlHints)| {
        if let Some(ElementKind::Attribute(attribute)) = diagram.get_mut(at).map(|x| &mut x.kind) {
            apply(&mut attribute.sql);
        }
    };
    hint(&mut diagram, id, |h| h.auto_increment = true);
    hint(&mut diagram, email, |h| {
        h.not_null = true;
        h.unique = true;
    });
    let logical = convert(&diagram, &Options::default()).logical;
    let table = logical.elements.iter().find_map(|e| e.table()).unwrap();
    let field = |n: &str| table.fields.iter().position(|f| f.name == n).unwrap();
    assert_eq!(table.fields[field("id")].complement, "AUTO_INCREMENT");
    assert_eq!(table.fields[field("email")].complement, "NOT NULL");
    assert_eq!(table.fields[field("email")].data_type, "VARCHAR(80)");
    assert!(table
        .constraints
        .iter()
        .any(|c| c.kind == ConstraintKind::Unique && c.fields == [field("email")]));
}
