use cardinal_analysis::validate::{validate, Config, RuleId, Severity};
use cardinal_core::Diagram;

fn open(name: &str) -> Diagram {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cardinal-brmodelo/fixtures")
        .join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    cardinal_brmodelo::open(&bytes, name)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
        .diagram
}

fn rules(diagram: &Diagram) -> Vec<(RuleId, String)> {
    validate(diagram, &Config::default())
        .into_iter()
        .map(|f| (f.rule, f.message))
        .collect()
}

#[test]
fn rich_conceptual() {
    let diagram = open("rich.brM3");
    let findings = validate(&diagram, &Config::default());
    for x in &findings {
        eprintln!("{:?} {:?} {}", x.severity, x.rule, x.message);
    }
    let rule_ids: Vec<RuleId> = findings.iter().map(|x| x.rule).collect();
    assert!(!rule_ids.contains(&RuleId::EntityWithoutIdentifier));
    assert!(rule_ids.contains(&RuleId::MultivaluedAttribute));
    assert!(rule_ids.contains(&RuleId::ManyToManyWithAttributes));
    assert!(
        findings.iter().all(|x| x.severity != Severity::Error),
        "{findings:#?}"
    );
}

#[test]
fn small_conceptual_files() {
    assert!(
        rules(&open("conceitual_pessoa.brM3")).is_empty(),
        "{:?}",
        rules(&open("conceitual_pessoa.brM3"))
    );
    let found = rules(&open("conceitual_relacionamento.brM3"));
    assert!(
        found
            .iter()
            .all(|(id, _)| *id != RuleId::RelationshipFewLinks
                && *id != RuleId::LinkWithoutCardinality),
        "{found:?}"
    );
    assert!(rules(&open("conceitual_legenda.brM3")).is_empty());
}

#[test]
fn logical_file() {
    for name in ["logico_funcionario.brM3", "template1.xml"] {
        let found = rules(&open(name));
        eprintln!("{name}: {found:#?}");
        assert!(found
            .iter()
            .any(|(id, m)| *id == RuleId::TableWithoutPrimaryKey && m.contains("Dependente")));
        assert!(found
            .iter()
            .any(|(id, m)| *id == RuleId::NonPortableName && m.contains("Funcionário")));
        assert!(found
            .iter()
            .all(|(id, _)| *id != RuleId::ForeignKeyMismatch));
    }
}
