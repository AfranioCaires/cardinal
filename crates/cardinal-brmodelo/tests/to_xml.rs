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
        let n = p.file_name().unwrap().to_string_lossy().to_string();
        let d = cardinal_brmodelo::open(&std::fs::read(&p).unwrap(), &n)
            .unwrap()
            .diagram;
        if d.kind == DiagramKind::Conceptual
            && d.elements
                .iter()
                .any(|e| matches!(e.kind, ElementKind::Entity))
        {
            out.push((
                format!("{n} (logical)"),
                convert(&d, &Options::default()).logical,
            ));
        }
        out.push((n, d));
    }
    out
}

fn r(v: f32) -> i64 {
    v.round() as i64
}

fn signature(d: &Diagram) -> Vec<String> {
    signature_with(d, false)
}

fn as_brmodelo_loads(d: &Diagram) -> Diagram {
    let mut d = d.clone();
    let many = |c: Card| matches!(c, Card::ZeroMany | Card::OneMany);
    let card = |d: &Diagram, line: ElementId, at_b: bool| {
        d.elements.iter().find_map(|e| match &e.kind {
            ElementKind::Cardinality(c) if c.line == Some(line) && c.at_b == at_b => Some(c.card),
            _ => None,
        })
    };
    if d.kind == DiagramKind::Logical {
        let lines: Vec<ElementId> = d
            .elements
            .iter()
            .filter(|e| e.line().is_some())
            .map(|e| e.id)
            .collect();
        for l in lines {
            if card(&d, l, false).is_some_and(many) && card(&d, l, true).is_some_and(many) {
                for e in d.elements.iter_mut() {
                    if let ElementKind::Cardinality(c) = &mut e.kind {
                        if c.line == Some(l) && !c.at_b {
                            c.card = if c.card == Card::OneMany {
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
    d
}

fn signature_with(d: &Diagram, loose: bool) -> Vec<String> {
    let mut v: Vec<String> = d
        .elements
        .iter()
        .map(|e| {
            let mut s = format!(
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
                    s += &format!(
                        " a={:?} b={:?} pts={pts:?} arrows={}/{} dashed={} smart={}",
                        l.a.element, l.b.element, l.a.arrow, l.b.arrow, l.dashed, l.smart
                    );
                }
                ElementKind::Cardinality(c) => {
                    s += &format!(
                        " {:?} line={:?} at_b={} role={:?} manual={}",
                        c.card, c.line, c.at_b, c.role, c.manual
                    )
                }
                ElementKind::Attribute(a) => s += &format!(" {a:?}"),
                ElementKind::Table(t) => {
                    s += &format!(
                        " {:?} {:?} show={}",
                        t.fields, t.constraints, t.show_constraints
                    )
                }
                ElementKind::Legend { items } => s += &format!(" {items:?}"),
                ElementKind::Specialization(x) | ElementKind::Union(x) => {
                    s += &format!(
                        " total={} general={:?} dir={}",
                        x.total,
                        if loose { None } else { x.general },
                        x.direction
                    )
                }
                _ => {}
            }
            if !e.kind.is_connector() {
                s += &format!(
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
            s += &format!(" parent={parent:?} style={:?} extra={extra:?}", e.style);
            s
        })
        .collect();
    v.sort();
    v
}

#[test]
fn xml_round_trip_on_every_fixture() {
    let mut bad = 0;
    for (n, d) in fixtures() {
        let x = cardinal_brmodelo::to_xml::to_xml(&d);
        let back = cardinal_brmodelo::open_xml(&x, &n)
            .unwrap_or_else(|e| panic!("{n}: {e}"))
            .diagram;
        assert_eq!(back.kind, d.kind, "{n}");
        assert_eq!(back.author, d.author, "{n}");
        assert_eq!(back.notes, d.notes, "{n}");
        assert_eq!(back.extra, d.extra, "{n}");
        let (a, b) = (signature(&d), signature(&back));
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
    for (n, d) in fixtures() {
        let stem = match n.strip_suffix(" (logical)") {
            Some(base) => format!("{}_logical", base.replace('.', "_")),
            None => n.replace('.', "_"),
        };
        let p = std::path::Path::new(&dir).join(format!("{stem}.brM3"));
        let Ok(bytes) = std::fs::read(&p) else {
            continue;
        };
        let back = cardinal_brmodelo::open(&bytes, &n).unwrap().diagram;
        checked += 1;
        let (a, b) = (
            signature_with(&as_brmodelo_loads(&d), true),
            signature_with(&back, true),
        );
        if a != b {
            bad += 1;
            for l in a.iter().filter(|l| !b.contains(l)) {
                eprintln!("{n} original : {l}");
            }
            for l in b.iter().filter(|l| !a.contains(l)) {
                eprintln!("{n} brModelo  : {l}");
            }
        }
    }
    eprintln!("{checked} files saved by brModelo 3 checked");
    assert!(checked > 0, "no saved copies found in {dir}");
    assert_eq!(bad, 0);
}
