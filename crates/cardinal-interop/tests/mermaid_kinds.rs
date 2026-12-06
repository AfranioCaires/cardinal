//! Mermaid architecture, block, kanban, timeline, journey, requirement, tree view and swimlane diagrams from the
//! mermaid.js.org syntax pages, read into Cardinal and written back without loss.
//!
//! Every fixture is an example copied from its syntax page, except `architecture-group-edges.mmd`, which combines
//! the `{group}` edge snippet of the architecture page with the two group declarations it refers to.

// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use cardinal_core::extra::{self, mermaid as keys};
use cardinal_core::{Diagram, DiagramKind, Element, ElementKind};
use cardinal_interop::{apply_mermaid, mermaid, mermaid_header, parse_mermaid};

fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/mermaid")
        .join(name);
    std::fs::read_to_string(&path).expect("fixture exists")
}

fn read(name: &str) -> Diagram {
    parse_mermaid(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn text_of(diagram: &Diagram, id: Option<cardinal_core::ElementId>) -> String {
    id.and_then(|i| diagram.get(i))
        .map_or_else(|| "-".to_string(), |e| format!("{:?}", e.text))
}

/// Every element with what the text said about it, its holder and the ends of lines told by their text.
fn summary(diagram: &Diagram) -> Vec<String> {
    let mut out: Vec<String> = diagram
        .elements
        .iter()
        .map(|e| match &e.kind {
            ElementKind::Line(line) => format!(
                "line {} -> {} {:?} tail={} head={} dashed={} {:?}",
                text_of(diagram, line.a.element),
                text_of(diagram, line.line_end.element),
                e.text,
                line.a.arrow,
                line.line_end.arrow,
                line.dashed,
                e.extra
            ),
            ElementKind::Shape { shape } => format!(
                "{shape} {:?} in {} {:?}",
                e.text,
                text_of(diagram, e.owner),
                e.extra
            ),
            other => format!("{other:?}"),
        })
        .collect();
    out.push(format!(
        "{:?} {:?} {:?}",
        diagram.kind, diagram.name, diagram.extra
    ));
    out
}

fn round_trip(name: &str) {
    let first = read(name);
    let written = mermaid(&first);
    let second = parse_mermaid(&written).unwrap_or_else(|e| panic!("{name}: {e:?}\n{written}"));
    assert_eq!(summary(&first), summary(&second), "{name}\n{written}");
}

fn shape<'a>(diagram: &'a Diagram, text: &str) -> &'a Element {
    diagram
        .elements
        .iter()
        .find(|e| !e.kind.is_connector() && e.text == text)
        .unwrap_or_else(|| panic!("no shape {text:?}"))
}

fn shape_id(element: &Element) -> &str {
    match &element.kind {
        ElementKind::Shape { shape } => shape,
        _ => "",
    }
}

fn owner_text<'a>(diagram: &'a Diagram, element: &Element) -> Option<&'a str> {
    element
        .owner
        .and_then(|o| diagram.get(o))
        .map(|o| o.text.as_str())
}

fn extra<'a>(element: &'a Element, key: &str) -> Option<&'a str> {
    element.extra.get(key).map(String::as_str)
}

/// The lines as `from -> to: label`, by the text of their ends.
fn links(diagram: &Diagram) -> Vec<String> {
    diagram
        .elements
        .iter()
        .filter_map(|e| {
            let line = e.line()?;
            let from = diagram.get(line.a.element?)?;
            let to = diagram.get(line.line_end.element?)?;
            Some(format!("{} -> {}: {}", from.text, to.text, e.text))
        })
        .collect()
}

const ARCHITECTURE: &[&str] = &[
    "architecture.mmd",
    "architecture-align-column.mmd",
    "architecture-grid.mmd",
    "architecture-junctions.mmd",
    "architecture-icons.mmd",
    "architecture-group-edges.mmd",
];

const BLOCK: &[&str] = &[
    "block.mmd",
    "block-simple.mmd",
    "block-columns.mmd",
    "block-span.mmd",
    "block-nested.mmd",
    "block-composite.mmd",
    "block-database.mmd",
    "block-asymmetric.mmd",
    "block-trapezoids.mmd",
    "block-double-circle.mmd",
    "block-arrows.mmd",
    "block-space.mmd",
    "block-edge-label.mmd",
    "block-style.mmd",
    "block-classes.mmd",
    "block-flow.mmd",
];

const KANBAN: &[&str] = &["kanban.mmd", "kanban-basic.mmd", "kanban-metadata.mmd"];

const TIMELINE: &[&str] = &[
    "timeline.mmd",
    "timeline-inline-events.mmd",
    "timeline-sections.mmd",
    "timeline-line-breaks.mmd",
    "timeline-direction.mmd",
    "timeline-config.mmd",
];

const REQUIREMENT: &[&str] = &[
    "requirement.mmd",
    "requirement-config.mmd",
    "requirement-markdown.mmd",
    "requirement-all.mmd",
    "requirement-direction.mmd",
    "requirement-classes.mmd",
];

const TREE_VIEW: &[&str] = &[
    "tree-view-box.mmd",
    "tree-view-box-annotations.mmd",
    "tree-view-box-deep.mmd",
    "tree-view-annotations.mmd",
    "tree-view-config.mmd",
    "tree-view-icon-none.mmd",
    "tree-view-quoted.mmd",
    "tree-view-emoji.mmd",
];

const SWIMLANE: &[&str] = &[
    "swimlane.mmd",
    "swimlane-labels.mmd",
    "swimlane-titled.mmd",
    "swimlane-shapes.mmd",
];

#[test]
fn every_fixture_is_recognised_as_mermaid_by_its_keyword() {
    let all = [
        ARCHITECTURE,
        BLOCK,
        KANBAN,
        TIMELINE,
        &["journey.mmd"],
        REQUIREMENT,
        TREE_VIEW,
        SWIMLANE,
    ];
    for name in all.concat() {
        assert!(mermaid_header(&fixture(name)).is_some(), "{name}");
    }
}

#[test]
fn architecture_groups_become_zones_holding_their_services() {
    let diagram = read("architecture.mmd");
    assert_eq!(diagram.kind, DiagramKind::SystemDesign);
    let group = shape(&diagram, "API");
    assert_eq!(shape_id(group), "sys_zone");
    assert_eq!(extra(group, keys::ID), Some("api"));
    assert_eq!(
        owner_text(&diagram, shape(&diagram, "Database")),
        Some("API")
    );
}

#[test]
fn architecture_built_in_icons_pick_the_system_design_shape() {
    let diagram = read("architecture.mmd");
    assert_eq!(shape_id(shape(&diagram, "Database")), "sys_database");
    assert_eq!(shape_id(shape(&diagram, "Server")), "sys_service");
    let disk = diagram
        .elements
        .iter()
        .find(|e| extra(e, keys::ID) == Some("disk1"))
        .unwrap();
    assert_eq!(shape_id(disk), "sys_bucket");
    assert_eq!(extra(disk, keys::ICON), Some("disk"));
}

#[test]
fn architecture_iconify_logos_bind_the_bundled_service_icon() {
    let diagram = read("architecture-icons.mmd");
    let server = shape(&diagram, "Server");
    assert_eq!(extra(server, extra::ICON), Some("aws/ec2"));
    assert_eq!(extra(server, keys::ICON), Some("logos:aws-ec2"));
    let glacier = diagram
        .elements
        .iter()
        .find(|e| extra(e, keys::ID) == Some("disk1"))
        .unwrap();
    assert_eq!(extra(glacier, extra::ICON), Some("aws/s3-glacier"));
}

#[test]
fn architecture_edges_keep_their_sides_and_arrowheads() {
    let diagram = read("architecture-align-column.mmd");
    let line = diagram
        .elements
        .iter()
        .find(|e| e.line().is_some())
        .unwrap();
    assert_eq!(extra(line, keys::SIDES), Some("R L"));
    let drawn = line.line().unwrap();
    assert!(!drawn.a.arrow && drawn.line_end.arrow);
}

#[test]
fn architecture_junctions_become_dots_keeping_their_ids() {
    let diagram = read("architecture-junctions.mmd");
    let junction = diagram
        .elements
        .iter()
        .find(|e| extra(e, keys::ID) == Some("junctionCenter"))
        .unwrap();
    assert_eq!(shape_id(junction), "free_junction");
    assert_eq!(links(&diagram).len(), 6);
}

#[test]
fn architecture_group_modifiers_are_kept_on_their_ends() {
    let diagram = read("architecture-group-edges.mmd");
    let line = diagram
        .elements
        .iter()
        .find(|e| e.line().is_some())
        .unwrap();
    assert_eq!(extra(line, keys::GROUP_ENDS), Some("from to"));
    assert_eq!(extra(line, keys::SIDES), Some("B T"));
}

#[test]
fn architecture_align_directives_are_kept_as_written() {
    let diagram = read("architecture-grid.mmd");
    let kept = extra::mermaid::STATEMENTS;
    assert!(diagram.extra[kept].starts_with("align row src_a src_b src_c\n"));
    assert_eq!(diagram.extra[kept].lines().count(), 6);
}

#[test]
fn a_malformed_architecture_line_is_reported() {
    let errors =
        parse_mermaid("architecture-beta\n    service db(database)[Db]\n    db:Q -- R:db\n")
            .unwrap_err();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].line, 3);
}

#[test]
fn architecture_fixtures_survive_a_round_trip() {
    ARCHITECTURE.iter().for_each(|name| round_trip(name));
}

#[test]
fn block_columns_wrap_blocks_into_rows() {
    let diagram = read("block-columns.mmd");
    assert_eq!(diagram.kind, DiagramKind::Free);
    let (a, c, d) = (
        shape(&diagram, "a").bounds,
        shape(&diagram, "c").bounds,
        shape(&diagram, "d").bounds,
    );
    assert_eq!(a.y, c.y);
    assert_eq!(d.x, a.x);
    assert!(d.y > a.y);
}

#[test]
fn block_spans_widen_the_block() {
    let diagram = read("block-span.mmd");
    let (a, b) = (shape(&diagram, "A label"), shape(&diagram, "b"));
    assert_eq!(extra(b, keys::SPAN), Some("2"));
    assert!(b.bounds.w > a.bounds.w);
}

#[test]
fn block_composites_hold_their_blocks_in_their_own_columns() {
    let diagram = read("block-composite.mmd");
    let group = diagram
        .elements
        .iter()
        .find(|e| extra(e, keys::ID) == Some("group1"))
        .unwrap();
    assert_eq!(extra(group, keys::COLUMNS), Some("2"));
    assert_eq!(extra(group, keys::SPAN), Some("2"));
    assert_eq!(shape(&diagram, "h").owner, Some(group.id));
    assert!(group.bounds.contains(shape(&diagram, "k").bounds.center()));
}

#[test]
fn block_bracket_forms_pick_the_free_shape_and_keep_what_it_cannot_draw() {
    let database = read("block-database.mmd");
    assert_eq!(shape_id(shape(&database, "Database")), "free_cylinder");
    let circle = read("block-double-circle.mmd");
    let element = shape(&circle, "This is the text in the circle");
    assert_eq!(extra(element, keys::SHAPE), Some("((()))"));
}

#[test]
fn block_arrows_keep_their_directions() {
    let diagram = read("block-arrows.mmd");
    let arrow = diagram
        .elements
        .iter()
        .find(|e| extra(e, keys::ID) == Some("blockArrowId7"))
        .unwrap();
    assert_eq!(arrow.text, "Label");
    assert_eq!(extra(arrow, keys::SHAPE), Some("<[]>(x, down)"));
}

#[test]
fn block_space_is_kept_before_the_next_block() {
    let diagram = read("block-space.mmd");
    assert_eq!(extra(shape(&diagram, "idb"), keys::SPACE), Some("3"));
    assert_eq!(extra(shape(&diagram, "ida"), keys::SPACE), None);
}

#[test]
fn block_links_keep_their_labels() {
    let diagram = read("block-edge-label.mmd");
    assert_eq!(links(&diagram), ["A -> B: X"]);
}

#[test]
fn a_block_link_can_declare_the_shape_of_its_blocks() {
    let diagram = read("block-style.mmd");
    let start = shape(&diagram, "Start");
    assert_eq!(shape_id(start), "free_rounded_rectangle");
    assert_eq!(extra(start, keys::ID), Some("id1"));
    assert_eq!(links(&diagram), ["Start -> Stop: "]);
}

#[test]
fn block_styles_are_kept_as_written() {
    let diagram = read("block-classes.mmd");
    let kept = &diagram.extra[keys::STATEMENTS];
    assert!(kept.contains("classDef front fill:#696,stroke:#333;"));
    assert!(kept.contains("class Backend,Database back"));
}

#[test]
fn block_fixtures_survive_a_round_trip() {
    BLOCK.iter().for_each(|name| round_trip(name));
}

#[test]
fn kanban_columns_hold_their_cards_in_order() {
    let diagram = read("kanban.mmd");
    let done = shape(&diagram, "Done");
    let cards: Vec<&str> = diagram
        .elements
        .iter()
        .filter(|e| e.owner == Some(done.id))
        .map(|e| e.text.as_str())
        .collect();
    assert_eq!(cards.len(), 3);
    assert_eq!(cards[0], "define getData");
    assert!(shape(&diagram, "Todo").bounds.x < done.bounds.x);
}

#[test]
fn kanban_card_metadata_is_kept_as_written() {
    let diagram = read("kanban-metadata.mmd");
    let card = shape(&diagram, "Update Database Function");
    assert_eq!(extra(card, keys::ID), Some("id3"));
    assert_eq!(
        extra(card, keys::TYPE),
        Some("{ ticket: MC-2037, assigned: 'knsv', priority: 'High' }")
    );
}

#[test]
fn kanban_items_without_an_id_keep_their_brackets() {
    let diagram = read("kanban.mmd");
    assert_eq!(
        extra(shape(&diagram, "Create Documentation"), keys::ID),
        Some("")
    );
    assert_eq!(extra(shape(&diagram, "Todo"), keys::ID), None);
}

#[test]
fn kanban_fixtures_survive_a_round_trip() {
    KANBAN.iter().for_each(|name| round_trip(name));
}

#[test]
fn timeline_periods_link_to_their_events() {
    let diagram = read("timeline.mmd");
    assert_eq!(diagram.name, "History of Social Media Platform");
    let links = links(&diagram);
    assert!(links.contains(&"2004 -> Facebook: ".to_string()));
    assert!(links.contains(&"2004 -> Google: ".to_string()));
}

#[test]
fn timeline_events_on_their_own_line_read_like_inline_ones() {
    assert_eq!(
        summary(&read("timeline.mmd")),
        summary(&read("timeline-inline-events.mmd"))
    );
}

#[test]
fn timeline_sections_hold_their_periods_and_events() {
    let diagram = read("timeline-sections.mmd");
    let period = shape(&diagram, "Industry 4.0");
    assert_eq!(owner_text(&diagram, period), Some("21st century"));
    let event = shape(&diagram, "Internet, Robotics, Internet of Things");
    assert_eq!(owner_text(&diagram, event), Some("21st century"));
}

#[test]
fn timeline_line_breaks_become_line_breaks() {
    let diagram = read("timeline-sections.mmd");
    shape(&diagram, "Machinery, Water power, Steam \npower");
}

#[test]
fn timeline_direction_is_kept() {
    let diagram = read("timeline-direction.mmd");
    assert_eq!(
        diagram.extra.get(keys::DIRECTION).map(String::as_str),
        Some("TD")
    );
}

#[test]
fn timeline_fixtures_survive_a_round_trip() {
    TIMELINE.iter().for_each(|name| round_trip(name));
}

#[test]
fn journey_tasks_keep_their_score_and_actors() {
    let diagram = read("journey.mmd");
    assert_eq!(diagram.name, "My working day");
    let task = shape(&diagram, "Do work");
    assert_eq!(extra(task, keys::SCORE), Some("1"));
    assert_eq!(extra(task, keys::ACTORS), Some("Me, Cat"));
}

#[test]
fn journey_sections_hold_their_tasks() {
    let diagram = read("journey.mmd");
    let task = shape(&diagram, "Sit down");
    assert_eq!(owner_text(&diagram, task), Some("Go home"));
}

#[test]
fn journey_fixture_survives_a_round_trip() {
    round_trip("journey.mmd");
}

#[test]
fn requirements_become_classifiers_holding_their_properties() {
    let diagram = read("requirement.mmd");
    assert_eq!(diagram.kind, DiagramKind::Class);
    shape(
        &diagram,
        "<<requirement>>\ntest_req\n--\nid: 1\ntext: the test text.\nrisk: high\nverifymethod: test",
    );
    shape(&diagram, "<<element>>\ntest_entity\n--\ntype: simulation");
}

#[test]
fn requirement_relationships_become_dashed_arrows_named_by_their_type() {
    let diagram = read("requirement.mmd");
    let line = diagram
        .elements
        .iter()
        .find(|e| e.line().is_some())
        .unwrap();
    assert_eq!(line.text, "satisfies");
    let drawn = line.line().unwrap();
    assert!(drawn.dashed && drawn.line_end.arrow);
}

#[test]
fn a_reversed_requirement_relationship_keeps_its_arrow() {
    let diagram = read("requirement-all.mmd");
    let copies = diagram
        .elements
        .iter()
        .find(|e| e.text == "copies")
        .unwrap();
    assert_eq!(extra(copies, keys::ARROW), Some("<-"));
    let to = copies.line().unwrap().line_end.element.unwrap();
    assert!(diagram.get(to).unwrap().text.contains("\ntest_req\n"));
}

#[test]
fn quoted_requirement_names_are_kept_as_markdown() {
    let diagram = read("requirement-markdown.mmd");
    let element = diagram.elements.first().unwrap();
    assert!(element.text.starts_with("<<requirement>>\n__test_req__\n"));
    assert_eq!(extra(element, keys::MARKDOWN), Some("true"));
}

#[test]
fn requirement_classes_and_styles_are_kept() {
    let diagram = read("requirement-classes.mmd");
    let element = diagram.elements.first().unwrap();
    assert_eq!(extra(element, keys::CLASS), Some("important"));
    assert!(diagram.extra[keys::STATEMENTS].contains("class test_entity important"));
}

#[test]
fn requirement_fixtures_survive_a_round_trip() {
    REQUIREMENT.iter().for_each(|name| round_trip(name));
}

#[test]
fn tree_view_box_drawing_columns_make_the_depth() {
    let diagram = read("tree-view-box-deep.mmd");
    assert_eq!(diagram.kind, DiagramKind::Tree);
    let links = links(&diagram);
    assert!(links.contains(&"src/ -> renderer.ts: ".to_string()));
    assert!(links.contains(&"packages/ -> parser/: ".to_string()));
    assert!(!links.iter().any(|l| l.ends_with("-> README.md: ")));
}

#[test]
fn tree_view_annotations_are_kept() {
    let diagram = read("tree-view-annotations.mmd");
    let app = shape(&diagram, "App.tsx");
    assert_eq!(extra(app, keys::CLASS), Some("highlight"));
    assert_eq!(extra(app, keys::ICON), Some("logos:react"));
    assert_eq!(extra(app, keys::DESCRIPTION), Some("main component"));
}

#[test]
fn tree_view_labels_may_hold_spaces() {
    let diagram = read("tree-view-emoji.mmd");
    shape(&diagram, "🚀 rocket-app/");
    shape(&diagram, "⚙️ config.yaml");
}

#[test]
fn tree_view_fixtures_survive_a_round_trip() {
    TREE_VIEW.iter().for_each(|name| round_trip(name));
}

#[test]
fn swimlane_lanes_become_containers_holding_their_steps() {
    let diagram = read("swimlane-titled.mmd");
    assert_eq!(diagram.kind, DiagramKind::Flowchart);
    let step = shape(&diagram, "Review terms");
    assert_eq!(owner_text(&diagram, step), Some("Finance team"));
}

#[test]
fn swimlanes_are_written_back_as_swimlanes() {
    let written = mermaid(&read("swimlane.mmd"));
    assert!(written.starts_with("swimlane-beta "), "{written}");
}

#[test]
fn swimlane_fixtures_survive_a_round_trip() {
    SWIMLANE.iter().for_each(|name| round_trip(name));
}

/// The shape whose text has a line reading `line`.
fn shape_with_line<'a>(diagram: &'a Diagram, line: &str) -> &'a Element {
    diagram
        .elements
        .iter()
        .find(|e| !e.kind.is_connector() && e.text.lines().any(|l| l == line))
        .unwrap_or_else(|| panic!("no shape with {line:?}"))
}

#[test]
fn requirement_direction_left_to_right_puts_the_source_left_of_its_target() {
    let diagram = read("requirement-direction.mmd");
    let (entity, requirement) = (
        shape_with_line(&diagram, "test_entity"),
        shape_with_line(&diagram, "test_req"),
    );
    assert!(entity.bounds.right() <= requirement.bounds.x);
}

#[test]
fn requirement_direction_bottom_to_top_puts_the_source_below_its_target() {
    let text = fixture("requirement-direction.mmd").replace("direction LR", "direction BT");
    let diagram = parse_mermaid(&text).unwrap();
    let (entity, requirement) = (
        shape_with_line(&diagram, "test_entity"),
        shape_with_line(&diagram, "test_req"),
    );
    assert!(requirement.bounds.bottom() <= entity.bounds.y);
}

#[test]
fn re_applying_kanban_text_keeps_a_moved_card_where_it_was() {
    let text = fixture("kanban.mmd");
    let mut diagram = read("kanban.mmd");
    let card = shape(&diagram, "Design grammar").id;
    let moved = diagram.get(card).unwrap().bounds.translate(700.0, 40.0);
    diagram.get_mut(card).unwrap().bounds = moved;
    let applied = apply_mermaid(&text, &diagram).unwrap();
    assert_eq!(shape(&applied, "Design grammar").bounds, moved);
    assert_eq!(
        shape(&applied, "define getData").bounds,
        shape(&diagram, "define getData").bounds
    );
}

#[test]
fn re_applying_architecture_text_keeps_a_moved_service_and_places_a_new_one_below() {
    let text = fixture("architecture.mmd");
    let mut diagram = read("architecture.mmd");
    let server = shape(&diagram, "Server").id;
    cardinal_core::layout::move_elements(&mut diagram, &[server], 60.0, 90.0);
    let moved = diagram.get(server).unwrap().bounds;
    let drawing = diagram.extent().unwrap();
    let grown = format!("{text}    service cache(database)[Cache]\n");
    let applied = apply_mermaid(&grown, &diagram).unwrap();
    assert_eq!(shape(&applied, "Server").bounds, moved);
    assert!(shape(&applied, "Cache").bounds.y >= drawing.bottom());
}
