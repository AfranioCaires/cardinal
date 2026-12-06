//! Edits of a presentation's slides. An edit that names a missing slide changes nothing and says so by its return
//! value.

use super::{Presentation, Slide, SlideDiagram, SlideId, SlideLayout};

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

/// Links slide `slide` to a diagram, or unlinks it with `None`. Unlinking drops the reveal steps, which only name
/// parts of the diagram.
pub fn set_diagram(
    presentation: &mut Presentation,
    slide: SlideId,
    diagram: Option<SlideDiagram>,
) -> bool {
    let Some(target) = presentation.slide_mut(slide) else {
        return false;
    };
    if diagram.is_none() {
        target.steps.clear();
    }
    target.diagram = diagram;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
