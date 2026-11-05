use cardinal_core::*;

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join(name),
    )
    .unwrap()
}

fn signature(d: &Diagram, with_points: bool) -> Vec<String> {
    let mut v: Vec<String> = d
        .elements
        .iter()
        .map(|e| {
            let mut s = format!("#{} {} {:?}", e.id.0, e.kind.label(), e.text);
            match &e.kind {
                ElementKind::Line(l) => {
                    s += &format!(
                        " a={:?} b={:?} pts={:?} arrows={}/{}",
                        l.a.element,
                        l.b.element,
                        if with_points {
                            format!("{:?}", l.points)
                        } else {
                            l.points.len().to_string()
                        },
                        l.a.arrow,
                        l.b.arrow
                    )
                }
                ElementKind::Cardinality(c) => {
                    s += &format!(" {:?} line={:?} at_b={}", c.card, c.line, c.at_b)
                }
                ElementKind::Attribute(a) => s += &format!(" {a:?}"),
                ElementKind::Table(t) => s += &format!(" {:?} {:?}", t.fields, t.constraints),
                ElementKind::Legend { items } => s += &format!(" {items:?}"),
                _ => {}
            }
            if with_points && !matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_))
                || !with_points
                    && !matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_))
            {
                s += &format!(" bounds={:?}", e.bounds);
            }
            s += &format!(" parent={:?} style={:?}", e.parent, e.style);
            s
        })
        .collect();
    v.sort();
    v
}

fn check(xml: &str, binary: &str) -> Diagram {
    check_with(xml, binary, true)
}

fn check_with(xml: &str, binary: &str, with_points: bool) -> Diagram {
    let a = cardinal_legacy::open(&fixture(xml), "x").unwrap();
    let b = cardinal_legacy::open(&fixture(binary), "x").unwrap();
    assert_eq!(a.format, cardinal_legacy::LegacyFormat::Xml);
    assert_eq!(b.format, cardinal_legacy::LegacyFormat::Serialized);
    assert_eq!(a.diagram.kind, b.diagram.kind);
    let (sa, sb) = (
        signature(&a.diagram, with_points),
        signature(&b.diagram, with_points),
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
    let d = check("template0.xml", "conceitual_pessoa.brM3");
    assert_eq!(d.kind, DiagramKind::Conceptual);
    let person = d
        .elements
        .iter()
        .find(|e| e.text == "Pessoa")
        .expect("Pessoa");
    assert!(matches!(person.kind, ElementKind::Entity));
    assert!(d.elements.iter().any(
        |e| e.text == "Código" && matches!(&e.kind, ElementKind::Attribute(a) if a.identifier)
    ));
    assert_eq!(d.neighbors(person.id).len(), 4);
}

#[test]
fn logical_employee() {
    let d = check("template1.xml", "logico_funcionario.brM3");
    let dependent = d.elements.iter().find(|e| e.text == "Dependente").unwrap();
    let t = dependent.table().unwrap();
    assert_eq!(t.fields.len(), 2);
    let fk = t
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey)
        .expect("fk");
    let employee = d.elements.iter().find(|e| e.text == "Funcionário").unwrap();
    assert_eq!(fk.references, Some(employee.id));
    assert_eq!(fk.fields, vec![0]);
    assert_eq!(fk.referenced_fields, vec![0]);
}

#[test]
fn conceptual_relationship() {
    let d = check("template3.xml", "conceitual_relacionamento.brM3");
    assert!(d
        .elements
        .iter()
        .any(|e| matches!(e.kind, ElementKind::Relationship)));
    let cards = d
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
    let t = cardinal_legacy::read_templates(&bytes).unwrap();
    assert_eq!(t.len(), 4);
    assert!(t
        .iter()
        .all(|t| !t.thumbnail.is_empty() && !t.diagram.elements.is_empty()));
}

#[test]
fn native_roundtrip() {
    let d = cardinal_legacy::open(&fixture("conceitual_relacionamento.brM3"), "rel")
        .unwrap()
        .diagram;
    let s = cardinal_core::format::to_string(&d).unwrap();
    assert_eq!(cardinal_core::format::from_str(&s).unwrap(), d);
}

#[test]
fn rich_specialization_apex() {
    let d = check_with("rich.xml", "rich.brM3", false);
    let customer = d.elements.iter().find(|e| e.text == "Cliente").unwrap().id;
    let specialization = d
        .elements
        .iter()
        .find(|e| matches!(e.kind, ElementKind::Specialization(_)))
        .unwrap();
    assert_eq!(d.triangle_general(specialization.id), Some(customer));
    assert!(matches!(&specialization.kind, ElementKind::Specialization(s) if s.total));
}
