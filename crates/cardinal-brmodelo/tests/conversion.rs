// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::unwrap_used)]

use cardinal_core::convert::{convert, DecisionKey, Options};
use cardinal_core::*;

fn rich() -> Diagram {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/rich.brM3");
    cardinal_brmodelo::open(&std::fs::read(path).unwrap(), "Loja")
        .unwrap()
        .diagram
}

fn table<'a>(diagram: &'a Diagram, name: &str) -> &'a Table {
    diagram
        .elements
        .iter()
        .find(|e| e.text == name)
        .and_then(|e| e.table())
        .unwrap_or_else(|| {
            let names: Vec<_> = diagram
                .elements
                .iter()
                .filter(|e| e.table().is_some())
                .map(|e| &e.text)
                .collect();
            panic!("no table {name}; have {names:?}")
        })
}

fn field_names(table: &Table) -> Vec<&str> {
    table.fields.iter().map(|f| f.name.as_str()).collect()
}

/// Every foreign key of `diagram` as `(table, columns, referenced table, referenced columns)`.
fn foreign_keys(diagram: &Diagram) -> Vec<(String, Vec<String>, String, Vec<String>)> {
    let names = |t: &Table, idx: &[usize]| idx.iter().map(|&i| t.fields[i].name.clone()).collect();
    let mut out = Vec::new();
    for table_element in &diagram.elements {
        let Some(table) = table_element.table() else {
            continue;
        };
        for constraint in table
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let element = constraint.references.and_then(|r| diagram.get(r)).unwrap();
            let rt = element.table().unwrap();
            out.push((
                table_element.text.clone(),
                names(table, &constraint.fields),
                element.text.clone(),
                names(rt, &constraint.referenced_fields),
            ));
        }
    }
    out
}

fn references(diagram: &Diagram, table: &str, referenced: &str, column: &str) -> bool {
    foreign_keys(diagram)
        .iter()
        .any(|(t, _, r, rc)| t == table && r == referenced && rc == &[column])
}

#[test]
fn default_conversion() {
    let src = rich();
    let conversion = convert(&src, &Options::default());
    let customer = table(&conversion.logical, "Cliente");
    assert!(field_names(customer).contains(&"CPF") && field_names(customer).contains(&"CNPJ"));
    assert!(field_names(customer).contains(&"Cliente_TIPO"));
    assert!(field_names(customer).contains(&"Rua"));
    let phone = table(&conversion.logical, "Telefone");
    assert_eq!(phone.fields.iter().filter(|f| f.primary_key).count(), 2);
    let order = table(&conversion.logical, "Pedido");
    assert!(field_names(order).contains(&"fk_Cliente_Codigo"));
    let contains_table = table(&conversion.logical, "Contem");
    assert_eq!(
        contains_table
            .fields
            .iter()
            .filter(|f| f.primary_key)
            .count(),
        2
    );
    assert!(field_names(contains_table).contains(&"Quantidade"));
    let employee = table(&conversion.logical, "Funcionario");
    assert!(employee.fields.iter().any(|f| f.foreign_key));
    assert!(references(
        &conversion.logical,
        "Pedido",
        "Cliente",
        "Codigo"
    ));
    assert!(conversion.errors.is_empty(), "{:?}", conversion.errors);
}

#[test]
fn flipping_a_decision_changes_the_result() {
    let src = rich();
    let first = convert(&src, &Options::default());
    let sp = first
        .decisions
        .iter()
        .find(|d| matches!(d.key, DecisionKey::Specialization(_)))
        .unwrap();
    let mut opts = Options::default();
    opts.choices.insert(sp.key, 0);
    let conversion = convert(&src, &opts);
    let natural_person = table(&conversion.logical, "Pessoa_Fisica");
    assert!(natural_person
        .fields
        .iter()
        .any(|f| f.primary_key && f.foreign_key));
    for step in &conversion.steps {
        for id in &step.results {
            assert!(conversion.logical.get(*id).is_some());
        }
    }
}

#[test]
fn brmodelo_logical_file_keeps_keys_and_foreign_keys() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/logico_funcionario.brM3");
    let diagram = cardinal_brmodelo::open(&std::fs::read(path).unwrap(), "Empresa")
        .unwrap()
        .diagram;
    let employee = table(&diagram, "Funcionário");
    let id = employee.fields.iter().position(|f| f.name == "ID").unwrap();
    assert_eq!(employee.fields[id].data_type, "INT");
    assert!(employee.primary_key().contains(&id));
    assert!(foreign_keys(&diagram).contains(&(
        "Dependente".to_string(),
        vec!["ID_RESPONSAVEL".to_string()],
        "Funcionário".to_string(),
        vec!["ID".to_string()],
    )));
}
