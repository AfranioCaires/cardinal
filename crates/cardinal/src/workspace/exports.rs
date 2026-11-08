//! Text exports of the active diagram: SQL dialects, Prisma, DBML, Mermaid, PlantUML, TikZ, data dictionaries and the legacy brModelo XML.
//!
//! Formats that need tables (SQL, Prisma, DBML) convert a conceptual diagram to logical first, using default options.
use cardinal_core::{Diagram, DiagramKind};
use cardinal_i18n::tr;
use cardinal_interop::PrismaProvider;
use cardinal_sql::Dialect;
use gpui::Context;

use super::{Tone, Workspace};
use crate::io;

#[derive(Clone, Copy, Debug, PartialEq)]
/// A text format the active diagram can be exported to.
pub enum TextExport {
    Sql(Dialect),
    Prisma,
    Dbml,
    Mermaid,
    PlantUml,
    Tikz,
    DictionaryMd,
    DictionaryHtml,
    LegacyXml,
}

impl TextExport {
    /// Every format, with the SQL dialects first, in menu order.
    pub fn all() -> Vec<TextExport> {
        let mut v: Vec<_> = Dialect::ALL.iter().map(|d| TextExport::Sql(*d)).collect();
        v.extend([
            TextExport::Prisma,
            TextExport::Dbml,
            TextExport::Mermaid,
            TextExport::PlantUml,
            TextExport::Tikz,
            TextExport::DictionaryMd,
            TextExport::DictionaryHtml,
            TextExport::LegacyXml,
        ]);
        v
    }

    /// Localized menu label.
    pub fn label(self) -> String {
        match self {
            TextExport::Sql(d) => tr!("workspace.export_sql", dialect = d.label()),
            TextExport::Prisma => tr!("workspace.export_prisma").into(),
            TextExport::Dbml => tr!("workspace.export_dbml").into(),
            TextExport::Mermaid => tr!("workspace.export_mermaid").into(),
            TextExport::PlantUml => tr!("workspace.export_plantuml").into(),
            TextExport::Tikz => tr!("workspace.export_tikz").into(),
            TextExport::DictionaryMd => tr!("workspace.export_dict_md").into(),
            TextExport::DictionaryHtml => tr!("workspace.export_dict_html").into(),
            TextExport::LegacyXml => tr!("workspace.export_legacy").into(),
        }
    }

    fn ext(self) -> &'static str {
        match self {
            TextExport::Sql(_) => "sql",
            TextExport::Prisma => "prisma",
            TextExport::Dbml => "dbml",
            TextExport::Mermaid => "mmd",
            TextExport::PlantUml => "puml",
            TextExport::Tikz => "tex",
            TextExport::DictionaryMd => "md",
            TextExport::DictionaryHtml => "html",
            TextExport::LegacyXml => "xml",
        }
    }

    fn wants_tables(self) -> bool {
        matches!(
            self,
            TextExport::Sql(_) | TextExport::Prisma | TextExport::Dbml
        )
    }

    /// Produces the export text for `d`.
    pub fn render(self, d: &Diagram) -> String {
        let converted;
        let d = if self.wants_tables() && d.kind == DiagramKind::Conceptual {
            converted = cardinal_core::convert::convert(d, &Default::default()).logical;
            &converted
        } else {
            d
        };
        match self {
            TextExport::Sql(dialect) => {
                cardinal_sql::generate(d, dialect, &Default::default()).text
            }
            TextExport::Prisma => cardinal_interop::prisma(d, PrismaProvider::Postgresql),
            TextExport::Dbml => cardinal_interop::dbml(d),
            TextExport::Mermaid => cardinal_interop::mermaid(d),
            TextExport::PlantUml => cardinal_interop::plantuml(d),
            TextExport::Tikz => cardinal_interop::tikz_standalone(d),
            TextExport::DictionaryMd => cardinal_interop::dictionary_markdown(d),
            TextExport::DictionaryHtml => cardinal_interop::dictionary_html(d),
            TextExport::LegacyXml => cardinal_legacy::to_xml::to_xml(d),
        }
    }
}

impl Workspace {
    /// Asks for a destination and writes the diagram in `fmt`.
    pub fn export_text(&mut self, fmt: TextExport, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let text = fmt.render(&doc.diagram);
        let ext = fmt.ext();
        let sug = io::suggested_path(doc).with_extension(ext);
        self.ask_save_path(
            tr!("workspace.export"),
            &ext.to_uppercase(),
            &[ext],
            sug,
            cx,
            move |this, path, cx| {
                match crate::io::write_file(&path, text.as_bytes()) {
                    Ok(()) => this.say(tr!("workspace.exported", path = path.display()), Tone::Ok),
                    Err(e) => this.say(tr!("workspace.export_failed", error = e), Tone::Error),
                }
                cx.notify();
            },
        );
    }
}
