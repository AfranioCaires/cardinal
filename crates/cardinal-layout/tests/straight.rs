// Integration tests may unwrap like unit tests; clippy only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use cardinal_core::layout::anchor;
use cardinal_core::*;
use cardinal_layout::{arrange, LayoutOptions};

fn open(name: &str) -> Diagram {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cardinal-brmodelo/fixtures")
        .join(name);
    let bytes = std::fs::read(&path).unwrap();
    cardinal_brmodelo::open(&bytes, name).unwrap().diagram
}

pub fn crooked(diagram: &Diagram) -> (usize, usize) {
    let core = |id: Option<ElementId>| {
        id.and_then(|i| diagram.get(i)).filter(|e| {
            !matches!(
                e.kind,
                ElementKind::Attribute(_) | ElementKind::Line(_) | ElementKind::Cardinality(_)
            )
        })
    };
    let (mut bad, mut all) = (0, 0);
    for e in &diagram.elements {
        let Some(line) = e.line() else { continue };
        let (Some(a), Some(element)) = (core(line.a.element), core(line.line_end.element)) else {
            continue;
        };
        if a.id == element.id {
            continue;
        }
        all += 1;
        let (pa, pb) = (anchor(a), anchor(element));
        if (pa.x - pb.x).abs() > 1.0 && (pa.y - pb.y).abs() > 1.0 {
            bad += 1;
        }
    }
    (bad, all)
}

#[test]
fn rich_links_are_mostly_straight() {
    let mut diagram = open("rich.brM3");
    arrange(&mut diagram, &LayoutOptions::default());
    let (bad, all) = crooked(&diagram);
    eprintln!("rich: {bad} tortas de {all}");
    assert!(bad * 3 <= all, "{bad} of {all} links are crooked");
    let over = over_text(&diagram);
    assert!(over.is_empty(), "lines over attribute names: {over:?}");
}

fn over_text(diagram: &Diagram) -> Vec<(String, String)> {
    let name = |id: Option<ElementId>| {
        id.and_then(|i| diagram.get(i))
            .map(|e| e.text.clone())
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    for le in &diagram.elements {
        let Some(line) = le.line() else { continue };
        let is_attr = |id: Option<ElementId>| {
            id.and_then(|i| diagram.get(i))
                .is_some_and(|e| matches!(e.kind, ElementKind::Attribute(_)))
        };
        if is_attr(line.a.element) || is_attr(line.line_end.element) {
            continue;
        }
        let pts = cardinal_core::layout::route(diagram, le);
        for a in diagram
            .elements
            .iter()
            .filter(|e| matches!(e.kind, ElementKind::Attribute(_)))
        {
            let rect = cardinal_core::layout::drawn_bounds(a);
            let hit = pts.windows(2).any(|w| {
                (0..=200).any(|i| {
                    let t = i as f32 / 200.0;
                    rect.contains(Point::new(
                        w[0].x + (w[1].x - w[0].x) * t,
                        w[0].y + (w[1].y - w[0].y) * t,
                    ))
                })
            });
            if hit {
                out.push((
                    format!("{}–{}", name(line.a.element), name(line.line_end.element)),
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
    let mut diagram = cardinal_core::convert::convert(&src, &Default::default()).logical;
    arrange(&mut diagram, &LayoutOptions::default());
    let mut bent = Vec::new();
    for le in diagram.elements.iter().filter(|e| e.line().is_some()) {
        let line = le.line().unwrap();
        if line.a.element == line.line_end.element {
            continue;
        }
        let pts = cardinal_core::layout::route(&diagram, le);
        let one_straight = pts.len() == 2
            && ((pts[0].x - pts[1].x).abs() < 1.0 || (pts[0].y - pts[1].y).abs() < 1.0);
        if !one_straight {
            let name = |id: Option<ElementId>| {
                id.and_then(|i| diagram.get(i))
                    .map(|e| e.text.clone())
                    .unwrap_or_default()
            };
            bent.push(format!(
                "{}–{}: {:?}",
                name(line.a.element),
                name(line.line_end.element),
                pts
            ));
        }
    }
    eprintln!("logical: {} non-straight lines", bent.len());
    if let Ok(out) = std::env::var("CARDINAL_DUMP") {
        let project = cardinal_core::project::Project::single(diagram.clone());
        std::fs::write(out, cardinal_core::format::write(&project).unwrap()).unwrap();
    }
    assert!(bent.is_empty(), "{bent:#?}");
}
