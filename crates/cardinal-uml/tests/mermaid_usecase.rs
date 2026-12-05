//! Mermaid use case diagrams (`usecase-beta`) from the mermaid.js.org syntax page read into Cardinal and written back
//! without loss, and the configuration of the UML kinds.

// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use cardinal_core::extra::{mermaid as keys, sketch_level};
use cardinal_core::uml::Relation;
use cardinal_core::{Diagram, DiagramKind, Element, ElementKind};

fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/mermaid")
        .join(name);
    std::fs::read_to_string(&path).expect("fixture exists")
}

fn read(text: &str) -> Diagram {
    let import = cardinal_uml::mermaid::read(text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert!(import.warnings.is_empty(), "{:?}\n{text}", import.warnings);
    import.pages.into_iter().next().expect("a page").diagram
}

fn shape_id(element: &Element) -> &str {
    match &element.kind {
        ElementKind::Shape { shape } => shape,
        _ => "",
    }
}

fn named<'a>(diagram: &'a Diagram, text: &str) -> &'a Element {
    diagram
        .elements
        .iter()
        .find(|e| e.text == text && e.line().is_none())
        .unwrap_or_else(|| panic!("no element {text}"))
}

fn label(diagram: &Diagram, id: Option<cardinal_core::ElementId>) -> String {
    id.and_then(|i| diagram.get(i))
        .map(|e| e.text.clone())
        .unwrap_or_default()
}

/// The line between the elements labelled `from` and `to`.
fn link<'a>(diagram: &'a Diagram, from: &str, to: &str) -> &'a Element {
    diagram
        .elements
        .iter()
        .find(|e| {
            e.line().is_some_and(|l| {
                label(diagram, l.a.element) == from && label(diagram, l.line_end.element) == to
            })
        })
        .unwrap_or_else(|| panic!("no line {from} -> {to}"))
}

/// Every element with its boundary, and every line with its relation, without positions.
fn summary(diagram: &Diagram) -> Vec<String> {
    let boundary = |e: &Element| {
        diagram
            .elements
            .iter()
            .find(|b| {
                shape_id(b) == "uml_system" && b.id != e.id && b.bounds.contains(e.bounds.center())
            })
            .map_or(String::new(), |b| b.text.clone())
    };
    let mut out: Vec<String> = diagram
        .elements
        .iter()
        .map(|e| match e.line() {
            Some(line) => format!(
                "{:?} -> {:?} {:?} {:?} {:?}",
                label(diagram, line.a.element),
                label(diagram, line.line_end.element),
                e.text,
                Relation::of(e, Relation::for_kind(DiagramKind::UseCase)),
                e.extra
            ),
            None => format!(
                "{} {:?} in {:?} {:?}",
                shape_id(e),
                e.text,
                boundary(e),
                e.extra
            ),
        })
        .collect();
    out.sort();
    out.push(format!("diagram {:?} {:?}", diagram.name, diagram.extra));
    out
}

fn round_trip(name: &str) {
    let first = read(&fixture(name));
    let written = cardinal_interop::mermaid(&first);
    let second = read(&written);
    assert_eq!(summary(&first), summary(&second), "{written}");
}

#[test]
fn actors_and_use_cases_sit_in_their_boundary() {
    let diagram = read(&fixture("usecase-basic.mmd"));
    assert_eq!(diagram.kind, DiagramKind::UseCase);
    assert_eq!(shape_id(named(&diagram, "Customer")), "uml_actor");
    let checkout = named(&diagram, "Place order");
    assert_eq!(shape_id(checkout), "uml_use_case");
    let system = named(&diagram, "Order system");
    assert_eq!(shape_id(system), "uml_system");
    assert!(system.bounds.contains(checkout.bounds.center()));
    assert_eq!(
        diagram.extra.get(keys::DIRECTION).map(String::as_str),
        Some("LR")
    );
}

#[test]
fn an_undeclared_end_becomes_a_use_case_and_brackets_draw_a_rectangle() {
    let diagram = read(&fixture("usecase-declarations.mmd"));
    assert_eq!(shape_id(named(&diagram, "Sign in")), "uml_use_case");
    assert_eq!(shape_id(named(&diagram, "Main administrator")), "uml_actor");
    let report = named(&diagram, "Generate report");
    assert_eq!(
        report.extra.get(keys::SHAPE).map(String::as_str),
        Some("[]")
    );
    let reset = named(&diagram, "Reset password");
    assert_eq!(
        reset.extra.get(keys::ID).map(String::as_str),
        Some("Reset_password")
    );
}

#[test]
fn actor_metadata_and_stereotypes_are_kept() {
    let diagram = read(&fixture("usecase-stereotypes.mmd"));
    let agent = named(&diagram, "Sales agent");
    assert_eq!(
        agent.extra.get(keys::TYPE).map(String::as_str),
        Some("business: true")
    );
    assert_eq!(
        agent.extra.get(keys::STEREOTYPE).map(String::as_str),
        Some("Employee")
    );
    let broker = named(&diagram, "Broker");
    assert_eq!(
        broker.extra.get(keys::TYPE).map(String::as_str),
        Some("type: hollow, business: true")
    );
}

#[test]
fn include_extend_and_generalization_become_uml_relations() {
    let diagram = read(&fixture("usecase-include-extend.mmd"));
    let relation = |from: &str, to: &str| {
        Relation::of(
            link(&diagram, from, to),
            Relation::for_kind(DiagramKind::UseCase),
        )
    };
    assert_eq!(relation("Checkout", "Payment"), Some(Relation::Include));
    assert_eq!(relation("ApplyCoupon", "Checkout"), Some(Relation::Extend));
    assert_eq!(relation("Admin", "Person"), Some(Relation::Generalization));
}

#[test]
fn an_association_label_is_the_line_text() {
    let diagram = read(&fixture("usecase-labelled.mmd"));
    assert_eq!(
        link(&diagram, "User", "Login").text,
        "include account details"
    );
}

#[test]
fn circle_cross_and_reversed_operators_are_kept() {
    let diagram = read(&fixture("usecase-associations.mmd"));
    let arrow = |from: &str, to: &str| link(&diagram, from, to).extra.get(keys::ARROW).cloned();
    let heads = |from: &str, to: &str| {
        let line = link(&diagram, from, to).line().unwrap();
        (line.a.arrow, line.line_end.arrow)
    };
    assert_eq!(heads("Start", "Support"), (true, false));
    assert_eq!(arrow("Start", "Support"), None);
    assert_eq!(heads("User", "Finish"), (false, false));
    assert_eq!(arrow("User", "Finish").as_deref(), Some("--x"));
    assert_eq!(arrow("Finish", "Support").as_deref(), Some("x--"));
}

#[test]
fn edge_ids_and_styling_statements_are_kept() {
    let diagram = read(&fixture("usecase-edge-ids.mmd"));
    let opens = link(&diagram, "Customer", "Checkout");
    assert_eq!(
        opens.extra.get(keys::EDGE).map(String::as_str),
        Some("opens")
    );
    assert_eq!(opens.text, "starts checkout");
    assert_eq!(
        opens.extra.get(keys::ARROW).map(String::as_str),
        Some("-- --->")
    );
    let kept = diagram
        .extra
        .get(keys::STATEMENTS)
        .expect("statements kept");
    assert!(kept.contains("opens@{ animation: fast }"), "{kept}");
    assert!(kept.starts_with("classDef emphasized"), "{kept}");
}

#[test]
fn a_note_is_attached_to_its_target_by_a_dotted_line() {
    let diagram = read(&fixture("usecase-notes.mmd"));
    let note = named(&diagram, "Requires an **active session**");
    assert_eq!(shape_id(note), "uml_use_case_note");
    let line = link(&diagram, "Requires an **active session**", "Sign in");
    assert!(line.line().is_some_and(|l| l.dashed));
}

#[test]
fn json_tables_and_accessibility_blocks_are_kept_as_written() {
    let json = read(&fixture("usecase-json.mmd"));
    let kept = json.extra.get(keys::STATEMENTS).unwrap();
    assert!(
        kept.starts_with("json Payload@{\n  \"2\": \"second in source\","),
        "{kept}"
    );
    let access = read(&fixture("usecase-accessibility.mmd"));
    let kept = access.extra.get(keys::STATEMENTS).unwrap();
    assert!(
        kept.starts_with("accTitle: Account access use cases\naccDescr {"),
        "{kept}"
    );
}

#[test]
fn a_use_case_diagram_keeps_its_configuration() {
    let diagram = read(&fixture("usecase-config.mmd"));
    assert_eq!(
        diagram.extra.get(keys::CONFIG).map(String::as_str),
        Some("theme: default\nlook: classic\nlayout: dagre")
    );
}

#[test]
fn every_use_case_fixture_round_trips() {
    for name in [
        "usecase-basic.mmd",
        "usecase-config.mmd",
        "usecase-declarations.mmd",
        "usecase-actor-variants.mmd",
        "usecase-stereotypes.mmd",
        "usecase-labels.mmd",
        "usecase-markdown.mmd",
        "usecase-boundary.mmd",
        "usecase-boundary-quoted.mmd",
        "usecase-associations.mmd",
        "usecase-labelled.mmd",
        "usecase-include-extend.mmd",
        "usecase-edge-ids.mmd",
        "usecase-notes.mmd",
        "usecase-json.mmd",
        "usecase-styling.mmd",
        "usecase-accessibility.mmd",
        "usecase-complete.mmd",
    ] {
        round_trip(name);
    }
}

#[test]
fn a_sequence_diagram_keeps_a_hand_drawn_look_and_its_theme() {
    let text = format!(
        "---\nconfig:\n  look: handDrawn\n  theme: neutral\n---\n{}",
        fixture("notes.mmd")
    );
    let first = read(&text);
    assert_eq!(sketch_level(&first.extra), Some(1));
    let written = cardinal_interop::mermaid(&first);
    assert!(
        written.starts_with(
            "---\nconfig:\n  look: handDrawn\n  theme: neutral\n---\nsequenceDiagram\n"
        ),
        "{written}"
    );
    assert_eq!(read(&written).extra, first.extra);
}

#[test]
fn a_class_diagram_after_a_directive_is_still_recognised() {
    let text =
        "%%{init: { 'logLevel': 'debug', 'theme': 'dark' } }%%\nclassDiagram\n  Animal <|-- Duck\n";
    assert_eq!(cardinal_uml::mermaid::kind(text), Some("classDiagram"));
    let diagram = read(text);
    assert!(diagram.extra.contains_key(keys::INIT));
}
