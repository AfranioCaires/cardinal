//! Diagrams Cardinal writes as PlantUML or Mermaid read back with the same elements and lines.

// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::expect_used)]

use cardinal_core::{Diagram, ElementKind};

fn counts(diagram: &Diagram) -> (usize, usize) {
    let lines = diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Line(_)))
        .count();
    (diagram.elements.len() - lines, lines)
}

fn first(imp: cardinal_uml::Import) -> Diagram {
    imp.pages.into_iter().next().expect("a page").diagram
}

const CLASSES: &str = "classDiagram\n  class Animal {\n    <<abstract>>\n    +String name\n    +move(int d) bool\n  }\n  \
     class Duck\n  class Pond\n  Animal <|-- Duck\n  Duck \"1\" --> \"*\" Pond : lives in\n  Pond *-- Animal\n";

const SEQUENCE: &str = "sequenceDiagram\n  participant A as Alice\n  participant B as Bob\n  A->>B: Hello\n  B-->>A: Hi\n  A-)B: bye\n";

const STATES: &str = "stateDiagram-v2\n  [*] --> Idle\n  Idle --> Busy : job\n  Busy --> Idle : done\n  Busy --> [*]\n";

#[test]
fn class_sequence_and_state_diagrams_survive_both_text_formats() {
    for src in [CLASSES, SEQUENCE, STATES] {
        let diagram = first(cardinal_uml::mermaid::read(src).expect("reads the source"));
        let want = counts(&diagram);

        let mmd = cardinal_interop::mermaid(&diagram);
        let back =
            first(cardinal_uml::mermaid::read(&mmd).unwrap_or_else(|e| panic!("{e}\n{mmd}")));
        assert_eq!(counts(&back), want, "Mermaid round trip of\n{mmd}");

        let puml = cardinal_interop::plantuml(&diagram);
        let imp =
            cardinal_uml::plantuml::read(puml.as_bytes()).unwrap_or_else(|e| panic!("{e}\n{puml}"));
        assert_eq!(counts(&first(imp)), want, "PlantUML round trip of\n{puml}");
    }
}

#[test]
fn use_case_diagrams_survive_plantuml() {
    let src = "@startuml\nactor Customer\nusecase (Checkout) as C\n(Pay)\nCustomer --> C\nC .> (Pay) : <<include>>\n@enduml\n";
    let diagram = first(cardinal_uml::plantuml::read(src.as_bytes()).expect("reads"));
    assert_eq!(diagram.kind, cardinal_core::DiagramKind::UseCase);
    let want = counts(&diagram);
    let puml = cardinal_interop::plantuml(&diagram);
    let back = first(
        cardinal_uml::plantuml::read(puml.as_bytes()).unwrap_or_else(|e| panic!("{e}\n{puml}")),
    );
    assert_eq!(counts(&back), want, "PlantUML round trip of\n{puml}");
}

#[test]
fn c4_plantuml_reads_into_a_c4_diagram() {
    let src = "@startuml\n!include https://example.invalid/C4_Container.puml\nPerson(user, \"User\", \"A customer\")\n\
               System_Boundary(shop, \"Shop\") {\n  Container(web, \"Web app\", \"React\", \"The store front\")\n  \
               ContainerDb(db, \"Database\", \"PostgreSQL\")\n}\nSystem_Ext(pay, \"Payments\")\n\
               Rel(user, web, \"Uses\", \"HTTPS\")\nRel(web, db, \"Reads\")\nRel_Back(pay, web, \"Calls\")\n@enduml\n";
    let diagram = first(cardinal_uml::plantuml::read(src.as_bytes()).expect("reads"));
    assert_eq!(diagram.kind, cardinal_core::DiagramKind::C4);
    assert_eq!(counts(&diagram), (5, 3));
    let shape = |text: &str| {
        diagram
            .elements
            .iter()
            .find(|e| e.text.starts_with(text))
            .and_then(|e| match &e.kind {
                ElementKind::Shape { shape } => Some(shape.to_string()),
                _ => None,
            })
    };
    assert_eq!(shape("User").as_deref(), Some("c4_person"));
    assert_eq!(shape("Database").as_deref(), Some("c4_database"));
    assert_eq!(shape("Payments").as_deref(), Some("c4_external"));
    let web = diagram
        .elements
        .iter()
        .find(|e| e.text.starts_with("Web app"))
        .unwrap();
    let shop = diagram.elements.iter().find(|e| e.text == "Shop").unwrap();
    assert_eq!(web.extra.get("tech").map(String::as_str), Some("React"));
    let (outer, inner) = (shop.bounds, web.bounds);
    assert!(
        outer.x <= inner.x
            && outer.y <= inner.y
            && outer.right() >= inner.right()
            && outer.bottom() >= inner.bottom()
    );
}
