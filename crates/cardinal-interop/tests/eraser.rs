//! Eraser diagram-as-code text for its five kinds, read into Cardinal and written back without loss.
//!
//! The fixtures named after a kind and a feature (`cloud-nested-groups.eraser`, `erd-products.eraser`...) are
//! examples copied verbatim from the syntax pages of docs.eraser.io, and `sequence-api.eraser` is the `code` of the
//! example on its API reference page. `cloud-checkout.eraser`, `flowchart-triage.eraser`, `erd-billing.eraser`,
//! `sequence-checkout.eraser` and `bpmn-expense.eraser` were written for these tests, to combine every feature of
//! their kind in one diagram.

// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use cardinal_core::extra::{self, eraser as keys};
use cardinal_core::{ConstraintKind, Diagram, DiagramKind, Element, ElementKind};
use cardinal_interop::{
    apply_eraser, eraser, eraser_kind, looks_like_eraser, parse_eraser, parse_eraser_as, EraserKind,
};

fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/eraser")
        .join(name);
    std::fs::read_to_string(&path).expect("fixture exists")
}

/// Reads fixture `name` as `kind`, which must go without a warning.
fn read(name: &str, kind: EraserKind) -> Diagram {
    let read = parse_eraser_as(&fixture(name), kind).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    assert!(read.warnings.is_empty(), "{name}: {:?}", read.warnings);
    read.diagram
}

fn named<'a>(diagram: &'a Diagram, text: &str) -> &'a Element {
    diagram
        .elements
        .iter()
        .find(|e| e.text == text && e.line().is_none())
        .unwrap_or_else(|| panic!("no element {text:?}"))
}

fn shape(element: &Element) -> &str {
    match &element.kind {
        ElementKind::Shape { shape } => shape,
        _ => "",
    }
}

fn owner_text(diagram: &Diagram, element: &Element) -> String {
    element
        .owner
        .and_then(|o| diagram.get(o))
        .map_or_else(String::new, |o| o.text.clone())
}

/// Every line as `from connector to: label`, the connector told by its arrowheads and dashes.
fn connections(diagram: &Diagram) -> Vec<String> {
    let text = |id: Option<cardinal_core::ElementId>| {
        id.and_then(|i| diagram.get(i))
            .map_or_else(String::new, |e| e.text.clone())
    };
    diagram
        .elements
        .iter()
        .filter_map(|e| {
            let line = e.line()?;
            let connector = match (line.a.arrow, line.line_end.arrow, line.dashed) {
                (false, true, false) => ">",
                (true, false, false) => "<",
                (true, true, false) => "<>",
                (false, false, true) => "--",
                (false, true, true) => "-->",
                (true, false, true) => "<--",
                (true, true, true) => "<-->",
                (false, false, false) => "-",
            };
            Some(format!(
                "{} {connector} {}: {}",
                text(line.a.element),
                text(line.line_end.element),
                e.text
            ))
        })
        .collect()
}

/// What a diagram says, without positions: every element with its shape, holder and extras, and the diagram's own.
fn summary(diagram: &Diagram) -> Vec<String> {
    let mut out: Vec<String> = diagram
        .elements
        .iter()
        .filter(|e| e.line().is_none())
        .map(|e| {
            format!(
                "{} {:?} in {:?} {:?} {:?} {:?}",
                shape(e),
                e.text,
                owner_text(diagram, e),
                e.extra,
                e.style.border,
                e.table()
            )
        })
        .collect();
    out.sort();
    let mut lines = connections(diagram);
    lines.sort();
    out.extend(lines);
    out.push(format!(
        "{:?} {:?} {:?}",
        diagram.kind, diagram.name, diagram.extra
    ));
    out
}

/// Writes `diagram`, reads it back and checks that nothing was lost and that writing again gives the same text.
fn round_trip(diagram: &Diagram) -> String {
    let written = eraser(diagram);
    let again = parse_eraser(&written).unwrap_or_else(|e| panic!("{written}\n{e:?}"));
    assert!(again.warnings.is_empty(), "{written}\n{:?}", again.warnings);
    assert_eq!(summary(&again.diagram), summary(diagram), "{written}");
    assert_eq!(eraser(&again.diagram), written);
    written
}

#[test]
fn nested_groups_become_zones_holding_their_members() {
    let diagram = read("cloud-nested-groups.eraser", EraserKind::CloudArchitecture);
    assert_eq!(diagram.kind, DiagramKind::SystemDesign);
    assert_eq!(shape(named(&diagram, "VPC Subnet")), "sys_zone");
    let main = named(&diagram, "Main Server");
    assert_eq!(shape(main), "sys_zone");
    assert_eq!(owner_text(&diagram, main), "VPC Subnet");
    let server = named(&diagram, "Server");
    assert_eq!(owner_text(&diagram, server), "Main Server");
    assert_eq!(shape(server), "sys_icon");
    assert_eq!(
        server.extra.get(extra::ICON).map(String::as_str),
        Some("aws/ec2")
    );
    let data = named(&diagram, "Data");
    assert_eq!(
        data.extra.get(extra::ICON).map(String::as_str),
        Some("aws/rds")
    );
    assert!(main.bounds.contains(server.bounds.center()));
    round_trip(&diagram);
}

#[test]
fn group_properties_stay_on_the_zone() {
    let diagram = read("cloud-group-props.eraser", EraserKind::CloudArchitecture);
    let group = named(&diagram, "Main Server");
    assert_eq!(shape(group), "sys_zone");
    assert_eq!(
        group.extra.get(keys::ICON).map(String::as_str),
        Some("aws-ec2")
    );
    assert_eq!(
        group.extra.get(keys::COLOR).map(String::as_str),
        Some("blue")
    );
    assert!(group.style.border.is_some());
    round_trip(&diagram);
}

#[test]
fn a_fan_out_connects_the_node_to_every_listed_one() {
    let diagram = read("cloud-fan-out.eraser", EraserKind::CloudArchitecture);
    assert_eq!(
        connections(&diagram),
        [
            "Server > Worker1: ",
            "Server > Worker2: ",
            "Server > Worker3: "
        ]
    );
    round_trip(&diagram);
}

#[test]
fn a_connection_label_and_color_go_on_the_line() {
    let diagram = read(
        "cloud-connection-props.eraser",
        EraserKind::CloudArchitecture,
    );
    assert_eq!(
        connections(&diagram),
        ["Storage > Server: Cache Hit", "Storage > Server: "]
    );
    let colored: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| e.line().is_some())
        .collect();
    assert!(colored
        .iter()
        .all(|e| e.extra.get(keys::COLOR).map(String::as_str) == Some("green")));
    let written = round_trip(&diagram);
    assert!(written.contains("Storage > Server: Cache Hit [color: green]\n"));
    assert!(written.contains("Storage > Server: [color: green]\n"));
}

#[test]
fn a_quoted_name_keeps_its_reserved_characters() {
    let diagram = read("cloud-quoted-name.eraser", EraserKind::CloudArchitecture);
    named(&diagram, "https://localhost:8080");
    let written = round_trip(&diagram);
    assert!(written.contains("User > \"https://localhost:8080\": GET\n"));
}

#[test]
fn a_line_break_in_a_label_becomes_a_new_line() {
    let diagram = read("cloud-wrap.eraser", EraserKind::CloudArchitecture);
    let node = named(&diagram, "web-01\n10.0.12.34");
    assert_eq!(
        node.extra.get(keys::NAME).map(String::as_str),
        Some("web-01")
    );
    assert_eq!(
        diagram.extra.get(keys::STATEMENTS).map(String::as_str),
        Some("wrap off")
    );
    let written = round_trip(&diagram);
    assert!(written.contains("web-01 [label: \"web-01\\n10.0.12.34\", icon: aws-ec2]\n"));
}

#[test]
fn nodes_keep_distinct_names_when_their_labels_repeat() {
    let diagram = read("cloud-labels.eraser", EraserKind::CloudArchitecture);
    let labelled: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| e.text == "server")
        .collect();
    assert_eq!(labelled.len(), 2);
    let written = round_trip(&diagram);
    assert!(written.contains("Server_A [label: server]\n"));
    assert!(written.contains("Server_B [label: server]\n"));
}

#[test]
fn a_color_mode_draws_the_diagram_in_its_preset_and_node_styles_are_kept() {
    let diagram = read("styling-color-mode.eraser", EraserKind::Flowchart);
    assert_eq!(
        extra::style_preset(&diagram.extra),
        extra::StylePreset::Bold
    );
    assert_eq!(diagram.extra.get(keys::STATEMENTS), None);
    let server = named(&diagram, "Server");
    assert_eq!(
        server.extra.get(keys::PROPS).map(String::as_str),
        Some("colorMode: bold")
    );
    let written = round_trip(&diagram);
    assert!(written.contains("colorMode bold\n"));
    assert!(written.contains("Server [color: green, colorMode: bold]\n"));
}

#[test]
fn a_style_mode_draws_the_diagram_in_its_preset() {
    let diagram = parse_eraser_as("styleMode watercolor\nA > B\n", EraserKind::Flowchart)
        .unwrap()
        .diagram;
    assert_eq!(
        extra::style_preset(&diagram.extra),
        extra::StylePreset::Watercolor
    );
    assert!(round_trip(&diagram).contains("styleMode watercolor\n"));
}

#[test]
fn a_second_mode_is_kept_as_written_since_one_preset_is_drawn() {
    let text = "colorMode pastel\nstyleMode shadow\nA > B\n";
    let diagram = parse_eraser_as(text, EraserKind::Flowchart)
        .unwrap()
        .diagram;
    assert_eq!(
        extra::style_preset(&diagram.extra),
        extra::StylePreset::Pastel
    );
    assert_eq!(
        diagram.extra.get(keys::STATEMENTS).map(String::as_str),
        Some("styleMode shadow")
    );
    let written = round_trip(&diagram);
    assert!(written.contains("colorMode pastel\nstyleMode shadow\n"));
}

#[test]
fn a_preset_chosen_in_cardinal_replaces_the_mode_kept_as_written() {
    let text = "colorMode pastel\nstyleMode shadow\nA > B\n";
    let mut diagram = parse_eraser_as(text, EraserKind::Flowchart)
        .unwrap()
        .diagram;
    extra::set_style_preset(&mut diagram.extra, extra::StylePreset::Watercolor);
    let written = eraser(&diagram);
    assert!(written.contains("styleMode watercolor\n"));
    assert!(!written.contains("shadow"));
    assert!(!written.contains("colorMode"));
}

#[test]
fn a_web_link_becomes_the_element_link_and_other_links_are_kept() {
    let text = "Docs [link: https://example.com/a]\nPlan [link: other-diagram]\nDocs > Plan\n";
    let diagram = parse_eraser_as(text, EraserKind::Flowchart)
        .unwrap()
        .diagram;
    assert_eq!(named(&diagram, "Docs").link, "https://example.com/a");
    let plan = named(&diagram, "Plan");
    assert!(plan.link.is_empty());
    assert_eq!(
        plan.extra.get(keys::PROPS).map(String::as_str),
        Some("link: other-diagram")
    );
    let written = round_trip(&diagram);
    assert!(written.contains("Docs [link: \"https://example.com/a\"]\n"));
    assert!(written.contains("Plan [link: other-diagram]\n"));
}

#[test]
fn wrap_off_turns_wrapping_off_on_the_element() {
    let text = "Notes [wrap: OFF]\nMore [wrap: false]\nNotes > More\n";
    let diagram = parse_eraser_as(text, EraserKind::Flowchart)
        .unwrap()
        .diagram;
    for name in ["Notes", "More"] {
        let element = named(&diagram, name);
        assert_eq!(element.style.wrap, Some(false));
        assert!(!element.extra.contains_key(keys::PROPS));
    }
}

#[test]
fn wrap_on_leaves_the_element_wrapping() {
    let text = "Notes [wrap: on]\nMore [wrap: True]\nNotes > More\n";
    let diagram = parse_eraser_as(text, EraserKind::Flowchart)
        .unwrap()
        .diagram;
    for name in ["Notes", "More"] {
        let element = named(&diagram, name);
        assert_eq!(element.style.wrap, None);
        assert!(!element.extra.contains_key(keys::PROPS));
    }
}

#[test]
fn wrap_off_is_written_back_and_a_stale_kept_wrap_is_dropped() {
    let text = "Notes [wrap: off]\nMore\nNotes > More\n";
    let mut diagram = parse_eraser_as(text, EraserKind::Flowchart)
        .unwrap()
        .diagram;
    let written = eraser(&diagram);
    assert!(written.contains("Notes [wrap: off]\n"), "{written}");
    let again = parse_eraser(&written).unwrap().diagram;
    assert_eq!(named(&again, "Notes").style.wrap, Some(false));
    assert_eq!(eraser(&again), written);
    let more = diagram
        .elements
        .iter_mut()
        .find(|e| e.text == "More")
        .unwrap();
    more.extra.insert(keys::PROPS.into(), "wrap: off".into());
    let written = eraser(&diagram);
    assert!(written.contains("More\n"), "{written}");
    assert!(!written.contains("More [wrap"), "{written}");
}

#[test]
fn a_connection_style_is_kept_on_its_line() {
    let diagram = read("styling-connector.eraser", EraserKind::Flowchart);
    let line = diagram
        .elements
        .iter()
        .find(|e| e.line().is_some())
        .unwrap();
    assert_eq!(
        line.extra.get(keys::PROPS).map(String::as_str),
        Some("connectorStyle: arc")
    );
    let written = round_trip(&diagram);
    assert!(written.contains("connectorStyle straight\n"));
    assert!(written.contains("A > B: [connectorStyle: arc]\n"));
}

#[test]
fn the_legend_is_kept_as_written() {
    let diagram = read("legend.eraser", EraserKind::Flowchart);
    assert_eq!(
        diagram.extra.get(keys::LEGEND).map(String::as_str),
        Some("legend {\n  [connection: -->, label: Async]\n  [color: red, label: Error]\n  [icon: aws-lambda, label: Lambda]\n  [shape: diamond, label: Decision]\n}")
    );
    round_trip(&diagram);
}

#[test]
fn icons_pick_bundled_services_and_general_shapes_and_keep_their_names() {
    let diagram = read("cloud-checkout.eraser", EraserKind::CloudArchitecture);
    let browser = named(&diagram, "Browser");
    assert_eq!(shape(browser), "sys_client");
    let receipts = named(&diagram, "Receipts");
    assert_eq!(
        receipts.extra.get(extra::ICON).map(String::as_str),
        Some("aws/s3")
    );
    let stripe = named(&diagram, "Stripe");
    assert_eq!(shape(stripe), "sys_service");
    assert_eq!(
        stripe.extra.get(extra::ICON).map(String::as_str),
        Some("custom/stripe-payments")
    );
    assert_eq!(
        stripe.extra.get(keys::ICON).map(String::as_str),
        Some("stripe-payments")
    );
}

#[test]
fn an_icon_no_bundled_icon_draws_names_the_projects_own_icon() {
    let read = parse_eraser_as(
        "Billing [icon: acme-billing]\n",
        EraserKind::CloudArchitecture,
    )
    .unwrap();
    let billing = named(&read.diagram, "Billing");
    assert_eq!(
        billing.extra.get(extra::ICON).map(String::as_str),
        Some("custom/acme-billing")
    );
}

#[test]
fn a_node_showing_the_projects_own_icon_is_written_with_its_name() {
    let mut diagram = parse_eraser_as("Billing\n", EraserKind::CloudArchitecture)
        .unwrap()
        .diagram;
    let id = named(&diagram, "Billing").id;
    let billing = diagram.get_mut(id).unwrap();
    billing
        .extra
        .insert(extra::ICON.into(), extra::custom_icon_id("acme-billing"));
    let written = eraser(&diagram);
    assert!(
        written.contains("Billing [icon: acme-billing]"),
        "{written}"
    );
    let again = parse_eraser(&written).unwrap().diagram;
    assert_eq!(
        named(&again, "Billing")
            .extra
            .get(extra::ICON)
            .map(String::as_str),
        Some("custom/acme-billing")
    );
}

#[test]
fn a_cloud_architecture_diagram_round_trips() {
    let text = fixture("cloud-checkout.eraser");
    assert_eq!(eraser_kind(&text), EraserKind::CloudArchitecture);
    let read = parse_eraser(&text).unwrap();
    assert!(read.warnings.is_empty(), "{:?}", read.warnings);
    let diagram = read.diagram;
    assert_eq!(diagram.name, "Checkout service");
    assert_eq!(
        extra::flow_direction(&diagram.extra),
        Some(extra::FlowDirection::Down)
    );
    assert_eq!(
        diagram.extra.get(keys::STATEMENTS).map(String::as_str),
        Some("typeface clean")
    );
    assert_eq!(
        extra::style_preset(&diagram.extra),
        extra::StylePreset::Pastel
    );
    let mut lines = connections(&diagram);
    lines.sort();
    assert_eq!(
        lines,
        [
            "API Gateway > Checkout: ",
            "Browser > Load Balancer: ",
            "Checkout --> Receipts: Async upload",
            "Checkout > Orders DB: ",
            "Checkout > Payments: ",
            "Load Balancer > API Gateway: ",
            "Mobile App > Load Balancer: ",
            "Orders DB - Receipts: ",
            "Payments <--> Stripe: Charge card",
        ]
    );
    let written = round_trip(&diagram);
    assert!(written.starts_with("// cloud-architecture-diagram\ntitle Checkout service\n"));
}

#[test]
fn a_group_lists_its_members_separated_by_commas() {
    let diagram = read("flow-groups.eraser", EraserKind::Flowchart);
    assert_eq!(diagram.kind, DiagramKind::Flowchart);
    for issue in ["Issue1", "Issue2", "Issue3"] {
        assert_eq!(owner_text(&diagram, named(&diagram, issue)), "Loop");
    }
    round_trip(&diagram);
}

#[test]
fn groups_nest_inside_groups() {
    let diagram = read("flow-nested-groups.eraser", EraserKind::Flowchart);
    assert_eq!(
        owner_text(&diagram, named(&diagram, "Inner Loop")),
        "Outer Loop"
    );
    assert_eq!(
        owner_text(&diagram, named(&diagram, "Issue2")),
        "Inner Loop"
    );
    assert_eq!(
        owner_text(&diagram, named(&diagram, "Issue3")),
        "Outer Loop"
    );
    round_trip(&diagram);
}

#[test]
fn a_chain_connects_each_stop_to_the_next() {
    let diagram = read("flow-chain.eraser", EraserKind::Flowchart);
    assert_eq!(
        connections(&diagram),
        ["Issue > Bug: ", "Bug > Duplicate?: "]
    );
    round_trip(&diagram);
}

#[test]
fn a_fan_out_in_a_flow_chart_branches() {
    let diagram = read("flow-fan-out.eraser", EraserKind::Flowchart);
    assert_eq!(
        connections(&diagram),
        ["Issue > Bug: ", "Issue > Feature: "]
    );
    round_trip(&diagram);
}

#[test]
fn flow_chart_shapes_become_flowchart_shapes_and_the_others_are_kept() {
    let diagram = read("flowchart-triage.eraser", EraserKind::Flowchart);
    let shapes: Vec<(&str, &str)> = [
        "Start", "Triage", "Spec", "Queue", "Sync", "Hold", "Archive", "Bug",
    ]
    .into_iter()
    .map(|n| (n, shape(named(&diagram, n))))
    .collect();
    assert_eq!(
        shapes,
        [
            ("Start", "flow_terminator"),
            ("Triage", "flow_decision"),
            ("Spec", "flow_document"),
            ("Queue", "free_cylinder"),
            ("Sync", "flow_connector"),
            ("Hold", "flow_parallelogram"),
            ("Archive", "free_hexagon"),
            ("Bug", "flow_process"),
        ]
    );
    let duplicate = named(&diagram, "Duplicate, maybe?");
    assert_eq!(
        duplicate.extra.get(keys::NAME).map(String::as_str),
        Some("Duplicate?")
    );
    assert_eq!(owner_text(&diagram, duplicate), "Review");
}

#[test]
fn an_eraser_parallelogram_reads_as_the_native_parallelogram() {
    let diagram = read("flowchart-triage.eraser", EraserKind::Flowchart);
    let hold = named(&diagram, "Hold");
    assert_eq!(shape(hold), "flow_parallelogram");
    assert!(!hold.extra.contains_key(keys::SHAPE));
}

#[test]
fn an_eraser_ellipse_and_triangle_read_as_flowchart_shapes() {
    let text = "Round [shape: ellipse]\nPoint [shape: triangle]\nRound > Point\n";
    let diagram = parse_eraser_as(text, EraserKind::Flowchart)
        .unwrap()
        .diagram;
    assert_eq!(shape(named(&diagram, "Round")), "flow_ellipse");
    assert_eq!(shape(named(&diagram, "Point")), "flow_triangle");
    let written = round_trip(&diagram);
    assert!(written.contains("Round [shape: ellipse]\n"), "{written}");
    assert!(written.contains("Point [shape: triangle]\n"), "{written}");
}

#[test]
fn every_connector_draws_its_arrowheads_and_dashes() {
    let diagram = read("flowchart-triage.eraser", EraserKind::Flowchart);
    let lines = connections(&diagram);
    for expected in [
        "Feature -- Spec: ",
        "Spec <-- Queue: ",
        "Queue <> Sync: ",
        "Sync - Hold: ",
        "Hold <--> Archive: ",
        "Triage > Bug: is a bug",
    ] {
        assert!(
            lines.iter().any(|l| l == expected),
            "{expected} in {lines:?}"
        );
    }
}

#[test]
fn a_flow_chart_round_trips() {
    let text = fixture("flowchart-triage.eraser");
    assert_eq!(eraser_kind(&text), EraserKind::Flowchart);
    let diagram = read("flowchart-triage.eraser", EraserKind::Flowchart);
    let written = round_trip(&diagram);
    assert!(written.contains("Hold [shape: parallelogram, color: yellow]\n"));
    assert!(written.contains("Hold <--> Archive: [color: blue]\n"));
}

#[test]
fn attribute_types_and_key_marks_become_fields() {
    let diagram = read("erd-products.eraser", EraserKind::EntityRelationship);
    assert_eq!(diagram.kind, DiagramKind::Logical);
    let table = named(&diagram, "products").table().unwrap();
    let fields: Vec<(&str, &str, bool)> = table
        .fields
        .iter()
        .map(|f| (f.name.as_str(), f.data_type.as_str(), f.primary_key))
        .collect();
    assert_eq!(
        fields,
        [
            ("id", "int", true),
            ("format", "enum(DVD, Blu-ray)", false),
            ("price", "decimal(10,2)", false)
        ]
    );
    let written = round_trip(&diagram);
    assert!(written.contains("  format \"enum(DVD, Blu-ray)\"\n"));
}

#[test]
fn a_relationship_between_attributes_becomes_a_foreign_key() {
    let diagram = read("erd-relation-color.eraser", EraserKind::EntityRelationship);
    let teams = named(&diagram, "teams");
    let users = named(&diagram, "users");
    let table = users.table().unwrap();
    let key = table
        .constraints
        .iter()
        .find(|c| c.kind == ConstraintKind::ForeignKey)
        .expect("a foreign key");
    assert_eq!(key.references, Some(teams.id));
    let line = key.line.and_then(|l| diagram.get(l)).expect("its line");
    assert_eq!(
        line.extra.get(keys::COLOR).map(String::as_str),
        Some("green")
    );
    let written = round_trip(&diagram);
    assert!(written.contains("users.teamId > teams.id: [color: green]\n"));
}

#[test]
fn a_relationship_between_entities_becomes_a_free_line() {
    let diagram = read("erd-entity-relation.eraser", EraserKind::EntityRelationship);
    assert!(named(&diagram, "users")
        .table()
        .unwrap()
        .constraints
        .iter()
        .all(|c| c.kind != ConstraintKind::ForeignKey));
    let written = round_trip(&diagram);
    assert!(written.contains("users > teams\n"));
}

#[test]
fn a_quoted_entity_name_keeps_its_slash() {
    let diagram = read("erd-quoted.eraser", EraserKind::EntityRelationship);
    let entity = named(&diagram, "CI/CD");
    assert_eq!(
        entity.extra.get(keys::ICON).map(String::as_str),
        Some("gear")
    );
    let written = round_trip(&diagram);
    assert!(written.contains("\"CI/CD\" [icon: gear] {\n  id string pk\n}\n"));
}

#[test]
fn an_entity_relationship_diagram_round_trips_every_cardinality() {
    let text = fixture("erd-billing.eraser");
    assert_eq!(eraser_kind(&text), EraserKind::EntityRelationship);
    let diagram = read("erd-billing.eraser", EraserKind::EntityRelationship);
    assert_eq!(
        diagram.extra.get(extra::NOTATION).map(String::as_str),
        Some("crows_foot")
    );
    let email = named(&diagram, "users")
        .table()
        .unwrap()
        .fields
        .iter()
        .find(|f| f.name == "email")
        .cloned()
        .unwrap();
    assert!(email.unique);
    assert_eq!(email.complement, "not null");
    let written = round_trip(&diagram);
    for relationship in [
        "users.teamId > teams.id\n",
        "users.id < invoices.ownerId: [color: green]\n",
        "profiles.userId - users.id\n",
        "invoices.id <> tags.id\n",
        "teams > tags\n",
    ] {
        assert!(
            written.contains(relationship),
            "{relationship}in\n{written}"
        );
    }
}

#[test]
fn the_api_example_reads_columns_messages_an_activation_and_a_loop() {
    let diagram = read("sequence-api.eraser", EraserKind::Sequence);
    assert_eq!(diagram.kind, DiagramKind::Sequence);
    let count = |id: &str| diagram.elements.iter().filter(|e| shape(e) == id).count();
    assert_eq!(count("uml_lifeline"), 3);
    assert_eq!(count("uml_activation"), 1);
    assert_eq!(count("uml_fragment"), 1);
    assert_eq!(
        connections(&diagram),
        [
            "Client > Server: Data request",
            "Server <> Service: Service request",
            "Service > Service: Check availability",
            "Server - Service: Data processing",
            "Server --> Client: Data response",
        ]
    );
    let fragment = diagram
        .elements
        .iter()
        .find(|e| shape(e) == "uml_fragment")
        .unwrap();
    assert_eq!(fragment.text, "loop until success");
    let written = round_trip(&diagram);
    assert!(written.contains("Client > Server: Data request\nactivate Server\n"));
    assert!(written.contains(
        "loop [label: until success, color: green] {\n  Service > Service: Check availability\n}\n"
    ));
}

#[test]
fn alt_and_else_blocks_become_one_fragment_with_a_section() {
    let diagram = read("sequence-alt.eraser", EraserKind::Sequence);
    let fragments: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| shape(e) == "uml_fragment")
        .collect();
    assert_eq!(fragments.len(), 1);
    assert_eq!(fragments[0].text, "alt if complete\nelse if failed");
    let written = round_trip(&diagram);
    assert!(written.contains(
        "alt [label: if complete] {\n  Server > Client: Success\n}\nelse [label: if failed] {\n  Server > Client: Failure\n}\n"
    ));
}

#[test]
fn order_puts_the_listed_columns_first() {
    let diagram = read("sequence-order.eraser", EraserKind::Sequence);
    let server = named(&diagram, "Server");
    let client = named(&diagram, "Client");
    assert!(server.bounds.x < client.bounds.x);
    let written = round_trip(&diagram);
    assert!(written.contains("Server\nClient\n"));
}

#[test]
fn columns_take_properties_written_inside_a_message() {
    let diagram = read("sequence-inline-props.eraser", EraserKind::Sequence);
    let app = named(&diagram, "Web App");
    assert_eq!(
        app.extra.get(keys::ICON).map(String::as_str),
        Some("monitor")
    );
    let db = named(&diagram, "DB");
    assert_eq!(db.extra.get(keys::COLOR).map(String::as_str), Some("green"));
    round_trip(&diagram);
}

#[test]
fn a_sequence_diagram_round_trips_its_blocks() {
    let text = fixture("sequence-checkout.eraser");
    assert_eq!(eraser_kind(&text), EraserKind::Sequence);
    let diagram = read("sequence-checkout.eraser", EraserKind::Sequence);
    assert_eq!(
        diagram.extra.get(keys::STATEMENTS).map(String::as_str),
        Some("autoNumber on")
    );
    let texts: Vec<&str> = diagram
        .elements
        .iter()
        .filter(|e| shape(e) == "uml_fragment")
        .map(|e| e.text.as_str())
        .collect();
    assert_eq!(
        texts,
        [
            "par in parallel\nand meanwhile",
            "opt has coupon",
            "break card declined"
        ]
    );
    let written = round_trip(&diagram);
    assert!(written
        .contains("\"Order Service\" > Payments: Charge card\n}\nand [label: meanwhile] {\n"));
}

#[test]
fn pools_hold_lanes_and_lanes_hold_typed_flow_objects() {
    let diagram = read("bpmn-pool.eraser", EraserKind::Bpmn);
    assert_eq!(diagram.kind, DiagramKind::Bpmn);
    assert_eq!(shape(named(&diagram, "Online store")), "bpmn_pool");
    let lane = named(&diagram, "Warehouse");
    assert_eq!(shape(lane), "bpmn_lane");
    assert_eq!(owner_text(&diagram, lane), "Online store");
    let objects: Vec<(&str, String)> = ["Place order", "Shipped", "Approved?"]
        .into_iter()
        .map(|n| {
            (
                shape(named(&diagram, n)),
                owner_text(&diagram, named(&diagram, n)),
            )
        })
        .collect();
    assert_eq!(
        objects,
        [
            ("bpmn_task", "Warehouse".to_string()),
            ("bpmn_start", "Warehouse".to_string()),
            ("bpmn_gateway", "Warehouse".to_string())
        ]
    );
    assert!(lane
        .bounds
        .contains(named(&diagram, "Shipped").bounds.center()));
    round_trip(&diagram);
}

#[test]
fn a_quoted_flow_object_keeps_its_slash() {
    let diagram = read("bpmn-quoted.eraser", EraserKind::Bpmn);
    assert_eq!(
        owner_text(&diagram, named(&diagram, "Place / cancel order")),
        "Customer"
    );
    let written = round_trip(&diagram);
    assert!(written.contains("  \"Place / cancel order\" [type: activity]\n"));
}

#[test]
fn events_start_or_end_the_flow_they_sit_in() {
    let text = fixture("bpmn-expense.eraser");
    assert_eq!(eraser_kind(&text), EraserKind::Bpmn);
    let diagram = read("bpmn-expense.eraser", EraserKind::Bpmn);
    assert_eq!(shape(named(&diagram, "Start")), "bpmn_start");
    assert_eq!(shape(named(&diagram, "Paid")), "bpmn_end");
    let fill = named(&diagram, "Fill report");
    let pay = named(&diagram, "Pay out");
    assert!(fill.bounds.x < pay.bounds.x);
    let written = round_trip(&diagram);
    assert!(written.contains("Approved? > Revise: no [color: red]\n"));
}

#[test]
fn the_kind_is_told_from_the_statements() {
    let kinds: Vec<(&str, EraserKind)> = [
        "cloud-nested-groups.eraser",
        "flow-chain.eraser",
        "flow-shape.eraser",
        "erd-products.eraser",
        "erd-relation-color.eraser",
        "sequence-api.eraser",
        "sequence-alt.eraser",
        "bpmn-pool.eraser",
    ]
    .into_iter()
    .map(|name| (name, eraser_kind(&fixture(name))))
    .collect();
    assert_eq!(
        kinds,
        [
            ("cloud-nested-groups.eraser", EraserKind::CloudArchitecture),
            ("flow-chain.eraser", EraserKind::Flowchart),
            ("flow-shape.eraser", EraserKind::Flowchart),
            ("erd-products.eraser", EraserKind::EntityRelationship),
            ("erd-relation-color.eraser", EraserKind::EntityRelationship),
            ("sequence-api.eraser", EraserKind::Sequence),
            ("sequence-alt.eraser", EraserKind::Sequence),
            ("bpmn-pool.eraser", EraserKind::Bpmn),
        ]
    );
}

#[test]
fn the_kind_comment_picks_the_kind() {
    let text = "// sequence-diagram\nA > B: hello\n";
    assert_eq!(eraser_kind(text), EraserKind::Sequence);
    assert!(looks_like_eraser(text));
}

#[test]
fn pasted_eraser_text_is_recognised_and_other_text_is_not() {
    assert!(looks_like_eraser(&fixture("cloud-checkout.eraser")));
    assert!(looks_like_eraser(&fixture("bpmn-pool.eraser")));
    assert!(!looks_like_eraser("Issue > Bug\n"));
    assert!(!looks_like_eraser("flowchart LR\n  A --> B\n"));
    assert!(!looks_like_eraser("Table users {\n  id integer [pk]\n}\n"));
    assert!(!looks_like_eraser(
        "Some notes about the meeting: bring snacks.\n"
    ));
}

#[test]
fn a_line_that_cannot_be_read_is_skipped_with_a_warning() {
    let read = parse_eraser_as("A > B\nA >< B\nC [color: red\n", EraserKind::Flowchart).unwrap();
    assert_eq!(read.warnings.len(), 2);
    assert_eq!(read.warnings[0].line, 2);
    assert_eq!(connections(&read.diagram), ["A > B: "]);
}

#[test]
fn a_block_left_open_is_closed_with_a_warning() {
    let read = parse_eraser_as("Group {\n  A\n", EraserKind::Flowchart).unwrap();
    assert_eq!(read.warnings.len(), 1);
    assert_eq!(
        owner_text(&read.diagram, named(&read.diagram, "A")),
        "Group"
    );
}

#[test]
fn empty_text_is_an_error() {
    assert!(parse_eraser("// only a comment\n\n").is_err());
}

/// Reads `name` as `kind` with its `direction right` statement turned to `direction`.
fn read_towards(name: &str, kind: EraserKind, direction: &str) -> Diagram {
    let text = fixture(name).replace("direction right", &format!("direction {direction}"));
    let read = parse_eraser_as(&text, kind).unwrap();
    assert!(read.warnings.is_empty(), "{:?}", read.warnings);
    read.diagram
}

#[test]
fn direction_right_puts_the_source_left_of_its_target() {
    let diagram = read("flowchart-triage.eraser", EraserKind::Flowchart);
    let (start, triage) = (named(&diagram, "Start"), named(&diagram, "Triage"));
    assert!(
        start.bounds.right() <= triage.bounds.x,
        "{start:?} {triage:?}"
    );
}

#[test]
fn direction_left_puts_the_source_right_of_its_target() {
    let diagram = read_towards("flowchart-triage.eraser", EraserKind::Flowchart, "left");
    let (start, triage) = (named(&diagram, "Start"), named(&diagram, "Triage"));
    assert!(
        triage.bounds.right() <= start.bounds.x,
        "{start:?} {triage:?}"
    );
}

#[test]
fn direction_down_puts_the_source_above_its_target() {
    let diagram = read_towards("flowchart-triage.eraser", EraserKind::Flowchart, "down");
    let (start, triage) = (named(&diagram, "Start"), named(&diagram, "Triage"));
    assert!(
        start.bounds.bottom() <= triage.bounds.y,
        "{start:?} {triage:?}"
    );
}

#[test]
fn direction_up_puts_the_source_below_its_target() {
    let diagram = read_towards("flowchart-triage.eraser", EraserKind::Flowchart, "up");
    let (start, triage) = (named(&diagram, "Start"), named(&diagram, "Triage"));
    assert!(
        triage.bounds.bottom() <= start.bounds.y,
        "{start:?} {triage:?}"
    );
    assert!(eraser(&diagram).contains("\ndirection up\n"));
}

#[test]
fn a_direction_eraser_does_not_know_is_kept_as_written() {
    let diagram = read_towards("flowchart-triage.eraser", EraserKind::Flowchart, "sideways");
    assert_eq!(extra::flow_direction(&diagram.extra), None);
    assert!(eraser(&diagram).contains("\ndirection sideways\n"));
}

#[test]
fn a_groups_members_stay_inside_its_bounds() {
    for direction in ["down", "right", "up", "left"] {
        let text = fixture("cloud-checkout.eraser")
            .replace("direction down", &format!("direction {direction}"));
        let diagram = parse_eraser(&text).unwrap().diagram;
        for element in diagram.elements.iter().filter(|e| e.line().is_none()) {
            let Some(group) = element.owner.and_then(|o| diagram.get(o)) else {
                continue;
            };
            assert_eq!(
                group.bounds.union(&element.bounds),
                group.bounds,
                "{direction}: {} outside {}",
                element.text,
                group.text
            );
        }
    }
}

#[test]
fn groups_and_nodes_side_by_side_do_not_overlap() {
    for direction in ["down", "right", "up", "left"] {
        let text = fixture("cloud-checkout.eraser")
            .replace("direction down", &format!("direction {direction}"));
        let diagram = parse_eraser(&text).unwrap().diagram;
        let shapes: Vec<&Element> = diagram
            .elements
            .iter()
            .filter(|e| e.line().is_none())
            .collect();
        for (i, first) in shapes.iter().enumerate() {
            for second in shapes.iter().skip(i + 1).filter(|s| s.owner == first.owner) {
                assert!(
                    !first.bounds.intersects(&second.bounds),
                    "{direction}: {} overlaps {}",
                    first.text,
                    second.text
                );
            }
        }
    }
}

#[test]
fn connections_between_groups_are_drawn_with_elbows() {
    let diagram = read("cloud-checkout.eraser", EraserKind::CloudArchitecture);
    let lines: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|e| e.line().is_some())
        .collect();
    assert!(!lines.is_empty());
    for line in lines {
        assert_eq!(
            line.line().unwrap().path,
            cardinal_core::LinePath::Orthogonal
        );
    }
}

#[test]
fn bpmn_direction_left_runs_the_flow_right_to_left() {
    let diagram = read_towards("bpmn-expense.eraser", EraserKind::Bpmn, "left");
    let (start, fill) = (named(&diagram, "Start"), named(&diagram, "Fill report"));
    assert!(fill.bounds.right() <= start.bounds.x, "{start:?} {fill:?}");
}

#[test]
fn bpmn_direction_down_is_kept_with_lanes_laid_across() {
    let diagram = read_towards("bpmn-expense.eraser", EraserKind::Bpmn, "down");
    let (start, fill) = (named(&diagram, "Start"), named(&diagram, "Fill report"));
    assert!(start.bounds.right() <= fill.bounds.x, "{start:?} {fill:?}");
    assert!(eraser(&diagram).contains("\ndirection down\n"));
}

#[test]
fn re_applying_text_keeps_a_moved_element_where_it_was() {
    let text = fixture("cloud-checkout.eraser");
    let mut diagram = parse_eraser(&text).unwrap().diagram;
    let stripe = named(&diagram, "Stripe").id;
    let moved = diagram.get(stripe).unwrap().bounds.translate(500.0, 300.0);
    diagram.get_mut(stripe).unwrap().bounds = moved;
    let applied = apply_eraser(&text, &diagram).unwrap().diagram;
    assert_eq!(named(&applied, "Stripe").bounds, moved);
    assert_eq!(
        named(&applied, "Checkout").bounds,
        named(&diagram, "Checkout").bounds
    );
}

#[test]
fn re_applying_text_places_a_new_element_below_the_drawing() {
    let text = fixture("cloud-checkout.eraser");
    let diagram = parse_eraser(&text).unwrap().diagram;
    let drawing = diagram.extent().unwrap();
    let applied = apply_eraser(&format!("{text}\nAudit log\n"), &diagram)
        .unwrap()
        .diagram;
    assert!(named(&applied, "Audit log").bounds.y >= drawing.bottom());
    assert_eq!(
        named(&applied, "Stripe").bounds,
        named(&diagram, "Stripe").bounds
    );
}

#[test]
fn a_new_member_of_a_moved_group_moves_with_it() {
    let text = fixture("cloud-checkout.eraser");
    let mut diagram = parse_eraser(&text).unwrap().diagram;
    let subnet = named(&diagram, "Public Subnet").id;
    cardinal_core::layout::move_elements(&mut diagram, &[subnet], 0.0, 400.0);
    let grown = text.replace(
        "    API Gateway [icon: aws-api-gateway]\n",
        "    API Gateway [icon: aws-api-gateway]\n    WAF\n",
    );
    let applied = apply_eraser(&grown, &diagram).unwrap().diagram;
    let (group, waf) = (named(&applied, "Public Subnet"), named(&applied, "WAF"));
    assert_eq!(owner_text(&applied, waf), "Public Subnet");
    assert_eq!(group.bounds.union(&waf.bounds), group.bounds);
}

#[test]
fn eraser_star_and_trapezoid_read_as_native_shapes_and_are_written_back() {
    let text = "Top [shape: star]\nBase [shape: trapezoid]\nTop > Base\n";
    let read = parse_eraser_as(text, EraserKind::Flowchart).expect("parses");
    assert!(read.warnings.is_empty(), "{:?}", read.warnings);
    assert_eq!(shape(named(&read.diagram, "Top")), "flow_star");
    assert_eq!(shape(named(&read.diagram, "Base")), "flow_trapezoid");
    let written = round_trip(&read.diagram);
    assert!(written.contains("Top [shape: star]\n"), "{written}");
    assert!(written.contains("Base [shape: trapezoid]\n"), "{written}");
}
