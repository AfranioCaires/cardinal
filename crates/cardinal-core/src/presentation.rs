//! Presentations: slides stored in a [`Project`] next to its models and papers.
//!
//! A presentation shares the model id space, so a comment, a tab or a link can name it. Each slide has a layout,
//! a title and blocks of text (the same [`Block`]s as a paper), an optional diagram of the project with a crop, the
//! steps that reveal parts of that diagram, speaker notes, a planned duration and the transition into it. A linked
//! diagram is only a [`ModelId`], so it follows the model and shows a placeholder once the model is gone. Edits are
//! in [`edit`], where every slide goes on the page in [`place`], and the presenter's walk through slides and steps
//! is in [`navigate`].

pub mod edit;
pub mod navigate;
pub mod place;

use cardinal_i18n::tr;
use serde::{Deserialize, Serialize};

use crate::geom::Rect;
use crate::model::{Element, ElementId, LayerId, RichText};
use crate::paper::{Block, BlockId, BlockKind};
use crate::project::{ModelId, Project};

/// A presentation of the project: its name, look and slides in showing order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Presentation {
    /// Allocated by [`Project::next_model_id`], the same allocator as models and papers.
    pub id: ModelId,
    pub name: String,
    #[serde(default)]
    pub props: PresentationProps,
    #[serde(default)]
    pub slides: Vec<Slide>,
}

/// How every slide of a presentation looks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PresentationProps {
    /// The document aesthetic that styles the slides, such as `especime`. Empty for the default one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub aesthetic: String,
    #[serde(default)]
    pub aspect: Aspect,
}

/// The shape of every slide.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aspect {
    /// 16:9.
    #[default]
    Wide,
    /// 4:3.
    Standard,
}

impl Aspect {
    pub const ALL: [Aspect; 2] = [Aspect::Wide, Aspect::Standard];

    /// Width and height of a slide in pixels at 96 to the inch: PowerPoint's 13.33 × 7.5 and 10 × 7.5 inches.
    pub fn size(self) -> (f32, f32) {
        match self {
            Aspect::Wide => (1280.0, 720.0),
            Aspect::Standard => (960.0, 720.0),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Aspect::Wide => "16:9",
            Aspect::Standard => "4:3",
        }
    }
}

/// Identifier of a slide, unique within one presentation. Serialized as a bare number.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct SlideId(pub u32);

/// One slide.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    pub id: SlideId,
    #[serde(default)]
    pub layout: SlideLayout,
    #[serde(default = "empty_text")]
    pub title: RichText,
    /// The text under the title, or the left column.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub body: Vec<Block>,
    /// The right column of [`SlideLayout::TwoColumns`] when the slide links no diagram.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aside: Vec<Block>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagram: Option<SlideDiagram>,
    /// Steps that reveal parts of the diagram, in order. Parts that no step names show from the start.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<RevealStep>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Planned time on the slide, in seconds; 0 when not planned.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub duration: u32,
    /// How the presenter moves into the slide; `None` follows the presenter's own camera setting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<Transition>,
}

fn empty_text() -> RichText {
    RichText::new("")
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// Where a slide puts its title, text and diagram.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlideLayout {
    /// A large title with the body as its subtitle.
    Title,
    #[default]
    TitleText,
    /// The title over the diagram; the body is not shown.
    DiagramTitle,
    /// The title over two columns: the body, and the diagram or else the aside.
    TwoColumns,
    /// The diagram alone, over the whole slide.
    Blank,
}

impl SlideLayout {
    pub const ALL: [SlideLayout; 5] = [
        SlideLayout::Title,
        SlideLayout::TitleText,
        SlideLayout::DiagramTitle,
        SlideLayout::TwoColumns,
        SlideLayout::Blank,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SlideLayout::Title => tr!("slides.layout.title"),
            SlideLayout::TitleText => tr!("slides.layout.title_text"),
            SlideLayout::DiagramTitle => tr!("slides.layout.diagram_title"),
            SlideLayout::TwoColumns => tr!("slides.layout.two_columns"),
            SlideLayout::Blank => tr!("slides.layout.blank"),
        }
    }
}

/// A diagram of the same project drawn on a slide as it is now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlideDiagram {
    pub model: ModelId,
    #[serde(default)]
    pub crop: DiagramCrop,
}

/// The part of a diagram a slide shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagramCrop {
    #[default]
    Whole,
    /// A rectangle in diagram coordinates.
    Area(Rect),
}

impl DiagramCrop {
    pub fn is_whole(&self) -> bool {
        *self == DiagramCrop::Whole
    }
}

/// One step of a reveal: the layers and elements that appear together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RevealStep {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<LayerId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elements: Vec<ElementId>,
}

impl RevealStep {
    /// Whether this step makes `element` appear, by its id or by its layer.
    pub fn names(&self, element: &Element) -> bool {
        self.elements.contains(&element.id)
            || element
                .layer
                .is_some_and(|layer| self.layers.contains(&layer))
    }
}

/// How the presenter moves into a slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Transition {
    /// The camera glides from the previous slide over `ms` milliseconds.
    Smooth {
        ms: u32,
    },
    Cut,
}

impl Default for Transition {
    fn default() -> Self {
        Transition::Smooth { ms: 600 }
    }
}

impl Transition {
    pub fn label(self) -> &'static str {
        match self {
            Transition::Smooth { .. } => tr!("slides.transition.smooth"),
            Transition::Cut => tr!("slides.transition.cut"),
        }
    }

    /// How long the camera glides, in milliseconds; `None` cuts.
    pub fn glide_ms(self) -> Option<u32> {
        match self {
            Transition::Smooth { ms } => Some(ms),
            Transition::Cut => None,
        }
    }
}

impl Slide {
    pub fn new(id: SlideId, layout: SlideLayout) -> Self {
        Self {
            id,
            layout,
            title: empty_text(),
            body: Vec::new(),
            aside: Vec::new(),
            diagram: None,
            steps: Vec::new(),
            notes: String::new(),
            duration: 0,
            transition: None,
        }
    }

    /// One above the highest block id in use in either column, starting at 1.
    pub fn next_block_id(&self) -> BlockId {
        BlockId(
            self.body
                .iter()
                .chain(&self.aside)
                .map(|b| b.id.0)
                .max()
                .unwrap_or(0)
                + 1,
        )
    }

    /// Appends a block of `kind` to the body and returns its new id.
    pub fn push(&mut self, kind: BlockKind) -> BlockId {
        let id = self.next_block_id();
        self.body.push(Block::new(id, kind));
        id
    }

    /// Appends a block of `kind` to the aside and returns its new id.
    pub fn push_aside(&mut self, kind: BlockKind) -> BlockId {
        let id = self.next_block_id();
        self.aside.push(Block::new(id, kind));
        id
    }

    /// The models the slide's diagram and blocks link to, the diagram first.
    pub fn linked_models(&self) -> impl Iterator<Item = &ModelId> {
        self.diagram.iter().map(|d| &d.model).chain(
            self.body
                .iter()
                .chain(&self.aside)
                .filter_map(|b| b.kind.linked_model()),
        )
    }
}

impl Presentation {
    pub fn new(id: ModelId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            props: PresentationProps::default(),
            slides: Vec::new(),
        }
    }

    /// One above the highest slide id in use, starting at 1.
    pub fn next_slide_id(&self) -> SlideId {
        SlideId(self.slides.iter().map(|s| s.id.0).max().unwrap_or(0) + 1)
    }

    pub fn slide(&self, id: SlideId) -> Option<&Slide> {
        self.slides.iter().find(|s| s.id == id)
    }

    pub fn slide_mut(&mut self, id: SlideId) -> Option<&mut Slide> {
        self.slides.iter_mut().find(|s| s.id == id)
    }

    /// Position of slide `id` in showing order.
    pub fn index_of(&self, id: SlideId) -> Option<usize> {
        self.slides.iter().position(|s| s.id == id)
    }

    /// The models the slides link to, in showing order, repeated when linked twice.
    pub fn linked_models(&self) -> impl Iterator<Item = &ModelId> {
        self.slides.iter().flat_map(Slide::linked_models)
    }
}

impl Project {
    /// Appends an empty presentation and returns its new id.
    pub fn add_presentation(&mut self, name: impl Into<String>) -> ModelId {
        let id = self.next_model_id();
        self.presentations.push(Presentation::new(id.clone(), name));
        id
    }

    pub fn presentation(&self, id: &ModelId) -> Option<&Presentation> {
        self.presentations.iter().find(|p| &p.id == id)
    }

    pub fn presentation_mut(&mut self, id: &ModelId) -> Option<&mut Presentation> {
        self.presentations.iter_mut().find(|p| &p.id == id)
    }

    /// Removes a presentation together with its comments. The diagrams it shows are untouched.
    pub fn remove_presentation(&mut self, id: &ModelId) {
        self.presentations.retain(|p| &p.id != id);
        self.comments.retain(|c| &c.model != id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Diagram, DiagramKind};

    #[test]
    fn a_new_slide_follows_the_presenters_camera_and_is_written_without_a_transition() {
        let slide = Slide::new(SlideId(1), SlideLayout::TitleText);
        assert_eq!(slide.transition, None);
        let json = serde_json::to_string(&slide).unwrap();
        assert!(!json.contains("transition"));
        assert_eq!(Transition::Smooth { ms: 300 }.glide_ms(), Some(300));
        assert_eq!(Transition::Cut.glide_ms(), None);
    }

    #[test]
    fn presentations_share_the_model_id_space() {
        let mut project = Project::new("p");
        let model = project.add_model(Diagram::new(DiagramKind::C4, "Containers"));
        let paper = project.add_paper("doc");
        let presentation = project.add_presentation("Faturamento");
        assert_eq!(
            (model, paper, presentation.clone()),
            (
                ModelId("m1".into()),
                ModelId("m2".into()),
                ModelId("m3".into())
            )
        );
        assert_eq!(
            project.add_model(Diagram::new(DiagramKind::C4, "Contexto")),
            ModelId("m4".into())
        );
        assert!(project.presentation(&presentation).is_some());
    }

    #[test]
    fn linked_models_include_slide_diagrams_and_diagram_blocks() {
        let (first, second) = (ModelId("m1".into()), ModelId("m2".into()));
        let mut presentation = Presentation::new(ModelId("m9".into()), "p");
        let mut slide = Slide::new(SlideId(1), SlideLayout::TwoColumns);
        slide.diagram = Some(SlideDiagram {
            model: first.clone(),
            crop: DiagramCrop::Whole,
        });
        slide.push(BlockKind::paragraph("texto"));
        slide.push(BlockKind::Diagram {
            model: second.clone(),
            width: 1.0,
            crop: Default::default(),
        });
        presentation.slides.push(slide);
        presentation
            .slides
            .push(Slide::new(SlideId(2), SlideLayout::TitleText));
        assert_eq!(
            presentation.linked_models().collect::<Vec<_>>(),
            vec![&first, &second]
        );
    }

    #[test]
    fn block_ids_are_unique_across_both_columns() {
        let mut slide = Slide::new(SlideId(1), SlideLayout::TwoColumns);
        assert_eq!(slide.push(BlockKind::paragraph("a")), BlockId(1));
        assert_eq!(slide.push_aside(BlockKind::paragraph("b")), BlockId(2));
        assert_eq!(slide.push(BlockKind::paragraph("c")), BlockId(3));
    }

    #[test]
    fn removing_a_presentation_takes_its_comments() {
        let mut project = Project::new("p");
        let id = project.add_presentation("Slides");
        project.comments.push(crate::project::Comment {
            id: 1,
            model: id.clone(),
            element: None,
            block: None,
            author: String::new(),
            text: "revisar".into(),
            created: String::new(),
            resolved: false,
            reply_to: None,
            at: None,
        });
        project.remove_presentation(&id);
        assert!(project.presentations.is_empty());
        assert!(project.comments.is_empty());
    }

    #[test]
    fn a_step_names_an_element_by_id_or_by_layer() {
        let mut element = Element::new(
            ElementId(4),
            crate::model::ElementKind::Group,
            Rect::new(0.0, 0.0, 1.0, 1.0),
            "Banco",
        );
        let step = RevealStep {
            name: "Núcleo".into(),
            layers: vec![LayerId(2)],
            elements: vec![ElementId(9)],
        };
        assert!(!step.names(&element));
        element.layer = Some(LayerId(2));
        assert!(step.names(&element));
        element.layer = None;
        element.id = ElementId(9);
        assert!(step.names(&element));
    }
}
