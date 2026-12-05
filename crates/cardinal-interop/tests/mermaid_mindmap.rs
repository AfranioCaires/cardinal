//! Mermaid mind maps from the mermaid.js.org syntax page read into Cardinal and written back without loss.

// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use cardinal_core::extra::mermaid as keys;
use cardinal_core::{mind, Diagram, DiagramKind, Element};
use cardinal_interop::{mermaid, parse_mermaid};

fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/mermaid")
        .join(name);
    std::fs::read_to_string(&path).expect("fixture exists")
}

fn read(name: &str) -> Diagram {
    parse_mermaid(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn topic<'a>(diagram: &'a Diagram, text: &str) -> &'a Element {
    diagram
        .elements
        .iter()
        .find(|e| mind::is_topic(e) && e.text == text)
        .unwrap_or_else(|| panic!("no topic {text}"))
}

/// Each topic with its parent and what Mermaid said about it, in reading order.
fn summary(diagram: &Diagram) -> Vec<String> {
    let parents = mind::parents(diagram);
    let mut out: Vec<String> = diagram
        .elements
        .iter()
        .filter(|e| mind::is_topic(e))
        .map(|e| {
            let parent = parents
                .get(&e.id)
                .and_then(|p| diagram.get(*p))
                .map_or("", |p| p.text.as_str());
            format!("{:?} under {parent:?} {:?}", e.text, e.extra)
        })
        .collect();
    out.push(format!("diagram {:?}", diagram.extra));
    out
}

fn round_trip(name: &str) {
    let first = read(name);
    let written = mermaid(&first);
    let second = parse_mermaid(&written).unwrap_or_else(|e| panic!("{e:?}\n{written}"));
    assert_eq!(summary(&first), summary(&second), "{written}");
}

#[test]
fn the_indentation_makes_the_topic_tree() {
    let diagram = read("mindmap.mmd");
    assert_eq!(diagram.kind, DiagramKind::MindMap);
    let parents = mind::parents(&diagram);
    let parent_of = |text: &str| {
        let id = parents.get(&topic(&diagram, text).id).copied();
        id.and_then(|i| diagram.get(i)).map(|e| e.text.clone())
    };
    assert_eq!(parent_of("Origins").as_deref(), Some("mindmap"));
    assert_eq!(parent_of("Long history").as_deref(), Some("Origins"));
    assert_eq!(
        parent_of("British popular psychology author Tony Buzan").as_deref(),
        Some("Popularisation")
    );
    assert_eq!(parent_of("Mermaid").as_deref(), Some("Tools"));
    assert_eq!(parent_of("mindmap"), None);
}

#[test]
fn a_line_break_tag_becomes_a_line_break() {
    let diagram = read("mindmap.mmd");
    topic(&diagram, "On effectiveness\nand features");
}

#[test]
fn an_icon_belongs_to_the_topic_above_it() {
    let diagram = read("mindmap-icons.mmd");
    let a = topic(&diagram, "A");
    assert_eq!(
        a.extra.get(keys::ICON).map(String::as_str),
        Some("fa fa-book")
    );
    let b = topic(&diagram, "B");
    assert_eq!(
        b.extra.get(keys::ICON).map(String::as_str),
        Some("mdi mdi-skull-outline")
    );
    assert_eq!(b.extra.get(keys::SHAPE).map(String::as_str), Some("()"));
}

#[test]
fn classes_belong_to_the_topic_above_them() {
    let diagram = read("mindmap-classes.mmd");
    let a = topic(&diagram, "A");
    assert_eq!(
        a.extra.get(keys::CLASS).map(String::as_str),
        Some("urgent large")
    );
    assert!(!topic(&diagram, "C").extra.contains_key(keys::CLASS));
}

#[test]
fn every_node_shape_is_kept_with_its_id() {
    let shapes = [
        ("mindmap-square.mmd", "I am a square", "[]"),
        ("mindmap-rounded.mmd", "I am a rounded square", "()"),
        ("mindmap-circle.mmd", "I am a circle", "(())"),
        ("mindmap-bang.mmd", "I am a bang", "))(("),
        ("mindmap-cloud.mmd", "I am a cloud", ")("),
        ("mindmap-hexagon.mmd", "I am a hexagon", "{{}}"),
    ];
    for (file, text, brackets) in shapes {
        let diagram = read(file);
        let root = topic(&diagram, text);
        assert_eq!(
            root.extra.get(keys::SHAPE).map(String::as_str),
            Some(brackets),
            "{file}"
        );
        assert_eq!(
            root.extra.get(keys::ID).map(String::as_str),
            Some("id"),
            "{file}"
        );
        round_trip(file);
    }
}

#[test]
fn the_default_shape_keeps_no_brackets() {
    let diagram = read("mindmap-default.mmd");
    let root = topic(&diagram, "I am the default shape");
    assert!(root.extra.is_empty(), "{:?}", root.extra);
}

#[test]
fn a_markdown_string_keeps_its_lines_and_markers() {
    let diagram = read("mindmap-markdown.mmd");
    let root = topic(
        &diagram,
        "**Root** with\na second line\nUnicode works too: 🤓",
    );
    assert_eq!(
        root.extra.get(keys::MARKDOWN).map(String::as_str),
        Some("true")
    );
    topic(&diagram, "Regular labels still works");
}

#[test]
fn a_less_indented_line_climbs_to_the_closest_shallower_topic() {
    let diagram = read("mindmap-indent.mmd");
    let parents = mind::parents(&diagram);
    let parent = parents
        .get(&topic(&diagram, "C").id)
        .and_then(|p| diagram.get(*p));
    assert_eq!(parent.map(|p| p.text.as_str()), Some("A"));
}

#[test]
fn the_theme_and_its_variables_are_kept() {
    let diagram = read("mindmap-theme.mmd");
    let config = diagram.extra.get(keys::CONFIG).expect("config kept");
    assert!(config.starts_with("theme: base\nmindmap:\n  colorBy: depth\nthemeVariables:\n"));
    assert!(config.contains("cScaleLabel3: '#451a03'"));
}

#[test]
fn every_mind_map_fixture_round_trips() {
    for file in [
        "mindmap.mmd",
        "mindmap-default.mmd",
        "mindmap-icons.mmd",
        "mindmap-classes.mmd",
        "mindmap-markdown.mmd",
        "mindmap-indent.mmd",
        "mindmap-theme.mmd",
    ] {
        round_trip(file);
    }
}

#[test]
fn a_mind_map_drawn_in_cardinal_writes_bare_topics() {
    let mut diagram = Diagram::new(DiagramKind::MindMap, "");
    let def = cardinal_core::shapes::def("mind_root").unwrap();
    let root = cardinal_core::edit::create_shape(&mut diagram, def, Default::default());
    diagram.get_mut(root).unwrap().set_text("Plan".into());
    let child = mind::add_topic(&mut diagram, root).unwrap();
    diagram
        .get_mut(child)
        .unwrap()
        .set_text("Goals (2027)".into());
    assert_eq!(mermaid(&diagram), "mindmap\n  Plan\n    \"Goals (2027)\"\n");
}
