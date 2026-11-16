// Integration tests may unwrap like unit tests; clippy only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use cardinal_core::convert::{convert, Options as ConvOptions};
use cardinal_core::{Diagram, DiagramKind};
use cardinal_sql::{generate, Dialect, Options, Severity};

fn fixture(name: &str) -> Diagram {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cardinal-brmodelo/fixtures")
        .join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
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
    for name in names {
        let diagram = fixture(&name);
        match diagram.kind {
            DiagramKind::Logical => out.push((name, diagram)),
            DiagramKind::Conceptual => {
                out.push((name, convert(&diagram, &ConvOptions::default()).logical))
            }
            _ => {}
        }
    }
    out
}

#[test]
fn generic_script_of_every_fixture() {
    let all = logical_fixtures();
    assert!(all.len() >= 4, "too few fixtures: {}", all.len());
    for (name, diagram) in &all {
        let stem: String = name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        common::snapshot(
            &format!("fixture_{stem}"),
            &generate(diagram, Dialect::Generic, &Options::default()).text,
        );
    }
}

#[test]
fn generic_prefix_and_separator_apply_to_every_statement() {
    for (name, mut diagram) in logical_fixtures() {
        diagram
            .extra
            .insert(cardinal_core::extra::SCHEMA_PREFIX.into(), "tb_".into());
        diagram.extra.insert(
            cardinal_core::extra::STATEMENT_SEPARATOR.into(),
            "
GO"
            .into(),
        );
        let text = generate(&diagram, Dialect::Generic, &Options::default()).text;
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
    for (name, diagram) in logical_fixtures() {
        let tables = diagram
            .elements
            .iter()
            .filter(|e| e.table().is_some())
            .count();
        for dialect in Dialect::ALL {
            let opts = Options {
                include_drop: true,
                include_comments: true,
            };
            let ddl = generate(&diagram, dialect, &opts);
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
    let diagram = convert(&fixture("rich.brM3"), &ConvOptions::default()).logical;
    let pg = generate(&diagram, Dialect::PostgreSql, &Options::default()).text;
    assert!(pg.starts_with(&format!("/* {} (PostgreSQL): */\n", diagram.name)));
    assert!(pg.contains("REFERENCES Cliente (Codigo)"));
    let pos = |s: &str| {
        pg.find(&format!("CREATE TABLE {s} ("))
            .unwrap_or_else(|| panic!("{s}"))
    };
    assert!(pos("Cliente") < pos("Pedido"));
    let lite = generate(&diagram, Dialect::Sqlite, &Options::default()).text;
    assert!(!lite.contains("ALTER TABLE"));
    assert!(lite.contains("FOREIGN KEY (fk_Cliente_Codigo) REFERENCES Cliente (Codigo)"));
}

#[test]
fn brmodelo_logical_fixture_per_dialect() {
    let diagram = fixture("logico_funcionario.brM3");
    let ms = generate(&diagram, Dialect::SqlServer, &Options::default()).text;
    assert!(ms.contains("CREATE TABLE Funcionário ("));
    assert!(ms.contains("ID INT CONSTRAINT PK_Funcionário PRIMARY KEY"));
    assert!(ms.contains("FOREIGN KEY (ID_RESPONSAVEL)\n    REFERENCES Funcionário (ID)"));
}
