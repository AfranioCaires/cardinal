//! Tests against a real Astah project: a class diagram with associations, dependencies, enumerations and operations.

use cardinal_core::{uml, DiagramKind, ElementKind, Marker};

use super::*;

const AGROTECH: &[u8] = include_bytes!("../fixtures/agrotech.asta");

fn page() -> Page {
    let imp = read(AGROTECH).expect("reads");
    assert_eq!(imp.pages.len(), 1, "{:?}", imp.warnings);
    imp.pages.into_iter().next().unwrap()
}

#[test]
fn recognizes_archives_and_bare_streams() {
    assert!(looks_like_astah(AGROTECH));
    let es = entity_store(AGROTECH).unwrap();
    assert!(looks_like_astah(&es));
    assert!(!looks_like_astah(b"<mxfile>"));
    assert_eq!(read(&es).unwrap().pages.len(), 1);
}

#[test]
fn reads_the_class_diagram() {
    let p = page();
    assert_eq!(p.name, "Class Diagram0");
    assert_eq!(p.diagram.kind, DiagramKind::Class);
    let d = &p.diagram;
    let boxes: Vec<_> = d.elements.iter().filter(|e| uml::is_class_box(e)).collect();
    assert_eq!(boxes.len(), 31);
    let admin = boxes
        .iter()
        .find(|e| e.text.lines().next() == Some("Administrador"))
        .expect("Administrador");
    assert_eq!(admin.bounds.x, 85.49609375);
    assert_eq!(admin.bounds.y, -17.0);
    assert_eq!(
        admin.extra.get(keys::METACLASS).map(String::as_str),
        Some("UClassifier")
    );
}

#[test]
fn every_line_is_attached_at_both_ends() {
    let p = page();
    let lines: Vec<_> = p
        .diagram
        .elements
        .iter()
        .filter_map(|e| e.line().map(|l| (e, l)))
        .collect();
    assert_eq!(lines.len(), 17 + 8);
    for (e, l) in lines {
        assert!(
            l.a.element.is_some() && l.b.element.is_some(),
            "{:?}",
            e.extra
        );
        assert!(l.points.len() >= 2);
    }
}

#[test]
fn dependencies_are_dashed_arrows() {
    let p = page();
    let deps: Vec<_> = p
        .diagram
        .elements
        .iter()
        .filter(|e| e.extra.get(keys::METACLASS).map(String::as_str) == Some("UDependency"))
        .collect();
    assert_eq!(deps.len(), 8);
    for e in deps {
        let l = e.line().unwrap();
        assert!(l.dashed && l.b.arrow && l.b.marker == Marker::None);
    }
}

#[test]
fn enumerations_and_members_render_as_text() {
    let p = page();
    let enums: Vec<_> = p
        .diagram
        .elements
        .iter()
        .filter(|e| matches!(&e.kind, ElementKind::Shape { shape } if shape == "uml_enumeration"))
        .collect();
    assert_eq!(enums.len(), 7);
    assert!(enums.iter().all(|e| e.text.starts_with("«enumeration»\n")));
    let c = enums
        .iter()
        .find(|e| e.text.contains("\nClassificacao"))
        .expect("Classificacao");
    assert_eq!(
        uml::compartments(&c.text)[1],
        [
            "MUITO_BAIXO",
            "BAIXO",
            "MEDIO",
            "ADEQUADO",
            "ALTO",
            "MUITO_ALTO"
        ]
    );
    let ops: usize = p
        .diagram
        .elements
        .iter()
        .map(|e| {
            uml::compartments(&e.text)
                .get(2)
                .map_or(0, |c| c.iter().filter(|l| l.contains('(')).count())
        })
        .sum();
    assert_eq!(ops, 5);
}

#[test]
fn relationship_ends_get_crows_feet() {
    use cardinal_core::Marker;
    assert_eq!(crate::er::marker("1"), Marker::MandatoryOne);
    assert_eq!(crate::er::marker("0..1"), Marker::ZeroOrOne);
    assert_eq!(crate::er::marker("0..*"), Marker::ZeroOrMany);
    assert_eq!(crate::er::marker("1..*"), Marker::OneOrMany);
    assert_eq!(crate::er::marker(""), Marker::None);
}

/// Reads every Astah project in the folder named by `ASTAH_CORPUS`: none may fail, and every line must be
/// attached unless Astah itself leaves it free. Run with `cargo test -p cardinal-astah -- --ignored`.
#[test]
#[ignore = "needs a folder of .asta files in ASTAH_CORPUS"]
fn reads_a_corpus_of_real_projects() {
    let Ok(dir) = std::env::var("ASTAH_CORPUS") else {
        return;
    };
    let mut read_files = 0;
    for f in std::fs::read_dir(dir).unwrap() {
        let path = f.unwrap().path();
        let bytes = std::fs::read(&path).unwrap();
        if !looks_like_astah(&bytes) {
            continue;
        }
        let imp = read(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        read_files += 1;
        let loose = imp
            .warnings
            .iter()
            .filter(|w| w.contains("could not attach"))
            .count();
        assert!(loose <= 5, "{}: {loose} loose lines", path.display());
    }
    assert!(read_files > 0);
}
