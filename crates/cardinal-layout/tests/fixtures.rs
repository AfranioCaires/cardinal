use cardinal_core::layout::drawn_bounds;
use cardinal_core::*;
use cardinal_layout::{layout_conceptual, layout_logical, tidy, LayoutOptions};

fn fixtures() -> Vec<(String, Diagram)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cardinal-legacy/fixtures");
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
            let d = cardinal_legacy::open(&bytes, &name).ok()?.diagram;
            Some((name, d))
        })
        .collect()
}

fn overlaps(d: &Diagram) -> Vec<String> {
    let rects: Vec<(&Element, Rect)> = d
        .elements
        .iter()
        .filter(|e| {
            !matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_))
                && e.parent.is_none()
        })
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

fn auto(d: &mut Diagram) {
    match d.kind {
        DiagramKind::Logical => layout_logical(d, &LayoutOptions::default()),
        _ => layout_conceptual(d, &LayoutOptions::default()),
    }
}

fn dump(name: &str, d: &Diagram) {
    if let Ok(dir) = std::env::var("CARDINAL_LAYOUT_DUMP") {
        std::fs::write(
            std::path::Path::new(&dir).join(format!("{name}.{}", format::EXTENSION)),
            format::to_string(d).unwrap(),
        )
        .unwrap();
    }
}

#[test]
fn every_fixture_lays_out_without_overlaps() {
    let all = fixtures();
    assert!(all.len() >= 5, "fixtures found: {}", all.len());
    for (name, src) in all {
        let mut d = src.clone();
        auto(&mut d);
        let o = overlaps(&d);
        assert!(o.is_empty(), "{name} ({:?}): {o:#?}", d.kind);
        let mut again = src.clone();
        auto(&mut again);
        assert_eq!(d, again, "{name}: deterministic");
        for e in &d.elements {
            if let Some(l) = e.line() {
                if l.a.element.is_some() && l.b.element.is_some() {
                    assert_eq!(l.points.len(), 2, "{name}");
                }
            }
        }
        dump(&name, &d);

        let mut t = src.clone();
        tidy(&mut t, &[]);
        let o = overlaps(&t);
        assert!(o.is_empty(), "tidy {name}: {o:#?}");
    }
}

#[test]
fn converted_logical_models_lay_out_without_overlaps() {
    for (name, src) in fixtures()
        .into_iter()
        .filter(|(_, d)| d.kind == DiagramKind::Conceptual)
    {
        let mut l = convert::convert(&src, &Default::default()).logical;
        layout_logical(&mut l, &LayoutOptions::default());
        let o = overlaps(&l);
        assert!(o.is_empty(), "{name} (logical): {o:#?}");
        dump(&format!("{name}_logical"), &l);
    }
}
