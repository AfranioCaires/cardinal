//! The presenter's walk: through a slide's reveal steps, then on to the next slide; what each step still hides;
//! and the planned time around the current slide.

use crate::model::{Element, ElementId, LayerId};

use super::{Presentation, Slide};

/// Where the presenter stands: a slide by position, and how many of its reveal steps are shown past the first.
/// Step `n` shows the slide's steps `0..=n`; a slide without steps has only step 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cue {
    pub slide: usize,
    pub step: usize,
}

impl Slide {
    /// How many cues the slide takes: one per reveal step, and one when it has none.
    pub fn stops(&self) -> usize {
        self.steps.len().max(1)
    }

    /// What is still hidden at step `step`: the layers and elements of the later steps.
    pub fn hidden_at(&self, step: usize) -> Hidden {
        let mut hidden = Hidden::default();
        for later in self.steps.iter().skip(step + 1) {
            hidden.layers.extend(&later.layers);
            hidden.elements.extend(&later.elements);
        }
        hidden
    }
}

/// The layers and elements a reveal still hides.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hidden {
    pub layers: Vec<LayerId>,
    pub elements: Vec<ElementId>,
}

impl Hidden {
    pub fn is_empty(&self) -> bool {
        self.layers.is_empty() && self.elements.is_empty()
    }

    /// Whether `element` is hidden, by its id or by its layer.
    pub fn hides(&self, element: &Element) -> bool {
        self.elements.contains(&element.id)
            || element
                .layer
                .is_some_and(|layer| self.layers.contains(&layer))
    }
}

/// The first cue, or `None` for a presentation without slides.
pub fn first(presentation: &Presentation) -> Option<Cue> {
    (!presentation.slides.is_empty()).then_some(Cue::default())
}

/// The cue after `cue`: the slide's next step, else the next slide's first; `None` past the last.
pub fn next(presentation: &Presentation, cue: Cue) -> Option<Cue> {
    let slide = presentation.slides.get(cue.slide)?;
    if cue.step + 1 < slide.stops() {
        return Some(Cue {
            step: cue.step + 1,
            ..cue
        });
    }
    presentation.slides.get(cue.slide + 1)?;
    Some(Cue {
        slide: cue.slide + 1,
        step: 0,
    })
}

/// The cue before `cue`: the slide's previous step, else the previous slide's last; `None` before the first.
pub fn previous(presentation: &Presentation, cue: Cue) -> Option<Cue> {
    if cue.step > 0 {
        presentation.slides.get(cue.slide)?;
        return Some(Cue {
            step: cue.step - 1,
            ..cue
        });
    }
    let slide = cue.slide.checked_sub(1)?;
    let stops = presentation.slides.get(slide)?.stops();
    Some(Cue {
        slide,
        step: stops - 1,
    })
}

/// The planned time of every slide together, in seconds.
pub fn total_seconds(presentation: &Presentation) -> u32 {
    presentation.slides.iter().map(|s| s.duration).sum()
}

/// The planned time of the slides before position `slide`, in seconds.
pub fn seconds_before(presentation: &Presentation, slide: usize) -> u32 {
    presentation
        .slides
        .iter()
        .take(slide)
        .map(|s| s.duration)
        .sum()
}

/// The planned time from the start of position `slide` to the end, in seconds.
pub fn seconds_from(presentation: &Presentation, slide: usize) -> u32 {
    total_seconds(presentation).saturating_sub(seconds_before(presentation, slide))
}

/// A slide's number among `total`, both padded to two digits: "04 / 12". `index` counts from 0.
pub fn page_label(index: usize, total: usize) -> String {
    format!("{:02} / {:02}", index + 1, total)
}

/// `seconds` as minutes and seconds, "07:05"; minutes keep counting past the hour.
pub fn clock(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

/// Reads a planned time written as "m:ss" or as whole minutes, in seconds; `None` when it is neither. Blank is 0.
pub fn parse_clock(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.is_empty() {
        return Some(0);
    }
    let Some((minutes, seconds)) = text.split_once(':') else {
        return text.parse::<u32>().ok()?.checked_mul(60);
    };
    let seconds: u32 = seconds.trim().parse().ok().filter(|s| *s < 60)?;
    let minutes: u32 = match minutes.trim() {
        "" => 0,
        minutes => minutes.parse().ok()?,
    };
    minutes.checked_mul(60)?.checked_add(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::edit::add_slide;
    use crate::presentation::{RevealStep, SlideLayout};
    use crate::project::ModelId;

    fn deck() -> Presentation {
        let mut presentation = Presentation::new(ModelId("m1".into()), "p");
        for duration in [60, 90, 30] {
            add_slide(&mut presentation, usize::MAX, SlideLayout::TitleText);
            if let Some(slide) = presentation.slides.last_mut() {
                slide.duration = duration;
            }
        }
        presentation.slides[1].steps = ["Núcleo", "Emissão", "Externos"]
            .iter()
            .enumerate()
            .map(|(i, name)| RevealStep {
                name: (*name).into(),
                layers: Vec::new(),
                elements: vec![ElementId(i as u32 + 1)],
            })
            .collect();
        presentation
    }

    fn cue(slide: usize, step: usize) -> Cue {
        Cue { slide, step }
    }

    #[test]
    fn presenter_navigation_walks_steps_then_slides() {
        let presentation = deck();
        let mut walked = vec![first(&presentation).unwrap()];
        while let Some(after) = next(&presentation, *walked.last().unwrap()) {
            walked.push(after);
        }
        assert_eq!(
            walked,
            vec![cue(0, 0), cue(1, 0), cue(1, 1), cue(1, 2), cue(2, 0)]
        );
        let mut back = vec![cue(2, 0)];
        while let Some(before) = previous(&presentation, *back.last().unwrap()) {
            back.push(before);
        }
        walked.reverse();
        assert_eq!(back, walked);
    }

    #[test]
    fn a_step_hides_what_the_later_steps_reveal() {
        let presentation = deck();
        let slide = &presentation.slides[1];
        assert_eq!(
            slide.hidden_at(0).elements,
            vec![ElementId(2), ElementId(3)]
        );
        assert_eq!(slide.hidden_at(1).elements, vec![ElementId(3)]);
        assert!(slide.hidden_at(2).is_empty());
    }

    #[test]
    fn timing_adds_up_the_planned_durations() {
        let presentation = deck();
        assert_eq!(total_seconds(&presentation), 180);
        assert_eq!(seconds_before(&presentation, 2), 150);
        assert_eq!(seconds_from(&presentation, 1), 120);
        assert_eq!(clock(425), "07:05");
        assert_eq!(clock(3_725), "62:05");
    }

    #[test]
    fn slides_are_numbered_from_one_padded_to_two_digits() {
        assert_eq!(page_label(3, 12), "04 / 12");
        assert_eq!(page_label(11, 120), "12 / 120");
    }

    #[test]
    fn a_planned_time_reads_as_minutes_and_seconds_or_whole_minutes() {
        assert_eq!(parse_clock("4:00"), Some(240));
        assert_eq!(parse_clock(" 1:05 "), Some(65));
        assert_eq!(parse_clock("3"), Some(180));
        assert_eq!(parse_clock(""), Some(0));
        assert_eq!(parse_clock("1:75"), None);
        assert_eq!(parse_clock("abc"), None);
        assert_eq!(parse_clock(&clock(425)), Some(425));
    }
}
