use serde::{Deserialize, Serialize};

use crate::geom::Color;
use crate::model::{Picture, RichText};
use crate::presentation::DiagramCrop;
use crate::project::ModelId;

/// Identifier of a block, unique within one paper. Serialized as a bare number.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct BlockId(pub u32);

/// Horizontal alignment of a block's content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
    Justify,
}

impl Align {
    fn is_start(&self) -> bool {
        *self == Align::Start
    }
}

/// What a callout warns about, which picks its label and tint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalloutTone {
    #[default]
    Note,
    Tip,
    Warning,
    Danger,
}

impl CalloutTone {
    pub const ALL: [CalloutTone; 4] = [Self::Note, Self::Tip, Self::Warning, Self::Danger];

    /// The name the file format and the clipboard's HTML write.
    pub fn name(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::Tip => "tip",
            Self::Warning => "warning",
            Self::Danger => "danger",
        }
    }

    /// The hue every output mixes into the page for the tint behind the callout.
    pub fn hue(self) -> Color {
        match self {
            Self::Note => Color(0x1D, 0x4E, 0xD8, 255),
            Self::Tip => Color(0x15, 0x80, 0x3D, 255),
            Self::Warning => Color(0xB4, 0x53, 0x09, 255),
            Self::Danger => Color(0xC4, 0x1E, 0x3A, 255),
        }
    }
}

/// One block of a paper.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub id: BlockId,
    pub kind: BlockKind,
    #[serde(default, skip_serializing_if = "Align::is_start")]
    pub align: Align,
}

impl Block {
    pub fn new(id: BlockId, kind: BlockKind) -> Self {
        Self {
            id,
            kind,
            align: Align::Start,
        }
    }
}

/// What a block is and holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BlockKind {
    /// A heading of `level` 1 (chapter) to 6.
    Heading {
        level: u8,
        text: RichText,
    },
    Paragraph {
        text: RichText,
    },
    /// An item of a bulleted or numbered list, nested `level` steps deep (0 is the outermost).
    ListItem {
        ordered: bool,
        #[serde(default)]
        level: u8,
        text: RichText,
    },
    Quote {
        text: RichText,
    },
    /// A tinted box under a label that says its tone.
    Callout {
        #[serde(default)]
        tone: CalloutTone,
        text: RichText,
    },
    /// Preformatted code in language `lang` (empty when unknown).
    Code {
        #[serde(default, skip_serializing_if = "String::is_empty")]
        lang: String,
        text: String,
    },
    Divider,
    PageBreak,
    /// The table of contents, built from the headings.
    Toc,
    Image {
        picture: Picture,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        caption: String,
    },
    /// A diagram of the same project, drawn as it is now. Its caption is numbered when the paper is laid out.
    Diagram {
        model: ModelId,
        /// Fraction of the text width, from 0 to 1.
        #[serde(default = "full_width")]
        width: f32,
        /// The part of the diagram shown.
        #[serde(default, skip_serializing_if = "DiagramCrop::is_whole")]
        crop: DiagramCrop,
    },
    /// The data dictionary of a logical model: one table per entity, drawn as the model is now.
    Dictionary {
        model: ModelId,
    },
    /// The DDL of a logical model in `dialect` (an SQL dialect name such as `mysql`; empty for the project's own).
    Ddl {
        model: ModelId,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        dialect: String,
    },
    /// What the model check finds in a model, as it is now.
    Check {
        model: ModelId,
    },
    /// The entities (or tables) of a model with their description and how many columns they have.
    Entities {
        model: ModelId,
    },
    /// The decisions the paper's own `ADR-…` quotes record, as a table.
    Adr,
    /// Rows of cells; the first row is the header.
    Table {
        rows: Vec<Vec<RichText>>,
    },
}

fn full_width() -> f32 {
    1.0
}

impl BlockKind {
    /// The model a diagram or a live block draws from.
    pub fn linked_model(&self) -> Option<&ModelId> {
        match self {
            BlockKind::Diagram { model, .. }
            | BlockKind::Dictionary { model }
            | BlockKind::Ddl { model, .. }
            | BlockKind::Check { model }
            | BlockKind::Entities { model } => Some(model),
            _ => None,
        }
    }

    /// A paragraph of plain `text`.
    pub fn paragraph(text: &str) -> Self {
        BlockKind::Paragraph {
            text: RichText::new(text),
        }
    }

    /// A heading of plain `text`.
    pub fn heading(level: u8, text: &str) -> Self {
        BlockKind::Heading {
            level,
            text: RichText::new(text),
        }
    }

    /// The styled text of a heading, paragraph, list item, quote or callout.
    pub fn rich(&self) -> Option<&RichText> {
        match self {
            BlockKind::Heading { text, .. }
            | BlockKind::Paragraph { text }
            | BlockKind::ListItem { text, .. }
            | BlockKind::Quote { text }
            | BlockKind::Callout { text, .. } => Some(text),
            _ => None,
        }
    }

    pub fn rich_mut(&mut self) -> Option<&mut RichText> {
        match self {
            BlockKind::Heading { text, .. }
            | BlockKind::Paragraph { text }
            | BlockKind::ListItem { text, .. }
            | BlockKind::Quote { text }
            | BlockKind::Callout { text, .. } => Some(text),
            _ => None,
        }
    }

    /// The text the caret moves through: the rich text of a text block or the source of a code block.
    pub fn text(&self) -> Option<&str> {
        match self {
            BlockKind::Code { text, .. } => Some(text),
            other => other.rich().map(|rich| rich.text.as_str()),
        }
    }

    /// Whether the block holds editable text.
    pub fn is_text(&self) -> bool {
        self.text().is_some()
    }

    /// Replaces the text, carrying styled stretches over the unchanged parts.
    pub(crate) fn set_text(&mut self, new: &str) {
        match self {
            BlockKind::Code { text, .. } => *text = new.to_string(),
            other => {
                if let Some(rich) = other.rich_mut() {
                    rich.rebase(new);
                }
            }
        }
    }

    /// The text as rich text; code comes back unstyled.
    pub(crate) fn take_rich(&self) -> Option<RichText> {
        match self {
            BlockKind::Code { text, .. } => Some(RichText::new(text)),
            other => other.rich().cloned(),
        }
    }

    /// Puts `text` into this kind, which must be a text kind; others stay as they are.
    pub(crate) fn with_rich(mut self, rich: RichText) -> Self {
        match &mut self {
            BlockKind::Code { text, .. } => *text = rich.text,
            other => {
                if let Some(slot) = other.rich_mut() {
                    *slot = rich;
                }
            }
        }
        self
    }
}
