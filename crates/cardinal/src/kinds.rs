//! How the app presents each diagram kind: one row per kind of names, help text, its place in the gallery and
//! its main action. What a kind *means* is in [`cardinal_core::kinds`].
use cardinal_core::DiagramKind;
use cardinal_i18n::tr;

/// A group of diagram kinds and examples.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Data,
    Uml,
    Architecture,
    /// Screen sketches.
    Screens,
    /// Hierarchies and ideas: org charts, trees and mind maps.
    Structure,
    Process,
    Planning,
    Free,
}

impl Category {
    /// Every category, in the order the chips list them.
    pub const ALL: [Category; 8] = [
        Category::Data,
        Category::Uml,
        Category::Architecture,
        Category::Screens,
        Category::Structure,
        Category::Process,
        Category::Planning,
        Category::Free,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Data => tr!("start.category.data"),
            Category::Uml => tr!("start.category.uml"),
            Category::Architecture => tr!("start.category.architecture"),
            Category::Screens => tr!("start.category.screens"),
            Category::Structure => tr!("start.category.structure"),
            Category::Process => tr!("start.category.process"),
            Category::Planning => tr!("start.category.planning"),
            Category::Free => tr!("start.category.free"),
        }
    }
}

/// The main action of a kind, run by Ctrl+Enter and shown in the title bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Primary {
    /// Reviews the conversion of a conceptual model into a logical one.
    ToLogical,
    /// Shows or hides the SQL panel.
    Sql,
}

pub struct KindUi {
    /// Short tag on tabs and the model bar.
    pub chip: fn() -> &'static str,
    /// Line under the kind's name in the gallery telling what it is for.
    pub detail: fn() -> &'static str,
    pub category: Category,
    /// Title of the empty state shown while the diagram has no elements.
    pub empty_title: fn() -> &'static str,
    pub primary: Option<Primary>,
    pub services: Services,
}

/// How a kind uses the bundled service icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Services {
    /// Not offered.
    None,
    /// The icons drawer places bare icons.
    Icons,
    /// Icons place the shape that plays the service's role, and every service shape can be bound to a service.
    Shapes,
}

/// The [`KindUi`] of `kind`.
pub fn ui(kind: DiagramKind) -> KindUi {
    use Category as C;
    use DiagramKind as K;
    let row = |chip, detail, category, empty_title| KindUi {
        chip,
        detail,
        category,
        empty_title,
        primary: None,
        services: Services::None,
    };
    match kind {
        K::Conceptual => KindUi {
            primary: Some(Primary::ToLogical),
            ..row(
                || tr!("shell.chip.conceptual"),
                || tr!("start.detail.conceptual"),
                C::Data,
                || tr!("canvas.empty_title.conceptual"),
            )
        },
        K::Logical => KindUi {
            primary: Some(Primary::Sql),
            ..row(
                || tr!("shell.chip.logical"),
                || tr!("start.detail.logical"),
                C::Data,
                || tr!("canvas.empty_title.logical"),
            )
        },
        K::Document => row(
            || tr!("shell.chip.document"),
            || tr!("start.detail.document"),
            C::Data,
            || tr!("canvas.empty_title.document"),
        ),
        K::Flowchart => row(
            || tr!("shell.chip.flowchart"),
            || tr!("start.detail.flowchart"),
            C::Process,
            || tr!("canvas.empty_title.flowchart"),
        ),
        K::Activity => row(
            || tr!("shell.chip.activity"),
            || tr!("start.detail.activity"),
            C::Process,
            || tr!("canvas.empty_title.activity"),
        ),
        K::Wbs => row(
            || tr!("shell.chip.wbs"),
            || tr!("start.detail.wbs"),
            C::Planning,
            || tr!("canvas.empty_title.wbs"),
        ),
        K::Free => KindUi {
            services: Services::Icons,
            ..row(
                || tr!("shell.chip.free"),
                || tr!("start.detail.free"),
                C::Free,
                || tr!("canvas.empty_title.free"),
            )
        },
        K::Excalidraw => row(
            || tr!("shell.chip.excalidraw"),
            || tr!("start.detail.excalidraw"),
            C::Free,
            || tr!("canvas.empty_title.excalidraw"),
        ),
        K::SystemDesign => KindUi {
            services: Services::Shapes,
            ..row(
                || tr!("shell.chip.system_design"),
                || tr!("start.detail.system_design"),
                C::Architecture,
                || tr!("canvas.empty_title.system_design"),
            )
        },
        K::Wireframe => row(
            || tr!("shell.chip.wireframe"),
            || tr!("start.detail.wireframe"),
            C::Screens,
            || tr!("canvas.empty_title.wireframe"),
        ),
        K::OrgChart => row(
            || tr!("shell.chip.org_chart"),
            || tr!("start.detail.org_chart"),
            C::Structure,
            || tr!("canvas.empty_title.org_chart"),
        ),
        K::Tree => row(
            || tr!("shell.chip.tree"),
            || tr!("start.detail.tree"),
            C::Structure,
            || tr!("canvas.empty_title.tree"),
        ),
        K::MindMap => row(
            || tr!("shell.chip.mind_map"),
            || tr!("start.detail.mind_map"),
            C::Structure,
            || tr!("canvas.empty_title.mind_map"),
        ),
        K::Network => row(
            || tr!("shell.chip.network"),
            || tr!("start.detail.network"),
            C::Architecture,
            || tr!("canvas.empty_title.network"),
        ),
        K::C4 => row(
            || tr!("shell.chip.c4"),
            || tr!("start.detail.c4"),
            C::Architecture,
            || tr!("canvas.empty_title.c4"),
        ),
        K::Dfd => row(
            || tr!("shell.chip.dfd"),
            || tr!("start.detail.dfd"),
            C::Process,
            || tr!("canvas.empty_title.dfd"),
        ),
        K::EventStorming => row(
            || tr!("shell.chip.event_storming"),
            || tr!("start.detail.event_storming"),
            C::Process,
            || tr!("canvas.empty_title.event_storming"),
        ),
        K::Bpmn => row(
            || tr!("shell.chip.bpmn"),
            || tr!("start.detail.bpmn"),
            C::Process,
            || tr!("canvas.empty_title.bpmn"),
        ),
        K::Class => row(
            || tr!("shell.chip.class"),
            || tr!("start.detail.class"),
            C::Uml,
            || tr!("canvas.empty_title.class"),
        ),
        K::UseCase => row(
            || tr!("shell.chip.use_case"),
            || tr!("start.detail.use_case"),
            C::Uml,
            || tr!("canvas.empty_title.use_case"),
        ),
        K::Sequence => row(
            || tr!("shell.chip.sequence"),
            || tr!("start.detail.sequence"),
            C::Uml,
            || tr!("canvas.empty_title.sequence"),
        ),
        K::State => row(
            || tr!("shell.chip.state"),
            || tr!("start.detail.state"),
            C::Uml,
            || tr!("canvas.empty_title.state"),
        ),
    }
}

/// The short code of what the editor shows for `doc`, for its tab: the paper or presentation code, else the model
/// kind's.
pub fn open_chip(doc: &crate::doc::Document) -> &'static str {
    if doc.active_paper.is_some() {
        return tr!("shell.chip.paper");
    }
    if doc.active_presentation.is_some() {
        return tr!("shell.chip.presentation");
    }
    (ui(doc.diagram.kind).chip)()
}

#[cfg(test)]
mod tests {
    use super::open_chip;
    use crate::doc::Document;
    use cardinal_core::paper::Paper;
    use cardinal_core::presentation::Presentation;
    use cardinal_core::project::ModelId;
    use cardinal_core::{Diagram, DiagramKind};
    use cardinal_i18n::tr;

    #[test]
    fn the_tab_code_follows_the_open_paper_or_presentation() {
        let mut doc = Document::new(1, Diagram::new(DiagramKind::Conceptual, "d"));
        assert_eq!(open_chip(&doc), tr!("shell.chip.conceptual"));
        doc.add_paper(Paper::new(ModelId::default(), "doc"));
        assert_eq!(open_chip(&doc), tr!("shell.chip.paper"));
        doc.add_presentation(Presentation::new(ModelId::default(), "p"));
        assert_eq!(open_chip(&doc), tr!("shell.chip.presentation"));
    }
}
