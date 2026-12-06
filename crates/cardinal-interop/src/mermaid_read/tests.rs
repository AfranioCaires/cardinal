//! Tests for Mermaid import, including round trips through `crate::mermaid`.

use super::*;
use cardinal_core::ElementKind;

const SHOP: &str = r#"---
title: "Shop"
---
erDiagram
    %% customers place orders
    CUSTOMER ||--o{ ORDER : places
    ORDER }o--|{ PRODUCT : "contains"
    CUSTOMER {
        int id PK "key"
        string name
    }
    ORDER { }
"#;

#[test]
fn conceptual_from_mermaid() {
    let diagram = parse_mermaid(SHOP).unwrap();
    assert_eq!(diagram.kind, DiagramKind::Conceptual);
    assert_eq!(diagram.name, "Shop");
    let count =
        |f: fn(&ElementKind) -> bool| diagram.elements.iter().filter(|e| f(&e.kind)).count();
    assert_eq!(count(|k| matches!(k, ElementKind::Entity)), 3);
    assert_eq!(count(|k| matches!(k, ElementKind::Relationship)), 2);
    let dsl = mermaid_to_dsl(SHOP, None).unwrap();
    assert!(
        dsl.contains("relationship \"places\" (\"CUSTOMER\" (1,1), \"ORDER\" (0,n))"),
        "{dsl}"
    );
    assert!(dsl.contains("*\"id\""), "{dsl}");
}

#[test]
fn foreign_keys_make_a_logical_model() {
    let text = "erDiagram\n  Customer ||--o{ Order : places\n  Customer {\n    int id PK\n  }\n  Order {\n    int number PK\n    int customer_id FK\n  }\n";
    let diagram = parse_mermaid(text).unwrap();
    assert_eq!(diagram.kind, DiagramKind::Logical);
    let dsl = mermaid_to_dsl(text, None).unwrap();
    assert!(
        dsl.contains("fk (\"customer_id\") -> \"Customer\""),
        "{dsl}"
    );
}

#[test]
fn our_own_export_reads_back() {
    let src = parse_mermaid(SHOP).unwrap();
    let again = parse_mermaid(&crate::mermaid(&src)).unwrap();
    assert_eq!(src.elements.len(), again.elements.len());
    let logical = parse_mermaid(
        "erDiagram\n  A ||--o{ B : r\n  A {\n    int id PK\n  }\n  B {\n    int a_id FK\n  }\n",
    )
    .unwrap();
    let back = parse_mermaid(&crate::mermaid(&logical)).unwrap();
    assert_eq!(back.kind, DiagramKind::Logical);
}

#[test]
fn rich_fixture_survives_a_mermaid_round_trip() {
    let src = cardinal_brmodelo::open(
        include_bytes!("../../../cardinal-brmodelo/fixtures/rich.brM3"),
        "rich",
    )
    .expect("fixture")
    .diagram;
    let back = apply_mermaid(&crate::mermaid(&src), &src).unwrap();
    let names = |d: &Diagram, k: fn(&ElementKind) -> bool| {
        let mut v: Vec<String> = d
            .elements
            .iter()
            .filter(|e| k(&e.kind))
            .map(|e| e.text.clone())
            .collect();
        v.sort();
        v
    };
    for k in [
        (|k: &ElementKind| matches!(k, ElementKind::Entity)) as fn(&ElementKind) -> bool,
        |k| matches!(k, ElementKind::Relationship),
    ] {
        assert_eq!(names(&src, k), names(&back, k));
    }
    let spec = |k: &ElementKind| matches!(k, ElementKind::Specialization(_));
    assert_eq!(names(&src, spec).len(), names(&back, spec).len());
    assert!(back.elements.iter().any(|e| e.text == "Código"));
    assert!(back
        .elements
        .iter()
        .any(|e| matches!(&e.kind, ElementKind::Attribute(a) if a.multivalued)));
    let at = |d: &Diagram, n: &str| d.elements.iter().find(|e| e.text == n).map(|e| e.bounds);
    assert_eq!(at(&src, "Cliente"), at(&back, "Cliente"));
    assert_eq!(src.elements.len(), back.elements.len());
    assert_eq!(at(&src, "Endereço"), at(&back, "Endereço"));
}

#[test]
fn control_characters_in_names_are_escaped_in_the_dsl() {
    let text = "erDiagram\n  p[\"Tab\there\"]\n  p ||--o{ Account : has\n";
    let dsl = mermaid_to_dsl(text, None).unwrap();
    assert!(dsl.contains("\"Tab\\there\""), "{dsl}");
    let diagram = parse_mermaid(text).unwrap();
    assert!(diagram.elements.iter().any(|e| e.text == "Tab\there"));
}

#[test]
fn words_aliases_and_errors() {
    let diagram = parse_mermaid(
        "erDiagram\n  p[\"Pessoa Física\"]\n  p only one to zero or more Account : has\n",
    )
    .unwrap();
    assert!(diagram.elements.iter().any(|e| e.text == "Pessoa Física"));
    let errors = parse_mermaid("erDiagram\n  A <-> B\n  C {\n    int\n").unwrap_err();
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert_eq!(errors[0].line, 2);
}

#[test]
fn a_mermaid_type_that_is_not_read_says_so_instead_of_failing_on_a_line() {
    let errors = parse_mermaid("sequenceDiagram\n    Alice->>Bob: Hi\n").unwrap_err();
    assert_eq!(errors.len(), 1);
    let message = errors[0].to_string();
    assert!(message.contains("sequenceDiagram"), "{message}");
    assert!(!message.contains("Alice"), "{message}");
}

#[test]
fn er_text_skips_style_class_and_accessibility_lines() {
    let text = "erDiagram\n    accTitle: Shop\n    accDescr: Customers and orders\n    \
                CUSTOMER ||--o{ ORDER : places\n    classDef big fill:#f9f\n    class CUSTOMER big\n    \
                style ORDER fill:#bbf\n";
    let diagram = parse_mermaid(text).unwrap();
    assert!(diagram.elements.iter().any(|e| e.text == "CUSTOMER"));
}

#[test]
fn gantt_and_pie_are_headers_cardinal_does_not_read() {
    assert_eq!(mermaid_header("gantt\n  title Plan\n"), Some("gantt"));
    assert!(!mermaid_reads("gantt"));
    assert!(!mermaid_reads("pie"));
}

#[test]
fn flowchart_er_mindmap_and_journey_are_read() {
    for header in ["flowchart", "graph", "erDiagram", "mindmap", "journey"] {
        assert!(mermaid_reads(header), "{header}");
    }
}
