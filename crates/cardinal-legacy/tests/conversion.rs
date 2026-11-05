use cardinal_core::convert::{convert, DecisionKey, Options};
use cardinal_core::*;

fn rich() -> Diagram {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/rich.brM3");
    cardinal_legacy::open(&std::fs::read(p).unwrap(), "Loja")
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

#[test]
fn default_conversion() {
    let src = rich();
    let c = convert(&src, &Options::default());
    let sql = cardinal_core::sql::generate(&c.logical);
    eprintln!("{}", sql.text);
    for s in &c.steps {
        eprintln!("- {}", s.rule);
    }
    for d in &c.decisions {
        eprintln!("? {} -> {}", d.title, d.options[d.chosen].label);
    }
    eprintln!("errors: {:?}\nproblems: {:?}", c.errors, sql.problems);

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
    assert!(sql.text.contains("REFERENCES Cliente (Codigo)"));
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
fn legacy_logical_sql() {
    let p =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/logico_funcionario.brM3");
    let d = cardinal_legacy::open(&std::fs::read(p).unwrap(), "Empresa")
        .unwrap()
        .diagram;
    let sql = cardinal_core::sql::generate(&d);
    eprintln!("{}", sql.text);
    assert!(sql.text.contains("CREATE TABLE Funcionário"));
    assert!(sql.text.contains("ID INT PRIMARY KEY"));
    assert!(sql
        .text
        .contains("FOREIGN KEY (ID_RESPONSAVEL)\n    REFERENCES Funcionário (ID)"));
}
