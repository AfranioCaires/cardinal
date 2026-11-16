// Test helpers may panic like the tests; clippy.toml only exempts `#[test]` fns.
#![allow(clippy::unwrap_used)]

use cardinal_core::convert::{convert, Options};
use cardinal_core::*;
use cardinal_interop::dsl;

fn fixtures() -> Vec<(String, Diagram)> {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cardinal-brmodelo/fixtures");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .collect();
    names.sort();
    let mut out = Vec::new();
    for p in names {
        let text = p.file_name().unwrap().to_string_lossy().to_string();
        let diagram = cardinal_brmodelo::open(&std::fs::read(&p).unwrap(), &text)
            .unwrap()
            .diagram;
        if diagram.kind == DiagramKind::Conceptual
            && diagram
                .elements
                .iter()
                .any(|e| matches!(e.kind, ElementKind::Entity))
        {
            out.push((
                format!("{text} (logical)"),
                convert(&diagram, &Options::default()).logical,
            ));
        }
        out.push((text, diagram));
    }
    assert!(!out.is_empty(), "no fixtures in {}", dir.display());
    out
}

#[test]
fn dsl_round_trip_is_identical() {
    for (text, diagram) in fixtures() {
        let p1 = dsl::print(&diagram);
        let parsed = dsl::parse(&p1).unwrap_or_else(|e| panic!("{text}: {e:?}\n{p1}"));
        let p2 = dsl::print(&parsed.diagram);
        assert_eq!(p1, p2, "{text}");
        eprintln!("--- {text}\n{p1}");
    }
}

#[test]
fn apply_keeps_layout_of_existing_elements() {
    for (text, d) in fixtures() {
        let p1 = dsl::print(&d);
        let diagram = dsl::apply(&p1, &d).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        assert_eq!(dsl::print(&diagram), p1, "{text}");
        for e in diagram.elements.iter().filter(|e| !e.kind.is_connector()) {
            let element = d.get(e.id).unwrap_or_else(|| {
                panic!(
                    "{text}: #{} {} {:?} got a new id",
                    e.id.0,
                    e.kind.label(),
                    e.text
                )
            });
            assert_eq!(element.text, e.text, "{text}");
            assert_eq!(element.bounds, e.bounds, "{text}: {}", e.text);
            assert_eq!(element.style, e.style, "{text}: {}", e.text);
        }
        for e in diagram.elements.iter().filter(|e| e.line().is_some()) {
            if let Some(element) = d.get(e.id) {
                assert_eq!(
                    element.line().map(|l| &l.points),
                    e.line().map(|l| &l.points),
                    "{text}"
                );
            }
        }
    }
}

#[test]
fn exports_run_on_every_fixture() {
    for (n, diagram) in fixtures() {
        let m = cardinal_interop::mermaid(&diagram);
        assert!(m.contains("erDiagram"), "{n}");
        let t = cardinal_interop::tikz(&diagram);
        assert!(
            t.contains(r"\begin{tikzpicture}") && t.contains(r"\end{tikzpicture}"),
            "{n}"
        );
        let md = cardinal_interop::dictionary_markdown(&diagram);
        assert!(md.starts_with("# Data dictionary"), "{n}");
        let h = cardinal_interop::dictionary_html(&diagram);
        assert!(h.starts_with("<!doctype html>"), "{n}");
        if diagram.kind == DiagramKind::Logical {
            let db = cardinal_interop::dbml(&diagram);
            assert!(db.contains("Table "), "{n}");
            let pu = cardinal_interop::plantuml(&diagram);
            assert!(pu.contains("@startuml") && pu.contains("entity "), "{n}");
            for p in cardinal_interop::PrismaProvider::ALL {
                let text = cardinal_interop::prisma(&diagram, p);
                assert!(text.contains("model "), "{n}");
            }
        }
    }
}

#[test]
fn prisma_on_converted_rich_fixture() {
    let (_, diagram) = fixtures()
        .into_iter()
        .find(|(n, _)| n == "rich.xml (logical)")
        .unwrap();
    let text = cardinal_interop::prisma(&diagram, cardinal_interop::PrismaProvider::Postgresql);
    for want in [
        "model Cliente {",
        "  Codigo       Int        @id",
        "@db.VarChar(80)",
        "pedidos      Pedido[]",
        "cliente           Cliente?  @relation(fields: [fk_Cliente_Codigo], references: [Codigo], onDelete: Cascade)",
        "model Contem {",
        "@@id([fk_Pedido_Numero, fk_Produto_Codigo])",
        "@relation(\"Funcionario_FkFuncionarioGerenciaMatricula\", fields: [fk_Funcionario_Gerencia_Matricula], references: [Matricula], onDelete: SetNull)",
        "Funcionario[] @relation(\"Funcionario_FkFuncionarioGerenciaMatricula\")",
    ] {
        assert!(text.contains(want), "missing {want:?} in\n{text}");
    }
    assert!(
        !text.contains("url "),
        "Prisma 7 does not accept url in the schema"
    );
    assert!(text.contains("provider = \"prisma-client\"\n  output   = \"../generated/prisma\""));
    let v6 = cardinal_interop::prisma_for(
        &diagram,
        cardinal_interop::PrismaProvider::Mysql,
        cardinal_interop::PrismaVersion::V6,
    );
    assert!(v6.contains("provider = \"mysql\"\n  url      = env(\"DATABASE_URL\")"));
    assert!(v6.contains("provider = \"prisma-client-js\""));
    assert_eq!(
        text,
        cardinal_interop::prisma(&diagram, cardinal_interop::PrismaProvider::Postgresql),
        "deterministic"
    );
}
