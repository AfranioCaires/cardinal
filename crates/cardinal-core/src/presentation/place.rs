//! Where each part of a slide goes on the page: the regions of its layout at the presentation's aspect, with the
//! content each one shows. Lengths are pixels at 96 to the inch, from the slide's top left corner; the screen, the
//! PDF and the PowerPoint file all read the same regions.

use crate::geom::Rect;
use crate::model::RichText;
use crate::paper::{linked, Block, Linked};
use crate::project::{Model, Project};

use super::navigate::page_label;
use super::{Aspect, DiagramCrop, Presentation, SlideLayout};

const MARGIN: f32 = 64.0;
const TITLE_TOP: f32 = 48.0;
const TITLE_HEIGHT: f32 = 96.0;
const CONTENT_TOP: f32 = 176.0;
/// Space kept under the content for the footer.
const CONTENT_BOTTOM: f32 = 88.0;
const FOOTER_HEIGHT: f32 = 24.0;
const FOOTER_BOTTOM: f32 = 40.0;
const COLUMN_GAP: f32 = 48.0;
/// Where the title of a [`SlideLayout::Title`] slide starts, as a fraction of the height.
const COVER_TITLE: f32 = 0.3;
const COVER_TITLE_HEIGHT: f32 = 136.0;
const COVER_GAP: f32 = 32.0;

/// A slide laid out on its page.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed<'a> {
    pub width: f32,
    pub height: f32,
    /// `None` when the layout has no title or the title is empty.
    pub title: Option<PlacedTitle<'a>>,
    /// Text regions in reading order: one, or two for two columns.
    pub columns: Vec<PlacedBlocks<'a>>,
    pub diagram: Option<PlacedDiagram<'a>>,
    pub footer: Option<Footer>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedTitle<'a> {
    pub bounds: Rect,
    pub text: &'a RichText,
    /// Whether it is the large title of a [`SlideLayout::Title`] slide.
    pub large: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedBlocks<'a> {
    pub bounds: Rect,
    pub blocks: &'a [Block],
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedDiagram<'a> {
    pub bounds: Rect,
    pub slot: DiagramSlot<'a>,
}

/// What the diagram region shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiagramSlot<'a> {
    Shown {
        model: &'a Model,
        crop: DiagramCrop,
    },
    /// The linked model was removed; the region shows a placeholder.
    Missing,
    /// The layout has a diagram region but the slide links no diagram yet.
    Empty,
}

/// The line at the foot of a slide: "Projeto · Apresentação · data" on the left, "04 / 12" on the right.
#[derive(Clone, Debug, PartialEq)]
pub struct Footer {
    pub bounds: Rect,
    pub text: String,
    pub number: String,
}

/// The footer's words: the project, the presentation when it is named apart from the project, and the date.
fn footer_text(project: &str, presentation: &str, date: &str) -> String {
    let (project, presentation) = (project.trim(), presentation.trim());
    let presentation = if presentation == project {
        ""
    } else {
        presentation
    };
    [project, presentation, date.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Lays out slide `index` of `presentation`, with `date` as the footer's date (empty for none).
pub fn place<'a>(
    project: &'a Project,
    presentation: &'a Presentation,
    index: usize,
    date: &str,
) -> Option<Placed<'a>> {
    let slide = presentation.slides.get(index)?;
    let (width, height) = presentation.props.aspect.size();
    let inner = width - 2.0 * MARGIN;
    let content = Rect::new(
        MARGIN,
        CONTENT_TOP,
        inner,
        height - CONTENT_TOP - CONTENT_BOTTOM,
    );
    let half = (inner - COLUMN_GAP) / 2.0;
    let left = Rect::new(content.x, content.y, half, content.h);
    let right = Rect::new(content.x + half + COLUMN_GAP, content.y, half, content.h);
    let title = title_region(slide.layout, presentation.props.aspect);

    let slot = || -> DiagramSlot<'a> {
        let Some(diagram) = &slide.diagram else {
            return DiagramSlot::Empty;
        };
        match linked(project, &diagram.model) {
            Linked::Found(model) => DiagramSlot::Shown {
                model,
                crop: diagram.crop,
            },
            Linked::Missing => DiagramSlot::Missing,
        }
    };
    let blocks = |bounds: Rect, blocks: &'a [Block]| PlacedBlocks { bounds, blocks };
    let diagram = |bounds: Rect| PlacedDiagram {
        bounds,
        slot: slot(),
    };

    let (title, columns, diagram) = match slide.layout {
        SlideLayout::Title => {
            let below = title.map_or(0.0, |(bounds, _)| bounds.bottom()) + COVER_GAP;
            let subtitle = Rect::new(MARGIN, below, inner, height - CONTENT_BOTTOM - below);
            (title, vec![blocks(subtitle, &slide.body)], None)
        }
        SlideLayout::TitleText => (title, vec![blocks(content, &slide.body)], None),
        SlideLayout::DiagramTitle => (title, Vec::new(), Some(diagram(content))),
        SlideLayout::TwoColumns if slide.diagram.is_some() => {
            (title, vec![blocks(left, &slide.body)], Some(diagram(right)))
        }
        SlideLayout::TwoColumns => (
            title,
            vec![blocks(left, &slide.body), blocks(right, &slide.aside)],
            None,
        ),
        SlideLayout::Blank => {
            let whole = Rect::new(MARGIN, MARGIN, inner, height - 2.0 * MARGIN);
            (
                None,
                Vec::new(),
                slide.diagram.is_some().then(|| diagram(whole)),
            )
        }
    };
    let title = title
        .filter(|_| !slide.title.text.trim().is_empty())
        .map(|(bounds, large)| PlacedTitle {
            bounds,
            text: &slide.title,
            large,
        });
    let footer = (slide.layout != SlideLayout::Blank).then(|| Footer {
        bounds: Rect::new(
            MARGIN,
            height - FOOTER_BOTTOM - FOOTER_HEIGHT,
            inner,
            FOOTER_HEIGHT,
        ),
        text: footer_text(&project.name, &presentation.name, date),
        number: page_label(index, presentation.slides.len()),
    });
    Some(Placed {
        width,
        height,
        title,
        columns,
        diagram,
        footer,
    })
}

/// Where `layout` puts the title at `aspect`, and whether it is the large title of a [`SlideLayout::Title`] slide;
/// `None` for a layout without a title. Unlike [`place`], it answers for an empty title too, so an editor can offer
/// the region before anything is written in it.
pub fn title_region(layout: SlideLayout, aspect: Aspect) -> Option<(Rect, bool)> {
    let (width, height) = aspect.size();
    let inner = width - 2.0 * MARGIN;
    match layout {
        SlideLayout::Title => Some((
            Rect::new(MARGIN, height * COVER_TITLE, inner, COVER_TITLE_HEIGHT),
            true,
        )),
        SlideLayout::TitleText | SlideLayout::DiagramTitle | SlideLayout::TwoColumns => {
            Some((Rect::new(MARGIN, TITLE_TOP, inner, TITLE_HEIGHT), false))
        }
        SlideLayout::Blank => None,
    }
}

/// The largest rectangle with the proportions of `content` that fits centred in `slot`.
pub fn fit(content: Rect, slot: Rect) -> Rect {
    if content.w <= 0.0 || content.h <= 0.0 {
        return slot;
    }
    let scale = (slot.w / content.w).min(slot.h / content.h);
    let (w, h) = (content.w * scale, content.h * scale);
    Rect::new(
        slot.x + (slot.w - w) / 2.0,
        slot.y + (slot.h - h) / 2.0,
        w,
        h,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Diagram, DiagramKind};
    use crate::paper::BlockKind;
    use crate::presentation::edit::add_slide;
    use crate::presentation::{Aspect, SlideDiagram};
    use crate::project::ModelId;

    fn project_with_slide(layout: SlideLayout) -> (Project, ModelId, ModelId) {
        let mut project = Project::new("Faturamento ERP");
        let model = project.add_model(Diagram::new(DiagramKind::C4, "Containers"));
        let id = project.add_presentation("Emitir NF-e");
        let presentation = project.presentation_mut(&id).unwrap();
        let slide = add_slide(presentation, 0, layout);
        let slide = presentation.slide_mut(slide).unwrap();
        slide.title = RichText::new("Containers");
        slide.push(BlockKind::paragraph("texto"));
        slide.diagram = Some(SlideDiagram {
            model: model.clone(),
            crop: DiagramCrop::Whole,
        });
        (project, id, model)
    }

    #[test]
    fn a_removed_diagram_makes_the_slide_show_the_placeholder() {
        let (mut project, id, model) = project_with_slide(SlideLayout::DiagramTitle);
        let shown = place(&project, project.presentation(&id).unwrap(), 0, "").unwrap();
        assert!(matches!(
            shown.diagram.unwrap().slot,
            DiagramSlot::Shown { model: found, .. } if found.id == model
        ));
        project.remove_model(&model);
        let placed = place(&project, project.presentation(&id).unwrap(), 0, "").unwrap();
        assert_eq!(placed.diagram.unwrap().slot, DiagramSlot::Missing);
    }

    #[test]
    fn two_columns_put_the_diagram_on_the_right_of_the_text() {
        let (project, id, _) = project_with_slide(SlideLayout::TwoColumns);
        let placed = place(&project, project.presentation(&id).unwrap(), 0, "").unwrap();
        let text = placed.columns[0].bounds;
        let diagram = placed.diagram.unwrap().bounds;
        assert_eq!(placed.columns.len(), 1);
        assert!(text.right() < diagram.x);
        assert_eq!(text.w, diagram.w);
    }

    #[test]
    fn every_region_stays_inside_the_slide_at_both_aspects() {
        for aspect in Aspect::ALL {
            for layout in SlideLayout::ALL {
                let (mut project, id, _) = project_with_slide(layout);
                project.presentation_mut(&id).unwrap().props.aspect = aspect;
                let placed = place(&project, project.presentation(&id).unwrap(), 0, "").unwrap();
                let regions = placed
                    .title
                    .iter()
                    .map(|t| t.bounds)
                    .chain(placed.columns.iter().map(|c| c.bounds))
                    .chain(placed.diagram.iter().map(|d| d.bounds))
                    .chain(placed.footer.iter().map(|f| f.bounds));
                for region in regions {
                    assert!(region.w > 0.0 && region.h > 0.0, "{layout:?} {region:?}");
                    let inside = region.x >= 0.0
                        && region.y >= 0.0
                        && region.right() <= placed.width
                        && region.bottom() <= placed.height;
                    assert!(inside, "{layout:?} {region:?}");
                }
            }
        }
    }

    #[test]
    fn a_presentation_named_as_its_project_is_named_once_in_the_footer() {
        assert_eq!(
            footer_text("Plano 2027", "Plano 2027", "28/12/2026"),
            "Plano 2027 · 28/12/2026"
        );
        assert_eq!(footer_text("ERP", " ", ""), "ERP");
    }

    #[test]
    fn the_footer_names_project_presentation_and_date_and_numbers_the_slide() {
        let (mut project, id, _) = project_with_slide(SlideLayout::TitleText);
        let presentation = project.presentation_mut(&id).unwrap();
        for _ in 0..11 {
            add_slide(presentation, usize::MAX, SlideLayout::TitleText);
        }
        let presentation = project.presentation(&id).unwrap();
        let footer = place(&project, presentation, 3, "06/12/2026")
            .unwrap()
            .footer
            .unwrap();
        assert_eq!(footer.text, "Faturamento ERP · Emitir NF-e · 06/12/2026");
        assert_eq!(footer.number, "04 / 12");
    }

    #[test]
    fn an_empty_title_takes_no_region() {
        let (mut project, id, _) = project_with_slide(SlideLayout::TitleText);
        project.presentation_mut(&id).unwrap().slides[0].title = RichText::new("  ");
        let placed = place(&project, project.presentation(&id).unwrap(), 0, "").unwrap();
        assert_eq!(placed.title, None);
    }

    #[test]
    fn an_empty_title_still_has_a_region_to_write_in() {
        let (mut project, id, _) = project_with_slide(SlideLayout::TitleText);
        project.presentation_mut(&id).unwrap().slides[0].title = RichText::new("");
        let region = title_region(SlideLayout::TitleText, Aspect::Wide).unwrap();
        project.presentation_mut(&id).unwrap().slides[0].title = RichText::new("Containers");
        let placed = place(&project, project.presentation(&id).unwrap(), 0, "").unwrap();
        assert_eq!(placed.title.unwrap().bounds, region.0);
        assert_eq!(title_region(SlideLayout::Blank, Aspect::Wide), None);
        assert!(
            title_region(SlideLayout::Title, Aspect::Standard)
                .unwrap()
                .1
        );
    }

    #[test]
    fn fit_keeps_the_proportions_and_centres() {
        let fitted = fit(
            Rect::new(10.0, 10.0, 200.0, 100.0),
            Rect::new(0.0, 0.0, 100.0, 100.0),
        );
        assert_eq!(fitted, Rect::new(0.0, 25.0, 100.0, 50.0));
    }
}
