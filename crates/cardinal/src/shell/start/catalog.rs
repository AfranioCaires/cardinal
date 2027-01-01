pub use cardinal_editor::kinds::{
    document_category, examples, examples_matching, kinds, kinds_matching, matches,
};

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
