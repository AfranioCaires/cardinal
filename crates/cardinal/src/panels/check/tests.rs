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
    for mut diagram in models {
        loop {
            let findings = validate(&diagram, &Config::default());
            let Some(finding) = findings.iter().find(|f| f.fix.is_some()) else {
                break;
            };
            let (fix, target) = (finding.fix.unwrap(), finding.elements[0]);
            cardinal_analysis::repair(&mut diagram, target, fix, "INTEGER");
            let again = validate(&diagram, &Config::default());
            assert!(
                !again
                    .iter()
                    .any(|g| g.rule == finding.rule && g.message == finding.message),
                "{fix:?} left {finding:#?}"
            );
            repaired += 1;
        }
    }
    assert!(repaired >= 4, "only {repaired} repairs ran");
}
