//! Edits of a presentation's slides. An edit that names a missing slide changes nothing and says so by its return
//! value.

use std::ops::Range;

use crate::geom::Rect;
use crate::model::{Diagram, Element, Mark};
use crate::paper::Block;
use crate::project::ModelId;

use super::{
    DiagramCrop, Presentation, RevealStep, Slide, SlideDiagram, SlideId, SlideLayout, Transition,
};

/// The lists of blocks a slide holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlideRegion {
    Body,
    Aside,
}

/// Inserts an empty slide of `layout` at position `at` (clamped to the end) and returns its new id.
pub fn add_slide(presentation: &mut Presentation, at: usize, layout: SlideLayout) -> SlideId {
    let id = presentation.next_slide_id();
    let at = at.min(presentation.slides.len());
    presentation.slides.insert(at, Slide::new(id, layout));
    id
}

pub fn remove_slide(presentation: &mut Presentation, slide: SlideId) -> bool {
    let Some(index) = presentation.index_of(slide) else {
        return false;
    };
    presentation.slides.remove(index);
    true
}

/// Moves slide `slide` to position `to` (clamped to the last), keeping every id.
pub fn move_slide(presentation: &mut Presentation, slide: SlideId, to: usize) -> bool {
    let Some(from) = presentation.index_of(slide) else {
        return false;
    };
    let moved = presentation.slides.remove(from);
    let to = to.min(presentation.slides.len());
    presentation.slides.insert(to, moved);
    true
}

/// Puts a copy of slide `slide` right after it and returns the copy's id.
pub fn duplicate_slide(presentation: &mut Presentation, slide: SlideId) -> Option<SlideId> {
    let index = presentation.index_of(slide)?;
    let mut copy = presentation.slides.get(index)?.clone();
    copy.id = presentation.next_slide_id();
    let id = copy.id;
    presentation.slides.insert(index + 1, copy);
    Some(id)
}

/// Changes the layout of slide `slide`. Its text, diagram and steps stay, even those the new layout does not show.
pub fn set_layout(presentation: &mut Presentation, slide: SlideId, layout: SlideLayout) -> bool {
    let Some(target) = presentation.slide_mut(slide) else {
        return false;
    };
    target.layout = layout;
    true
}

/// Links slide `slide` to a diagram, or unlinks it with `None`. Unlinking or linking another diagram drops the
/// reveal steps, which only name parts of the diagram.
pub fn set_diagram(
    presentation: &mut Presentation,
    slide: SlideId,
    diagram: Option<SlideDiagram>,
) -> bool {
    let Some(target) = presentation.slide_mut(slide) else {
        return false;
    };
    let same_model = matches!(
        (&target.diagram, &diagram),
        (Some(before), Some(after)) if before.model == after.model
    );
    if !same_model {
        target.steps.clear();
    }
    target.diagram = diagram;
    true
}

/// Shows `crop` of the diagram of slide `slide`. A slide without a diagram stays as it is.
pub fn set_crop(presentation: &mut Presentation, slide: SlideId, crop: DiagramCrop) -> bool {
    let Some(diagram) = presentation
        .slide_mut(slide)
        .and_then(|target| target.diagram.as_mut())
    else {
        return false;
    };
    diagram.crop = crop;
    true
}

/// Replaces the reveal steps of slide `slide`; an empty list shows the whole diagram at once.
pub fn set_steps(presentation: &mut Presentation, slide: SlideId, steps: Vec<RevealStep>) -> bool {
    let Some(target) = presentation.slide_mut(slide) else {
        return false;
    };
    target.steps = steps;
    true
}

/// One reveal step per layer of `diagram`, in layer order and named after the layer.
pub fn steps_by_layer(diagram: &Diagram) -> Vec<RevealStep> {
    diagram
        .layers
        .iter()
        .map(|layer| RevealStep {
            name: layer.name.clone(),
            layers: vec![layer.id],
            elements: Vec::new(),
        })
        .collect()
}

/// Room left around a frame on its slide, in diagram units, so its border stays inside the crop.
const FRAME_MARGIN: f32 = 16.0;

/// The parts of `diagram` a tour stops at, in the order they were drawn: its frames, or without frames the
/// containers no other element holds.
pub fn tour_stops(diagram: &Diagram) -> Vec<&Element> {
    let frames: Vec<&Element> = diagram
        .elements
        .iter()
        .filter(|element| crate::shapes::is_frame(element))
        .collect();
    if !frames.is_empty() {
        return frames;
    }
    diagram
        .elements
        .iter()
        .filter(|element| crate::shapes::holds_others(element) && element.owner.is_none())
        .collect()
}

/// Inserts one slide per [tour stop](tour_stops) of `diagram` at position `at`, each titled after its stop, cropped
/// to it and entered with a smooth camera, and returns their ids in order.
pub fn add_tour(
    presentation: &mut Presentation,
    at: usize,
    model: &ModelId,
    diagram: &Diagram,
) -> Vec<SlideId> {
    let start = at.min(presentation.slides.len());
    let mut added = Vec::new();
    for (offset, stop) in tour_stops(diagram).into_iter().enumerate() {
        let title = stop.text.lines().next().unwrap_or_default().trim();
        let layout = if title.is_empty() {
            SlideLayout::Blank
        } else {
            SlideLayout::DiagramTitle
        };
        let id = presentation.next_slide_id();
        let mut slide = Slide::new(id, layout);
        slide.title = crate::model::RichText::new(title);
        slide.diagram = Some(SlideDiagram {
            model: model.clone(),
            crop: DiagramCrop::Area(Rect::new(
                stop.bounds.x - FRAME_MARGIN,
                stop.bounds.y - FRAME_MARGIN,
                stop.bounds.w + 2.0 * FRAME_MARGIN,
                stop.bounds.h + 2.0 * FRAME_MARGIN,
            )),
        });
        slide.transition = Some(Transition::default());
        presentation.slides.insert(start + offset, slide);
        added.push(id);
    }
    added
}

pub fn set_notes(presentation: &mut Presentation, slide: SlideId, notes: &str) -> bool {
    let Some(target) = presentation.slide_mut(slide) else {
        return false;
    };
    target.notes = notes.to_string();
    true
}

/// Plans `seconds` on slide `slide`; 0 leaves it unplanned.
pub fn set_duration(presentation: &mut Presentation, slide: SlideId, seconds: u32) -> bool {
    let Some(target) = presentation.slide_mut(slide) else {
        return false;
    };
    target.duration = seconds;
    true
}

pub fn set_transition(
    presentation: &mut Presentation,
    slide: SlideId,
    transition: Option<Transition>,
) -> bool {
    let Some(target) = presentation.slide_mut(slide) else {
        return false;
    };
    target.transition = transition;
    true
}

/// Runs `change` on the blocks of `region` of slide `slide`, so the edits of [`crate::paper::edit`] work on a slide
/// as they do on a document. Returns what `change` returned, or `None` when the slide is missing.
pub fn edit_blocks<R>(
    presentation: &mut Presentation,
    slide: SlideId,
    region: SlideRegion,
    change: impl FnOnce(&mut Vec<Block>) -> R,
) -> Option<R> {
    let target = presentation.slide_mut(slide)?;
    let blocks = match region {
        SlideRegion::Body => &mut target.body,
        SlideRegion::Aside => &mut target.aside,
    };
    Some(change(blocks))
}

/// Replaces the title of slide `slide` with `text`, keeping the styles of the parts that did not change.
pub fn set_title_text(presentation: &mut Presentation, slide: SlideId, text: &str) -> bool {
    let Some(target) = presentation.slide_mut(slide) else {
        return false;
    };
    target.title.rebase(text);
    true
}

/// Applies `mark` to the bytes `range` of the title of slide `slide`.
pub fn mark_title(
    presentation: &mut Presentation,
    slide: SlideId,
    range: Range<usize>,
    mark: Mark,
) -> bool {
    let Some(target) = presentation.slide_mut(slide) else {
        return false;
    };
    target.title.mark(range, mark);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::History;
    use crate::model::Flag;
    use crate::paper::{edit as paper_edit, BlockKind};
    use crate::presentation::{DiagramCrop, RevealStep};
    use crate::project::ModelId;

    fn deck(count: u32) -> Presentation {
        let mut presentation = Presentation::new(ModelId("m1".into()), "p");
        for _ in 0..count {
            add_slide(&mut presentation, usize::MAX, SlideLayout::TitleText);
        }
        presentation
    }

    fn ids(presentation: &Presentation) -> Vec<u32> {
        presentation.slides.iter().map(|s| s.id.0).collect()
    }

    #[test]
    fn reorder_keeps_ids() {
        let mut presentation = deck(4);
        assert!(move_slide(&mut presentation, SlideId(1), 2));
        assert_eq!(ids(&presentation), vec![2, 3, 1, 4]);
        assert!(move_slide(&mut presentation, SlideId(4), 0));
        assert_eq!(ids(&presentation), vec![4, 2, 3, 1]);
        assert!(!move_slide(&mut presentation, SlideId(9), 0));
    }

    #[test]
    fn a_slide_added_in_the_middle_takes_a_fresh_id() {
        let mut presentation = deck(2);
        let id = add_slide(&mut presentation, 1, SlideLayout::Blank);
        assert_eq!(id, SlideId(3));
        assert_eq!(ids(&presentation), vec![1, 3, 2]);
    }

    #[test]
    fn a_duplicate_follows_its_original_with_a_new_id() {
        let mut presentation = deck(2);
        presentation.slides[0].notes = "abrir com o contexto".into();
        let copy = duplicate_slide(&mut presentation, SlideId(1)).unwrap();
        assert_eq!(ids(&presentation), vec![1, 3, 2]);
        assert_eq!(
            presentation.slide(copy).unwrap().notes,
            "abrir com o contexto"
        );
        assert_eq!(duplicate_slide(&mut presentation, SlideId(9)), None);
    }

    #[test]
    fn removing_a_slide_keeps_the_others_in_order() {
        let mut presentation = deck(3);
        assert!(remove_slide(&mut presentation, SlideId(2)));
        assert!(!remove_slide(&mut presentation, SlideId(2)));
        assert_eq!(ids(&presentation), vec![1, 3]);
    }

    #[test]
    fn unlinking_the_diagram_drops_its_steps() {
        let mut presentation = deck(1);
        let diagram = SlideDiagram {
            model: ModelId("m2".into()),
            crop: DiagramCrop::Whole,
        };
        assert!(set_diagram(&mut presentation, SlideId(1), Some(diagram)));
        presentation.slides[0].steps.push(RevealStep::default());
        assert!(set_diagram(&mut presentation, SlideId(1), None));
        assert!(presentation.slides[0].steps.is_empty());
        assert!(set_layout(
            &mut presentation,
            SlideId(1),
            SlideLayout::Blank
        ));
        assert_eq!(presentation.slides[0].layout, SlideLayout::Blank);
    }

    #[test]
    fn linking_another_diagram_drops_the_steps_but_a_new_crop_keeps_them() {
        let mut presentation = deck(1);
        let linked = |model: &str| SlideDiagram {
            model: ModelId(model.into()),
            crop: DiagramCrop::Whole,
        };
        set_diagram(&mut presentation, SlideId(1), Some(linked("m2")));
        presentation.slides[0].steps.push(RevealStep::default());
        let area = DiagramCrop::Area(crate::geom::Rect::new(0.0, 0.0, 10.0, 10.0));
        assert!(set_crop(&mut presentation, SlideId(1), area));
        assert_eq!(presentation.slides[0].steps.len(), 1);
        set_diagram(&mut presentation, SlideId(1), Some(linked("m2")));
        assert_eq!(presentation.slides[0].steps.len(), 1);
        set_diagram(&mut presentation, SlideId(1), Some(linked("m3")));
        assert!(presentation.slides[0].steps.is_empty());
    }

    #[test]
    fn a_crop_needs_a_linked_diagram() {
        let mut presentation = deck(1);
        assert!(!set_crop(&mut presentation, SlideId(1), DiagramCrop::Whole));
    }

    #[test]
    fn steps_by_layer_name_one_step_per_layer_in_order() {
        let mut diagram = Diagram::new(crate::model::DiagramKind::C4, "Containers");
        diagram.layers = ["Núcleo", "Emissão", "Externos"]
            .iter()
            .enumerate()
            .map(|(i, name)| crate::model::Layer::new(crate::model::LayerId(i as u32 + 1), *name))
            .collect();
        let steps = steps_by_layer(&diagram);
        let names: Vec<&str> = steps.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Núcleo", "Emissão", "Externos"]);
        assert_eq!(steps[1].layers, vec![crate::model::LayerId(2)]);
        let mut presentation = deck(1);
        assert!(set_steps(&mut presentation, SlideId(1), steps));
        assert_eq!(presentation.slides[0].steps.len(), 3);
    }

    #[test]
    fn notes_duration_and_transition_belong_to_one_slide() {
        let mut presentation = deck(2);
        assert!(set_notes(&mut presentation, SlideId(2), "falar do SEFAZ"));
        assert!(set_duration(&mut presentation, SlideId(2), 240));
        assert!(set_transition(
            &mut presentation,
            SlideId(2),
            Some(Transition::Cut)
        ));
        assert_eq!(presentation.slides[1].notes, "falar do SEFAZ");
        assert_eq!(presentation.slides[1].duration, 240);
        assert_eq!(presentation.slides[1].transition, Some(Transition::Cut));
        assert_eq!(presentation.slides[0].notes, "");
        assert!(!set_notes(&mut presentation, SlideId(9), "x"));
    }

    #[test]
    fn typing_in_a_slide_body_changes_only_that_slide() {
        let mut presentation = deck(2);
        let first = edit_blocks(&mut presentation, SlideId(1), SlideRegion::Body, |blocks| {
            let after = None;
            paper_edit::insert_block(blocks, after, BlockKind::paragraph("ab"))
        })
        .unwrap();
        let untouched = presentation.slides[1].clone();
        edit_blocks(&mut presentation, SlideId(1), SlideRegion::Body, |blocks| {
            paper_edit::insert_text(blocks, first, 1, "X")
        });
        let text = presentation.slides[0].body[0].kind.text().unwrap();
        assert_eq!(text, "aXb");
        assert_eq!(presentation.slides[1], untouched);
    }

    #[test]
    fn the_aside_is_edited_apart_from_the_body() {
        let mut presentation = deck(1);
        edit_blocks(
            &mut presentation,
            SlideId(1),
            SlideRegion::Aside,
            |blocks| paper_edit::insert_block(blocks, None, BlockKind::paragraph("side")),
        );
        assert!(presentation.slides[0].body.is_empty());
        assert_eq!(presentation.slides[0].aside.len(), 1);
    }

    #[test]
    fn editing_the_blocks_of_a_missing_slide_does_nothing() {
        let mut presentation = deck(1);
        let before = presentation.clone();
        let result = edit_blocks(&mut presentation, SlideId(9), SlideRegion::Body, |blocks| {
            paper_edit::insert_block(blocks, None, BlockKind::Divider)
        });
        assert_eq!(result, None);
        assert_eq!(presentation, before);
    }

    #[test]
    fn a_new_slide_block_takes_an_id_unique_in_its_region() {
        let mut blocks = Vec::new();
        let first = paper_edit::insert_block(&mut blocks, None, BlockKind::Divider);
        let second = paper_edit::insert_block(&mut blocks, Some(first), BlockKind::Divider);
        assert_ne!(first, second);
    }

    #[test]
    fn splitting_a_slide_paragraph_adds_a_block_to_that_region() {
        let mut presentation = deck(1);
        let id = edit_blocks(&mut presentation, SlideId(1), SlideRegion::Body, |blocks| {
            paper_edit::insert_block(blocks, None, BlockKind::paragraph("abcd"))
        })
        .unwrap();
        edit_blocks(&mut presentation, SlideId(1), SlideRegion::Body, |blocks| {
            paper_edit::split(blocks, id, 2)
        });
        assert_eq!(presentation.slides[0].body.len(), 2);
    }

    #[test]
    fn setting_the_title_keeps_the_styles_of_the_unchanged_start() {
        let mut presentation = deck(1);
        assert!(set_title_text(&mut presentation, SlideId(1), "Intro"));
        assert!(mark_title(
            &mut presentation,
            SlideId(1),
            0..5,
            Mark::Set(Flag::Bold, true)
        ));
        assert!(set_title_text(&mut presentation, SlideId(1), "Intro two"));
        let title = &presentation.slides[0].title;
        assert_eq!(title.text, "Intro two");
        assert!(title.has(0..5, Flag::Bold, false));
        assert!(!set_title_text(&mut presentation, SlideId(9), "x"));
    }

    #[test]
    fn undo_restores_the_previous_title_of_a_slide() {
        let mut presentation = deck(1);
        set_title_text(&mut presentation, SlideId(1), "Before");
        let mut history: History<Presentation> = History::new(10);
        history.record("title", &presentation);
        set_title_text(&mut presentation, SlideId(1), "After");
        assert_eq!(history.undo(&mut presentation).as_deref(), Some("title"));
        assert_eq!(presentation.slides[0].title.text, "Before");
        assert_eq!(history.redo(&mut presentation).as_deref(), Some("title"));
        assert_eq!(presentation.slides[0].title.text, "After");
    }

    fn frame(diagram: &mut Diagram, x: f32, text: &str) -> crate::model::ElementId {
        diagram.add(
            crate::model::ElementKind::Shape {
                shape: "sketch_frame".into(),
            },
            Rect::new(x, 0.0, 200.0, 100.0),
            text,
        )
    }

    #[test]
    fn a_tour_gives_each_frame_a_slide_cropped_to_it_in_drawing_order() {
        let mut diagram = Diagram::new(crate::model::DiagramKind::Excalidraw, "quadro");
        frame(&mut diagram, 400.0, "Depois\nsegunda linha");
        frame(&mut diagram, 0.0, "");
        let mut presentation = deck(2);
        let model = ModelId("m2".into());
        let added = add_tour(&mut presentation, 1, &model, &diagram);
        assert_eq!(added, vec![SlideId(3), SlideId(4)]);
        assert_eq!(ids(&presentation), vec![1, 3, 4, 2]);
        let first = presentation.slide(SlideId(3)).unwrap();
        assert_eq!(first.title.text, "Depois");
        assert_eq!(first.layout, SlideLayout::DiagramTitle);
        assert_eq!(
            first.diagram.as_ref().unwrap().crop,
            DiagramCrop::Area(Rect::new(384.0, -16.0, 232.0, 132.0))
        );
        assert!(first.transition.is_some());
        assert_eq!(
            presentation.slide(SlideId(4)).unwrap().layout,
            SlideLayout::Blank
        );
    }

    #[test]
    fn a_diagram_without_frames_is_toured_by_its_outer_containers() {
        let mut diagram = Diagram::new(crate::model::DiagramKind::Excalidraw, "c4");
        let outer = diagram.add(
            crate::model::ElementKind::Group,
            Rect::new(0.0, 0.0, 300.0, 300.0),
            "Sistema",
        );
        let inner = diagram.add(
            crate::model::ElementKind::Group,
            Rect::new(10.0, 10.0, 100.0, 100.0),
            "API",
        );
        for id in [outer, inner] {
            diagram.get_mut(id).unwrap().container = true;
        }
        diagram.get_mut(inner).unwrap().owner = Some(outer);
        let stops: Vec<&str> = tour_stops(&diagram)
            .iter()
            .map(|e| e.text.as_str())
            .collect();
        assert_eq!(stops, vec!["Sistema"]);
        let mut empty = Diagram::new(crate::model::DiagramKind::Excalidraw, "vazio");
        empty.add(
            crate::model::ElementKind::Text,
            Rect::new(0.0, 0.0, 10.0, 10.0),
            "só texto",
        );
        let mut presentation = deck(1);
        assert!(add_tour(&mut presentation, 9, &ModelId("m".into()), &empty).is_empty());
        assert_eq!(ids(&presentation), vec![1]);
    }
}
