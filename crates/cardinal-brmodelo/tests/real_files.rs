//! The files shipped with brModelo 3 itself (see `fixtures/app/README.md`) besides its template pack, which
//! `equivalence.rs` reads.

// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::unwrap_used)]

use cardinal_brmodelo::Error;

fn app_file(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/app")
        .join(name);
    std::fs::read(path).unwrap()
}

#[test]
fn the_help_document_is_refused_as_a_diagram() {
    match cardinal_brmodelo::open(&app_file("Ajuda.brMh"), "Ajuda") {
        Err(Error::NotADiagram(class)) => assert_eq!(class, "helper.AjudaManager"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_autosave_list_without_diagrams_recovers_nothing() {
    let recovered = cardinal_brmodelo::read_autosave(&app_file("autosave.chc")).unwrap();
    assert!(recovered.diagrams.is_empty() && recovered.warnings.is_empty());
}
