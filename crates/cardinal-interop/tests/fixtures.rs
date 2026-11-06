use cardinal_core::convert::{convert, Options};
use cardinal_core::*;
use cardinal_interop::dsl;

fn fixtures() -> Vec<(String, Diagram)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cardinal-legacy/fixtures");
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .collect();
    names.sort();
    let mut out = Vec::new();
    for p in names {
        let n = p.file_name().unwrap().to_string_lossy().to_string();
        let d = cardinal_legacy::open(&std::fs::read(&p).unwrap(), &n)
            .unwrap()
            .diagram;
        if d.kind == DiagramKind::Conceptual
            && d.elements
                .iter()
                .any(|e| matches!(e.kind, ElementKind::Entity))
        {
            out.push((
                format!("{n} (logical)"),
                convert(&d, &Options::default()).logical,
            ));
        }
        out.push((n, d));
    }
    out
}

#[test]
fn dsl_round_trip_is_identical() {
    for (n, d) in fixtures() {
        let p1 = dsl::print(&d);
        let parsed = dsl::parse(&p1).unwrap_or_else(|e| panic!("{n}: {e:?}\n{p1}"));
        let p2 = dsl::print(&parsed.diagram);
        assert_eq!(p1, p2, "{n}");
        eprintln!("--- {n}\n{p1}");
    }
}

#[test]
fn apply_keeps_layout_of_existing_elements() {
    for (n, d) in fixtures() {
        let p1 = dsl::print(&d);
        let r = dsl::apply(&p1, &d).unwrap_or_else(|e| panic!("{n}: {e:?}"));
        assert_eq!(dsl::print(&r), p1, "{n}");
        for e in r
            .elements
            .iter()
            .filter(|e| !matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_)))
        {
            let o = d.get(e.id).unwrap_or_else(|| {
                panic!(
                    "{n}: #{} {} {:?} got a new id",
                    e.id.0,
                    e.kind.label(),
                    e.text
                )
            });
            assert_eq!(o.text, e.text, "{n}");
            assert_eq!(o.bounds, e.bounds, "{n}: {}", e.text);
            assert_eq!(o.style, e.style, "{n}: {}", e.text);
        }
        for e in r.elements.iter().filter(|e| e.line().is_some()) {
            if let Some(o) = d.get(e.id) {
                assert_eq!(
                    o.line().map(|l| &l.points),
                    e.line().map(|l| &l.points),
                    "{n}"
                );
            }
        }
    }
}

#[test]
fn exports_run_on_every_fixture() {
    for (n, d) in fixtures() {
        let m = cardinal_interop::mermaid(&d);
        assert!(m.contains("erDiagram"), "{n}");
        let t = cardinal_interop::tikz(&d);
        assert!(
            t.contains(r"\begin{tikzpicture}") && t.contains(r"\end{tikzpicture}"),
            "{n}"
        );
        let md = cardinal_interop::dictionary_markdown(&d);
        assert!(md.starts_with("# Data dictionary"), "{n}");
        let h = cardinal_interop::dictionary_html(&d);
        assert!(h.starts_with("<!doctype html>"), "{n}");
        if d.kind == DiagramKind::Logical {
            let db = cardinal_interop::dbml(&d);
            assert!(db.contains("Table "), "{n}");
            let pu = cardinal_interop::plantuml(&d);
            assert!(pu.contains("@startuml") && pu.contains("entity "), "{n}");
            for p in cardinal_interop::PrismaProvider::ALL {
                let s = cardinal_interop::prisma(&d, p);
                assert!(s.contains("model "), "{n}");
            }
        }
    }
}

#[test]
fn prisma_on_converted_rich_fixture() {
    let (_, d) = fixtures()
        .into_iter()
        .find(|(n, _)| n == "rich.xml (logical)")
        .unwrap();
    let s = cardinal_interop::prisma(&d, cardinal_interop::PrismaProvider::Postgresql);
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
        assert!(s.contains(want), "missing {want:?} in\n{s}");
    }
    assert!(
        !s.contains("url "),
        "Prisma 7 does not accept url in the schema"
    );
    assert!(s.contains("provider = \"prisma-client\"\n  output   = \"../generated/prisma\""));
    let v6 = cardinal_interop::prisma_for(
        &d,
        cardinal_interop::PrismaProvider::Mysql,
        cardinal_interop::PrismaVersion::V6,
    );
    assert!(v6.contains("provider = \"mysql\"\n  url      = env(\"DATABASE_URL\")"));
    assert!(v6.contains("provider = \"prisma-client-js\""));
    assert_eq!(
        s,
        cardinal_interop::prisma(&d, cardinal_interop::PrismaProvider::Postgresql),
        "deterministic"
    );
}
