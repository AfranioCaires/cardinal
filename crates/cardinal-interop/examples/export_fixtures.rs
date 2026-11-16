//! Exports every brModelo fixture in every interop format, for manual inspection.
//!
//! Usage: `cargo run -p cardinal-interop --example export_fixtures -- <output dir>`. Each file in
//! `cardinal-brmodelo/fixtures` is opened; conceptual diagrams with entities are also converted to a logical
//! model, and each resulting diagram is written once per format.

use cardinal_core::convert::{convert, Options};
use cardinal_core::*;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output directory"));
    std::fs::create_dir_all(&out).unwrap();
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../cardinal-brmodelo/fixtures");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    for p in files {
        let stem = p.file_name().unwrap().to_string_lossy().replace('.', "_");
        let diagram = cardinal_brmodelo::open(&std::fs::read(&p).unwrap(), &stem)
            .unwrap()
            .diagram;
        let mut all = vec![(stem.clone(), diagram.clone())];
        if diagram.kind == DiagramKind::Conceptual
            && diagram
                .elements
                .iter()
                .any(|e| matches!(e.kind, ElementKind::Entity))
        {
            all.push((
                format!("{stem}_logical"),
                convert(&diagram, &Options::default()).logical,
            ));
        }
        for (name, diagram) in all {
            let w = |ext: &str, s: String| {
                std::fs::write(out.join(format!("{name}.{ext}")), s).unwrap()
            };
            w("mmd", cardinal_interop::mermaid(&diagram));
            w("tex", cardinal_interop::tikz_standalone(&diagram));
            w("dic.md", cardinal_interop::dictionary_markdown(&diagram));
            w("dic.html", cardinal_interop::dictionary_html(&diagram));
            w("model.txt", cardinal_interop::dsl::print(&diagram));
            w("xml", cardinal_brmodelo::to_xml::to_xml(&diagram));
            if diagram.kind == DiagramKind::Logical {
                w("dbml", cardinal_interop::dbml(&diagram));
                w("puml", cardinal_interop::plantuml(&diagram));
                for p in cardinal_interop::PrismaProvider::ALL {
                    for (prisma_version, tag) in [
                        (cardinal_interop::PrismaVersion::V6, "6"),
                        (cardinal_interop::PrismaVersion::V7, "7"),
                    ] {
                        let dir = out.join(format!("prisma{tag}_{}", p.name()));
                        std::fs::create_dir_all(&dir).unwrap();
                        std::fs::write(
                            dir.join(format!("{name}.prisma")),
                            cardinal_interop::prisma_for(&diagram, p, prisma_version),
                        )
                        .unwrap();
                    }
                }
            }
        }
    }
}
