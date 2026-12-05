//! Mermaid sequence diagrams from the mermaid.js.org syntax pages read into Cardinal and write back without loss.

// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use cardinal_core::extra::mermaid as keys;
use cardinal_core::{Diagram, Element, ElementKind};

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

fn shapes<'a>(diagram: &'a Diagram, id: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
    diagram.elements.iter().filter(move |e| shape_id(e) == id)
}

fn label(diagram: &Diagram, id: Option<cardinal_core::ElementId>) -> String {
    id.and_then(|i| diagram.get(i))
        .map(|e| e.text.clone())
        .unwrap_or_default()
}

/// Everything a reader of the sequence sees, top to bottom, without positions.
fn summary(diagram: &Diagram) -> Vec<String> {
    let mut rows: Vec<(f32, String)> = Vec::new();
    let mut lifelines: Vec<&Element> = shapes(diagram, "uml_lifeline").collect();
    lifelines.sort_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x));
    let mut out: Vec<String> = lifelines
        .iter()
        .map(|l| format!("lifeline {} {:?}", l.text, l.extra))
        .collect();
    out.push(format!("diagram {:?}", diagram.extra));
    for fragment in shapes(diagram, "uml_fragment") {
        let text = format!(
            "fragment {:?} {:?} {:?}",
            fragment.text, fragment.extra, fragment.style.fill
        );
        rows.push((fragment.bounds.y, text));
    }
    for note in shapes(diagram, "uml_sequence_note") {
        rows.push((
            note.bounds.y,
            format!("note {:?} {:?}", note.text, note.extra),
        ));
    }
    let count = shapes(diagram, "uml_activation").count();
    out.push(format!("activations {count}"));
    for element in &diagram.elements {
        let Some(line) = element.line() else {
            continue;
        };
        let y = line.points.first().map_or(0.0, |p| p.y);
        let text = format!(
            "message {} -> {} {:?} {:?} dashed={} arrows={}/{}",
            label(diagram, line.a.element),
            label(diagram, line.line_end.element),
            element.text,
            element.extra,
            line.dashed,
            line.a.arrow,
            line.line_end.arrow
        );
        rows.push((y, text));
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.extend(rows.into_iter().map(|(_, text)| text));
    out
}

const FIXTURES: &[&str] = &[
    "activate.mmd",
    "actors.mmd",
    "aliases.mmd",
    "alt-opt.mmd",
    "autonumber.mmd",
    "box.mmd",
    "break.mmd",
    "critical.mmd",
    "note-right.mmd",
    "notes.mmd",
    "par.mmd",
    "rect.mmd",
];

#[test]
fn every_fixture_reads_back_the_same_sequence_after_writing_it() {
    for name in FIXTURES {
        let diagram = read(&fixture(name));
        let text = cardinal_interop::mermaid(&diagram);
        let back = read(&text);
        assert_eq!(summary(&back), summary(&diagram), "{name}\n{text}");
    }
}

#[test]
fn writing_is_stable_after_one_round_trip() {
    for name in FIXTURES {
        let first = cardinal_interop::mermaid(&read(&fixture(name)));
        let second = cardinal_interop::mermaid(&read(&first));
        assert_eq!(second, first, "{name}");
    }
}

#[test]
fn alt_keeps_its_guard_and_else_section_and_opt_follows_it() {
    let diagram = read(&fixture("alt-opt.mmd"));
    let texts: Vec<&str> = shapes(&diagram, "uml_fragment")
        .map(|f| f.text.as_str())
        .collect();
    assert_eq!(texts, ["alt is sick\nelse is well", "opt Extra response"]);
    let text = cardinal_interop::mermaid(&diagram);
    let alt = text.find("alt is sick").expect(&text);
    let sick = text.find("Not so good :(").expect(&text);
    let well = text.find("else is well").expect(&text);
    let daisy = text.find("Feeling fresh like a daisy").expect(&text);
    assert!(alt < sick && sick < well && well < daisy, "{text}");
}

#[test]
fn par_and_critical_keep_their_and_and_option_sections() {
    let par = read(&fixture("par.mmd"));
    let text = cardinal_interop::mermaid(&par);
    assert!(text.contains("par Alice to Bob\n"), "{text}");
    assert!(text.contains("and Alice to John\n"), "{text}");
    let critical = read(&fixture("critical.mmd"));
    let text = cardinal_interop::mermaid(&critical);
    assert_eq!(text.matches("option ").count(), 2, "{text}");
    assert!(
        text.contains("critical Establish a connection to the DB\n"),
        "{text}"
    );
}

#[test]
fn a_break_holds_only_the_messages_written_inside_it() {
    let diagram = read(&fixture("break.mmd"));
    let fragment = shapes(&diagram, "uml_fragment").next().unwrap();
    let inside: Vec<&str> = diagram
        .elements
        .iter()
        .filter(|e| {
            e.line()
                .and_then(|l| l.points.first())
                .is_some_and(|p| p.y > fragment.bounds.y && p.y < fragment.bounds.bottom())
        })
        .map(|e| e.text.as_str())
        .collect();
    assert_eq!(inside, ["show failure"]);
}

#[test]
fn arrows_without_a_relation_of_their_own_are_kept() {
    let diagram = read(&fixture("break.mmd"));
    let text = cardinal_interop::mermaid(&diagram);
    assert!(text.contains("Consumer-->API: Book something\n"), "{text}");
}

#[test]
fn rect_blocks_keep_their_color_and_nest() {
    let diagram = read(&fixture("rect.mmd"));
    let fills: Vec<_> = shapes(&diagram, "uml_fragment")
        .map(|f| f.style.fill)
        .collect();
    assert_eq!(
        fills,
        [
            Some(cardinal_core::Color(191, 223, 255, 255)),
            Some(cardinal_core::Color(200, 150, 255, 255))
        ]
    );
    let text = cardinal_interop::mermaid(&diagram);
    assert!(text.contains("rect rgb(191, 223, 255)\n"), "{text}");
    assert!(text.contains("rect rgb(200, 150, 255)\n"), "{text}");
}

#[test]
fn plus_and_minus_marks_draw_nested_activation_bars() {
    let diagram = read(&fixture("rect.mmd"));
    let mut bars: Vec<(f32, f32)> = shapes(&diagram, "uml_activation")
        .map(|b| (b.bounds.y, b.bounds.bottom()))
        .collect();
    bars.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(bars.len(), 3);
    assert!(bars[0].0 < bars[1].0 && bars[1].1 < bars[0].1, "{bars:?}");
}

#[test]
fn activate_statements_draw_a_bar_on_the_named_lifeline() {
    let diagram = read(&fixture("activate.mmd"));
    let bar = shapes(&diagram, "uml_activation").next().unwrap();
    let john = diagram.elements.iter().find(|e| e.text == "John").unwrap();
    assert_eq!(bar.bounds.center().x, john.bounds.center().x);
    let text = cardinal_interop::mermaid(&diagram);
    assert!(text.contains("activate John\n"), "{text}");
    assert!(text.contains("deactivate John\n"), "{text}");
}

#[test]
fn notes_keep_their_place_beside_or_over_participants() {
    let diagram = read(&fixture("notes.mmd"));
    let note = shapes(&diagram, "uml_sequence_note").next().unwrap();
    assert_eq!(note.text, "A typical interaction");
    assert_eq!(
        note.extra.get(keys::NOTE).map(String::as_str),
        Some("over Alice,John")
    );
    let text = cardinal_interop::mermaid(&read(&fixture("note-right.mmd")));
    assert!(
        text.contains("Note right of John: Text in note\n"),
        "{text}"
    );
}

#[test]
fn boxes_group_their_participants_on_the_way_back() {
    let text = cardinal_interop::mermaid(&read(&fixture("box.mmd")));
    assert!(
        text.contains("    box Purple Alice & John\n    participant A\n    participant J\n    end\n    box Another Group\n"),
        "{text}"
    );
}

#[test]
fn autonumber_is_written_back() {
    let diagram = read(&fixture("autonumber.mmd"));
    assert_eq!(
        diagram.extra.get(keys::AUTONUMBER).map(String::as_str),
        Some("autonumber")
    );
    assert!(cardinal_interop::mermaid(&diagram).starts_with("sequenceDiagram\n    autonumber\n"));
}

#[test]
fn actors_stay_actors_and_aliases_keep_their_ids() {
    let text = cardinal_interop::mermaid(&read(&fixture("actors.mmd")));
    assert!(text.contains("    actor Alice\n    actor Bob\n"), "{text}");
    let text = cardinal_interop::mermaid(&read(&fixture("aliases.mmd")));
    assert!(text.contains("    participant A as Alice\n"), "{text}");
    assert!(text.contains("A->>J: Hello John, how are you?\n"), "{text}");
}
