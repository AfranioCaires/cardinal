use std::collections::BTreeSet;

use cardinal_core::convert::{convert, DecisionKey, Options};
use cardinal_core::*;
use cardinal_reverse::suggest_conceptual;

fn rels(d: &Diagram) -> Vec<(String, BTreeSet<String>)> {
    let mut v: Vec<_> = d
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Relationship))
        .map(|r| {
            (
                r.text.clone(),
                d.neighbors(r.id)
                    .into_iter()
                    .filter_map(|n| d.get(n))
                    .filter(|e| {
                        matches!(e.kind, ElementKind::Entity | ElementKind::AssociativeEntity)
                    })
                    .map(|e| e.text.clone())
                    .collect(),
            )
        })
        .collect();
    v.sort();
    v
}

fn entities(d: &Diagram) -> BTreeSet<String> {
    d.elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Entity))
        .map(|e| e.text.clone())
        .collect()
}

#[test]
fn rich_round_trip() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cardinal-brmodelo/fixtures/rich.brM3");
    let src = cardinal_brmodelo::open(&std::fs::read(p).unwrap(), "Shop")
        .unwrap()
        .diagram;
    let first = convert(&src, &Options::default());
    let mut opts = Options::default();
    opts.choices.insert(DecisionKey::Naming, 1);
    for d in &first.decisions {
        if matches!(d.key, DecisionKey::Specialization(_)) {
            opts.choices.insert(d.key, 0);
        }
    }
    let logical = convert(&src, &opts).logical;
    let s = suggest_conceptual(&logical);
    for n in &s.notes {
        eprintln!("- {n}");
    }
    let got = entities(&s.diagram);
    let want = entities(&src);
    eprintln!("original: {want:?}\nsuggested: {got:?}");
    assert!(want.is_subset(&got), "{want:?} not in {got:?}");
    assert_eq!(
        got.difference(&want).cloned().collect::<Vec<_>>(),
        vec!["Telefone".to_string()]
    );

    let orig = rels(&src);
    let sugg = rels(&s.diagram);
    eprintln!("original: {orig:?}\nsuggested: {sugg:?}");
    for (name, ends) in &orig {
        let hit = sugg
            .iter()
            .find(|(n, e)| e == ends && (n == name || !(name == "Contém" || name == "Gerencia")))
            .unwrap_or_else(|| panic!("relationship {name} {ends:?} not suggested"));
        if name == "Contém" || name == "Gerencia" {
            assert_eq!(&hit.0, name);
        }
    }
    let contains = s
        .diagram
        .elements
        .iter()
        .find(|e| e.text == "Contém")
        .unwrap();
    assert!(s
        .diagram
        .neighbors(contains.id)
        .iter()
        .any(|n| s.diagram.get(*n).is_some_and(|a| a.text == "Quantidade")));
    let customer = s
        .diagram
        .elements
        .iter()
        .find(|e| e.text == "Cliente")
        .unwrap();
    assert!(s
        .diagram
        .neighbors(customer.id)
        .iter()
        .filter_map(|n| s.diagram.get(*n))
        .any(
            |a| a.text == "Código" && matches!(&a.kind, ElementKind::Attribute(x) if x.identifier)
        ));
    assert!(
        s.notes.iter().any(|n| n.contains("weak entity")),
        "specialized children are identified by Cliente"
    );
    let again = convert(&s.diagram, &opts).logical;
    let tables = |d: &Diagram| {
        d.elements
            .iter()
            .filter(|e| e.table().is_some())
            .map(|e| e.text.clone())
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(tables(&again), tables(&logical));
    if let Ok(dir) = std::env::var("LAYOUT_DUMP") {
        std::fs::write(
            std::path::Path::new(&dir).join("suggestion_rich.dump"),
            format::to_string(&s.diagram).unwrap(),
        )
        .unwrap();
    }
}
