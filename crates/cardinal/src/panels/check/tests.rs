use super::analyse_fds;

#[test]
fn transitive_dependency_is_reported_and_decomposed() {
    let r =
        analyse_fds("Order(number, date, ssn, name, city)\nnumber -> date, ssn\nssn -> name, city")
            .unwrap();
    assert_eq!(r.form.label(), "2NF");
    assert_eq!(r.keys, [["number"]]);
    assert_eq!(r.problems.len(), 1);
    assert_eq!(r.problems[0].chain, "number → ssn → name, city");
    assert_eq!(r.rels.as_ref().map(Vec::len), Some(2));
}

#[test]
fn parse_errors_come_back_as_text() {
    assert!(analyse_fds("a b c").is_err());
}

#[test]
fn legacy_setting_names_still_load() {
    let rule = cardinal_analysis::RuleId::all()[0];
    let mut project = cardinal_core::project::Project::new("p");
    project.settings.insert(
        "regras_desligadas".into(),
        serde_json::json!([rule.as_str()]),
    );
    let doc = crate::doc::Document::from_project(1, project);
    assert!(super::config_of(&doc).disabled.contains(&rule));

    let mut d = cardinal_core::Diagram::new(cardinal_core::DiagramKind::Logical, "m");
    let id = d.add(
        cardinal_core::ElementKind::Text,
        cardinal_core::Rect::new(0.0, 0.0, 1.0, 1.0),
        "t",
    );
    d.get_mut(id).unwrap().extra.clear();
    let mut json = serde_json::to_value(&d).unwrap();
    json["elements"][0]["extra"] = serde_json::json!({"dependencias": "a -> b"});
    let d: cardinal_core::Diagram = serde_json::from_value(json).unwrap();
    assert_eq!(
        super::saved_fds(&d.elements[0].extra).map(String::as_str),
        Some("a -> b")
    );
}

#[test]
fn every_offered_repair_clears_its_finding() {
    use cardinal_analysis::{validate, Config};
    let parse = |text: &str| cardinal_interop::dsl::parse(text).unwrap().diagram;
    let models = [
        parse("model logical \"m\"\ntable clients { name: VARCHAR(20); note; }\ntable empty { }\n"),
        parse(
            "model logical \"m\"\ntable clients { id: INT pk; }\n\
             table orders { id: INT pk; client: INT; fk (client) -> clients; }\n",
        ),
        parse("model conceptual \"m\"\nentity client { name; }\n"),
    ];
    let mut repaired = 0;
    for mut d in models {
        loop {
            let findings = validate(&d, &Config::default());
            let Some(f) = findings.iter().find(|f| f.fix.is_some()) else {
                break;
            };
            let (fix, target) = (f.fix.unwrap(), f.elements[0]);
            super::fixes::repair(&mut d, target, fix, "INTEGER");
            let again = validate(&d, &Config::default());
            assert!(
                !again
                    .iter()
                    .any(|g| g.rule == f.rule && g.message == f.message),
                "{fix:?} left {f:#?}"
            );
            repaired += 1;
        }
    }
    assert!(repaired >= 4, "only {repaired} repairs ran");
}
