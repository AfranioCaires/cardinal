use cardinal_core::layout::anchor;
use cardinal_core::*;
use cardinal_layout::{layout_conceptual, LayoutOptions};

fn open(name: &str) -> Diagram {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cardinal-legacy/fixtures")
        .join(name);
    let bytes = std::fs::read(&p).unwrap();
    cardinal_legacy::open(&bytes, name).unwrap().diagram
}

pub fn crooked(d: &Diagram) -> (usize, usize) {
    let core = |id: Option<ElementId>| {
        id.and_then(|i| d.get(i)).filter(|e| {
            !matches!(
                e.kind,
                ElementKind::Attribute(_) | ElementKind::Line(_) | ElementKind::Cardinality(_)
            )
        })
    };
    let (mut bad, mut all) = (0, 0);
    for e in &d.elements {
        let Some(l) = e.line() else { continue };
        let (Some(a), Some(b)) = (core(l.a.element), core(l.b.element)) else {
            continue;
        };
        if a.id == b.id {
            continue;
        }
        all += 1;
        let (pa, pb) = (anchor(a), anchor(b));
        if (pa.x - pb.x).abs() > 1.0 && (pa.y - pb.y).abs() > 1.0 {
            bad += 1;
        }
    }
    (bad, all)
}

#[test]
fn rich_links_are_mostly_straight() {
    let mut d = open("rich.brM3");
    layout_conceptual(&mut d, &LayoutOptions::default());
    let (bad, all) = crooked(&d);
    eprintln!("rich: {bad} tortas de {all}");
    assert!(bad * 3 <= all, "{bad} of {all} links are crooked");
    let over = over_text(&d);
    assert!(over.is_empty(), "lines over attribute names: {over:?}");
}

fn over_text(d: &Diagram) -> Vec<(String, String)> {
    let name = |id: Option<ElementId>| {
        id.and_then(|i| d.get(i))
            .map(|e| e.text.clone())
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    for le in &d.elements {
        let Some(l) = le.line() else { continue };
        let is_attr = |id: Option<ElementId>| {
            id.and_then(|i| d.get(i))
                .is_some_and(|e| matches!(e.kind, ElementKind::Attribute(_)))
        };
        if is_attr(l.a.element) || is_attr(l.b.element) {
            continue;
        }
        let pts = cardinal_core::layout::route(d, le);
        for a in d
            .elements
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Attribute(_)))
        {
            let r = cardinal_core::layout::drawn_bounds(a);
            let hit = pts.windows(2).any(|w| {
                (0..=200).any(|i| {
                    let t = i as f32 / 200.0;
                    r.contains(Point::new(
                        w[0].x + (w[1].x - w[0].x) * t,
                        w[0].y + (w[1].y - w[0].y) * t,
                    ))
                })
            });
            if hit {
                out.push((
                    format!("{}–{}", name(l.a.element), name(l.b.element)),
                    a.text.clone(),
                ));
            }
        }
    }
    out
}

#[test]
fn rich_converted_to_logical_has_straight_lines() {
    let src = open("rich.brM3");
    let mut d = cardinal_core::convert::convert(&src, &Default::default()).logical;
    cardinal_layout::layout_logical(&mut d, &LayoutOptions::default());
    let mut bent = Vec::new();
    for le in d.elements.iter().filter(|e| e.line().is_some()) {
        let l = le.line().unwrap();
        if l.a.element == l.b.element {
            continue;
        }
        let pts = cardinal_core::layout::route(&d, le);
        let one_straight = pts.len() == 2
            && ((pts[0].x - pts[1].x).abs() < 1.0 || (pts[0].y - pts[1].y).abs() < 1.0);
        if !one_straight {
            let name = |id: Option<ElementId>| {
                id.and_then(|i| d.get(i))
                    .map(|e| e.text.clone())
                    .unwrap_or_default()
            };
            bent.push(format!(
                "{}–{}: {:?}",
                name(l.a.element),
                name(l.b.element),
                pts
            ));
        }
    }
    eprintln!("logical: {} non-straight lines", bent.len());
    if let Ok(out) = std::env::var("CARDINAL_DUMP") {
        let p = cardinal_core::project::Project::single(d.clone());
        std::fs::write(out, cardinal_core::format::write(&p).unwrap()).unwrap();
    }
    assert!(bent.is_empty(), "{bent:#?}");
}

