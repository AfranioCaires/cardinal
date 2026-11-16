//! Tests for the data dictionary exporters.

use super::*;

fn logical() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Logical, "Shop");
    let customer = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    diagram.get_mut(customer).unwrap().text = "Customer".into();
    diagram.get_mut(customer).unwrap().dictionary = "People who buy".into();
    edit::add_field(&mut diagram, customer, true, false);
    let order = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(400.0, 0.0),
    );
    diagram.get_mut(order).unwrap().text = "Order".into();
    edit::add_field(&mut diagram, order, true, false);
    edit::connect_tables(&mut diagram, order, customer).unwrap();
    if let ElementKind::Table(table) = &mut diagram.get_mut(order).unwrap().kind {
        table.fields[1].dictionary = "Who placed | the order".into();
    }
    diagram
}

#[test]
fn markdown_logical() {
    let md = dictionary_markdown(&logical());
    assert!(md.contains("## Tables"), "{md}");
    assert!(md.contains("People who buy"));
    assert!(
        md.contains(
            "| fk_Customer_id | INTEGER | FK |  | Customer.id | Who placed \\| the order |"
        ),
        "{md}"
    );
    assert!(md.contains("Foreign key: (fk_Customer_id) references Customer (id)"));
}

#[test]
fn html_is_self_contained() {
    let text = dictionary_html(&logical());
    assert!(text.contains("prefers-color-scheme: dark") && text.contains("@media print"));
    assert!(!text.contains("<link") && !text.contains("<script"));
    assert!(text.contains("<th scope=\"col\">Reference</th>"));
}
