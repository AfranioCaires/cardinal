use cardinal_core::{text::fold, DiagramKind};
use cardinal_i18n::tr;

/// What the main area of the start screen lists; one per destination of its sidebar.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum StartTab {
    /// Diagram kinds, document templates and a few examples.
    #[default]
    All,
    /// The examples, grouped by category.
    Examples,
    /// The files opened lately in the current workspace.
    Recent,
    /// The templates the user saved.
    Mine,
    /// Every document template, by subject; reached from the Documents heading of All.
    Documents,
}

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

    /// Number of blank kinds in the category.
    pub fn kind_count(self) -> usize {
        kinds(Some(self)).count()
    }

    /// Number of examples in the category.
    pub fn example_count(self) -> usize {
        examples(Some(self)).count()
    }
}

/// The diagram kinds shown for `filter`, in menu order; every kind when `filter` is `None`.
pub fn kinds(filter: Option<Category>) -> impl Iterator<Item = DiagramKind> {
    DiagramKind::ALL
        .into_iter()
        .filter(move |k| filter.is_none_or(|c| crate::kinds::ui(*k).category == c))
}

/// The examples shown for `filter`, in start screen order; every example when `filter` is `None`.
pub fn examples(filter: Option<Category>) -> impl Iterator<Item = crate::templates::Template> {
    crate::templates::Template::ALL
        .into_iter()
        .filter(move |s| filter.is_none_or(|c| crate::kinds::ui(s.kind).category == c))
}

/// Whether `query` appears in any of `haystacks`, ignoring case and accents. An empty query matches everything.
pub fn matches(query: &str, haystacks: &[&str]) -> bool {
    let query = fold(query.trim());
    query.is_empty() || haystacks.iter().any(|h| fold(h).contains(&query))
}

/// The kinds whose name or description match `query`, in menu order.
pub fn kinds_matching(query: &str) -> Vec<DiagramKind> {
    kinds(None)
        .filter(|k| matches(query, &[k.label(), (crate::kinds::ui(*k).detail)()]))
        .collect()
}

/// The examples whose name, description or kind match `query`, in start screen order.
pub fn examples_matching(query: &str) -> Vec<crate::templates::Template> {
    examples(None)
        .filter(|t| matches(query, &[t.label(), t.detail(), t.kind.label()]))
        .collect()
}

/// The name of a document template's subject, as its frontmatter `category` gives it.
pub fn document_category(category: &str) -> Option<&'static str> {
    Some(match category {
        "architecture" => tr!("start.doc_category.architecture"),
        "database" => tr!("start.doc_category.database"),
        "decisions" => tr!("start.doc_category.decisions"),
        "operations" => tr!("start.doc_category.operations"),
        "presentations" => tr!("start.doc_category.presentations"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_and_example_is_in_exactly_one_category() {
        let kinds: usize = Category::ALL.iter().map(|c| c.kind_count()).sum();
        let examples: usize = Category::ALL.iter().map(|c| c.example_count()).sum();
        assert_eq!(kinds, DiagramKind::ALL.len());
        assert_eq!(examples, crate::templates::Template::ALL.len());
    }

    #[test]
    fn search_ignores_case_and_accents() {
        assert!(matches("  ÇÃo ", &["Ligação"]));
        assert!(matches("", &["anything"]));
        assert!(!matches("kafka", &["Flowchart", "Steps and paths"]));
    }

    #[test]
    fn searching_finds_kinds_and_examples_by_name() {
        assert!(kinds_matching(DiagramKind::Flowchart.label()).contains(&DiagramKind::Flowchart));
        assert!(kinds_matching("zzzz").is_empty());
        assert_eq!(
            examples_matching("").len(),
            crate::templates::Template::ALL.len()
        );
    }
}
