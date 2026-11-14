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

    /// Number of blank kinds and templates in the category.
    pub fn count(self) -> usize {
        let kinds = DiagramKind::ALL
            .iter()
            .filter(|k| crate::kinds::ui(**k).category == self)
            .count();
        kinds + examples(Some(self)).count()
    }
}

/// The diagram kinds shown for `filter`, in menu order; every kind when `filter` is `None`.
pub fn templates(filter: Option<Category>) -> impl Iterator<Item = DiagramKind> {
    DiagramKind::ALL
        .into_iter()
        .filter(move |k| filter.is_none_or(|c| crate::kinds::ui(*k).category == c))
}

/// The templates shown for `filter`, in start screen order; every template when `filter` is `None`.
pub fn examples(filter: Option<Category>) -> impl Iterator<Item = crate::templates::Template> {
    crate::templates::Template::ALL
        .into_iter()
        .filter(move |s| filter.is_none_or(|c| crate::kinds::ui(s.kind).category == c))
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
    }
}
