mod common;

use cardinal_core::convert::{convert, Options as ConvOptions};
use cardinal_core::{Diagram, DiagramKind};
use cardinal_sql::{generate, Dialect, Options, Severity};

fn fixture(name: &str) -> Diagram {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cardinal-brmodelo/fixtures")
        .join(name);
    let bytes = std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    cardinal_brmodelo::open(&bytes, name)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"))
        .diagram
}

fn logical_fixtures() -> Vec<(String, Diagram)> {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cardinal-brmodelo/fixtures");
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
fn generic_script_of_every_fixture() {
    let all = logical_fixtures();
    assert!(all.len() >= 4, "too few fixtures: {}", all.len());
    for (name, d) in &all {
        let stem: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        common::snapshot(
            &format!("fixture_{stem}"),
            &generate(d, Dialect::Generic, &Options::default()).text,
        );
    }
}

#[test]
fn generic_prefix_and_separator_apply_to_every_statement() {
    for (name, mut d) in logical_fixtures() {
        d.extra
            .insert(cardinal_core::extra::SCHEMA_PREFIX.into(), "tb_".into());
        d.extra.insert(
            cardinal_core::extra::STATEMENT_SEPARATOR.into(),
            "
GO"
            .into(),
        );
        let text = generate(&d, Dialect::Generic, &Options::default()).text;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("CREATE TABLE ") {
                assert!(rest.starts_with("tb_"), "{name}: {line}");
            }
            assert!(!line.ends_with(';'), "{name}: {line}");
        }
        assert_eq!(
            text.matches(
                "
GO
"
            )
            .count(),
            text.matches("CREATE TABLE ").count() + text.matches("ALTER TABLE ").count(),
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
    assert!(pg.starts_with(&format!("/* {} (PostgreSQL): */\n", d.name)));
    assert!(pg.contains("REFERENCES Cliente (Codigo)"));
    let pos = |s: &str| {
        pg.find(&format!("CREATE TABLE {s} ("))
            .unwrap_or_else(|| panic!("{s}"))
    };
    assert!(pos("Cliente") < pos("Pedido"));
    let lite = generate(&d, Dialect::Sqlite, &Options::default()).text;
    assert!(!lite.contains("ALTER TABLE"));
    assert!(lite.contains("FOREIGN KEY (fk_Cliente_Codigo) REFERENCES Cliente (Codigo)"));
}

#[test]
fn brmodelo_logical_fixture_per_dialect() {
    let d = fixture("logico_funcionario.brM3");
    let ms = generate(&d, Dialect::SqlServer, &Options::default()).text;
    assert!(ms.contains("CREATE TABLE Funcionário ("));
    assert!(ms.contains("ID INT CONSTRAINT PK_Funcionário PRIMARY KEY"));
    assert!(ms.contains("FOREIGN KEY (ID_RESPONSAVEL)\n    REFERENCES Funcionário (ID)"));
}
