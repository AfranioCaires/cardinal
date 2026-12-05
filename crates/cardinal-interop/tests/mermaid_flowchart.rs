//! Mermaid flowcharts and Markdown from the mermaid.js.org syntax pages: styles, classes, links and directions read
//! into Cardinal and write back without loss.

// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use cardinal_core::{Color, Diagram, Element};
use cardinal_interop::{apply_mermaid, mermaid, mermaid_blocks, mermaid_header, parse_mermaid};

fn fixture(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/mermaid")
        .join(name);
    std::fs::read_to_string(&path).expect("fixture exists")
}

fn read(name: &str) -> Diagram {
    let text = fixture(name);
    parse_mermaid(&text).unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn node<'a>(diagram: &'a Diagram, text: &str) -> &'a Element {
    diagram
        .elements
        .iter()
        .find(|e| e.text == text && e.line().is_none())
        .unwrap_or_else(|| panic!("no node {text}"))
}

/// The line from the node labelled `from` to the one labelled `to`.
fn link<'a>(diagram: &'a Diagram, from: &str, to: &str) -> &'a Element {
    let (from, to) = (node(diagram, from).id, node(diagram, to).id);
    diagram
        .elements
        .iter()
        .find(|e| {
            e.line()
                .is_some_and(|l| l.a.element == Some(from) && l.line_end.element == Some(to))
        })
        .unwrap_or_else(|| panic!("no link"))
}

/// What the text says about each node and line, by label, without positions.
fn summary(diagram: &Diagram) -> Vec<String> {
    let label = |id: Option<cardinal_core::ElementId>| {
        id.and_then(|i| diagram.get(i))
            .map(|e| e.text.clone())
            .unwrap_or_default()
    };
    let mut out: Vec<String> = diagram
        .elements
        .iter()
        .map(|e| match e.line() {
            Some(line) => format!(
                "{} -> {} {:?} {:?} {:?} dashed={} width={} arrows={}/{}",
                label(line.a.element),
                label(line.line_end.element),
                e.text,
                e.style,
                e.extra,
                line.dashed,
                line.width,
                line.a.arrow,
                line.line_end.arrow
            ),
            None => format!(
                "{:?} {:?} {:?} {:?} {}",
                e.text, e.kind, e.style, e.extra, e.link
            ),
        })
        .collect();
    out.sort();
    out.push(format!("{:?}", diagram.extra));
    out
}

const FIXTURES: &[&str] = &[
    "class-default.mmd",
    "class-shorthand.mmd",
    "class-statement.mmd",
    "click-target.mmd",
    "click.mmd",
    "direction-bt.mmd",
    "direction-rl.mmd",
    "link-circle-cross.mmd",
    "link-ends.mmd",
    "link-style.mmd",
    "style.mmd",
    "thick.mmd",
];

#[test]
fn every_fixture_reads_back_the_same_after_writing_it() {
    for name in FIXTURES {
        let diagram = read(name);
        let text = mermaid(&diagram);
        let back = parse_mermaid(&text).unwrap_or_else(|e| panic!("{name}: {e:?}\n{text}"));
        assert_eq!(summary(&back), summary(&diagram), "{name}\n{text}");
    }
}

#[test]
fn every_fixture_merges_its_own_text_back_without_a_change() {
    for name in FIXTURES {
        let diagram = read(name);
        let text = mermaid(&diagram);
        let merged = apply_mermaid(&text, &diagram).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(merged, diagram, "{name}\n{text}");
    }
}

#[test]
fn writing_is_stable_after_one_round_trip() {
    for name in FIXTURES {
        let first = mermaid(&read(name));
        let second = mermaid(&parse_mermaid(&first).unwrap());
        assert_eq!(second, first, "{name}");
    }
}

#[test]
fn style_statements_set_fill_outline_and_text_color() {
    let diagram = read("style.mmd");
    let start = node(&diagram, "Start");
    assert_eq!(start.style.fill, Some(Color(255, 153, 255, 255)));
    assert_eq!(start.style.border, Some(Color(51, 51, 51, 255)));
    assert_eq!(cardinal_core::extra::stroke_width(&start.extra), Some(4.0));
    let stop = node(&diagram, "Stop");
    assert_eq!(stop.style.text_color, Some(Color::WHITE));
    assert_eq!(
        cardinal_core::extra::StrokeStyle::of(&stop.extra),
        cardinal_core::extra::StrokeStyle::Dashed
    );
}

#[test]
fn shorthand_classes_style_their_nodes_and_are_written_back() {
    let diagram = read("class-shorthand.mmd");
    assert_eq!(
        node(&diagram, "A").style.border,
        Some(Color(255, 0, 0, 255))
    );
    assert_eq!(
        node(&diagram, "C").style.border,
        Some(Color(0, 0, 255, 255))
    );
    let text = mermaid(&diagram);
    assert!(text.contains("    classDef foo stroke:#f00\n"), "{text}");
    assert!(text.contains("    class a foo\n"), "{text}");
    assert!(!text.contains("style a "), "{text}");
}

#[test]
fn class_statements_name_several_nodes_at_once() {
    let diagram = read("class-statement.mmd");
    for label in ["a", "b"] {
        let element = node(&diagram, label);
        assert_eq!(element.style.fill, Some(Color(255, 153, 255, 255)));
        assert_eq!(
            element.extra.get("mermaid.class").map(String::as_str),
            Some("className")
        );
    }
}

#[test]
fn the_default_class_styles_every_node_under_its_own_classes() {
    let diagram = read("class-default.mmd");
    assert_eq!(
        node(&diagram, "A").style.fill,
        Some(Color(255, 153, 102, 255))
    );
    assert_eq!(
        node(&diagram, "B").style.fill,
        Some(Color(255, 153, 255, 255))
    );
    assert_eq!(
        node(&diagram, "A").style.border,
        Some(Color(51, 51, 51, 255))
    );
}

#[test]
fn circle_and_cross_ends_are_kept_and_written_back() {
    let diagram = read("link-ends.mmd");
    let circle = link(&diagram, "A", "B");
    assert_eq!(
        circle.extra.get("mermaid.end_a").map(String::as_str),
        Some("o")
    );
    assert_eq!(
        circle.extra.get("mermaid.end_b").map(String::as_str),
        Some("o")
    );
    let text = mermaid(&diagram);
    assert!(text.contains("a o--o b\n"), "{text}");
    assert!(text.contains("b <--> c\n"), "{text}");
    assert!(text.contains("c x--x d\n"), "{text}");
    let text = mermaid(&read("link-circle-cross.mmd"));
    assert!(
        text.contains("a --o b\n") && text.contains("b --x c\n"),
        "{text}"
    );
}

#[test]
fn thick_links_are_drawn_wider_and_written_thick() {
    let diagram = read("thick.mmd");
    assert_eq!(link(&diagram, "A", "B").line().unwrap().width, 2.0);
    assert_eq!(link(&diagram, "C", "D").line().unwrap().width, 1.0);
    let text = mermaid(&diagram);
    assert!(text.contains("a ==> b\n"), "{text}");
    assert!(text.contains("b ==>|text| c\n"), "{text}");
    assert!(text.contains("c -.-> d\n"), "{text}");
}

#[test]
fn link_styles_apply_to_the_links_they_number() {
    let diagram = read("link-style.mmd");
    let fourth = link(&diagram, "D", "E");
    assert_eq!(fourth.style.border, Some(Color(255, 255, 51, 255)));
    assert_eq!(fourth.line().unwrap().width, 4.0);
    assert_eq!(
        fourth.extra.get("mermaid.style").map(String::as_str),
        Some("color:red")
    );
    let second = link(&diagram, "B", "C");
    assert_eq!(
        second.extra.get("mermaid.style").map(String::as_str),
        Some("color:blue")
    );
    assert!(link(&diagram, "A", "B").extra.is_empty());
}

#[test]
fn click_links_become_element_links_with_their_tooltip_and_target() {
    let diagram = read("click-target.mmd");
    let target = node(&diagram, "B");
    assert_eq!(target.link, "https://www.github.com");
    assert_eq!(
        target.extra.get("mermaid.tooltip").map(String::as_str),
        Some("Open this in a new tab")
    );
    assert_eq!(
        target.extra.get("mermaid.target").map(String::as_str),
        Some("_blank")
    );
    let text = mermaid(&diagram);
    assert!(
        text.contains(
            "click b href \"https://www.github.com\" \"Open this in a new tab\" _blank\n"
        ),
        "{text}"
    );
}

#[test]
fn click_callbacks_are_kept_as_written() {
    let diagram = read("click.mmd");
    assert!(node(&diagram, "A").link.is_empty());
    assert_eq!(node(&diagram, "D").link, "https://www.github.com");
    let text = mermaid(&diagram);
    assert!(
        text.contains("click a callback \"Tooltip for a callback\"\n"),
        "{text}"
    );
    assert!(
        text.contains("click c call callback() \"Tooltip for a callback\"\n"),
        "{text}"
    );
}

#[test]
fn right_to_left_is_kept_and_laid_out_backwards() {
    let diagram = read("direction-rl.mmd");
    assert!(node(&diagram, "End").bounds.x < node(&diagram, "Start").bounds.x);
    assert!(mermaid(&diagram).contains("flowchart RL\n"));
}

#[test]
fn bottom_to_top_is_kept_and_laid_out_backwards() {
    let diagram = read("direction-bt.mmd");
    assert!(node(&diagram, "Stop").bounds.y < node(&diagram, "Start").bounds.y);
    assert!(mermaid(&diagram).contains("flowchart BT\n"));
}

#[test]
fn mermaid_blocks_are_taken_from_markdown_in_order() {
    let blocks = mermaid_blocks(&fixture("docs.md"));
    assert_eq!(blocks.len(), 2);
    assert!(blocks[0].starts_with("flowchart LR\n"));
    assert!(blocks[1].starts_with("sequenceDiagram\n"));
    assert_eq!(parse_mermaid(&blocks[0]).unwrap().elements.len(), 9);
}

#[test]
fn markdown_without_mermaid_blocks_gives_none() {
    assert!(mermaid_blocks("# Title\n\n```rust\nfn main() {}\n```\n").is_empty());
}

#[test]
fn every_mermaid_diagram_header_is_recognised() {
    for header in cardinal_interop::MERMAID_HEADERS {
        let text = format!("---\ntitle: x\n---\n%% comment\n{header}\n");
        assert_eq!(mermaid_header(&text), Some(*header));
    }
    assert_eq!(mermaid_header("graph TD;\n  A-->B"), Some("graph"));
    assert_eq!(mermaid_header("# Not a diagram"), None);
}
