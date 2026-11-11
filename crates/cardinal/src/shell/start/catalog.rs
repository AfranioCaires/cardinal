use cardinal_core::DiagramKind;
use cardinal_i18n::tr;

/// A group of templates in the start screen sidebar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Data,
    Uml,
    Process,
    Planning,
    Free,
}

impl Category {
    /// Every category, in sidebar order.
    pub const ALL: [Category; 5] = [
        Category::Data,
        Category::Uml,
        Category::Process,
        Category::Planning,
        Category::Free,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Data => tr!("start.category.data"),
            Category::Uml => tr!("start.category.uml"),
            Category::Process => tr!("start.category.process"),
            Category::Planning => tr!("start.category.planning"),
            Category::Free => tr!("start.category.free"),
        }
    }

    /// The category a diagram kind's template is listed under.
    pub fn of(kind: DiagramKind) -> Category {
        match kind {
            DiagramKind::Conceptual | DiagramKind::Logical => Category::Data,
            DiagramKind::Class
            | DiagramKind::UseCase
            | DiagramKind::Sequence
            | DiagramKind::State => Category::Uml,
            DiagramKind::Flowchart | DiagramKind::Activity => Category::Process,
            DiagramKind::Wbs => Category::Planning,
            DiagramKind::Free | DiagramKind::SystemDesign | DiagramKind::Excalidraw => {
                Category::Free
            }
        }
    }

    /// Number of templates in the category.
    pub fn count(self) -> usize {
        DiagramKind::ALL
            .iter()
            .filter(|k| Category::of(**k) == self)
            .count()
    }
}

/// Short line under a template's name telling what it is for.
pub fn detail(kind: DiagramKind) -> &'static str {
    match kind {
        DiagramKind::Conceptual => tr!("start.detail.conceptual"),
        DiagramKind::Logical => tr!("start.detail.logical"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_is_in_exactly_one_category() {
        let total: usize = Category::ALL.iter().map(|c| c.count()).sum();
        assert_eq!(total, DiagramKind::ALL.len());
        assert_eq!(templates(None).count(), DiagramKind::ALL.len());
    }
}
