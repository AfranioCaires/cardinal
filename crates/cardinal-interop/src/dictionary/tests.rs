//! Tests for the data dictionary exporters.

use super::*;

fn logical() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Logical, "Shop");
    let p = edit::create(
        &mut d,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    d.get_mut(p).unwrap().text = "Customer".into();
    d.get_mut(p).unwrap().dictionary = "People who buy".into();
    edit::add_field(&mut d, p, true, false);
    let c = edit::create(
        &mut d,
        ElementKind::Table(Table::default()),
        Point::new(400.0, 0.0),
    );
    d.get_mut(c).unwrap().text = "Order".into();
    edit::add_field(&mut d, c, true, false);
    edit::connect_tables(&mut d, c, p).unwrap();
    if let ElementKind::Table(t) = &mut d.get_mut(c).unwrap().kind {
        t.fields[1].dictionary = "Who placed | the order".into();
    }
    d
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
    let h = dictionary_html(&logical());
    assert!(h.contains("prefers-color-scheme: dark") && h.contains("@media print"));
    assert!(!h.contains("<link") && !h.contains("<script"));
    assert!(h.contains("<th scope=\"col\">Reference</th>"));
}
