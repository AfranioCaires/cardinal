// Integration tests may unwrap like unit tests; clippy only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use cardinal_core::layout::drawn_bounds;
use cardinal_core::*;
use cardinal_layout::{arrange, tidy, LayoutOptions};

fn fixtures() -> Vec<(String, Diagram)> {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cardinal-brmodelo/fixtures");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    names.sort();
    names
        .into_iter()
        .filter_map(|p| {
            let bytes = std::fs::read(&p).ok()?;
            let name = p.file_stem()?.to_string_lossy().to_string();
            let diagram = cardinal_brmodelo::open(&bytes, &name).ok()?.diagram;
            Some((name, diagram))
        })
        .collect()
}

fn overlaps(diagram: &Diagram) -> Vec<String> {
    let rects: Vec<(&Element, Rect)> = diagram
        .elements
        .iter()
        .filter(|e| !e.kind.is_connector() && e.parent.is_none())
        .map(|e| (e, drawn_bounds(e)))
        .collect();
    let mut out = Vec::new();
    for i in 0..rects.len() {
        for j in i + 1..rects.len() {
            if rects[i].1.intersects(&rects[j].1) {
                out.push(format!(
                    "{:?} '{}' {:?} x {:?} '{}' {:?}",
                    rects[i].0.kind.label(),
                    rects[i].0.text,
                    rects[i].1,
                    rects[j].0.kind.label(),
                    rects[j].0.text,
                    rects[j].1
                ));
            }
        }
    }
    out
}

fn auto(diagram: &mut Diagram) {
    arrange(diagram, &LayoutOptions::default());
}

fn dump(name: &str, diagram: &Diagram) {
    if let Ok(dir) = std::env::var("CARDINAL_LAYOUT_DUMP") {
        std::fs::write(
            std::path::Path::new(&dir).join(format!("{name}.{}", format::EXTENSION)),
            format::to_string(diagram).unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn every_fixture_lays_out_without_overlaps() {
    let all = fixtures();
    assert!(all.len() >= 5, "fixtures found: {}", all.len());
    for (name, src) in all {
        let mut laid_out = src.clone();
        auto(&mut laid_out);
        let overlapping = overlaps(&laid_out);
        assert!(
            overlapping.is_empty(),
            "{name} ({:?}): {overlapping:#?}",
            laid_out.kind
        );
        let mut again = src.clone();
        auto(&mut again);
        assert_eq!(laid_out, again, "{name}: deterministic");
        for element in &laid_out.elements {
            if let Some(line) = element.line() {
                if line.a.element.is_some() && line.line_end.element.is_some() {
                    assert_eq!(line.points.len(), 2, "{name}");
                }
            }
        }
        dump(&name, &laid_out);

        let mut diagram = src;
        tidy(&mut diagram, &[]);
        let overlapping = overlaps(&diagram);
        assert!(overlapping.is_empty(), "tidy {name}: {overlapping:#?}");
    }
}

#[test]
fn converted_logical_models_lay_out_without_overlaps() {
    for (name, src) in fixtures()
        .into_iter()
        .filter(|(_, d)| d.kind == DiagramKind::Conceptual)
    {
        let mut diagram = convert::convert(&src, &Default::default()).logical;
        arrange(&mut diagram, &LayoutOptions::default());
        let overlapping = overlaps(&diagram);
        assert!(overlapping.is_empty(), "{name} (logical): {overlapping:#?}");
        dump(&format!("{name}_logical"), &diagram);
    }
}
