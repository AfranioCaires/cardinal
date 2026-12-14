//! Documents ("papers"): a flat list of blocks with page properties, stored in a [`Project`] next to its models.
//!
//! A paper shares the model id space, so a comment, a link or a tab can name either. Its blocks hold text, images,
//! tables and links to diagrams of the same project; a linked diagram is only a [`ModelId`], so it follows the model
//! and shows a placeholder once the model is gone ([`linked`]). Edits are in [`edit`].

mod block;
pub mod edit;
pub mod html;
pub mod selection;
pub mod typing;
pub mod undo;

pub use block::*;

use serde::{Deserialize, Serialize};

use crate::model::Picture;
use crate::project::{Model, ModelId, Project};

/// A document of the project: its name, page properties and blocks in reading order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Paper {
    /// Allocated by [`Project::next_model_id`], the same allocator as models.
    pub id: ModelId,
    pub name: String,
    #[serde(default)]
    pub props: PaperProps,
    #[serde(default)]
    pub blocks: Vec<Block>,
}

/// A list of blocks that the edits in [`edit`] can change: a paper, or a plain `Vec<Block>` such as a slide's body.
pub trait BlockList {
    fn blocks(&self) -> &Vec<Block>;
    fn blocks_mut(&mut self) -> &mut Vec<Block>;

    /// One above the highest block id in use, starting at 1.
    fn next_block_id(&self) -> BlockId {
        BlockId(self.blocks().iter().map(|b| b.id.0).max().unwrap_or(0) + 1)
    }

    fn block_mut(&mut self, id: BlockId) -> Option<&mut Block> {
        self.blocks_mut().iter_mut().find(|b| b.id == id)
    }

    /// Position of block `id` in reading order.
    fn index_of(&self, id: BlockId) -> Option<usize> {
        self.blocks().iter().position(|b| b.id == id)
    }
}

impl BlockList for Vec<Block> {
    fn blocks(&self) -> &Vec<Block> {
        self
    }

    fn blocks_mut(&mut self) -> &mut Vec<Block> {
        self
    }
}

impl BlockList for Paper {
    fn blocks(&self) -> &Vec<Block> {
        &self.blocks
    }

    fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }
}

/// How a paper is laid out: which template and aesthetic it follows and the choices those leave open.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PaperProps {
    /// The template the paper was made from, such as `documento-de-arquitetura`. Empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template: String,
    /// The aesthetic that styles the pages, such as `especime`. Empty for the default one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub aesthetic: String,
    #[serde(default)]
    pub cover: Cover,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<Picture>,
    /// The file name the logo was picked from, shown next to it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub logo_name: String,
    /// Whether headings are numbered (1, 1.1, …).
    #[serde(default = "numbered")]
    pub numbering: bool,
    /// The cover's labels: the document's code, version and date as the author writes them. An empty date prints
    /// today's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub code: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub version: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// The figure the cover leads with in the aesthetics that have one, such as `47 min`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub highlight: String,
    #[serde(default)]
    pub status: Status,
}

fn numbered() -> bool {
    true
}

impl Default for PaperProps {
    fn default() -> Self {
        Self {
            template: String::new(),
            aesthetic: String::new(),
            cover: Cover::default(),
            logo: None,
            logo_name: String::new(),
            numbering: numbered(),
            code: String::new(),
            version: String::new(),
            date: String::new(),
            highlight: String::new(),
            status: Status::default(),
        }
    }
}

/// The cover page's background.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    #[default]
    Light,
    Dark,
}

/// Where the document stands, printed on its cover.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Draft,
    Review,
    Approved,
}

impl Status {
    pub const ALL: [Status; 3] = [Status::Draft, Status::Review, Status::Approved];
}

/// How many diagrams, tables and images a paper shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Diagram blocks that draw a diagram; placeholders are not counted.
    pub diagrams: usize,
    pub tables: usize,
    pub images: usize,
}

impl Paper {
    pub fn new(id: ModelId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            props: PaperProps::default(),
            blocks: Vec::new(),
        }
    }

    /// A paper named `name` holding `text` as one code block, for content no editor reads.
    pub fn raw_text(id: ModelId, name: impl Into<String>, text: &str) -> Self {
        let mut paper = Self::new(id, name);
        paper.push(BlockKind::Code {
            lang: String::new(),
            text: text.to_string(),
        });
        paper
    }

    /// One above the highest block id in use, starting at 1.
    pub fn next_block_id(&self) -> BlockId {
        BlockId(self.blocks.iter().map(|b| b.id.0).max().unwrap_or(0) + 1)
    }

    /// Appends a block of `kind` and returns its new id.
    pub fn push(&mut self, kind: BlockKind) -> BlockId {
        let id = self.next_block_id();
        self.blocks.push(Block::new(id, kind));
        id
    }

    pub fn block(&self, id: BlockId) -> Option<&Block> {
        self.blocks.iter().find(|b| b.id == id)
    }

    pub fn block_mut(&mut self, id: BlockId) -> Option<&mut Block> {
        self.blocks.iter_mut().find(|b| b.id == id)
    }

    /// Position of block `id` in reading order.
    pub fn index_of(&self, id: BlockId) -> Option<usize> {
        self.blocks.iter().position(|b| b.id == id)
    }

    /// Words a reader sees in the text of headings, paragraphs, list items, quotes and table cells; code is left out.
    /// A word is a run without white space that holds a letter or a digit, so a lone dash is not one.
    pub fn word_count(&self) -> usize {
        fn words(text: &str) -> usize {
            text.split_whitespace()
                .filter(|word| word.chars().any(char::is_alphanumeric))
                .count()
        }
        self.blocks
            .iter()
            .map(|block| match &block.kind {
                BlockKind::Table { rows } => {
                    rows.iter().flatten().map(|cell| words(&cell.text)).sum()
                }
                kind => kind.rich().map_or(0, |rich| words(&rich.text)),
            })
            .sum()
    }

    /// The number block `block` takes in its caption, "Diagrama N": diagram blocks are counted in reading order,
    /// skipping those that link to nothing or to a removed model, which show a placeholder instead.
    pub fn diagram_number(&self, project: &Project, block: BlockId) -> Option<usize> {
        let mut number = 0;
        for current in &self.blocks {
            let BlockKind::Diagram { model, .. } = &current.kind else {
                continue;
            };
            let shown = !model.0.is_empty() && matches!(linked(project, model), Linked::Found(_));
            if shown {
                number += 1;
            }
            if current.id == block {
                return shown.then_some(number);
            }
        }
        None
    }

    /// What block `block` shows in its caption: its number and the name of the diagram it draws, or nothing when it
    /// is not a diagram block that draws one.
    pub fn diagram_caption<'a>(
        &self,
        project: &'a Project,
        block: BlockId,
    ) -> Option<(usize, &'a str)> {
        let number = self.diagram_number(project, block)?;
        let BlockKind::Diagram { model, .. } = &self.block(block)?.kind else {
            return None;
        };
        let Linked::Found(found) = linked(project, model) else {
            return None;
        };
        Some((number, found.diagram.name.as_str()))
    }

    /// The diagrams, tables and images the paper shows.
    pub fn counts(&self, project: &Project) -> Counts {
        let mut counts = Counts::default();
        for block in &self.blocks {
            match &block.kind {
                BlockKind::Diagram { model, .. }
                    if !model.0.is_empty()
                        && matches!(linked(project, model), Linked::Found(_)) =>
                {
                    counts.diagrams += 1
                }
                BlockKind::Table { .. } => counts.tables += 1,
                BlockKind::Image { .. } => counts.images += 1,
                _ => {}
            }
        }
        counts
    }

    /// The models the diagram and live blocks link to, in reading order, repeated when linked twice.
    pub fn linked_models(&self) -> impl Iterator<Item = &ModelId> {
        self.blocks.iter().filter_map(|b| b.kind.linked_model())
    }
}

/// What a diagram block's link points at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Linked<'a> {
    Found(&'a Model),
    /// The model was removed; the block shows a placeholder.
    Missing,
}

/// Looks up the model a diagram block links to.
pub fn linked<'a>(project: &'a Project, model: &ModelId) -> Linked<'a> {
    project.model(model).map_or(Linked::Missing, Linked::Found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Diagram, DiagramKind, RichText};

    #[test]
    fn raw_text_keeps_the_text_in_one_code_block() {
        let paper = Paper::raw_text(
            ModelId::default(),
            "gantt",
            "gantt
  title Plan
",
        );
        assert!(
            matches!(&paper.blocks[..], [Block { kind: BlockKind::Code { text, .. }, .. }] if text == "gantt
  title Plan
")
        );
    }

    #[test]
    fn papers_and_models_share_one_id_space() {
        let mut project = Project::new("p");
        let model = project.add_model(Diagram::new(DiagramKind::Conceptual, "m"));
        let paper = project.add_paper("doc");
        assert_eq!(model, ModelId("m1".into()));
        assert_eq!(paper, ModelId("m2".into()));
        assert_eq!(
            project.add_model(Diagram::new(DiagramKind::Logical, "l")),
            ModelId("m3".into())
        );
    }

    #[test]
    fn a_diagram_block_of_a_removed_model_is_missing() {
        let mut project = Project::new("p");
        let model = project.add_model(Diagram::new(DiagramKind::Conceptual, "Vendas"));
        let paper_id = project.add_paper("doc");
        let paper = project.paper_mut(&paper_id).unwrap();
        paper.push(BlockKind::Diagram {
            model: model.clone(),
            width: 1.0,
            crop: Default::default(),
        });
        assert!(matches!(linked(&project, &model), Linked::Found(found) if found.id == model));

        project.remove_model(&model);
        let paper = project.paper(&paper_id).unwrap();
        assert_eq!(paper.linked_models().collect::<Vec<_>>(), vec![&model]);
        assert_eq!(linked(&project, &model), Linked::Missing);
    }

    #[test]
    fn diagrams_are_numbered_in_reading_order_skipping_empty_and_removed_links() {
        let mut project = Project::new("p");
        let kept = project.add_model(Diagram::new(DiagramKind::C4, "Contexto"));
        let gone = project.add_model(Diagram::new(DiagramKind::C4, "Antigo"));
        let mut paper = Paper::new(ModelId("m9".into()), "doc");
        let diagram = |model: &ModelId| BlockKind::Diagram {
            model: model.clone(),
            width: 1.0,
            crop: Default::default(),
        };
        let empty = paper.push(diagram(&ModelId::default()));
        let removed = paper.push(diagram(&gone));
        let first = paper.push(diagram(&kept));
        let text = paper.push(BlockKind::paragraph("x"));
        let second = paper.push(diagram(&kept));
        project.remove_model(&gone);

        assert_eq!(paper.diagram_number(&project, empty), None);
        assert_eq!(paper.diagram_number(&project, removed), None);
        assert_eq!(paper.diagram_number(&project, first), Some(1));
        assert_eq!(paper.diagram_number(&project, text), None);
        assert_eq!(paper.diagram_number(&project, second), Some(2));
    }

    #[test]
    fn word_count_reads_text_and_table_cells_but_not_code_or_lone_marks() {
        let mut paper = Paper::new(ModelId("m1".into()), "doc");
        paper.push(BlockKind::heading(1, "Visão geral"));
        paper.push(BlockKind::paragraph("Um texto — com três palavras e mais"));
        paper.push(BlockKind::Code {
            lang: String::new(),
            text: "let x = 1;".into(),
        });
        paper.push(BlockKind::Table {
            rows: vec![vec![
                RichText::new("Papel"),
                RichText::new("Dono do produto"),
            ]],
        });
        paper.push(BlockKind::Divider);
        assert_eq!(paper.word_count(), 2 + 7 + 4);
    }

    #[test]
    fn counts_skip_diagram_placeholders() {
        let mut project = Project::new("p");
        let model = project.add_model(Diagram::new(DiagramKind::C4, "Containers"));
        let mut paper = Paper::new(ModelId("m9".into()), "doc");
        paper.push(BlockKind::Diagram {
            model,
            width: 1.0,
            crop: Default::default(),
        });
        paper.push(BlockKind::Diagram {
            model: ModelId::default(),
            width: 1.0,
            crop: Default::default(),
        });
        paper.push(BlockKind::Table { rows: Vec::new() });
        assert_eq!(
            paper.counts(&project),
            Counts {
                diagrams: 1,
                tables: 1,
                images: 0
            }
        );
    }

    #[test]
    fn a_diagram_caption_names_the_linked_model() {
        let mut project = Project::new("p");
        let model = project.add_model(Diagram::new(DiagramKind::C4, "Containers"));
        let mut paper = Paper::new(ModelId("m9".into()), "doc");
        let text = paper.push(BlockKind::paragraph("x"));
        let block = paper.push(BlockKind::Diagram {
            model,
            width: 1.0,
            crop: Default::default(),
        });
        assert_eq!(
            paper.diagram_caption(&project, block),
            Some((1, "Containers"))
        );
        assert_eq!(paper.diagram_caption(&project, text), None);
    }

    #[test]
    fn live_blocks_link_their_models_in_reading_order() {
        let mut paper = Paper::new(ModelId("m9".into()), "doc");
        let (first, second) = (ModelId("m1".into()), ModelId("m2".into()));
        paper.push(BlockKind::Dictionary {
            model: first.clone(),
        });
        paper.push(BlockKind::Adr);
        paper.push(BlockKind::Ddl {
            model: second.clone(),
            dialect: String::new(),
        });
        assert_eq!(
            paper.linked_models().collect::<Vec<_>>(),
            vec![&first, &second]
        );
    }

    #[test]
    fn block_ids_count_up_from_the_highest() {
        let mut paper = Paper::new(ModelId("m1".into()), "doc");
        assert_eq!(paper.push(BlockKind::Divider), BlockId(1));
        paper.blocks[0].id = BlockId(7);
        assert_eq!(paper.push(BlockKind::Toc), BlockId(8));
    }
}
