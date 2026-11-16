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
    for p in names {
        let text = p.file_name().unwrap().to_string_lossy().to_string();
        let diagram = cardinal_brmodelo::open(&std::fs::read(&p).unwrap(), &text)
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

fn r(v: f32) -> i64 {
    v.round() as i64
}

fn signature(diagram: &Diagram) -> Vec<String> {
    signature_with(diagram, false)
}

fn as_brmodelo_loads(d: &Diagram) -> Diagram {
    let mut diagram = d.clone();
    let many = |c: Card| matches!(c, Card::ZeroMany | Card::OneMany);
    let card = |d: &Diagram, line: ElementId, at_b: bool| {
        d.elements.iter().find_map(|e| match &e.kind {
            ElementKind::Cardinality(c) if c.line == Some(line) && c.at_b == at_b => Some(c.card),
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
        for l in lines {
            if card(&diagram, l, false).is_some_and(many)
                && card(&diagram, l, true).is_some_and(many)
            {
                for e in diagram.elements.iter_mut() {
                    if let ElementKind::Cardinality(card_label) = &mut e.kind {
                        if card_label.line == Some(l) && !card_label.at_b {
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
    let mut v: Vec<String> = diagram
        .elements
        .iter()
        .map(|e| {
            let mut text = format!(
                "#{} {} {:?} notes={:?} dic={:?}",
                e.id.0,
                e.kind.label(),
                e.text,
                e.notes,
                e.dictionary
            );
            match &e.kind {
                ElementKind::Line(l) => {
                    let pts: Vec<(i64, i64)> = if loose {
                        Vec::new()
                    } else {
                        l.points.iter().map(|p| (r(p.x), r(p.y))).collect()
                    };
                    text += &format!(
                        " a={:?} b={:?} pts={pts:?} arrows={}/{} dashed={} smart={}",
                        l.a.element,
                        l.line_end.element,
                        l.a.arrow,
                        l.line_end.arrow,
                        l.dashed,
                        l.smart
                    );
                }
                ElementKind::Cardinality(c) => {
                    text += &format!(
                        " {:?} line={:?} at_b={} role={:?} manual={}",
                        c.card, c.line, c.at_b, c.role, c.manual
                    )
                }
                ElementKind::Attribute(a) => text += &format!(" {a:?}"),
                ElementKind::Table(t) => {
                    text += &format!(
                        " {:?} {:?} show={}",
                        t.fields, t.constraints, t.show_constraints
                    )
                }
                ElementKind::Legend { items } => text += &format!(" {items:?}"),
                ElementKind::Specialization(x) | ElementKind::Union(x) => {
                    text += &format!(
                        " total={} general={:?} dir={}",
                        x.total,
                        if loose { None } else { x.general },
                        x.direction
                    )
                }
                _ => {}
            }
            if !e.kind.is_connector() {
                text += &format!(
                    " bounds=({},{},{},{})",
                    r(e.bounds.x),
                    r(e.bounds.y),
                    r(e.bounds.w),
                    r(e.bounds.h)
                );
            }
            let mut extra: Vec<_> = e
                .extra
                .iter()
                .filter(|(k, _)| {
                    k.as_str() != cardinal_brmodelo::BRMODELO_CLASS
                        && k.as_str() != cardinal_core::extra::ORIGIN
                })
                .collect();
            extra.sort();
            let parent = if matches!(e.kind, ElementKind::Cardinality(_)) {
                None
            } else {
                e.parent
            };
            text += &format!(" parent={parent:?} style={:?} extra={extra:?}", e.style);
            text
        })
        .collect();
    v.sort();
    v
}

#[test]
fn xml_round_trip_on_every_fixture() {
    let mut bad = 0;
    for (n, diagram) in fixtures() {
        let text = cardinal_brmodelo::to_xml::to_xml(&diagram);
        let back = cardinal_brmodelo::open_xml(&text, &n)
            .unwrap_or_else(|e| panic!("{n}: {e}"))
            .diagram;
        assert_eq!(back.kind, diagram.kind, "{n}");
        assert_eq!(back.author, diagram.author, "{n}");
        assert_eq!(back.notes, diagram.notes, "{n}");
        assert_eq!(back.extra, diagram.extra, "{n}");
        let (a, b) = (signature(&diagram), signature(&back));
        if a != b {
            bad += 1;
            for l in &a {
                if !b.contains(l) {
                    eprintln!("{n} original : {l}");
                }
            }
            for l in &b {
                if !a.contains(l) {
                    eprintln!("{n} reread    : {l}");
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
        let (a, b) = (
            signature_with(&as_brmodelo_loads(&diagram), true),
            signature_with(&back, true),
        );
        if a != b {
            bad += 1;
            for l in a.iter().filter(|l| !b.contains(l)) {
                eprintln!("{text} original : {l}");
            }
            for l in b.iter().filter(|l| !a.contains(l)) {
                eprintln!("{text} brModelo  : {l}");
            }
        }
    }
    eprintln!("{checked} files saved by brModelo 3 checked");
    assert!(checked > 0, "no saved copies found in {dir}");
    assert_eq!(bad, 0);
}
