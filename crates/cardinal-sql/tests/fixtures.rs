use cardinal_core::convert::{convert, Options as ConvOptions};
use cardinal_core::{Diagram, DiagramKind};
use cardinal_sql::{generate, Dialect, Options, Severity};

fn fixture(name: &str) -> Diagram {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cardinal-legacy/fixtures")
        .join(name);
    let bytes = std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    cardinal_legacy::open(&bytes, name)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"))
        .diagram
}

fn logical_fixtures() -> Vec<(String, Diagram)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cardinal-legacy/fixtures");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".brM3") || n.ends_with(".xml"))
        .collect();
    names.sort();
    let mut out = Vec::new();
    for n in names {
        let d = fixture(&n);
        match d.kind {
            DiagramKind::Logical => out.push((n, d)),
            DiagramKind::Conceptual => out.push((n, convert(&d, &ConvOptions::default()).logical)),
            _ => {}
        }
    }
    out
}

#[test]
fn generic_matches_legacy_generator_byte_for_byte() {
    let all = logical_fixtures();
    assert!(all.len() >= 4, "too few fixtures: {}", all.len());
    let mut tables = 0;
    for (name, d) in &all {
        let legacy = cardinal_core::sql::generate(d);
        let new = generate(d, Dialect::Generic, &Options::default());
        assert_eq!(new.text, legacy.text, "{name}");
        let lm: Vec<&str> = legacy.problems.iter().map(|p| p.message.as_str()).collect();
        let nm: Vec<&str> = new.problems.iter().map(|p| p.message.as_str()).collect();
        assert_eq!(nm, lm, "{name}");
        let le: Vec<_> = legacy.problems.iter().map(|p| p.table).collect();
        let ne: Vec<_> = new.problems.iter().map(|p| p.element).collect();
        assert_eq!(ne, le, "{name}");
        tables += d.elements.iter().filter(|e| e.table().is_some()).count();
    }
    assert!(tables > 10);
}

#[test]
fn generic_matches_legacy_with_prefix_and_separator() {
    for (name, mut d) in logical_fixtures() {
        d.extra
            .insert(cardinal_core::extra::SCHEMA_PREFIX.into(), "tb_".into());
        d.extra.insert(
            cardinal_core::extra::STATEMENT_SEPARATOR.into(),
            "\nGO".into(),
        );
        assert_eq!(
            generate(&d, Dialect::Generic, &Options::default()).text,
            cardinal_core::sql::generate(&d).text,
            "{name}"
        );
    }
}

#[test]
fn every_dialect_handles_every_fixture() {
    for (name, d) in logical_fixtures() {
        let tables = d.elements.iter().filter(|e| e.table().is_some()).count();
        for dialect in Dialect::ALL {
            let opts = Options {
                include_drop: true,
                include_comments: true,
                ..Default::default()
            };
            let ddl = generate(&d, dialect, &opts);
            assert_eq!(
                ddl.text.matches("CREATE TABLE ").count(),
                tables,
                "{name} {dialect:?}"
            );
            assert!(!ddl.text.contains("??"), "{name} {dialect:?}\n{}", ddl.text);
            let errors: Vec<_> = ddl
                .problems
                .iter()
                .filter(|p| {
                    p.severity == Severity::Error && !p.message.contains("has no data type")
                })
                .collect();
            assert!(errors.is_empty(), "{name} {dialect:?}: {errors:?}");
        }
    }
}

#[test]
fn rich_fixture_in_postgres_and_sqlite() {
    let d = convert(&fixture("rich.brM3"), &ConvOptions::default()).logical;
    let pg = generate(&d, Dialect::PostgreSql, &Options::default()).text;
    eprintln!("{pg}");
    assert!(pg.starts_with(&format!("/* {} (PostgreSQL): */\n", d.name)));
    assert!(pg.contains("REFERENCES Cliente (Codigo)"));
    let pos = |s: &str| {
        pg.find(&format!("CREATE TABLE {s} ("))
            .unwrap_or_else(|| panic!("{s}"))
    };
    assert!(pos("Cliente") < pos("Pedido"));
    let lite = generate(&d, Dialect::Sqlite, &Options::default()).text;
    eprintln!("{lite}");
    assert!(!lite.contains("ALTER TABLE"));
    assert!(lite.contains("FOREIGN KEY (fk_Cliente_Codigo) REFERENCES Cliente (Codigo)"));
}

#[test]
fn legacy_logical_fixture_per_dialect() {
    let d = fixture("logico_funcionario.brM3");
    let ms = generate(&d, Dialect::SqlServer, &Options::default()).text;
    eprintln!("{ms}");
    assert!(ms.contains("CREATE TABLE Funcionário ("));
    assert!(ms.contains("ID INT CONSTRAINT PK_Funcionário PRIMARY KEY"));
    assert!(ms.contains("FOREIGN KEY (ID_RESPONSAVEL)\n    REFERENCES Funcionário (ID)"));
}
