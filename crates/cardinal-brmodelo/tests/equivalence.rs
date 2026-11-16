// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::unwrap_used)]

use cardinal_core::*;

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join(name),
    )
    .unwrap()
}

fn signature(diagram: &Diagram, with_points: bool) -> Vec<String> {
    let mut lines: Vec<String> = diagram
        .elements
        .iter()
        .map(|element| {
            let mut text = format!(
                "#{} {} {:?}",
                element.id.0,
                element.kind.label(),
                element.text
            );
            match &element.kind {
                ElementKind::Line(line) => {
                    text += &format!(
                        " a={:?} b={:?} pts={:?} arrows={}/{}",
                        line.a.element,
                        line.line_end.element,
                        if with_points {
                            format!("{:?}", line.points)
                        } else {
                            line.points.len().to_string()
                        },
                        line.a.arrow,
                        line.line_end.arrow
                    )
                }
                ElementKind::Cardinality(card_label) => {
                    text += &format!(
                        " {:?} line={:?} at_b={}",
                        card_label.card, card_label.line, card_label.at_b
                    )
                }
                ElementKind::Attribute(attribute) => text += &format!(" {attribute:?}"),
                ElementKind::Table(table) => {
                    text += &format!(" {:?} {:?}", table.fields, table.constraints)
                }
                ElementKind::Legend { items } => text += &format!(" {items:?}"),
                _ => {}
            }
            if with_points && !element.kind.is_connector()
                || !with_points && !element.kind.is_connector()
            {
                text += &format!(" bounds={:?}", element.bounds);
            }
            text += &format!(" parent={:?} style={:?}", element.parent, element.style);
            text
        })
        .collect();
    lines.sort();
    lines
}

fn check(xml: &str, binary: &str) -> Diagram {
    check_with(xml, binary, true)
}

fn check_with(xml: &str, binary: &str, with_points: bool) -> Diagram {
    let xml_imported = cardinal_brmodelo::open(&fixture(xml), "x").unwrap();
    let imported = cardinal_brmodelo::open(&fixture(binary), "x").unwrap();
    assert_eq!(xml_imported.format, cardinal_brmodelo::FileFormat::Xml);
    assert_eq!(imported.format, cardinal_brmodelo::FileFormat::Serialized);
    assert_eq!(xml_imported.diagram.kind, imported.diagram.kind);
    let (sa, sb) = (
        signature(&xml_imported.diagram, with_points),
        signature(&imported.diagram, with_points),
    );
    if sa != sb {
        for line in &sa {
            if !sb.contains(line) {
                eprintln!("only XML : {line}");
            }
        }
        for line in &sb {
            if !sa.contains(line) {
                eprintln!("only binary: {line}");
            }
        }
        panic!("{xml} vs {binary} differ");
    }
    assert!(
        xml_imported.warnings.is_empty(),
        "{:?}",
        xml_imported.warnings
    );
    xml_imported.diagram
}

#[test]
fn conceptual_person() {
    let diagram = check("template0.xml", "conceitual_pessoa.brM3");
    assert_eq!(diagram.kind, DiagramKind::Conceptual);
    let person = diagram
        .elements
        .iter()
        .find(|e| e.text == "Pessoa")
        .expect("Pessoa");
    assert!(matches!(person.kind, ElementKind::Entity));
    assert!(diagram.elements.iter().any(
        |e| e.text == "Código" && matches!(&e.kind, ElementKind::Attribute(a) if a.identifier)
    ));
    assert_eq!(diagram.neighbors(person.id).len(), 4);
}

#[test]
fn logical_employee() {
    let diagram = check("template1.xml", "logico_funcionario.brM3");
    let dependent = diagram
        .elements
        .iter()
        .find(|e| e.text == "Dependente")
        .unwrap();
    let table = dependent.table().unwrap();
    assert_eq!(table.fields.len(), 2);
    let fk = table
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey)
        .expect("fk");
    let employee = diagram
        .elements
        .iter()
        .find(|e| e.text == "Funcionário")
        .unwrap();
    assert_eq!(fk.references, Some(employee.id));
    assert_eq!(fk.fields, vec![0]);
    assert_eq!(fk.referenced_fields, vec![0]);
}

#[test]
fn conceptual_relationship() {
    let diagram = check("template3.xml", "conceitual_relacionamento.brM3");
    assert!(diagram
        .elements
        .iter()
        .any(|e| matches!(e.kind, ElementKind::Relationship)));
    let cards = diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Cardinality(_)))
        .count();
    assert!(cards >= 2);
}

#[test]
fn conceptual_legend() {
    check("template2.xml", "conceitual_legenda.brM3");
}

#[test]
fn templates_load() {
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/app/Template.brMt"),
    )
    .unwrap();
    let pack = cardinal_brmodelo::read_templates(&bytes).unwrap();
    assert!(pack.warnings.is_empty(), "{:?}", pack.warnings);
    let templates = pack.templates;
    assert_eq!(templates.len(), 4);
    assert!(templates
        .iter()
        .all(|t| !t.thumbnail.is_empty() && !t.diagram.elements.is_empty()));
}

#[test]
fn native_roundtrip() {
    let diagram = cardinal_brmodelo::open(&fixture("conceitual_relacionamento.brM3"), "rel")
        .unwrap()
        .diagram;
    let text = cardinal_core::format::to_string(&diagram).unwrap();
    assert_eq!(cardinal_core::format::from_str(&text).unwrap(), diagram);
}

#[test]
fn rich_specialization_apex() {
    let diagram = check_with("rich.xml", "rich.brM3", false);
    let customer = diagram
        .elements
        .iter()
        .find(|e| e.text == "Cliente")
        .unwrap()
        .id;
    let specialization = diagram
        .elements
        .iter()
        .find(|e| matches!(e.kind, ElementKind::Specialization(_)))
        .unwrap();
    assert_eq!(diagram.triangle_general(specialization.id), Some(customer));
    assert!(matches!(&specialization.kind, ElementKind::Specialization(s) if s.total));
}
