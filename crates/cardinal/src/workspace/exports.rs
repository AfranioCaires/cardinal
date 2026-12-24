//! Text exports of the active diagram: SQL dialects, Prisma, DBML, Mermaid, Eraser, PlantUML, TikZ, data dictionaries and the brModelo 3 XML.
//!
//! Formats that need tables (SQL, Prisma, DBML, PlantUML) convert a conceptual diagram to logical first, using default options.
use cardinal_core::{Diagram, DiagramKind};
use cardinal_i18n::tr;
use cardinal_interop::PrismaProvider;
use cardinal_sql::{CodeOptions, CodeTarget, Dialect};
use gpui::Context;

use super::{Tone, Workspace};
use crate::io;

#[derive(Clone, Copy, Debug, PartialEq)]
/// A text format the active diagram can be exported to.
pub enum TextExport {
    Sql(Dialect),
    /// ORM models, an OpenAPI skeleton or sample rows, see [`CodeTarget`].
    Code(CodeTarget),
    Prisma,
    Prisma8,
    Dbml,
    Mermaid,
    PlantUml,
    Tikz,
    DictionaryMd,
    DictionaryHtml,
    BrModeloXml,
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
    /// Eraser diagram-as-code: cloud architecture, flow chart, entity relationship, sequence or BPMN.
    Eraser,
}

impl TextExport {
    /// The formats that mean something for diagrams of `kind`, in menu order; none when no diagram is open.
    ///
    /// Database formats go only with data models, the UML text formats only with the UML kinds that can say them,
    /// and kinds with no text format of their own, such as org charts or networks, get none: they still export as
    /// pictures, draw.io and Excalidraw.
    pub fn all(kind: Option<DiagramKind>) -> Vec<TextExport> {
        use DiagramKind as K;
        use TextExport as T;
        let Some(kind) = kind else {
            return Vec::new();
        };
        let sql = Dialect::ALL.iter().map(|d| T::Sql(*d));
        let code = CodeTarget::ALL.iter().map(|t| T::Code(*t));
        let rest: &[TextExport] = match kind {
            K::Conceptual | K::Logical => &[
                T::Prisma,
                T::Prisma8,
                T::Dbml,
                T::Mermaid,
                T::Eraser,
                T::PlantUml,
                T::Tikz,
                T::DictionaryMd,
                T::DictionaryHtml,
                T::BrModeloXml,
            ],
            K::Document => &[
                T::JsonSchema,
                T::MongoValidator,
                T::DictionaryMd,
                T::DictionaryHtml,
            ],
            K::Flowchart | K::Activity | K::Wbs | K::Free => {
                &[T::Mermaid, T::Eraser, T::Tikz, T::BrModeloXml]
            }
            K::SystemDesign => &[T::Mermaid, T::Eraser],
            K::Excalidraw => &[T::Mermaid],
            K::Sequence => &[T::Mermaid, T::Eraser, T::PlantUml],
            K::Class | K::State => &[T::Mermaid, T::PlantUml],
            K::UseCase => &[T::PlantUml],
            K::MindMap => &[T::Outline],
            K::C4 => &[T::MermaidC4, T::Structurizr],
            K::Bpmn => &[T::Bpmn, T::Eraser],
            K::Wireframe | K::OrgChart | K::Tree | K::Network | K::Dfd | K::EventStorming => &[],
        };
        let data = matches!(kind, K::Conceptual | K::Logical);
        sql.filter(|_| data)
            .chain(code.filter(|_| data))
            .chain(rest.iter().copied())
            .collect()
    }

    /// Localized menu label.
    pub fn label(self) -> String {
        match self {
            TextExport::Sql(dialect) => tr!("workspace.export_sql", dialect = dialect.label()),
            TextExport::Code(target) => match target {
                CodeTarget::Django => tr!("workspace.export_django"),
                CodeTarget::SqlAlchemy => tr!("workspace.export_sqlalchemy"),
                CodeTarget::Drizzle => tr!("workspace.export_drizzle"),
                CodeTarget::EfCore => tr!("workspace.export_efcore"),
                CodeTarget::OpenApi => tr!("workspace.export_openapi"),
                CodeTarget::SampleData => tr!("workspace.export_sample_data"),
            }
            .into(),
            TextExport::Prisma => tr!("workspace.export_prisma").into(),
            TextExport::Prisma8 => tr!("workspace.export_prisma8").into(),
            TextExport::Dbml => tr!("workspace.export_dbml").into(),
            TextExport::Mermaid => tr!("workspace.export_mermaid").into(),
            TextExport::PlantUml => tr!("workspace.export_plantuml").into(),
            TextExport::Tikz => tr!("workspace.export_tikz").into(),
            TextExport::DictionaryMd => tr!("workspace.export_dict_md").into(),
            TextExport::DictionaryHtml => tr!("workspace.export_dict_html").into(),
            TextExport::BrModeloXml => tr!("workspace.export_brmodelo").into(),
            TextExport::JsonSchema => tr!("workspace.export_json_schema").into(),
            TextExport::MongoValidator => tr!("workspace.export_mongo").into(),
            TextExport::Outline => tr!("workspace.export_outline").into(),
            TextExport::MermaidC4 => tr!("workspace.export_mermaid_c4").into(),
            TextExport::Structurizr => tr!("workspace.export_structurizr").into(),
            TextExport::Bpmn => tr!("workspace.export_bpmn").into(),
            TextExport::Eraser => tr!("workspace.export_eraser").into(),
        }
    }

    fn ext(self) -> &'static str {
        match self {
            TextExport::Sql(_) => "sql",
            TextExport::Code(target) => target.extension(),
            TextExport::Prisma | TextExport::Prisma8 => "prisma",
            TextExport::Dbml => "dbml",
            TextExport::Mermaid => "mmd",
            TextExport::PlantUml => "puml",
            TextExport::Tikz => "tex",
            TextExport::DictionaryMd => "md",
            TextExport::DictionaryHtml => "html",
            TextExport::BrModeloXml => "xml",
            TextExport::JsonSchema => "json",
            TextExport::MongoValidator => "js",
            TextExport::Outline => "md",
            TextExport::MermaidC4 => "mmd",
            TextExport::Structurizr => "dsl",
            TextExport::Bpmn => "bpmn",
            TextExport::Eraser => "eraser",
        }
    }

    fn wants_tables(self) -> bool {
        matches!(
            self,
            TextExport::Sql(_)
                | TextExport::Code(_)
                | TextExport::Prisma
                | TextExport::Prisma8
                | TextExport::Dbml
                | TextExport::PlantUml
                | TextExport::Eraser
        )
    }

    /// Produces the export text for `source`. `dialect` is the project's, which the Drizzle schema and the sample
    /// data follow.
    pub fn render(self, source: &Diagram, dialect: Dialect) -> String {
        let logical;
        let diagram = if self.wants_tables() {
            logical = crate::panels::sql::as_logical(source);
            &*logical
        } else {
            source
        };
        match self {
            TextExport::Sql(dialect) => {
                cardinal_sql::generate(diagram, dialect, &Default::default()).text
            }
            TextExport::Code(target) => cardinal_sql::generate_code(
                diagram,
                target,
                &CodeOptions {
                    dialect,
                    ..Default::default()
                },
            ),
            TextExport::Prisma => cardinal_interop::prisma(diagram, PrismaProvider::Postgresql),
            TextExport::Prisma8 => cardinal_interop::prisma8(diagram),
            TextExport::Dbml => cardinal_interop::dbml(diagram),
            TextExport::Mermaid => cardinal_interop::mermaid(diagram),
            TextExport::PlantUml => cardinal_interop::plantuml(diagram),
            TextExport::Tikz => cardinal_interop::tikz_standalone(diagram),
            TextExport::DictionaryMd => cardinal_interop::dictionary_markdown(diagram),
            TextExport::DictionaryHtml => cardinal_interop::dictionary_html(diagram),
            TextExport::BrModeloXml => cardinal_brmodelo::to_xml::to_xml(diagram),
            TextExport::JsonSchema => cardinal_interop::nosql::json_schema(diagram),
            TextExport::MongoValidator => cardinal_interop::nosql::mongo_validators(diagram),
            TextExport::Outline => cardinal_interop::outline::markdown_from_mind(diagram),
            TextExport::MermaidC4 => cardinal_interop::c4::mermaid_c4(diagram),
            TextExport::Structurizr => cardinal_interop::c4::structurizr(diagram),
            TextExport::Bpmn => cardinal_drawio::bpmn::write_bpmn(diagram),
            TextExport::Eraser => cardinal_interop::eraser(diagram),
        }
    }
}

impl Workspace {
    /// Asks for a destination and writes the diagram in `fmt`.
    pub fn export_text(&mut self, fmt: TextExport, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let dialect = crate::panels::sql::code_dialect(&doc.project_ref().settings);
        let text = fmt.render(&doc.diagram, dialect);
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
                    Ok(()) => this.say_written(
                        path.clone(),
                        crate::workspace::said!(tr!("workspace.exported", path = path.display())),
                        Tone::Ok,
                    ),
                    Err(error) => this.fail(
                        crate::workspace::said!(tr!("workspace.export_failed", error = error)),
                        Some(path.clone()),
                    ),
                }
                cx.notify();
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_formats_go_only_with_data_models() {
        let has_sql = |k| {
            TextExport::all(Some(k))
                .iter()
                .any(|f| matches!(f, TextExport::Sql(_)))
        };
        assert!(has_sql(DiagramKind::Conceptual));
        assert!(has_sql(DiagramKind::Logical));
        for k in DiagramKind::ALL {
            let data = k.is_relational();
            assert_eq!(has_sql(k), data, "{k:?}");
        }
        assert!(TextExport::all(Some(DiagramKind::OrgChart)).is_empty());
        assert_eq!(
            TextExport::all(Some(DiagramKind::UseCase)),
            vec![TextExport::PlantUml]
        );
        assert!(TextExport::all(None).is_empty());
    }

    #[test]
    fn every_offered_format_writes_something_for_its_kind() {
        for kind in DiagramKind::ALL {
            let template = crate::templates::Template::ALL
                .into_iter()
                .find(|t| t.kind == kind)
                .map(|t| t.build());
            let Some(diagram) = template else { continue };
            for export in TextExport::all(Some(kind)) {
                assert!(
                    !export
                        .render(&diagram, Dialect::default())
                        .trim()
                        .is_empty(),
                    "{kind:?} {export:?}"
                );
            }
        }
    }
}
