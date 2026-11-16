use std::collections::BTreeSet;

use cardinal_core::convert::{convert, DecisionKey, Options};
use cardinal_core::*;
use cardinal_reverse::suggest_conceptual;

fn rels(diagram: &Diagram) -> Vec<(String, BTreeSet<String>)> {
    let mut v: Vec<_> = diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Relationship))
        .map(|r| {
            (
                r.text.clone(),
                diagram
                    .neighbors(r.id)
                    .into_iter()
                    .filter_map(|n| diagram.get(n))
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

fn entities(diagram: &Diagram) -> BTreeSet<String> {
    diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Entity))
        .map(|e| e.text.clone())
        .collect()
}

#[test]
fn rich_round_trip() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cardinal-brmodelo/fixtures/rich.brM3");
    let src = cardinal_brmodelo::open(&std::fs::read(path).unwrap(), "Shop")
        .unwrap()
        .diagram;
    let first = convert(&src, &Options::default());
    let mut opts = Options::default();
    opts.choices.insert(DecisionKey::Naming, 1);
    for decision in &first.decisions {
        if matches!(decision.key, DecisionKey::Specialization(_)) {
            opts.choices.insert(decision.key, 0);
        }
    }
    let logical = convert(&src, &opts).logical;
    let suggestion = suggest_conceptual(&logical);
    for note in &suggestion.notes {
        eprintln!("- {note}");
    }
    let got = entities(&suggestion.diagram);
    let want = entities(&src);
    eprintln!("original: {want:?}\nsuggested: {got:?}");
    assert!(want.is_subset(&got), "{want:?} not in {got:?}");
    assert_eq!(
        got.difference(&want).cloned().collect::<Vec<_>>(),
        vec!["Telefone".to_string()]
    );

    let orig = rels(&src);
    let sugg = rels(&suggestion.diagram);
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
    let contains = suggestion
        .diagram
        .elements
        .iter()
        .find(|e| e.text == "Contém")
        .unwrap();
    assert!(suggestion
        .diagram
        .neighbors(contains.id)
        .iter()
        .any(|n| suggestion
            .diagram
            .get(*n)
            .is_some_and(|a| a.text == "Quantidade")));
    let customer = suggestion
        .diagram
        .elements
        .iter()
        .find(|e| e.text == "Cliente")
        .unwrap();
    assert!(suggestion
        .diagram
        .neighbors(customer.id)
        .iter()
        .filter_map(|n| suggestion.diagram.get(*n))
        .any(
            |a| a.text == "Código" && matches!(&a.kind, ElementKind::Attribute(x) if x.identifier)
        ));
    assert!(
        suggestion.notes.iter().any(|n| n.contains("weak entity")),
        "specialized children are identified by Cliente"
    );
    let again = convert(&suggestion.diagram, &opts).logical;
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
            format::to_string(&suggestion.diagram).unwrap(),
        )
        .unwrap();
    }
}
