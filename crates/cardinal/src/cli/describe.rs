//! `cardinal describe`: what an agent reads to understand a file.

use cardinal_analysis::{validate, Config};
use cardinal_core::{Diagram, DiagramKind, Element, ElementId, ElementKind};
use cardinal_i18n::tr;
use serde_json::{json, Map, Value};

use super::load::{self, Entry};
use super::output::{ErrorCode, Failure, Output};

/// Version of the JSON this command writes.
const SCHEMA: u32 = 1;

pub fn run(
    input: &str,
    from: Option<&str>,
    only: Option<usize>,
    json: bool,
) -> Result<Output, Failure> {
    let mut entries = load::diagrams(input, from, json)?;
    if let Some(index) = only {
        if index >= entries.len() {
            return Err(Failure::new(
                ErrorCode::Io,
                tr!("cli.error.no_diagram", index = index, count = entries.len()),
                json,
            ));
        }
        entries.retain(|entry| entry.index == index);
    }
    let diagrams: Vec<Value> = entries.iter().map(diagram).collect();
    let findings: Vec<Value> = entries.iter().flat_map(findings).collect();
    let text = entries
        .iter()
        .map(|entry| cardinal_interop::dsl::print(&entry.diagram))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Output {
        text,
        json: json!({
            "schema": SCHEMA,
            "cardinal": env!("CARGO_PKG_VERSION"),
            "format": cardinal_core::format::SCHEMA_VERSION,
            "diagrams": diagrams,
            "findings": findings,
        }),
    })
}

fn diagram(entry: &Entry) -> Value {
    let diagram = &entry.diagram;
    let elements: Vec<Value> = diagram
        .elements
        .iter()
        .filter(|e| listed(diagram, e))
        .map(|e| element(diagram, e))
        .collect();
    let relations: Vec<Value> = diagram
        .elements
        .iter()
        .filter_map(|e| relation(diagram, e))
        .collect();
    json!({
        "index": entry.index,
        "id": entry.model.0,
        "name": diagram.name,
        "level": kind_name(&diagram.kind),
        "editable": matches!(diagram.kind, DiagramKind::Conceptual | DiagramKind::Logical),
        "elements": elements,
        "relations": relations,
        "text": cardinal_interop::dsl::print(diagram),
    })
}

fn kind_name(kind: &impl serde::Serialize) -> String {
    match serde_json::to_value(kind) {
        Ok(Value::String(name)) => name,
        Ok(Value::Object(map)) => map
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        _ => String::new(),
    }
}

/// Lines and cardinality labels are relations, and an attribute that has an owner is a field of that owner.
fn listed(diagram: &Diagram, element: &Element) -> bool {
    match &element.kind {
        ElementKind::Line(_) | ElementKind::Cardinality(_) => false,
        ElementKind::Attribute(_) => diagram.attribute_owner(element.id).is_none(),
        _ => true,
    }
}

fn element(diagram: &Diagram, element: &Element) -> Value {
    let mut out = Map::new();
    out.insert("id".into(), element.id.0.into());
    out.insert("kind".into(), kind_name(&element.kind).into());
    out.insert("name".into(), element.text.clone().into());
    match &element.kind {
        ElementKind::Table(table) => {
            let key = table.primary_key();
            let fields: Vec<Value> = table
                .columns()
                .map(|(i, f)| {
                    json!({
                        "name": f.name, "type": f.data_type, "primary_key": key.contains(&i),
                        "foreign_key": f.foreign_key, "unique": f.unique, "complement": f.complement,
                    })
                })
                .collect();
            out.insert("fields".into(), fields.into());
            let constraints: Vec<Value> = table
                .constraints
                .iter()
                .map(|c| {
                    let names = |t: &[cardinal_core::model::Field], idx: &[usize]| -> Vec<String> {
                        idx.iter()
                            .filter_map(|i| t.get(*i))
                            .map(|f| f.name.clone())
                            .collect()
                    };
                    let target = c.references.and_then(|id| diagram.get(id));
                    let target_fields = match target.map(|t| &t.kind) {
                        Some(ElementKind::Table(t)) => names(&t.fields, &c.referenced_fields),
                        _ => Vec::new(),
                    };
                    json!({
                        "kind": kind_name(&c.kind), "name": c.name,
                        "fields": names(&table.fields, &c.fields),
                        "references": c.references.map(|id| id.0),
                        "referenced_fields": target_fields,
                    })
                })
                .collect();
            out.insert("constraints".into(), constraints.into());
        }
        ElementKind::Shape { shape } => {
            out.insert("shape".into(), shape.clone().into());
        }
        kind if kind.takes_attributes() => {
            out.insert("fields".into(), attributes(diagram, element.id).into());
        }
        _ => {}
    }
    Value::Object(out)
}

fn attributes(diagram: &Diagram, owner: ElementId) -> Vec<Value> {
    diagram
        .elements
        .iter()
        .filter(|e| diagram.attribute_owner(e.id) == Some(owner))
        .filter_map(|e| match &e.kind {
            ElementKind::Attribute(a) => Some(json!({
                "name": e.text, "type": a.data_type, "identifier": a.identifier,
                "optional": a.optional, "multivalued": a.is_multivalued(),
                "fields": attributes(diagram, e.id),
            })),
            _ => None,
        })
        .collect()
}

fn relation(diagram: &Diagram, element: &Element) -> Option<Value> {
    let line = element.line()?;
    let (from, to) = (line.a.element?, line.line_end.element?);
    let is_attribute = |id: ElementId| {
        matches!(
            diagram.get(id).map(|e| &e.kind),
            Some(ElementKind::Attribute(_))
        )
    };
    if is_attribute(from) || is_attribute(to) {
        return None;
    }
    let foreign_key = diagram.elements.iter().any(|e| match &e.kind {
        ElementKind::Table(t) => t.constraints.iter().any(|c| c.line == Some(element.id)),
        _ => false,
    });
    let label = [&line.a.label, &line.line_end.label]
        .into_iter()
        .filter(|l| !l.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" / ");
    Some(json!({
        "id": element.id.0, "from": from.0, "to": to.0,
        "kind": if foreign_key { "foreign_key" } else { "line" },
        "label": label,
    }))
}

fn findings(entry: &Entry) -> Vec<Value> {
    validate(&entry.diagram, &Config::default())
        .into_iter()
        .map(|f| {
            json!({
                "diagram": entry.index,
                "severity": kind_name(&f.severity),
                "code": f.rule.as_str(),
                "message": f.message,
                "element": f.elements.first().map(|id| id.0),
                "elements": f.elements.iter().map(|id| id.0).collect::<Vec<_>>(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::project::ModelId;

    fn entry(text: &str) -> Entry {
        let diagram = cardinal_interop::dsl::parse(text)
            .expect("valid text")
            .diagram;
        Entry {
            index: 0,
            model: ModelId("m1".into()),
            diagram,
            icons: Vec::new(),
        }
    }

    const CONCEPTUAL: &str = "model conceptual \"Store\"\nentity Customer {\n  *Id: INT;\n  Name: VARCHAR(80);\n}\nentity Order {\n  *Number: INT;\n}\nrelationship Places (Customer (1,1), Order (0,n));\n";
    const LOGICAL: &str = "model logical \"Store\"\ntable Customer {\n  Id: INT pk;\n}\ntable Order {\n  Number: INT pk;\n  Customer: INT fk;\n  fk (Customer) -> Customer (Id);\n}\n";

    #[test]
    fn a_conceptual_diagram_lists_entities_with_their_attributes() {
        let value = diagram(&entry(CONCEPTUAL));
        assert_eq!(value["level"], "conceptual");
        let customer = value["elements"]
            .as_array()
            .and_then(|all| all.iter().find(|e| e["name"] == "Customer"))
            .expect("Customer is listed");
        assert_eq!(customer["kind"], "entity");
        assert_eq!(customer["fields"][0]["name"], "Id");
        assert_eq!(customer["fields"][0]["identifier"], true);
        assert!(value["elements"]
            .as_array()
            .expect("elements")
            .iter()
            .all(|e| e["kind"] != "attribute" && e["kind"] != "line"));
    }

    #[test]
    fn a_conceptual_diagram_links_the_relationship_to_its_entities() {
        let value = diagram(&entry(CONCEPTUAL));
        assert_eq!(value["relations"].as_array().map(Vec::len), Some(2));
    }

    #[test]
    fn a_logical_diagram_lists_tables_and_the_foreign_key_as_a_relation() {
        let value = diagram(&entry(LOGICAL));
        assert_eq!(value["level"], "logical");
        let order = value["elements"]
            .as_array()
            .and_then(|all| all.iter().find(|e| e["name"] == "Order"))
            .expect("Order is listed");
        assert_eq!(order["fields"][0]["primary_key"], true);
        let foreign_key = order["constraints"]
            .as_array()
            .and_then(|all| all.iter().find(|c| c["kind"] == "foreign_key"))
            .expect("foreign key constraint");
        assert_eq!(foreign_key["referenced_fields"][0], "Id");
        assert_eq!(value["relations"][0]["kind"], "foreign_key");
    }

    #[test]
    fn the_text_of_a_description_parses_back_into_the_same_text() {
        for source in [CONCEPTUAL, LOGICAL] {
            let value = diagram(&entry(source));
            let text = value["text"].as_str().expect("text");
            let again = cardinal_interop::dsl::parse(text).expect("canonical text parses");
            assert_eq!(cardinal_interop::dsl::print(&again.diagram), text);
        }
    }

    #[test]
    fn a_table_without_a_primary_key_is_reported_as_a_finding() {
        let found = findings(&entry("model logical \"X\"\ntable T {\n  A: INT;\n}\n"));
        assert!(found.iter().any(|f| f["element"].is_number()));
    }

    #[test]
    fn only_conceptual_and_logical_diagrams_are_editable_as_text() {
        let flow = Entry {
            index: 0,
            model: ModelId("m1".into()),
            diagram: Diagram::new(DiagramKind::Flowchart, "Flow"),
            icons: Vec::new(),
        };
        assert_eq!(diagram(&flow)["editable"], false);
        assert_eq!(diagram(&entry(LOGICAL))["editable"], true);
    }
}
