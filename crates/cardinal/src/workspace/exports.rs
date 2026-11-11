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
    /// A JSON Schema of the collections of a document diagram.
    JsonSchema,
    /// A `mongosh` script creating the collections of a document diagram with validators.
    MongoValidator,
    /// The topics of a mind map as a Markdown outline.
    Outline,
    /// A C4 diagram in Mermaid's C4 syntax.
    MermaidC4,
    /// A C4 diagram as a Structurizr DSL workspace.
    Structurizr,
    /// A BPMN diagram as BPMN 2.0 XML, as bpmn.io and Camunda Modeler read it.
    Bpmn,
}

impl TextExport {
    /// The formats offered for diagrams of `kind`, in menu order: the schema formats for document diagrams, else
    /// every other format with the SQL dialects first.
    pub fn all(kind: Option<DiagramKind>) -> Vec<TextExport> {
        if kind == Some(DiagramKind::MindMap) {
            return vec![TextExport::Outline];
        }
        if kind == Some(DiagramKind::C4) {
            return vec![TextExport::MermaidC4, TextExport::Structurizr];
        }
        if kind == Some(DiagramKind::Bpmn) {
            return vec![TextExport::Bpmn];
        }
        if kind == Some(DiagramKind::Document) {
            return vec![
                TextExport::JsonSchema,
                TextExport::MongoValidator,
                TextExport::DictionaryMd,
                TextExport::DictionaryHtml,
            ];
        }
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
            TextExport::JsonSchema => tr!("workspace.export_json_schema").into(),
            TextExport::MongoValidator => tr!("workspace.export_mongo").into(),
            TextExport::Outline => tr!("workspace.export_outline").into(),
            TextExport::MermaidC4 => tr!("workspace.export_mermaid_c4").into(),
            TextExport::Structurizr => tr!("workspace.export_structurizr").into(),
            TextExport::Bpmn => tr!("workspace.export_bpmn").into(),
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
            TextExport::JsonSchema => "json",
            TextExport::MongoValidator => "js",
            TextExport::Outline => "md",
            TextExport::MermaidC4 => "mmd",
            TextExport::Structurizr => "dsl",
            TextExport::Bpmn => "bpmn",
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
            TextExport::JsonSchema => cardinal_interop::nosql::json_schema(d),
            TextExport::MongoValidator => cardinal_interop::nosql::mongo_validators(d),
            TextExport::Outline => cardinal_interop::outline::markdown_from_mind(d),
            TextExport::MermaidC4 => cardinal_interop::c4::mermaid_c4(d),
            TextExport::Structurizr => cardinal_interop::c4::structurizr(d),
            TextExport::Bpmn => cardinal_drawio::bpmn::write_bpmn(d),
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
