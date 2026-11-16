use cardinal_core::{edit, Diagram, DiagramKind, ElementKind, Point, Table};

use super::*;

fn names(sampled: &Sampled) -> Vec<(String, String, u8)> {
    sampled
        .fields
        .iter()
        .map(|f| (f.name.clone(), f.data_type.clone(), f.depth))
        .collect()
}

fn row(name: &str, ty: &str, depth: u8) -> (String, String, u8) {
    (name.into(), ty.into(), depth)
}

#[test]
fn documents_become_a_collection_with_nested_fields_in_reading_order() {
    let text = r#"[
        {"_id": {"$oid": "65a1f0c2e4b0a1b2c3d4e5f6"}, "customer": "ana", "created": {"$date": "2024-01-02T10:00:00Z"},
         "items": [{"sku": "A1", "qty": 2, "price": 9.5}], "tags": ["new"]},
        {"_id": {"$oid": "65a1f0c2e4b0a1b2c3d4e5f7"}, "customer": "bia", "items": [{"sku": "B2", "qty": 1, "gift": true}],
         "total": 12345678901}
    ]"#;
    let got = collections_from_json(text, "orders").unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].name, "orders");
    assert_eq!(
        names(&got[0]),
        vec![
            row("_id", "ObjectId", 0),
            row("customer", "String", 0),
            row("created", "Date", 0),
            row("items", "Array", 0),
            row("sku", "String", 1),
            row("qty", "Int32", 1),
            row("price", "Double", 1),
            row("gift", "Boolean", 1),
            row("tags", "Array<String>", 0),
            row("total", "Int64", 0),
        ]
    );
    assert!(got[0].fields[0].primary_key);
}

#[test]
fn a_database_export_gives_one_collection_per_key_and_lines_work_too() {
    let db = r#"{"clients": [{"name": "ana"}], "orders": [{"_id": 1, "client": "ana"}]}"#;
    let got = collections_from_json(db, "x").unwrap();
    let names: Vec<&str> = got.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["clients", "orders"]);
    assert_eq!(got[0].fields[0].name, "_id", "a missing _id is added");

    let lines = "{\"a\": 1}\n{\"b\": \"x\"}\n";
    let got = collections_from_json(lines, "events").unwrap();
    assert_eq!(got[0].fields.len(), 3);
    assert!(collections_from_json("not json", "x").is_err());
}

fn shop() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Document, "shop");
    let orders = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(0.0, 0.0),
    );
    let clients = edit::create(
        &mut diagram,
        ElementKind::Table(Table::default()),
        Point::new(400.0, 0.0),
    );
    diagram.get_mut(orders).unwrap().text = "orders".into();
    diagram.get_mut(clients).unwrap().text = "clients".into();
    let items = edit::add_field(&mut diagram, orders, false, false).unwrap();
    if let Some(ElementKind::Table(table)) = diagram.get_mut(orders).map(|e| &mut e.kind) {
        table.fields[items].name = "items".into();
        table.fields[items].data_type = "Array".into();
    }
    let sku = edit::add_nested_field(&mut diagram, orders, items).unwrap();
    if let Some(ElementKind::Table(table)) = diagram.get_mut(orders).map(|e| &mut e.kind) {
        table.fields[sku].name = "sku".into();
    }
    edit::connect_collections(&mut diagram, orders, clients).unwrap();
    diagram
}

#[test]
fn json_schema_nests_arrays_and_describes_references() {
    let text = json_schema(&shop());
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    let orders = &value["$defs"]["orders"];
    assert_eq!(orders["type"], "object");
    assert_eq!(orders["required"][0], "_id");
    assert_eq!(orders["properties"]["_id"]["pattern"], "^[0-9a-fA-F]{24}$");
    assert_eq!(orders["properties"]["items"]["type"], "array");
    assert_eq!(
        orders["properties"]["items"]["items"]["properties"]["sku"]["type"],
        "string"
    );
    assert!(orders["properties"]["clients_id"]["description"]
        .as_str()
        .unwrap()
        .contains("clients"));
    let at = |k: &str| text.find(&format!("\"{k}\": {{")).unwrap();
    assert!(
        at("_id") < at("items") && at("items") < at("clients_id"),
        "fields keep their order"
    );
}

#[test]
fn mongo_validators_use_bson_types_and_follow_embedding() {
    let mut diagram = shop();
    let line = diagram
        .elements
        .iter()
        .find(|e| e.line().is_some())
        .map(|e| e.id)
        .unwrap();
    edit::set_embedded(&mut diagram, line, true);
    let js = mongo_validators(&diagram);
    assert!(js.contains("db.createCollection(\"orders\""), "{js}");
    assert!(js.contains("\"bsonType\": \"objectId\""), "{js}");
    let start = js.find("db.createCollection(\"orders\"").unwrap();
    let orders = &js[start..js[start..].find(");").unwrap() + start];
    let embedded = orders.find("\"clients_id\"").unwrap();
    assert!(
        orders[embedded..].contains("\"bsonType\": \"object\""),
        "an embedded collection is written inside the one holding it: {orders}"
    );
}

#[test]
fn a_sample_database_becomes_collections_that_reference_each_other() {
    let db = r#"{
        "customers": [{"_id": {"$oid": "65a1f0c2e4b0a1b2c3d4e5f6"}, "name": "ana"}],
        "orders": [{"_id": 7, "customer_id": {"$oid": "65a1f0c2e4b0a1b2c3d4e5f6"}, "categoryId": "x", "total": 3}],
        "categories": [{"_id": "x"}]
    }"#;
    let diagram = diagram_from_json(db, "shop").unwrap();
    assert_eq!(diagram.kind, DiagramKind::Document);
    let tables: Vec<_> = diagram
        .elements
        .iter()
        .filter(|e| e.table().is_some())
        .collect();
    assert_eq!(tables.len(), 3);
    assert!(tables
        .windows(2)
        .all(|w| w[0].bounds.right() < w[1].bounds.x));
    let orders = tables[1].table().unwrap();
    let fks: Vec<_> = orders
        .constraints
        .iter()
        .map(|c| (orders.fields[c.fields[0]].name.as_str(), c.references))
        .collect();
    assert_eq!(
        fks,
        vec![
            ("customer_id", Some(tables[0].id)),
            ("categoryId", Some(tables[2].id))
        ]
    );
    assert_eq!(
        orders.fields[2].data_type, "String",
        "the sampled type is kept"
    );
    let lines: Vec<_> = diagram.elements.iter().filter_map(|e| e.line()).collect();
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|l| l.dashed && !edit::is_embedded(l)));
}
