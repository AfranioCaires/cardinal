use cardinal_core::DiagramKind;
use cardinal_i18n::tr;

/// What the main area of the start screen lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum StartTab {
    /// Every diagram kind, grouped by category.
    #[default]
    All,
    /// The files opened lately.
    Recent,
    /// The templates the user saved.
    Mine,
    /// The kinds of one category.
    Of(Category),
}

/// A group of diagram kinds in the start screen sidebar.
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
    /// Every category, in sidebar order.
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

    /// The icon beside the category in the start sidebar.
    pub fn icon(self) -> gpui_kit_assets::IconName {
        use gpui_kit_assets::IconName;
        match self {
            Category::Data => IconName::Database,
            Category::Uml => IconName::Boxes,
            Category::Architecture => IconName::Network,
            Category::Screens => IconName::AppWindow,
            Category::Structure => IconName::GitFork,
            Category::Process => IconName::Workflow,
            Category::Planning => IconName::Kanban,
            Category::Free => IconName::Brush,
        }
    }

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

    /// The category a diagram kind's template is listed under.
    pub fn of(kind: DiagramKind) -> Category {
        match kind {
            DiagramKind::Conceptual | DiagramKind::Logical | DiagramKind::Document => {
                Category::Data
            }
            DiagramKind::Class
            | DiagramKind::UseCase
            | DiagramKind::Sequence
            | DiagramKind::State => Category::Uml,
            DiagramKind::Flowchart
            | DiagramKind::Activity
            | DiagramKind::Dfd
            | DiagramKind::EventStorming
            | DiagramKind::Bpmn => Category::Process,
            DiagramKind::Wbs => Category::Planning,
            DiagramKind::SystemDesign | DiagramKind::Network | DiagramKind::C4 => {
                Category::Architecture
            }
            DiagramKind::Wireframe => Category::Screens,
            DiagramKind::OrgChart | DiagramKind::Tree | DiagramKind::MindMap => Category::Structure,
            DiagramKind::Free | DiagramKind::Excalidraw => Category::Free,
        }
    }

    /// Number of blank kinds and templates in the category.
    pub fn count(self) -> usize {
        let kinds = DiagramKind::ALL
            .iter()
            .filter(|k| Category::of(**k) == self)
            .count();
        kinds + examples(Some(self)).count()
    }
}

/// Short line under a template's name telling what it is for.
pub fn detail(kind: DiagramKind) -> &'static str {
    match kind {
        DiagramKind::Conceptual => tr!("start.detail.conceptual"),
        DiagramKind::Logical => tr!("start.detail.logical"),
        DiagramKind::Document => tr!("start.detail.document"),
        DiagramKind::Wireframe => tr!("start.detail.wireframe"),
        DiagramKind::OrgChart => tr!("start.detail.org_chart"),
        DiagramKind::Tree => tr!("start.detail.tree"),
        DiagramKind::MindMap => tr!("start.detail.mind_map"),
        DiagramKind::Network => tr!("start.detail.network"),
        DiagramKind::C4 => tr!("start.detail.c4"),
        DiagramKind::Dfd => tr!("start.detail.dfd"),
        DiagramKind::EventStorming => tr!("start.detail.event_storming"),
        DiagramKind::Bpmn => tr!("start.detail.bpmn"),
        DiagramKind::Flowchart => tr!("start.detail.flowchart"),
        DiagramKind::Activity => tr!("start.detail.activity"),
        DiagramKind::Wbs => tr!("start.detail.wbs"),
        DiagramKind::Free => tr!("start.detail.free"),
        DiagramKind::Class => tr!("start.detail.class"),
        DiagramKind::UseCase => tr!("start.detail.use_case"),
        DiagramKind::Sequence => tr!("start.detail.sequence"),
        DiagramKind::State => tr!("start.detail.state"),
        DiagramKind::SystemDesign => tr!("start.detail.system_design"),
        DiagramKind::Excalidraw => tr!("start.detail.excalidraw"),
    }
}

/// The templates shown for `filter`, in menu order; every kind when `filter` is `None`.
pub fn templates(filter: Option<Category>) -> impl Iterator<Item = DiagramKind> {
    DiagramKind::ALL
        .into_iter()
        .filter(move |k| filter.is_none_or(|c| Category::of(*k) == c))
}

/// The templates shown for `filter`, in start screen order; every template when `filter` is `None`.
pub fn examples(filter: Option<Category>) -> impl Iterator<Item = crate::templates::Template> {
    crate::templates::Template::ALL
        .into_iter()
        .filter(move |s| filter.is_none_or(|c| Category::of(s.kind()) == c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_is_in_exactly_one_category() {
        let total: usize = Category::ALL.iter().map(|c| c.count()).sum();
        assert_eq!(
            total,
            DiagramKind::ALL.len() + crate::templates::Template::ALL.len()
        );
        assert_eq!(templates(None).count(), DiagramKind::ALL.len());
    }
}
