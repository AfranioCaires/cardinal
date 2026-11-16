//! Exports every brModelo fixture in every interop format, for manual inspection.
//!
//! Usage: `cargo run -p cardinal-interop --example export_fixtures -- <output dir>`. Each file in
//! `cardinal-brmodelo/fixtures` is opened; conceptual diagrams with entities are also converted to a logical
//! model, and each resulting diagram is written once per format.

use std::error::Error;
use std::path::{Path, PathBuf};

use cardinal_core::convert::{convert, Options};
use cardinal_core::*;

fn main() -> Result<(), Box<dyn Error>> {
    let out = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("usage: export_fixtures <output dir>")?,
    );
    std::fs::create_dir_all(&out)?;
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cardinal-brmodelo/fixtures");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    for path in files {
        let stem = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .replace('.', "_");
        let diagram = cardinal_brmodelo::open(&std::fs::read(&path)?, &stem)
            .map_err(|error| format!("{}: {error}", path.display()))?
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
            let write = |extension: &str, text: String| {
                std::fs::write(out.join(format!("{name}.{extension}")), text)
            };
            write("mmd", cardinal_interop::mermaid(&diagram))?;
            write("tex", cardinal_interop::tikz_standalone(&diagram))?;
            write("dic.md", cardinal_interop::dictionary_markdown(&diagram))?;
            write("dic.html", cardinal_interop::dictionary_html(&diagram))?;
            write("model.txt", cardinal_interop::dsl::print(&diagram))?;
            write("xml", cardinal_brmodelo::to_xml::to_xml(&diagram))?;
            if diagram.kind != DiagramKind::Logical {
                continue;
            }
            write("dbml", cardinal_interop::dbml(&diagram))?;
            write("puml", cardinal_interop::plantuml(&diagram))?;
            for provider in cardinal_interop::PrismaProvider::ALL {
                for (prisma_version, tag) in [
                    (cardinal_interop::PrismaVersion::V6, "6"),
                    (cardinal_interop::PrismaVersion::V7, "7"),
                ] {
                    let dir = out.join(format!("prisma{tag}_{}", provider.name()));
                    std::fs::create_dir_all(&dir)?;
                    std::fs::write(
                        dir.join(format!("{name}.prisma")),
                        cardinal_interop::prisma_for(&diagram, provider, prisma_version),
                    )?;
                }
            }
        }
    }
    Ok(())
}
