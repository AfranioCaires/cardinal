// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::unwrap_used)]

use cardinal_core::convert::{convert, Options};
use cardinal_core::*;

fn fixtures() -> Vec<(String, Diagram)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .collect();
    names.sort();
    let mut out = Vec::new();
    for path in names {
        let text = path.file_name().unwrap().to_string_lossy().to_string();
        let diagram = cardinal_brmodelo::open(&std::fs::read(&path).unwrap(), &text)
            .unwrap()
            .diagram;
        if diagram.kind == DiagramKind::Conceptual
            && diagram
                .elements
                .iter()
                .any(|e| matches!(e.kind, ElementKind::Entity))
        {
            out.push((
                format!("{text} (logical)"),
                convert(&diagram, &Options::default()).logical,
            ));
        }
        out.push((text, diagram));
    }
    out
}

fn r(value: f32) -> i64 {
    value.round() as i64
}

fn signature(diagram: &Diagram) -> Vec<String> {
    signature_with(diagram, false)
}

fn as_brmodelo_loads(source: &Diagram) -> Diagram {
    let mut diagram = source.clone();
    let many = |c: Card| matches!(c, Card::ZeroMany | Card::OneMany);
    let card = |d: &Diagram, line: ElementId, at_b: bool| {
        d.elements.iter().find_map(|e| match &e.kind {
            ElementKind::Cardinality(card_label)
                if card_label.line == Some(line) && card_label.at_b == at_b =>
            {
                Some(card_label.card)
            }
            _ => None,
        })
    };
    if diagram.kind == DiagramKind::Logical {
        let lines: Vec<ElementId> = diagram
            .elements
            .iter()
            .filter(|e| e.line().is_some())
            .map(|e| e.id)
            .collect();
        for line in lines {
            if card(&diagram, line, false).is_some_and(many)
                && card(&diagram, line, true).is_some_and(many)
            {
                for element in diagram.elements.iter_mut() {
                    if let ElementKind::Cardinality(card_label) = &mut element.kind {
                        if card_label.line == Some(line) && !card_label.at_b {
                            card_label.card = if card_label.card == Card::OneMany {
                                Card::OneOne
                            } else {
                                Card::ZeroOne
                            };
                        }
                    }
                }
            }
        }
    }
    diagram
}

fn signature_with(diagram: &Diagram, loose: bool) -> Vec<String> {
    let mut lines: Vec<String> = diagram
        .elements
        .iter()
        .map(|element| {
            let mut text = format!(
                "#{} {} {:?} notes={:?} dic={:?}",
                element.id.0,
                element.kind.label(),
                element.text,
                element.notes,
                element.dictionary
            );
            match &element.kind {
                ElementKind::Line(line) => {
                    let pts: Vec<(i64, i64)> = if loose {
                        Vec::new()
                    } else {
                        line.points.iter().map(|p| (r(p.x), r(p.y))).collect()
                    };
                    text += &format!(
                        " a={:?} b={:?} pts={pts:?} arrows={}/{} dashed={} smart={}",
                        line.a.element,
                        line.line_end.element,
                        line.a.arrow,
                        line.line_end.arrow,
                        line.dashed,
                        line.smart
                    );
                }
                ElementKind::Cardinality(card_label) => {
                    text += &format!(
                        " {:?} line={:?} at_b={} role={:?} manual={}",
                        card_label.card,
                        card_label.line,
                        card_label.at_b,
                        card_label.role,
                        card_label.manual
                    )
                }
                ElementKind::Attribute(attribute) => text += &format!(" {attribute:?}"),
                ElementKind::Table(table) => {
                    text += &format!(
                        " {:?} {:?} show={}",
                        table.fields, table.constraints, table.show_constraints
                    )
                }
                ElementKind::Legend { items } => text += &format!(" {items:?}"),
                ElementKind::Specialization(specialization)
                | ElementKind::Union(specialization) => {
                    text += &format!(
                        " total={} general={:?} dir={}",
                        specialization.total,
                        if loose { None } else { specialization.general },
                        specialization.direction
                    )
                }
                _ => {}
            }
            if !element.kind.is_connector() {
                text += &format!(
                    " bounds=({},{},{},{})",
                    r(element.bounds.x),
                    r(element.bounds.y),
                    r(element.bounds.w),
                    r(element.bounds.h)
                );
            }
            let mut extra: Vec<_> = element
                .extra
                .iter()
                .filter(|(k, _)| {
                    k.as_str() != cardinal_brmodelo::BRMODELO_CLASS
                        && k.as_str() != cardinal_core::extra::ORIGIN
                })
                .collect();
            extra.sort();
            let parent = if matches!(element.kind, ElementKind::Cardinality(_)) {
                None
            } else {
                element.parent
            };
            text += &format!(
                " parent={parent:?} style={:?} extra={extra:?}",
                element.style
            );
            text
        })
        .collect();
    lines.sort();
    lines
}

#[test]
fn xml_round_trip_on_every_fixture() {
    let mut bad = 0;
    for (name, diagram) in fixtures() {
        let text = cardinal_brmodelo::to_xml::to_xml(&diagram);
        let back = cardinal_brmodelo::open_xml(&text, &name)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .diagram;
        assert_eq!(back.kind, diagram.kind, "{name}");
        assert_eq!(back.author, diagram.author, "{name}");
        assert_eq!(back.notes, diagram.notes, "{name}");
        assert_eq!(back.extra, diagram.extra, "{name}");
        let (original, reread) = (signature(&diagram), signature(&back));
        if original != reread {
            bad += 1;
            for line in &original {
                if !reread.contains(line) {
                    eprintln!("{name} original : {line}");
                }
            }
            for line in &reread {
                if !original.contains(line) {
                    eprintln!("{name} reread    : {line}");
                }
            }
        }
    }
    assert_eq!(bad, 0);
}

/// Compares each fixture with the copy brModelo 3 saved after loading Cardinal's output, from the
/// folder named by `CARDINAL_BRMODELO_SAVED`. Run with `cargo test -p cardinal-brmodelo -- --ignored`.
#[test]
#[ignore = "needs CARDINAL_BRMODELO_SAVED pointing at files saved by brModelo 3"]
fn brmodelo_saves_what_it_loaded() {
    let dir = std::env::var("CARDINAL_BRMODELO_SAVED").expect("CARDINAL_BRMODELO_SAVED is not set");
    let mut bad = 0;
    let mut checked = 0;
    for (text, diagram) in fixtures() {
        let stem = match text.strip_suffix(" (logical)") {
            Some(base) => format!("{}_logical", base.replace('.', "_")),
            None => text.replace('.', "_"),
        };
        let path = std::path::Path::new(&dir).join(format!("{stem}.brM3"));
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let back = cardinal_brmodelo::open(&bytes, &text).unwrap().diagram;
        checked += 1;
        let (original, saved) = (
            signature_with(&as_brmodelo_loads(&diagram), true),
            signature_with(&back, true),
        );
        if original != saved {
            bad += 1;
            for line in original.iter().filter(|l| !saved.contains(l)) {
                eprintln!("{text} original : {line}");
            }
            for line in saved.iter().filter(|l| !original.contains(l)) {
                eprintln!("{text} brModelo  : {line}");
            }
        }
    }
    eprintln!("{checked} files saved by brModelo 3 checked");
    assert!(checked > 0, "no saved copies found in {dir}");
    assert_eq!(bad, 0);
}
