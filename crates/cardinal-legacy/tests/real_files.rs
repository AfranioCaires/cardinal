use cardinal_legacy::javaser::{self, Node};

fn repo(path: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/app")
        .join(path)
}

fn summarize(name: &str) {
    let bytes = std::fs::read(repo(name)).unwrap();
    let s = javaser::parse(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
    let root = s.root().expect("root object");
    let mut classes: Vec<_> = s
        .nodes
        .iter()
        .filter_map(|n| match n {
            Node::ClassDesc(d) => Some(d.name.clone()),
            _ => None,
        })
        .collect();
    classes.sort();
    classes.dedup();
    eprintln!(
        "{name}: root={} nodes={} classes={:?}",
        root.class_name(),
        s.nodes.len(),
        classes
    );
}

#[test]
fn template_parses() {
    summarize("Template.brMt");
}

#[test]
fn help_parses() {
    summarize("Ajuda.brMh");
}

#[test]
fn autosave_parses() {
    let bytes = std::fs::read(repo("autosave.chc")).unwrap();
    javaser::parse(&bytes).unwrap();
}

#[test]
fn nested_fixtures_parse() {
    for f in [
        "conceitual_pessoa",
        "logico_funcionario",
        "conceitual_relacionamento",
        "conceitual_legenda",
    ] {
        let bytes = std::fs::read(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("fixtures/{f}.brM3")),
        )
        .unwrap();
        let outer = javaser::parse(&bytes).unwrap();
        let root = outer.root().unwrap();
        assert_eq!(root.class_name(), "controlador.apoios.GuardaPadraoBrM");
        let inner_bytes = root
            .obj_field("diagrama")
            .and_then(|o| o.bytes())
            .expect("diagrama bytes");
        let inner = javaser::parse(&inner_bytes).unwrap_or_else(|e| panic!("{f} inner: {e}"));
        let d = inner.root().unwrap();
        let mut classes: Vec<_> = inner
            .nodes
            .iter()
            .filter_map(|n| match n {
                Node::ClassDesc(d) => Some(d.name.clone()),
                _ => None,
            })
            .collect();
        classes.sort();
        classes.dedup();
        eprintln!(
            "{f}: version={:?} root={} nodes={}\n  {:?}",
            root.str_field("versaoDiagrama"),
            d.class_name(),
            inner.nodes.len(),
            classes
        );
    }
}
