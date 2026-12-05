//! Mermaid C4 diagrams from the mermaid.js.org syntax page read into Cardinal and written back without loss.

// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use cardinal_core::c4::kind_of;
use cardinal_core::extra::{container_boundary, mermaid as keys, TECH};
use cardinal_core::shapes::C4;
use cardinal_core::{Diagram, DiagramKind, Element};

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

fn element<'a>(diagram: &'a Diagram, alias: &str) -> &'a Element {
    diagram
        .elements
        .iter()
        .find(|e| e.extra.get(keys::ID).is_some_and(|a| a == alias))
        .unwrap_or_else(|| panic!("no element {alias}"))
}

fn alias(diagram: &Diagram, id: Option<cardinal_core::ElementId>) -> String {
    id.and_then(|i| diagram.get(i))
        .and_then(|e| e.extra.get(keys::ID).cloned())
        .unwrap_or_default()
}

/// Every element and relation with what Mermaid said about it, without positions.
fn summary(diagram: &Diagram) -> Vec<String> {
    let holder = |e: &Element| alias(diagram, diagram.owner_path(e.id).get(1).copied());
    let mut out: Vec<String> = diagram
        .elements
        .iter()
        .map(|e| match e.line() {
            Some(line) => format!(
                "{} -> {} {:?} {:?} arrows={}/{}",
                alias(diagram, line.a.element),
                alias(diagram, line.line_end.element),
                e.text,
                e.extra,
                line.a.arrow,
                line.line_end.arrow
            ),
            None => format!(
                "{:?} {:?} in {:?} {:?}",
                kind_of(e),
                e.text,
                holder(e),
                e.extra
            ),
        })
        .collect();
    out.sort();
    out.push(format!("diagram {} {:?}", diagram.name, diagram.extra));
    out
}

fn round_trip(name: &str) {
    let first = read(&fixture(name));
    let written = cardinal_interop::mermaid(&first);
    let second = read(&written);
    assert_eq!(summary(&first), summary(&second), "{written}");
}

#[test]
fn a_context_diagram_reads_people_systems_and_nested_boundaries() {
    let diagram = read(&fixture("c4-context.mmd"));
    assert_eq!(diagram.kind, DiagramKind::C4);
    assert_eq!(
        diagram.name,
        "System Context diagram for Internet Banking System"
    );
    let customer = element(&diagram, "customerA");
    assert_eq!(kind_of(customer), Some(C4::Person));
    assert_eq!(
        customer.text,
        "Banking Customer A\nA customer of the bank, with personal bank accounts."
    );
    let mainframe = element(&diagram, "SystemE");
    assert_eq!(kind_of(mainframe), Some(C4::Database));
    assert_eq!(
        mainframe.extra.get(keys::MACRO).map(String::as_str),
        Some("SystemDb_Ext")
    );
    let b2 = element(&diagram, "b2");
    let inner = element(&diagram, "SystemA");
    assert_eq!(diagram.owner_path(inner.id).get(1), Some(&b2.id));
}

#[test]
fn queue_and_external_variants_keep_their_macro() {
    let diagram = read(&fixture("c4-context.mmd"));
    let queue = element(&diagram, "SystemG");
    assert_eq!(kind_of(queue), Some(C4::External));
    assert_eq!(
        queue.extra.get(keys::MACRO).map(String::as_str),
        Some("SystemQueue_Ext")
    );
    let customer = element(&diagram, "customerC");
    assert_eq!(
        customer.extra.get(keys::MACRO).map(String::as_str),
        Some("Person_Ext")
    );
}

#[test]
fn a_generic_boundary_keeps_its_type_as_technology() {
    let diagram = read(&fixture("c4-context.mmd"));
    let b3 = element(&diagram, "b3");
    assert_eq!(kind_of(b3), Some(C4::Boundary));
    assert_eq!(b3.extra.get(TECH).map(String::as_str), Some("boundary"));
    assert_eq!(
        b3.extra.get(keys::MACRO).map(String::as_str),
        Some("Boundary")
    );
}

#[test]
fn style_updates_and_the_layout_config_are_kept() {
    let diagram = read(&fixture("c4-context.mmd"));
    assert_eq!(
        element(&diagram, "customerA")
            .extra
            .get(keys::UPDATE)
            .map(String::as_str),
        Some("$fontColor=\"red\", $bgColor=\"grey\", $borderColor=\"red\"")
    );
    assert_eq!(
        diagram.extra.get(keys::LAYOUT_CONFIG).map(String::as_str),
        Some("$c4ShapeInRow=\"3\", $c4BoundaryInRow=\"1\"")
    );
    let customer = element(&diagram, "customerA").id;
    let styled = diagram
        .elements
        .iter()
        .filter(|e| e.line().is_some_and(|l| l.a.element == Some(customer)))
        .find_map(|e| e.extra.get(keys::UPDATE))
        .expect("a styled relation");
    assert_eq!(
        styled,
        "$textColor=\"blue\", $lineColor=\"blue\", $offsetX=\"5\""
    );
}

#[test]
fn a_bidirectional_relation_has_arrows_at_both_ends() {
    let diagram = read(&fixture("c4-context.mmd"));
    let customer = element(&diagram, "customerA").id;
    let line = diagram
        .elements
        .iter()
        .filter_map(|e| e.line())
        .find(|l| l.a.element == Some(customer))
        .unwrap();
    assert!(line.a.arrow && line.line_end.arrow);
}

#[test]
fn a_relation_technology_is_its_last_line() {
    let diagram = read(&fixture("c4-container.mmd"));
    assert!(diagram.elements.iter().any(|e| e.text == "Uses\n[HTTPS]"));
}

#[test]
fn named_arguments_are_kept_as_written() {
    let diagram = read(&fixture("c4-container.mmd"));
    let customer = element(&diagram, "customer");
    assert_eq!(
        customer.text,
        "Customer\nA customer of the bank, with personal bank accounts"
    );
    assert_eq!(
        customer.extra.get(keys::ARGS).map(String::as_str),
        Some("$tags=\"v1.0\"")
    );
}

#[test]
fn a_back_relation_points_from_its_second_argument() {
    let diagram = read(&fixture("c4-container.mmd"));
    let (database, api) = (
        element(&diagram, "database").id,
        element(&diagram, "backend_api").id,
    );
    let (line, back) = diagram
        .elements
        .iter()
        .find_map(|e| Some((e.line()?, e)).filter(|(_, e)| e.text.starts_with("Reads from")))
        .unwrap();
    assert_eq!(
        (line.a.element, line.line_end.element),
        (Some(api), Some(database))
    );
    assert_eq!(
        back.extra.get(keys::MACRO).map(String::as_str),
        Some("Rel_Back")
    );
}

#[test]
fn a_container_boundary_frames_components() {
    let diagram = read(&fixture("c4-component.mmd"));
    let api = element(&diagram, "api");
    assert!(container_boundary(&api.extra));
    let sign = element(&diagram, "sign");
    assert_eq!(kind_of(sign), Some(C4::Component));
    assert_eq!(
        sign.extra.get(TECH).map(String::as_str),
        Some("MVC Rest Controller")
    );
    assert_eq!(diagram.owner_path(sign.id).get(1), Some(&api.id));
}

#[test]
fn the_dynamic_keyword_is_kept() {
    let diagram = read(&fixture("c4-dynamic.mmd"));
    assert_eq!(
        diagram.extra.get(keys::HEADER).map(String::as_str),
        Some("C4Dynamic")
    );
    let written = cardinal_interop::mermaid(&diagram);
    assert!(written.starts_with("C4Dynamic\n"), "{written}");
}

#[test]
fn deployment_nodes_nest_and_keep_their_type() {
    let diagram = read(&fixture("c4-deployment.mmd"));
    let apache = element(&diagram, "apache");
    assert_eq!(kind_of(apache), Some(C4::Boundary));
    assert_eq!(
        apache.extra.get(TECH).map(String::as_str),
        Some("Apache Tomcat 8.x")
    );
    assert_eq!(
        apache.extra.get(keys::MACRO).map(String::as_str),
        Some("Deployment_Node")
    );
    let path = diagram.owner_path(element(&diagram, "api").id);
    assert_eq!(path.get(1), Some(&apache.id));
    assert_eq!(path.get(3), Some(&element(&diagram, "plc").id));
}

#[test]
fn a_directional_relation_keeps_its_macro() {
    let diagram = read(&fixture("c4-deployment.mmd"));
    let macros: Vec<&str> = diagram
        .elements
        .iter()
        .filter_map(|e| e.extra.get(keys::MACRO).filter(|_| e.line().is_some()))
        .map(String::as_str)
        .collect();
    assert_eq!(macros, ["Rel_U", "Rel_R"]);
}

#[test]
fn a_rel_index_keeps_its_index() {
    let text =
        "C4Dynamic\nPerson(a, \"A\")\nSystem(b, \"B\")\nRelIndex(1, a, b, \"Calls\", \"HTTPS\")\n";
    let diagram = read(text);
    let line = diagram
        .elements
        .iter()
        .find(|e| e.line().is_some())
        .unwrap();
    assert_eq!(line.text, "Calls\n[HTTPS]");
    assert_eq!(line.extra.get(keys::INDEX).map(String::as_str), Some("1"));
    let written = cardinal_interop::mermaid(&diagram);
    assert!(
        written.contains("RelIndex(1, a, b, \"Calls\", \"HTTPS\")"),
        "{written}"
    );
}

#[test]
fn every_c4_fixture_round_trips() {
    for name in [
        "c4-context.mmd",
        "c4-container.mmd",
        "c4-component.mmd",
        "c4-dynamic.mmd",
        "c4-deployment.mmd",
    ] {
        round_trip(name);
    }
}
