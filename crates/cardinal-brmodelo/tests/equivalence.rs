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
    let mut v: Vec<String> = diagram
        .elements
        .iter()
        .map(|e| {
            let mut text = format!("#{} {} {:?}", e.id.0, e.kind.label(), e.text);
            match &e.kind {
                ElementKind::Line(l) => {
                    text += &format!(
                        " a={:?} b={:?} pts={:?} arrows={}/{}",
                        l.a.element,
                        l.line_end.element,
                        if with_points {
                            format!("{:?}", l.points)
                        } else {
                            l.points.len().to_string()
                        },
                        l.a.arrow,
                        l.line_end.arrow
                    )
                }
                ElementKind::Cardinality(c) => {
                    text += &format!(" {:?} line={:?} at_b={}", c.card, c.line, c.at_b)
                }
                ElementKind::Attribute(a) => text += &format!(" {a:?}"),
                ElementKind::Table(t) => text += &format!(" {:?} {:?}", t.fields, t.constraints),
                ElementKind::Legend { items } => text += &format!(" {items:?}"),
                _ => {}
            }
            if with_points && !e.kind.is_connector() || !with_points && !e.kind.is_connector() {
                text += &format!(" bounds={:?}", e.bounds);
            }
            text += &format!(" parent={:?} style={:?}", e.parent, e.style);
            text
        })
        .collect();
    v.sort();
    v
}

fn check(xml: &str, binary: &str) -> Diagram {
    check_with(xml, binary, true)
}

fn check_with(xml: &str, binary: &str, with_points: bool) -> Diagram {
    let a = cardinal_brmodelo::open(&fixture(xml), "x").unwrap();
    let imported = cardinal_brmodelo::open(&fixture(binary), "x").unwrap();
    assert_eq!(a.format, cardinal_brmodelo::FileFormat::Xml);
    assert_eq!(imported.format, cardinal_brmodelo::FileFormat::Serialized);
    assert_eq!(a.diagram.kind, imported.diagram.kind);
    let (sa, sb) = (
        signature(&a.diagram, with_points),
        signature(&imported.diagram, with_points),
    );
    if sa != sb {
        for l in &sa {
            if !sb.contains(l) {
                eprintln!("only XML : {l}");
            }
        }
        for l in &sb {
            if !sa.contains(l) {
                eprintln!("only binary: {l}");
            }
        }
        panic!("{xml} vs {binary} differ");
    }
    assert!(a.warnings.is_empty(), "{:?}", a.warnings);
    a.diagram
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
    let t = pack.templates;
    assert_eq!(t.len(), 4);
    assert!(t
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
