//! The slide editor of the web app: one presentation of a `.cardinal` file, edited by the rules of the desktop's
//! slide view (`crates/cardinal/src/slides`). The page draws the slides the core lays out, and writes the title, the
//! text columns and the notes of the slide shown in boxes over the regions the core names.

use std::collections::HashSet;

use cardinal_core::format;
use cardinal_core::geom::{Point, Rect};
use cardinal_core::model::{Flag, Mark, RichText};
use cardinal_core::paper::{Block, BlockKind};
use cardinal_core::presentation::edit::{self, SlideRegion};
use cardinal_core::presentation::navigate::Hidden;
use cardinal_core::presentation::place::DiagramSlot;
use cardinal_core::presentation::{
    place, DiagramCrop, Presentation, SlideDiagram, SlideId, SlideLayout,
};
use cardinal_core::project::ModelId;
use cardinal_core::ElementId;
use cardinal_editor::doc::Document;
use cardinal_editor::slides::{self as rules, TRANSITIONS};
use cardinal_i18n::{tr, tr_n};
use cardinal_paper::{Date, Pages};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::home::{date_label, slides_markup};
use crate::json;
use cardinal_paper::slides::{LARGE_TITLE, POINTS, RULE_GAP, SMALL, TITLE};

/// A region of the slide shown, in pixels of the slide at 96 to the inch.
#[derive(Serialize, Debug, Clone, Copy, PartialEq)]
pub struct Region {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl From<Rect> for Region {
    fn from(rect: Rect) -> Self {
        Region {
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
        }
    }
}

/// A text column of the slide shown: where it is, which list of blocks it writes, and its text as lines.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Column {
    pub region: &'static str,
    pub bounds: Region,
    pub text: String,
}

/// A choice of a menu.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

/// What the slide view draws beside and over the slides.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct DeckState {
    /// The index of the slide shown.
    pub selected: usize,
    pub slides: usize,
    pub layouts: Vec<&'static str>,
    pub layout: usize,
    pub title: String,
    /// Where the title is written, and whether it is a cover's large title; none for a layout without one.
    pub title_bounds: Option<(Region, bool)>,
    pub columns: Vec<Column>,
    pub notes: String,
    pub duration: String,
    pub transitions: Vec<&'static str>,
    pub transition: usize,
    /// The diagrams of the project the slide can show, and the one it shows, for a layout with a diagram.
    pub diagrams: Option<(Vec<Choice>, String)>,
    /// How the slide shows the diagram it links, when it links one.
    pub linked: Option<Linked>,
    pub size: (f32, f32),
    pub dirty: bool,
}

/// How the slide shown crops and reveals the diagram it links (slides/inspector.rs `render_slide_tab`).
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Linked {
    /// 0 for the whole diagram, 1 for a chosen area, or while one is being chosen.
    pub crop: usize,
    /// Whether the diagram is still in the project.
    pub found: bool,
    /// The names of the reveal steps, in order; none when the diagram shows all at once.
    pub steps: Vec<String>,
    /// The step previewed: the parts of the later steps are faded.
    pub step: Option<usize>,
    /// What the button that makes a slide of each frame or group of the diagram says, when it has any.
    pub tour: Option<String>,
}

/// A slide as presenter mode reads it.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Outline {
    pub title: String,
    pub notes: String,
    pub seconds: u32,
}

/// The presentation being edited and the slides last laid out.
pub struct DeckEditor {
    doc: Document,
    presentation: ModelId,
    selected: usize,
    today: Date,
    pages: Option<Pages>,
    /// The presentation as it was when writing in a box began, which its undo step returns to.
    writing: Option<Presentation>,
    /// The reveal step previewed on the slide shown.
    previewed: Option<usize>,
    /// Whether an area of the slide's diagram is being chosen: the slide shows it whole, the area dashed over it.
    cropping: bool,
}

impl DeckEditor {
    /// Opens presentation `presentation` of the `.cardinal` file `bytes`.
    pub fn open(bytes: &[u8], presentation: &str, today: Date) -> Result<DeckEditor, String> {
        let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
        let project = format::read(text).map_err(|error| error.to_string())?;
        let id = ModelId(presentation.to_string());
        if project.presentation(&id).is_none() {
            return Err(presentation.to_string());
        }
        let mut doc = Document::from_project(1, project);
        doc.open_presentation(&id);
        doc.dirty = false;
        Ok(DeckEditor {
            doc,
            presentation: id,
            selected: 0,
            today,
            pages: None,
            writing: None,
            previewed: None,
            cropping: false,
        })
    }

    pub fn save(&self) -> Result<Vec<u8>, String> {
        format::write(&self.doc.project())
            .map(String::into_bytes)
            .map_err(|error| error.to_string())
    }

    pub fn dirty(&self) -> bool {
        self.doc.dirty
    }

    pub fn saved(&mut self) {
        self.doc.dirty = false;
    }

    fn presentation(&self) -> Option<&Presentation> {
        self.doc.project_ref().presentation(&self.presentation)
    }

    fn slide_id(&self) -> Option<SlideId> {
        let presentation = self.presentation()?;
        presentation
            .slides
            .get(self.selected)
            .or_else(|| presentation.slides.last())
            .map(|slide| slide.id)
    }

    /// Lays the slides out, on dark sheets when `dark`, and returns how many there are.
    pub fn lay_out(&mut self, dark: bool) -> Result<usize, String> {
        let markup = slides_markup(
            self.doc.project_ref(),
            &self.presentation.0,
            dark,
            self.today,
        )?;
        let pages =
            cardinal_paper::compile(&markup, self.today).map_err(|error| error.to_string())?;
        let count = pages.len();
        self.pages = Some(pages);
        self.selected = self.selected.min(count.saturating_sub(1));
        Ok(count)
    }

    pub fn page(&self, index: usize) -> Option<String> {
        self.pages.as_ref()?.svg(index)
    }

    pub fn page_size(&self, index: usize) -> Option<(f32, f32)> {
        self.pages.as_ref()?.page_size(index)
    }

    pub fn select(&mut self, index: usize) {
        self.commit();
        let count = self.presentation().map_or(0, |p| p.slides.len());
        self.selected = index.min(count.saturating_sub(1));
        self.previewed = None;
        self.cropping = false;
    }

    /// Shows the slide's whole diagram, or starts choosing an area of it (`area`).
    pub fn pick_crop(&mut self, area: bool) -> bool {
        let Some(slide) = self.slide_id() else {
            return false;
        };
        self.cropping = area;
        if area {
            return true;
        }
        self.step(tr!("slides.edit.crop"), |presentation| {
            edit::set_crop(presentation, slide, DiagramCrop::Whole)
        });
        true
    }

    /// Crops the slide's diagram to the area a drag from `(x1, y1)` to `(x2, y2)` chose, in diagram units, unless it
    /// is too small to show anything.
    pub fn crop(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) -> bool {
        let (Some(slide), Some(area)) = (
            self.slide_id(),
            rules::crop_area(Point::new(x1, y1), Point::new(x2, y2)),
        ) else {
            return false;
        };
        self.step(tr!("slides.edit.crop"), |presentation| {
            edit::set_crop(presentation, slide, DiagramCrop::Area(area))
        })
    }

    /// Adds a slide for each frame or group of the slide's diagram after it, and shows the first.
    pub fn add_tour(&mut self) -> bool {
        let Some(model) = self
            .presentation()
            .and_then(|p| p.slides.get(self.selected)?.diagram.as_ref())
            .map(|diagram| diagram.model.clone())
        else {
            return false;
        };
        let Some(diagram) = self.doc.model_diagram(&model).cloned() else {
            return false;
        };
        let at = self.selected + 1;
        let mut added = Vec::new();
        self.step(tr!("slides.edit.tour"), |presentation| {
            added = edit::add_tour(presentation, at, &model, &diagram);
            !added.is_empty()
        });
        let Some(first) = added
            .first()
            .and_then(|id| self.presentation()?.index_of(*id))
        else {
            return false;
        };
        self.select(first);
        true
    }

    /// Reveals the slide's diagram all at once, or one step per layer (`by_layer`). Returns `false` when the diagram
    /// has no layers to reveal by.
    pub fn pick_reveal(&mut self, by_layer: bool) -> bool {
        let Some(slide) = self.slide_id() else {
            return false;
        };
        let steps = if by_layer {
            self.presentation()
                .and_then(|p| p.slide(slide)?.diagram.as_ref().map(|d| d.model.clone()))
                .and_then(|model| self.doc.model_diagram(&model).map(edit::steps_by_layer))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        if by_layer && steps.is_empty() {
            return false;
        }
        self.previewed = None;
        self.step(tr!("slides.edit.reveal"), |presentation| {
            edit::set_steps(presentation, slide, steps)
        });
        true
    }

    /// Previews reveal step `index` on the slide shown, or the whole diagram again when it is the one previewed.
    pub fn preview_step(&mut self, index: usize) {
        self.previewed = (self.previewed != Some(index)).then_some(index);
    }

    /// Runs `change` on the open presentation as one undo step named `label`.
    fn step(&mut self, label: &str, change: impl FnOnce(&mut Presentation) -> bool) -> bool {
        self.commit();
        self.doc.edit_presentation(label, change).unwrap_or(false)
    }

    /// Adds an empty slide of layout `layout` after the one shown, and shows it.
    pub fn add_slide(&mut self, layout: usize) -> bool {
        let Some(layout) = SlideLayout::ALL.get(layout).copied() else {
            return false;
        };
        let at = self
            .presentation()
            .map_or(0, |p| (self.selected + 1).min(p.slides.len()));
        let added = self.step(tr!("slides.edit.add"), |presentation| {
            edit::add_slide(presentation, at, layout);
            true
        });
        if added {
            self.selected = at;
        }
        added
    }

    pub fn duplicate(&mut self) -> bool {
        let Some(slide) = self.slide_id() else {
            return false;
        };
        let done = self.step(tr!("slides.edit.duplicate"), |presentation| {
            edit::duplicate_slide(presentation, slide).is_some()
        });
        if done {
            self.selected += 1;
        }
        done
    }

    /// Removes the slide shown; a presentation keeps at least one slide.
    pub fn remove(&mut self) -> bool {
        let Some(slide) = self.slide_id() else {
            return false;
        };
        if self.presentation().map_or(0, |p| p.slides.len()) < 2 {
            return false;
        }
        let done = self.step(tr!("slides.edit.remove"), |presentation| {
            edit::remove_slide(presentation, slide)
        });
        self.selected = self
            .selected
            .saturating_sub(usize::from(done && self.selected > 0));
        done
    }

    /// Moves the slide shown to position `to` in showing order.
    pub fn move_to(&mut self, to: usize) -> bool {
        let Some(slide) = self.slide_id() else {
            return false;
        };
        if to == self.selected {
            return false;
        }
        let done = self.step(tr!("slides.edit.move"), |presentation| {
            edit::move_slide(presentation, slide, to)
        });
        if done {
            self.selected = to.min(
                self.presentation()
                    .map_or(0, |p| p.slides.len().saturating_sub(1)),
            );
        }
        done
    }

    pub fn set_layout(&mut self, layout: usize) -> bool {
        let (Some(slide), Some(layout)) = (self.slide_id(), SlideLayout::ALL.get(layout).copied())
        else {
            return false;
        };
        let same = self
            .presentation()
            .and_then(|p| p.slide(slide))
            .is_some_and(|s| s.layout == layout);
        !same
            && self.step(tr!("slides.edit.layout"), |presentation| {
                edit::set_layout(presentation, slide, layout)
            })
    }

    pub fn set_transition(&mut self, index: usize) -> bool {
        let (Some(slide), Some(transition)) = (self.slide_id(), TRANSITIONS.get(index).copied())
        else {
            return false;
        };
        self.step(tr!("slides.edit.transition"), |presentation| {
            edit::set_transition(presentation, slide, transition)
        })
    }

    /// Plans the typed duration `text` (`m:ss`, whole minutes, or blank for none); `false` when it reads as neither.
    pub fn set_duration(&mut self, text: &str) -> bool {
        let (Some(slide), Some(seconds)) = (
            self.slide_id(),
            cardinal_core::presentation::navigate::parse_clock(text),
        ) else {
            return false;
        };
        self.step(tr!("slides.edit.duration"), |presentation| {
            edit::set_duration(presentation, slide, seconds)
        })
    }

    /// Shows diagram `model` of the project on the slide, or none when `model` is empty.
    pub fn set_diagram(&mut self, model: &str) -> bool {
        let Some(slide) = self.slide_id() else {
            return false;
        };
        let diagram = (!model.is_empty()).then(|| SlideDiagram {
            model: ModelId(model.to_string()),
            crop: Default::default(),
        });
        self.step(tr!("slides.edit.diagram"), |presentation| {
            edit::set_diagram(presentation, slide, diagram)
        })
    }

    /// Writes `text` as the title (`title`), the notes (`notes`) or a column (`body`, `aside`) of the slide shown.
    /// Typing goes in live; the box's step is taken by [`DeckEditor::commit`] when it is left.
    pub fn write(&mut self, target: &str, text: &str) -> bool {
        let Some(slide) = self.slide_id() else {
            return false;
        };
        if self.writing.is_none() {
            self.writing = self.presentation().cloned();
        }
        self.doc
            .presentation_live(|presentation| match target {
                "title" => edit::set_title_text(presentation, slide, text),
                "notes" => edit::set_notes(presentation, slide, text),
                "body" | "aside" => {
                    let region = if target == "body" {
                        SlideRegion::Body
                    } else {
                        SlideRegion::Aside
                    };
                    edit::edit_blocks(presentation, slide, region, |blocks| {
                        rules::set_column_text(blocks, text)
                    })
                    .unwrap_or(false)
                }
                _ => false,
            })
            .unwrap_or(false)
    }

    /// Takes what was written in a box as one undo step.
    pub fn commit(&mut self) {
        if let Some(before) = self.writing.take() {
            self.doc
                .record_presentation(tr!("slides.edit.text"), before);
        }
    }

    pub fn undo(&mut self) -> bool {
        self.commit();
        self.doc.undo().is_some()
    }

    pub fn redo(&mut self) -> bool {
        self.commit();
        self.doc.redo().is_some()
    }

    /// The name of the presentation and each slide's title, notes and planned time, in showing order.
    pub fn outline(&self) -> (String, Vec<Outline>) {
        let Some(presentation) = self.presentation() else {
            return (String::new(), Vec::new());
        };
        let slides = presentation
            .slides
            .iter()
            .map(|slide| Outline {
                title: slide.title.text.clone(),
                notes: slide.notes.clone(),
                seconds: slide.duration,
            })
            .collect();
        (presentation.name.clone(), slides)
    }

    pub fn state(&self) -> Option<DeckState> {
        let presentation = self.presentation()?;
        let index = self.selected.min(presentation.slides.len().checked_sub(1)?);
        let slide = presentation.slides.get(index)?;
        let project = self.doc.project_ref();
        let placed = place::place(project, presentation, index, "")?;
        let regions = [SlideRegion::Body, SlideRegion::Aside];
        let columns = placed
            .columns
            .iter()
            .zip(regions)
            .map(|(column, region)| Column {
                region: match region {
                    SlideRegion::Body => "body",
                    SlideRegion::Aside => "aside",
                },
                bounds: column.bounds.into(),
                text: rules::column_text(column.blocks),
            })
            .collect();
        let diagrams = rules::shows_diagram(slide.layout).then(|| {
            let mut choices: Vec<Choice> = project
                .models
                .iter()
                .map(|model| Choice {
                    value: model.id.0.clone(),
                    label: format!(
                        "{}  {}",
                        (cardinal_editor::kinds::ui(model.diagram.kind).chip)(),
                        model.diagram.name
                    ),
                })
                .collect();
            choices.push(Choice {
                value: String::new(),
                label: tr!("slides.no_diagram").to_string(),
            });
            let chosen = slide
                .diagram
                .as_ref()
                .map(|d| d.model.0.clone())
                .unwrap_or_default();
            (choices, chosen)
        });
        let linked = slide
            .diagram
            .as_ref()
            .filter(|_| rules::shows_diagram(slide.layout))
            .map(|diagram| Linked {
                crop: usize::from(matches!(diagram.crop, DiagramCrop::Area(_)) || self.cropping),
                found: project.model(&diagram.model).is_some(),
                steps: slide.steps.iter().map(|step| step.name.clone()).collect(),
                step: self.previewed.filter(|step| *step < slide.steps.len()),
                tour: project.model(&diagram.model).and_then(|model| {
                    let stops = edit::tour_stops(&model.diagram);
                    let first = stops.first()?;
                    Some(if cardinal_core::shapes::is_frame(first) {
                        tr_n!("slides.tour.frames", stops.len())
                    } else {
                        tr_n!("slides.tour.groups", stops.len())
                    })
                }),
            });
        Some(DeckState {
            selected: index,
            slides: presentation.slides.len(),
            layouts: SlideLayout::ALL
                .iter()
                .map(|layout| layout.label())
                .collect(),
            layout: SlideLayout::ALL
                .iter()
                .position(|l| *l == slide.layout)
                .unwrap_or(0),
            title: slide.title.text.clone(),
            title_bounds: place::title_region(slide.layout, presentation.props.aspect)
                .map(|(rect, large)| (rect.into(), large)),
            columns,
            notes: slide.notes.clone(),
            duration: rules::duration_label(slide.duration),
            transitions: vec![
                tr!("slides.transition.default"),
                cardinal_core::presentation::Transition::default().label(),
                cardinal_core::presentation::Transition::Cut.label(),
            ],
            transition: rules::transition_index(slide.transition),
            diagrams,
            linked,
            size: presentation.props.aspect.size(),
            dirty: self.doc.dirty,
        })
    }
}

/// A stretch of a text with one look, as the slide draws it.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// A CSS colour, when the stretch has its own.
    pub color: Option<String>,
}

/// One block of a column as the slide draws it. Sizes are slide pixels.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Row {
    pub marker: Option<String>,
    pub indent: f32,
    pub size: f32,
    pub face: &'static str,
    pub semibold: bool,
    pub muted: bool,
    pub italic: bool,
    pub runs: Vec<Run>,
    /// The label and CSS tint of a callout.
    pub callout: Option<(String, String)>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct SheetColumn {
    pub region: &'static str,
    pub bounds: Region,
    pub rows: Vec<Row>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct SheetTitle {
    pub bounds: Region,
    pub runs: Vec<Run>,
    pub large: bool,
    pub size: f32,
}

/// The diagram region: the drawing of the diagram over the area it frames, or the label of a missing or empty one.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct SheetDiagram {
    pub bounds: Region,
    pub svg: Option<String>,
    pub label: String,
    /// What of the diagram the drawing shows, in diagram units.
    pub frame: Option<Region>,
    /// While an area is being chosen: the one chosen so far, drawn dashed over the whole diagram.
    pub area: Option<Region>,
    pub cropping: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct SheetFooter {
    pub bounds: Region,
    pub text: String,
    pub number: String,
}

/// The colours of the slide's content, from its aesthetic; none where the aesthetic is unknown.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct SheetLook {
    pub ink: String,
    pub muted: String,
    pub rule: String,
    pub paper: String,
}

/// A slide drawn as the desktop's slide view draws it, in slide pixels.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Sheet {
    pub width: f32,
    pub height: f32,
    pub title: Option<SheetTitle>,
    pub columns: Vec<SheetColumn>,
    pub diagram: Option<SheetDiagram>,
    pub footer: Option<SheetFooter>,
    pub look: Option<SheetLook>,
    pub small: f32,
    pub rule_gap: f32,
}

fn css(color: cardinal_core::geom::Color) -> String {
    format!(
        "rgba({}, {}, {}, {})",
        color.0,
        color.1,
        color.2,
        f32::from(color.3) / 255.0
    )
}

/// `text` cut into stretches of one look each, as the desktop lays its marks over the words.
fn runs(text: &RichText) -> Vec<Run> {
    let plain = |part: &str| Run {
        text: part.to_string(),
        bold: false,
        italic: false,
        underline: false,
        strike: false,
        color: None,
    };
    let mut spans: Vec<_> = text.spans.iter().collect();
    spans.sort_by_key(|span| span.start);
    let mut end = 0;
    let mut out = Vec::new();
    for span in spans {
        let range = span.start.max(end)..span.end.min(text.text.len());
        let (Some(before), Some(inside)) = (
            text.text.get(end..range.start),
            text.text.get(range.clone()),
        ) else {
            continue;
        };
        if inside.is_empty() {
            continue;
        }
        if !before.is_empty() {
            out.push(plain(before));
        }
        out.push(Run {
            bold: span.bold == Some(true),
            italic: span.italic == Some(true),
            underline: span.underline == Some(true),
            strike: span.strike == Some(true),
            color: span.color.map(css),
            ..plain(inside)
        });
        end = range.end;
    }
    if let Some(rest) = text.text.get(end..).filter(|rest| !rest.is_empty()) {
        out.push(plain(rest));
    }
    out
}

/// A column's blocks as the slide draws them.
fn rows(blocks: &[Block]) -> Vec<Row> {
    let labels = cardinal_paper::labels::callout_labels();
    blocks
        .iter()
        .zip(rules::markers(blocks))
        .map(|(block, marker)| {
            let set = rules::block_look(&block.kind);
            let runs = match block.kind.rich() {
                Some(rich) => runs(rich),
                None => vec![Run {
                    text: block.kind.text().unwrap_or_default().to_string(),
                    bold: false,
                    italic: false,
                    underline: false,
                    strike: false,
                    color: None,
                }],
            };
            let callout = match &block.kind {
                BlockKind::Callout { tone, .. } => {
                    let hue = tone.hue();
                    Some((
                        labels.of(*tone).to_string(),
                        css(cardinal_core::geom::Color(hue.0, hue.1, hue.2, 26)),
                    ))
                }
                _ => None,
            };
            Row {
                marker,
                indent: rules::indent(&block.kind),
                size: set.size / POINTS,
                face: match set.face {
                    rules::Face::Display => "display",
                    rules::Face::Ui => "ui",
                    rules::Face::Mono => "mono",
                },
                semibold: set.semibold,
                muted: set.muted,
                italic: set.italic,
                runs,
                callout,
            }
        })
        .collect()
}

impl DeckEditor {
    /// Slide `index` drawn as the desktop draws it; in the editor (`editor`) a layout's title region shows even when
    /// the title is empty.
    pub fn sheet(&self, index: usize, editor: bool) -> Option<Sheet> {
        let presentation = self.presentation()?;
        let slide = presentation.slides.get(index)?;
        let project = self.doc.project_ref();
        let placed = place::place(project, presentation, index, &date_label(self.today))?;
        let title = match &placed.title {
            Some(title) => Some((title.bounds, title.text.clone(), title.large)),
            None if editor => place::title_region(slide.layout, presentation.props.aspect)
                .map(|(bounds, large)| (bounds, slide.title.clone(), large)),
            None => None,
        };
        let regions = ["body", "aside"];
        let shown = editor
            && index
                == self
                    .selected
                    .min(presentation.slides.len().saturating_sub(1));
        let cropping = shown && self.cropping;
        let hidden = match self.previewed.filter(|_| shown) {
            Some(step) => slide.hidden_at(step),
            None => Hidden::default(),
        };
        let diagram = placed.diagram.as_ref().map(|placed| {
            let (svg, label, frame, area) = match placed.slot {
                DiagramSlot::Shown { model, crop } => {
                    let diagram = self.doc.model_diagram(&model.id).unwrap_or(&model.diagram);
                    let chosen = match crop {
                        DiagramCrop::Area(area) => Some(area),
                        DiagramCrop::Whole => None,
                    };
                    let frame = chosen
                        .filter(|_| !cropping)
                        .unwrap_or_else(|| rules::diagram_frame(diagram));
                    let kept: HashSet<ElementId> = rules::shown_elements(diagram, &hidden)
                        .into_iter()
                        .collect();
                    let faded = cardinal_scene::scene::Paint {
                        highlight: &kept,
                        dim_others: true,
                        keep_ink: true,
                        ..cardinal_scene::scene::Paint::plain(cardinal_scene::Palette::light())
                    };
                    let paint = if hidden.is_empty() {
                        cardinal_scene::scene::Paint::plain(cardinal_scene::Palette::light())
                    } else {
                        faded
                    };
                    (
                        Some(cardinal_scene::svg::svg_painted(
                            diagram,
                            &paint,
                            None,
                            "",
                            "",
                            Some(frame),
                        )),
                        String::new(),
                        Some(frame.into()),
                        chosen.filter(|_| cropping).map(Region::from),
                    )
                }
                DiagramSlot::Missing => (
                    None,
                    tr!("paper.missing_diagram").to_uppercase(),
                    None,
                    None,
                ),
                DiagramSlot::Empty => (None, tr!("paper.empty_diagram").to_uppercase(), None, None),
            };
            SheetDiagram {
                bounds: placed.bounds.into(),
                svg,
                label,
                frame,
                area,
                cropping,
            }
        });
        let look = cardinal_paper::labels::aesthetic_named(&presentation.props.aesthetic).map(
            |aesthetic| SheetLook {
                ink: aesthetic.colors.ink,
                muted: aesthetic.colors.muted,
                rule: aesthetic.colors.rule,
                paper: aesthetic.colors.paper,
            },
        );
        Some(Sheet {
            width: placed.width,
            height: placed.height,
            title: title.map(|(bounds, text, large)| SheetTitle {
                bounds: bounds.into(),
                runs: runs(&text),
                large,
                size: if large { LARGE_TITLE } else { TITLE } / POINTS,
            }),
            columns: placed
                .columns
                .iter()
                .zip(regions)
                .map(|(column, region)| SheetColumn {
                    region,
                    bounds: column.bounds.into(),
                    rows: rows(column.blocks),
                })
                .collect(),
            diagram,
            footer: placed.footer.map(|footer| SheetFooter {
                bounds: footer.bounds.into(),
                text: footer.text.to_uppercase(),
                number: footer.number,
            }),
            look,
            small: SMALL / POINTS,
            rule_gap: RULE_GAP,
        })
    }

    /// Turns `flag` (`bold`, `italic`, `underline`) on over the bytes `start..end` of the title or a column of the
    /// slide shown, or off where all of it has it, as one undo step.
    pub fn mark(&mut self, target: &str, start: usize, end: usize, flag: &str) -> bool {
        let (Some(slide), Some(flag)) = (self.slide_id(), flag_named(flag)) else {
            return false;
        };
        if start >= end {
            return false;
        }
        let on = !self.marked(target, start..end, flag);
        self.step(tr!("slides.edit.style"), |presentation| match target {
            "title" => edit::mark_title(presentation, slide, start..end, Mark::Set(flag, on)),
            _ => region_named(target)
                .and_then(|region| {
                    edit::edit_blocks(presentation, slide, region, |blocks| {
                        rules::toggle_column(blocks, start..end, flag)
                    })
                })
                .unwrap_or(false),
        })
    }

    /// Whether all of the bytes `range` of the title or a column of the slide shown has `flag`.
    fn marked(&self, target: &str, range: std::ops::Range<usize>, flag: Flag) -> bool {
        let Some(slide) = self
            .presentation()
            .and_then(|p| p.slides.get(self.selected))
        else {
            return false;
        };
        match (target, region_named(target)) {
            ("title", _) => slide.title.has(range, flag, false),
            (_, Some(SlideRegion::Body)) => rules::column_has(&slide.body, range, flag),
            (_, Some(SlideRegion::Aside)) => rules::column_has(&slide.aside, range, flag),
            _ => false,
        }
    }

    /// Whether the bytes `start..end` of the title or a column have bold, italic and underline all over.
    pub fn marks(&self, target: &str, start: usize, end: usize) -> [bool; 3] {
        [Flag::Bold, Flag::Italic, Flag::Underline]
            .map(|flag| start < end && self.marked(target, start..end, flag))
    }
}

fn flag_named(name: &str) -> Option<Flag> {
    match name {
        "bold" => Some(Flag::Bold),
        "italic" => Some(Flag::Italic),
        "underline" => Some(Flag::Underline),
        _ => None,
    }
}

fn region_named(name: &str) -> Option<SlideRegion> {
    match name {
        "body" => Some(SlideRegion::Body),
        "aside" => Some(SlideRegion::Aside),
        _ => None,
    }
}

/// A presentation of a `.cardinal` file being edited in the web app.
#[wasm_bindgen]
pub struct Deck(DeckEditor);

#[wasm_bindgen]
impl Deck {
    pub fn open(
        bytes: &[u8],
        presentation: &str,
        year: i32,
        month: u8,
        day: u8,
    ) -> Result<Deck, JsError> {
        DeckEditor::open(bytes, presentation, Date { year, month, day })
            .map(Deck)
            .map_err(|error| JsError::new(&error))
    }

    /// JSON of slide `index` drawn as the desktop draws it (`Sheet`), in the editor when `editor`; `null` past the
    /// last slide.
    pub fn sheet(&self, index: usize, editor: bool) -> Result<String, JsError> {
        json(&self.0.sheet(index, editor))
    }

    pub fn mark(&mut self, target: &str, start: usize, end: usize, flag: &str) -> bool {
        self.0.mark(target, start, end, flag)
    }

    /// Whether bytes `start..end` of `target` are bold, italic and underlined all over.
    pub fn marks(&self, target: &str, start: usize, end: usize) -> Vec<u8> {
        self.0.marks(target, start, end).map(u8::from).to_vec()
    }

    pub fn save(&self) -> Result<Vec<u8>, JsError> {
        self.0.save().map_err(|error| JsError::new(&error))
    }

    pub fn dirty(&self) -> bool {
        self.0.dirty()
    }

    pub fn saved(&mut self) {
        self.0.saved();
    }

    pub fn lay_out(&mut self, dark: bool) -> Result<usize, JsError> {
        self.0.lay_out(dark).map_err(|error| JsError::new(&error))
    }

    pub fn page(&self, index: usize) -> Option<String> {
        self.0.page(index)
    }

    /// The width and height of slide `index`, in points; empty when there is no such slide.
    pub fn page_size(&self, index: usize) -> Vec<f32> {
        self.0
            .page_size(index)
            .map(|(w, h)| vec![w, h])
            .unwrap_or_default()
    }

    /// JSON of what the slide view draws for the slide shown, or `null`.
    pub fn state(&self) -> Result<String, JsError> {
        json(&self.0.state())
    }

    /// JSON `[name, slides]` of what presenter mode reads of each slide.
    pub fn outline(&self) -> Result<String, JsError> {
        json(&self.0.outline())
    }

    pub fn select(&mut self, index: usize) {
        self.0.select(index);
    }

    pub fn add_slide(&mut self, layout: usize) -> bool {
        self.0.add_slide(layout)
    }

    pub fn duplicate(&mut self) -> bool {
        self.0.duplicate()
    }

    pub fn remove(&mut self) -> bool {
        self.0.remove()
    }

    pub fn move_to(&mut self, to: usize) -> bool {
        self.0.move_to(to)
    }

    pub fn set_layout(&mut self, layout: usize) -> bool {
        self.0.set_layout(layout)
    }

    pub fn set_transition(&mut self, index: usize) -> bool {
        self.0.set_transition(index)
    }

    pub fn set_duration(&mut self, text: &str) -> bool {
        self.0.set_duration(text)
    }

    pub fn set_diagram(&mut self, model: &str) -> bool {
        self.0.set_diagram(model)
    }

    pub fn pick_crop(&mut self, area: bool) -> bool {
        self.0.pick_crop(area)
    }

    pub fn crop(&mut self, x1: f32, y1: f32, x2: f32, y2: f32) -> bool {
        self.0.crop(x1, y1, x2, y2)
    }

    pub fn pick_reveal(&mut self, by_layer: bool) -> bool {
        self.0.pick_reveal(by_layer)
    }

    pub fn add_tour(&mut self) -> bool {
        self.0.add_tour()
    }

    pub fn preview_step(&mut self, index: usize) {
        self.0.preview_step(index);
    }

    pub fn write(&mut self, target: &str, text: &str) -> bool {
        self.0.write(target, text)
    }

    pub fn commit(&mut self) {
        self.0.commit();
    }

    pub fn undo(&mut self) -> bool {
        self.0.undo()
    }

    pub fn redo(&mut self) -> bool {
        self.0.redo()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::project::Project;

    const TODAY: Date = Date {
        year: 2027,
        month: 1,
        day: 1,
    };

    fn opened() -> DeckEditor {
        let mut project = Project::new("Aula");
        let id = project.add_presentation("Aula");
        if let Some(presentation) = project.presentation_mut(&id) {
            edit::add_slide(presentation, 0, SlideLayout::Title);
            edit::add_slide(presentation, 1, SlideLayout::TwoColumns);
        }
        let bytes = format::write(&project).unwrap().into_bytes();
        DeckEditor::open(&bytes, &id.0, TODAY).unwrap()
    }

    #[test]
    fn a_slide_added_after_the_one_shown_is_shown_and_undo_takes_it_back() {
        let mut deck = opened();
        assert!(deck.add_slide(1));
        let state = deck.state().unwrap();
        assert_eq!((state.selected, state.slides, state.layout), (1, 3, 1));
        assert!(deck.undo());
        assert_eq!(deck.state().unwrap().slides, 2);
    }

    #[test]
    fn the_last_slide_cannot_be_removed_and_a_moved_slide_stays_shown() {
        let mut deck = opened();
        deck.select(1);
        assert!(deck.move_to(0));
        assert_eq!(deck.state().unwrap().selected, 0);
        assert_eq!(deck.state().unwrap().columns.len(), 2);
        assert!(deck.remove());
        assert!(!deck.remove());
    }

    #[test]
    fn writing_a_column_is_one_step_taken_when_the_box_is_left() {
        let mut deck = opened();
        deck.select(1);
        assert!(deck.write("title", "Plano"));
        assert!(deck.write("body", "Um\nDois"));
        deck.commit();
        let state = deck.state().unwrap();
        assert_eq!(state.title, "Plano");
        assert_eq!(
            state.columns.first().map(|c| c.text.as_str()),
            Some("Um\nDois")
        );
        let body = deck
            .presentation()
            .and_then(|p| p.slides.get(1))
            .map(|s| s.body.len());
        assert_eq!(body, Some(2));
        assert!(deck.undo());
        assert_eq!(deck.state().unwrap().title, "");
        assert!(deck.dirty());
    }

    #[test]
    fn a_duration_is_read_as_a_clock_and_the_layout_of_a_cover_has_a_large_title() {
        let mut deck = opened();
        assert!(deck.set_duration("1:30"));
        assert!(!deck.set_duration("depois"));
        let state = deck.state().unwrap();
        assert_eq!(state.duration, "01:30");
        assert!(state.title_bounds.is_some_and(|(_, large)| large));
        assert!(deck.set_transition(2));
        assert_eq!(deck.state().unwrap().transition, 2);
        assert_eq!(deck.lay_out(false).unwrap(), 2);
        assert!(deck.page(0).is_some_and(|svg| svg.contains("<svg")));
        let (name, slides) = deck.outline();
        assert_eq!(
            (name.as_str(), slides.first().map(|s| s.seconds)),
            ("Aula", Some(90))
        );
    }

    #[test]
    fn a_slide_is_drawn_with_its_title_columns_and_footer_and_a_mark_over_a_column_toggles() {
        let mut deck = opened();
        deck.select(1);
        assert!(deck.write("body", "Um dois\nTrês"));
        deck.commit();
        let sheet = deck.sheet(1, true).unwrap();
        assert!(sheet.title.is_some());
        assert_eq!(sheet.columns.len(), 2);
        assert_eq!(sheet.columns[0].rows.len(), 2);
        assert!(sheet
            .footer
            .is_some_and(|footer| footer.number.contains('2')));
        assert!(sheet.look.is_some());
        assert!(deck.mark("body", 3, 10, "bold"));
        assert_eq!(deck.marks("body", 3, 10), [true, false, false]);
        let runs = &deck.sheet(1, true).unwrap().columns[0].rows[0].runs;
        assert_eq!(
            runs.iter()
                .map(|run| (run.text.as_str(), run.bold))
                .collect::<Vec<_>>(),
            [("Um ", false), ("dois", true)]
        );
        assert!(deck.undo());
        assert_eq!(deck.marks("body", 3, 10), [false, false, false]);
    }

    #[test]
    fn an_area_chosen_by_a_drag_crops_the_diagram_and_whole_shows_all_of_it_again() {
        let mut project = Project::new("Aula");
        let diagram = cardinal_interop::dsl::parse("entity A; entity B;")
            .unwrap()
            .diagram;
        let model = project.add_model(diagram);
        let id = project.add_presentation("Aula");
        if let Some(presentation) = project.presentation_mut(&id) {
            edit::add_slide(presentation, 0, SlideLayout::DiagramTitle);
        }
        let bytes = format::write(&project).unwrap().into_bytes();
        let mut deck = DeckEditor::open(&bytes, &id.0, TODAY).unwrap();
        assert!(deck.set_diagram(&model.0));
        assert!(deck.pick_crop(true));
        assert_eq!(deck.state().unwrap().linked.map(|l| l.crop), Some(1));
        assert!(!deck.crop(0.0, 0.0, 4.0, 4.0));
        assert!(deck.crop(0.0, 0.0, 60.0, 40.0));
        let sheet = deck.sheet(0, true).unwrap();
        let drawn = sheet.diagram.unwrap();
        assert!(drawn.cropping);
        assert_eq!(drawn.area.map(|a| (a.w, a.h)), Some((60.0, 40.0)));
        assert!(deck.pick_crop(false));
        let drawn = deck.sheet(0, true).unwrap().diagram.unwrap();
        assert!(!drawn.cropping && drawn.area.is_none());
        assert_eq!(deck.state().unwrap().linked.map(|l| l.crop), Some(0));
    }

    #[test]
    fn a_diagram_without_layers_cannot_be_revealed_by_layer() {
        let mut project = Project::new("Aula");
        let diagram = cardinal_interop::dsl::parse("entity A;").unwrap().diagram;
        let model = project.add_model(diagram);
        let id = project.add_presentation("Aula");
        if let Some(presentation) = project.presentation_mut(&id) {
            edit::add_slide(presentation, 0, SlideLayout::DiagramTitle);
        }
        let bytes = format::write(&project).unwrap().into_bytes();
        let mut deck = DeckEditor::open(&bytes, &id.0, TODAY).unwrap();
        assert!(deck.set_diagram(&model.0));
        assert!(!deck.pick_reveal(true));
        assert!(deck.pick_reveal(false));
        assert!(deck.state().unwrap().linked.unwrap().steps.is_empty());
    }

    #[test]
    fn a_tour_adds_a_slide_per_frame_of_the_diagram_and_shows_the_first() {
        let text = crate::shell::example_text("Architecture").unwrap();
        let mut project = format::read(&text).unwrap();
        let model = project.models[0].id.clone();
        let id = project.add_presentation("Aula");
        if let Some(presentation) = project.presentation_mut(&id) {
            edit::add_slide(presentation, 0, SlideLayout::DiagramTitle);
        }
        let bytes = format::write(&project).unwrap().into_bytes();
        let mut deck = DeckEditor::open(&bytes, &id.0, TODAY).unwrap();
        assert!(deck.set_diagram(&model.0));
        let before = deck.state().unwrap().slides;
        assert!(deck.state().unwrap().linked.unwrap().tour.is_some());
        assert!(deck.add_tour());
        let state = deck.state().unwrap();
        assert!(state.slides > before);
        assert_eq!(state.selected, 1);
    }
}
