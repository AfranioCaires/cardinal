//! Mermaid configuration from the mermaid.js.org pages: front matter `config:` and `%%{init}%%` directives read into
//! the diagram and written back without loss.

// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use cardinal_core::extra::{mermaid as keys, set_sketch_level, sketch_level};
use cardinal_core::Diagram;
use cardinal_interop::{apply_mermaid, mermaid, parse_mermaid};

fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/mermaid")
        .join(name);
    std::fs::read_to_string(&path).expect("fixture exists")
}

fn read(name: &str) -> Diagram {
    parse_mermaid(&fixture(name)).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn config(diagram: &Diagram) -> Option<&str> {
    diagram.extra.get(keys::CONFIG).map(String::as_str)
}

#[test]
fn a_hand_drawn_look_turns_the_sketch_mode_on() {
    let diagram = read("config-hand-drawn.mmd");
    assert_eq!(sketch_level(&diagram.extra), Some(1));
    assert_eq!(config(&diagram), Some("theme: neutral"));
}

#[test]
fn the_sketch_mode_is_written_as_a_hand_drawn_look() {
    let written = mermaid(&read("config-hand-drawn.mmd"));
    assert!(
        written.starts_with("---\nconfig:\n  look: handDrawn\n  theme: neutral\n---\nflowchart"),
        "{written}"
    );
}

#[test]
fn a_classic_look_and_the_layout_are_kept_as_written() {
    let diagram = read("config-dagre.mmd");
    assert_eq!(sketch_level(&diagram.extra), None);
    assert_eq!(
        config(&diagram),
        Some("layout: dagre\nlook: classic\ntheme: default")
    );
}

#[test]
fn the_elk_layout_and_dark_theme_survive_a_round_trip() {
    let first = read("config-elk.mmd");
    assert_eq!(config(&first), Some("layout: elk\ntheme: dark"));
    let second = parse_mermaid(&mermaid(&first)).unwrap();
    assert_eq!(first.extra, second.extra);
}

#[test]
fn front_matter_entries_outside_config_are_kept() {
    let mut extra = Default::default();
    let title = keys::read_preamble(&fixture("config-front.mmd"), &mut extra);
    assert_eq!(title.as_deref(), Some("Frontmatter Example"));
    assert_eq!(
        extra.get(keys::FRONT).map(String::as_str),
        Some("displayMode: compact\ngantt:\n    useWidth: 400\n    compact: true")
    );
    assert_eq!(
        extra.get(keys::CONFIG).map(String::as_str),
        Some("theme: forest")
    );
}

#[test]
fn a_directive_is_written_back_before_the_keyword() {
    let diagram = read("config-directive.mmd");
    assert_eq!(
        diagram.extra.get(keys::INIT).map(String::as_str),
        Some("%%{init: { 'logLevel': 'debug', 'theme': 'dark' } }%%")
    );
    let written = mermaid(&diagram);
    assert!(
        written.starts_with("%%{init: { 'logLevel': 'debug', 'theme': 'dark' } }%%\nflowchart"),
        "{written}"
    );
}

#[test]
fn a_directive_over_several_lines_is_kept_whole() {
    let first = read("config-directive-block.mmd");
    let init = first.extra.get(keys::INIT).expect("directive kept");
    assert!(
        init.starts_with("%%{\n  init: {") && init.ends_with("}%%"),
        "{init}"
    );
    assert!(init.contains("\"curve\": \"linear\""));
    let second = parse_mermaid(&mermaid(&first)).unwrap();
    assert_eq!(first.extra, second.extra);
}

#[test]
fn turning_the_sketch_mode_off_drops_the_hand_drawn_look() {
    let mut diagram = read("config-hand-drawn.mmd");
    set_sketch_level(&mut diagram.extra, None);
    let written = mermaid(&diagram);
    assert!(!written.contains("handDrawn"), "{written}");
    assert!(written.contains("theme: neutral"), "{written}");
}

#[test]
fn an_entity_relationship_diagram_keeps_its_configuration() {
    let text = format!(
        "---\nconfig:\n  look: handDrawn\n  theme: forest\n---\n{}",
        "erDiagram\n    CUSTOMER ||--o{ ORDER : places\n"
    );
    let first = parse_mermaid(&text).unwrap();
    assert_eq!(sketch_level(&first.extra), Some(1));
    let written = mermaid(&first);
    assert!(
        written.contains("config:\n  look: handDrawn\n  theme: forest\n"),
        "{written}"
    );
    let second = parse_mermaid(&written).unwrap();
    assert_eq!(config(&first), config(&second));
}

#[test]
fn merging_text_takes_its_configuration() {
    let existing = read("config-dagre.mmd");
    let merged = apply_mermaid(&fixture("config-hand-drawn.mmd"), &existing).unwrap();
    assert_eq!(sketch_level(&merged.extra), Some(1));
    assert_eq!(config(&merged), Some("theme: neutral"));
}
