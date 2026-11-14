use cardinal_core::convert::{convert, DecisionKey, Options};
use cardinal_core::*;

fn rich() -> Diagram {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/rich.brM3");
    cardinal_brmodelo::open(&std::fs::read(p).unwrap(), "Loja")
        .unwrap()
        .diagram
}

fn table<'a>(d: &'a Diagram, name: &str) -> &'a Table {
    d.elements
        .iter()
        .find(|e| e.text == name)
        .and_then(|e| e.table())
        .unwrap_or_else(|| {
            let names: Vec<_> = d
                .elements
                .iter()
                .filter(|e| e.table().is_some())
                .map(|e| &e.text)
                .collect();
            panic!("no table {name}; have {names:?}")
        })
}

fn field_names(t: &Table) -> Vec<&str> {
    t.fields.iter().map(|f| f.name.as_str()).collect()
}

/// Every foreign key of `d` as `(table, columns, referenced table, referenced columns)`.
fn foreign_keys(d: &Diagram) -> Vec<(String, Vec<String>, String, Vec<String>)> {
    let names = |t: &Table, idx: &[usize]| idx.iter().map(|&i| t.fields[i].name.clone()).collect();
    let mut out = Vec::new();
    for e in &d.elements {
        let Some(t) = e.table() else { continue };
        for c in t
            .constraints
            .iter()
            .filter(|c| c.kind == ConstraintKind::ForeignKey)
        {
            let r = c.references.and_then(|r| d.get(r)).unwrap();
            let rt = r.table().unwrap();
            out.push((
                e.text.clone(),
                names(t, &c.fields),
                r.text.clone(),
                names(rt, &c.referenced_fields),
            ));
        }
    }
    out
}

fn references(d: &Diagram, table: &str, referenced: &str, column: &str) -> bool {
    foreign_keys(d)
        .iter()
        .any(|(t, _, r, rc)| t == table && r == referenced && rc == &[column])
}

#[test]
fn default_conversion() {
    let src = rich();
    let c = convert(&src, &Options::default());
    let customer = table(&c.logical, "Cliente");
    assert!(field_names(customer).contains(&"CPF") && field_names(customer).contains(&"CNPJ"));
    assert!(field_names(customer).contains(&"Cliente_TIPO"));
    assert!(field_names(customer).contains(&"Rua"));
    let phone = table(&c.logical, "Telefone");
    assert_eq!(phone.fields.iter().filter(|f| f.primary_key).count(), 2);
    let order = table(&c.logical, "Pedido");
    assert!(field_names(order).contains(&"fk_Cliente_Codigo"));
    let contains_table = table(&c.logical, "Contem");
    assert_eq!(
        contains_table
            .fields
            .iter()
            .filter(|f| f.primary_key)
            .count(),
        2
    );
    assert!(field_names(contains_table).contains(&"Quantidade"));
    let employee = table(&c.logical, "Funcionario");
    assert!(employee.fields.iter().any(|f| f.foreign_key));
    assert!(references(&c.logical, "Pedido", "Cliente", "Codigo"));
    assert!(c.errors.is_empty(), "{:?}", c.errors);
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
    let c = convert(&src, &opts);
    let natural_person = table(&c.logical, "Pessoa_Fisica");
    assert!(natural_person
        .fields
        .iter()
        .any(|f| f.primary_key && f.foreign_key));
    for s in &c.steps {
        for r in &s.results {
            assert!(c.logical.get(*r).is_some());
        }
    }
}

#[test]
fn brmodelo_logical_file_keeps_keys_and_foreign_keys() {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/logico_funcionario.brM3");
    let d = cardinal_brmodelo::open(&std::fs::read(p).unwrap(), "Empresa")
        .unwrap()
        .diagram;
    let employee = table(&d, "Funcionário");
    let id = employee.fields.iter().position(|f| f.name == "ID").unwrap();
    assert_eq!(employee.fields[id].data_type, "INT");
    assert!(employee.primary_key().contains(&id));
    assert!(foreign_keys(&d).contains(&(
        "Dependente".to_string(),
        vec!["ID_RESPONSAVEL".to_string()],
        "Funcionário".to_string(),
        vec!["ID".to_string()],
    )));
}
