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
    for path in names {
        let text = path.file_name().unwrap().to_string_lossy().to_string();
        let diagram = cardinal_brmodelo::open(&std::fs::read(&path).unwrap(), &text)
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
    for (text, original) in fixtures() {
        let p1 = dsl::print(&original);
        let diagram = dsl::apply(&p1, &original).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        assert_eq!(dsl::print(&diagram), p1, "{text}");
        for rebuilt in diagram.elements.iter().filter(|e| !e.kind.is_connector()) {
            let element = original.get(rebuilt.id).unwrap_or_else(|| {
                panic!(
                    "{text}: #{} {} {:?} got a new id",
                    rebuilt.id.0,
                    rebuilt.kind.label(),
                    rebuilt.text
                )
            });
            assert_eq!(element.text, rebuilt.text, "{text}");
            assert_eq!(element.bounds, rebuilt.bounds, "{text}: {}", rebuilt.text);
            assert_eq!(element.style, rebuilt.style, "{text}: {}", rebuilt.text);
        }
        for rebuilt in diagram.elements.iter().filter(|e| e.line().is_some()) {
            if let Some(element) = original.get(rebuilt.id) {
                assert_eq!(
                    element.line().map(|l| &l.points),
                    rebuilt.line().map(|l| &l.points),
                    "{text}"
                );
            }
        }
    }
}

#[test]
fn exports_run_on_every_fixture() {
    for (name, diagram) in fixtures() {
        let mermaid = cardinal_interop::mermaid(&diagram);
        assert!(mermaid.contains("erDiagram"), "{name}");
        let tikz = cardinal_interop::tikz(&diagram);
        assert!(
            tikz.contains(r"\begin{tikzpicture}") && tikz.contains(r"\end{tikzpicture}"),
            "{name}"
        );
        let md = cardinal_interop::dictionary_markdown(&diagram);
        assert!(md.starts_with("# Data dictionary"), "{name}");
        let html = cardinal_interop::dictionary_html(&diagram);
        assert!(html.starts_with("<!doctype html>"), "{name}");
        if diagram.kind == DiagramKind::Logical {
            let db = cardinal_interop::dbml(&diagram);
            assert!(db.contains("Table "), "{name}");
            let pu = cardinal_interop::plantuml(&diagram);
            assert!(pu.contains("@startuml") && pu.contains("entity "), "{name}");
            for provider in cardinal_interop::PrismaProvider::ALL {
                let text = cardinal_interop::prisma(&diagram, provider);
                assert!(text.contains("model "), "{name}");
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
        "  codigo      Int        @id @map(\"Codigo\")",
        "@db.VarChar(80)",
        "pedidos     Pedido[]",
        "cliente         Cliente?  @relation(fields: [fkClienteCodigo], references: [codigo], onDelete: Cascade)",
        "model Contem {",
        "@@id([fkPedidoNumero, fkProdutoCodigo])",
        "@relation(\"Funcionario_FkFuncionarioGerenciaMatricula\", fields: [fkFuncionarioGerenciaMatricula], references: [matricula], onDelete: SetNull)",
        "funcionarioGerenciaFuncionarios Funcionario[]",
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
