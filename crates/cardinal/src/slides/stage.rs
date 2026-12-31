//! Drawing a slide: the regions `place` gives, in the look of the presentation's aesthetic, with the linked diagram
//! drawn by the canvas renderer. The same drawing serves the thumbnails, the slide being edited and the slide shown
//! in a presentation; only the editor's text and diagram take clicks.

use crate::theme::tokens::{inset, space};
use crate::ui;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use cardinal_core::model::RichText;
use cardinal_core::paper::{Block, BlockKind, CalloutTone};
use cardinal_core::presentation::edit::{self, SlideRegion};
use cardinal_core::presentation::navigate::Hidden;
use cardinal_core::presentation::place::{fit, place, title_region, DiagramSlot};
use cardinal_core::presentation::{DiagramCrop, SlideId, SlideLayout};
use cardinal_core::project::ModelId;
use cardinal_core::{Diagram, ElementId, Rect};
use cardinal_i18n::tr;
use cardinal_paper::slides::{BODY, HEADINGS, LARGE_TITLE, POINTS, RULE_GAP, SMALL, TITLE};
use gpui::{
    canvas, div, prelude::*, px, AnyElement, Context, Div, FontStyle, FontWeight, HighlightStyle,
    MouseButton, Rgba, SharedString, StrikethroughStyle, Styled, StyledText, UnderlineStyle,
};
use gpui_component::input::{Backspace, Enter, Escape, Input};

use super::text::Target;
use crate::render::paint::{self, View};
use crate::render::scene::{self, Paint, Prim};
use crate::theme::{Tokens, DISPLAY_FONT, MONO_FONT, UI_FONT};
use crate::workspace::Workspace;

/// Room kept around the slide in the editor.
const STAGE_PAD: f32 = 28.0;
/// Height kept under the slide for the notes box.
const NOTES_H: f32 = 156.0;
/// Margin around a diagram drawn whole, in diagram units.
const DIAGRAM_MARGIN: f32 = 16.0;

/// Colours of the slide's content, from its aesthetic.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub ink: Rgba,
    pub muted: Rgba,
    pub rule: Rgba,
    pub paper: Rgba,
}

impl Look {
    /// The colours of aesthetic `slug`, or the light theme's where the aesthetic gives none.
    pub fn of(slug: &str) -> Self {
        let light = Tokens::light();
        let aesthetic = crate::paper::aesthetic_named(slug);
        let color = |hex: Option<&String>, fallback: Rgba| {
            hex.and_then(|hex| Rgba::try_from(hex.as_str()).ok())
                .unwrap_or(fallback)
        };
        let colors = aesthetic.as_ref().map(|a| &a.colors);
        Self {
            ink: color(colors.map(|c| &c.ink), light.text),
            muted: color(colors.map(|c| &c.muted), light.text_muted),
            rule: color(colors.map(|c| &c.rule), light.hairline),
            paper: color(colors.map(|c| &c.paper), light.sheet),
        }
    }
}

/// Where a slide is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Thumbnail,
    /// The slide being edited: text takes clicks, the parts of later reveal steps are faded.
    Editor,
    /// A slide of a presentation: the parts of later reveal steps are left out.
    Show,
    /// The presenter's view of the slide on screen: the parts of later reveal steps are faded.
    Presenter,
}

/// A diagram's drawing, in diagram units, and the bounds of all of it.
pub(crate) struct Art {
    prims: Rc<Vec<Prim>>,
    bounds: Rect,
}

/// The drawings of linked diagrams for one revision of one document, by model and by what the reveal hides.
#[derive(Default)]
pub(crate) struct ArtCache {
    stamp: Cell<(u64, u64)>,
    entries: RefCell<HashMap<(ModelId, Vec<ElementId>, bool), Rc<Art>>>,
}

impl ArtCache {
    /// The drawing of `diagram` (model `model` of document revision `stamp`) with `hidden` faded, or left out when
    /// `remove`.
    fn get(
        &self,
        stamp: (u64, u64),
        model: &ModelId,
        diagram: &Diagram,
        hidden: &Hidden,
        remove: bool,
    ) -> Rc<Art> {
        if self.stamp.get() != stamp {
            self.stamp.set(stamp);
            self.entries.borrow_mut().clear();
        }
        let shown = shown_elements(diagram, hidden);
        let key = (
            model.clone(),
            if hidden.is_empty() {
                Vec::new()
            } else {
                shown.clone()
            },
            remove,
        );
        if let Some(art) = self.entries.borrow().get(&key) {
            return art.clone();
        }
        let light = cardinal_scene::Palette::light();
        let whole = scene::build(diagram, &Paint::plain(light));
        let bounds = scene::bounds_of(diagram, &whole).inflate(DIAGRAM_MARGIN);
        let prims = match (hidden.is_empty(), remove) {
            (true, _) => whole,
            (false, true) => scene::build(
                &crate::render::export::part(diagram, &shown),
                &Paint::plain(light),
            ),
            (false, false) => {
                let highlight = shown.iter().copied().collect();
                scene::build(
                    diagram,
                    &Paint {
                        highlight: &highlight,
                        dim_others: true,
                        keep_ink: true,
                        ..Paint::plain(light)
                    },
                )
            }
        };
        let art = Rc::new(Art {
            prims: Rc::new(prims),
            bounds,
        });
        self.entries.borrow_mut().insert(key, art.clone());
        art
    }
}

/// The elements of `diagram` a reveal shows: those `hidden` does not name, without the lines that end on a hidden
/// one.
fn shown_elements(diagram: &Diagram, hidden: &Hidden) -> Vec<ElementId> {
    let hides = |id: Option<ElementId>| {
        id.and_then(|id| diagram.get(id))
            .is_some_and(|element| hidden.hides(element))
    };
    diagram
        .elements
        .iter()
        .filter(|element| !hidden.hides(element))
        .filter(|element| {
            element
                .line()
                .is_none_or(|line| !hides(line.a.element) && !hides(line.line_end.element))
        })
        .map(|element| element.id)
        .collect()
}

/// What a slide's diagram region shows.
pub(crate) enum Slot {
    Shown { art: Rc<Art>, frame: Rect },
    Missing,
    Empty,
}

/// A slide laid out and ready to draw, owning what it shows.
pub(crate) struct SlideView {
    pub width: f32,
    pub height: f32,
    pub index: usize,
    pub slide: SlideId,
    /// The title's region, its text and whether it is the large one. The editor gets the region of an empty title.
    title: Option<(Rect, RichText, bool)>,
    columns: Vec<(Rect, SlideRegion, Vec<Block>)>,
    diagram: Option<(Rect, Slot)>,
    footer: Option<(Rect, String, String)>,
    look: Look,
}

/// The area of a slide's diagram being chosen: where the drag started and where it is now, in diagram units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cropping {
    pub slide: SlideId,
    pub drag: Option<(cardinal_core::Point, cardinal_core::Point)>,
}

/// Scales slide lengths to the screen.
fn at(scale: f32, rect: Rect) -> (gpui::Pixels, gpui::Pixels, gpui::Pixels, gpui::Pixels) {
    (
        px(rect.x * scale),
        px(rect.y * scale),
        px(rect.w * scale),
        px(rect.h * scale),
    )
}

/// A type size in points as screen pixels at `scale`.
fn type_px(points: f32, scale: f32) -> gpui::Pixels {
    px(points / POINTS * scale)
}

/// `text` with its bold, italic, underline, strike and colour stretches.
fn styled(text: &RichText) -> StyledText {
    let mut spans: Vec<_> = text.spans.iter().collect();
    spans.sort_by_key(|span| span.start);
    let mut end = 0;
    let mut runs = Vec::new();
    for span in spans {
        let range = span.start.max(end)..span.end.min(text.text.len());
        if range.is_empty()
            || !text.text.is_char_boundary(range.start)
            || !text.text.is_char_boundary(range.end)
        {
            continue;
        }
        end = range.end;
        let style = HighlightStyle {
            font_weight: span.bold.filter(|on| *on).map(|_| FontWeight::BOLD),
            font_style: span.italic.filter(|on| *on).map(|_| FontStyle::Italic),
            underline: span.underline.filter(|on| *on).map(|_| UnderlineStyle {
                thickness: px(1.0),
                ..Default::default()
            }),
            strikethrough: span.strike.filter(|on| *on).map(|_| StrikethroughStyle {
                thickness: px(1.0),
                ..Default::default()
            }),
            color: span.color.map(|c| {
                Rgba {
                    r: f32::from(c.0) / 255.0,
                    g: f32::from(c.1) / 255.0,
                    b: f32::from(c.2) / 255.0,
                    a: f32::from(c.3) / 255.0,
                }
                .into()
            }),
            ..Default::default()
        };
        runs.push((range, style));
    }
    StyledText::new(SharedString::from(text.text.clone())).with_highlights(runs)
}

/// `content` in the tint of `tone`, under its label.
fn callout(tone: CalloutTone, content: AnyElement, scale: f32) -> AnyElement {
    let labels = crate::paper::callout_labels();
    let hue = crate::render::rgba(tone.hue());
    div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(4.0 * scale))
        .p(px(10.0 * scale))
        .bg(Rgba { a: 0.1, ..hue })
        .child(
            div()
                .text_size(type_px(SMALL, scale))
                .font_weight(FontWeight::BOLD)
                .child(SharedString::from(labels.of(tone).to_string())),
        )
        .child(div().flex().child(content))
        .into_any_element()
}

/// Type size, family, weight and colour of a block.
fn block_type(kind: &BlockKind, look: &Look) -> (f32, &'static str, FontWeight, Rgba) {
    match kind {
        BlockKind::Heading { level, .. } => (
            HEADINGS
                .get(usize::from(level.saturating_sub(1)))
                .copied()
                .unwrap_or(BODY),
            DISPLAY_FONT,
            FontWeight::SEMIBOLD,
            look.ink,
        ),
        BlockKind::Quote { .. } => (HEADINGS[2], UI_FONT, FontWeight::NORMAL, look.muted),
        BlockKind::Code { .. } => (SMALL + 2.0, MONO_FONT, FontWeight::NORMAL, look.ink),
        _ => (BODY, UI_FONT, FontWeight::NORMAL, look.ink),
    }
}

impl Workspace {
    /// Slide `index` of the open presentation, laid out for `mode`. In the editor the reveal step `step` is
    /// previewed; in a presentation the parts of the steps after `step` are left out.
    pub(crate) fn slide_view(
        &self,
        index: usize,
        mode: Mode,
        step: Option<usize>,
    ) -> Option<SlideView> {
        let doc = self.doc()?;
        let presentation = doc.presentation()?;
        let slide = presentation.slides.get(index)?;
        let placed = place(
            doc.project_ref(),
            presentation,
            index,
            &crate::paper::today_label(),
        )?;
        let hidden = match (mode, step) {
            (Mode::Thumbnail, _) | (Mode::Editor, None) => Hidden::default(),
            (Mode::Editor | Mode::Show | Mode::Presenter, Some(step)) => slide.hidden_at(step),
            (Mode::Show | Mode::Presenter, None) => slide.hidden_at(0),
        };
        let cropping =
            mode == Mode::Editor && self.slides.cropping.is_some_and(|c| c.slide == slide.id);
        let diagram = placed.diagram.as_ref().map(|region| {
            let slot = match region.slot {
                DiagramSlot::Shown { model, crop } => {
                    let diagram = doc.model_diagram(&model.id).unwrap_or(&model.diagram);
                    let art = self.slides.art.get(
                        (doc.id, doc.rev),
                        &model.id,
                        diagram,
                        &hidden,
                        mode == Mode::Show,
                    );
                    let frame = match crop {
                        DiagramCrop::Area(area) if !cropping => area,
                        _ => art.bounds,
                    };
                    Slot::Shown { art, frame }
                }
                DiagramSlot::Missing => Slot::Missing,
                DiagramSlot::Empty => Slot::Empty,
            };
            (region.bounds, slot)
        });
        let title = match (&placed.title, mode) {
            (Some(title), _) => Some((title.bounds, title.text.clone(), title.large)),
            (None, Mode::Editor) => title_region(slide.layout, presentation.props.aspect)
                .map(|(bounds, large)| (bounds, slide.title.clone(), large)),
            (None, _) => None,
        };
        let regions = [SlideRegion::Body, SlideRegion::Aside];
        Some(SlideView {
            width: placed.width,
            height: placed.height,
            index,
            slide: slide.id,
            title,
            columns: placed
                .columns
                .iter()
                .zip(regions)
                .map(|(column, region)| (column.bounds, region, column.blocks.to_vec()))
                .collect(),
            diagram,
            footer: placed
                .footer
                .map(|footer| (footer.bounds, footer.text, footer.number)),
            look: Look::of(&presentation.props.aesthetic),
        })
    }

    /// Draws `view` at `scale` screen pixels per slide pixel.
    pub(crate) fn render_slide_view(
        &self,
        view: SlideView,
        scale: f32,
        mode: Mode,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Div {
        let look = view.look;
        let editing = (mode == Mode::Editor)
            .then(|| self.writing_target())
            .flatten();
        let mut sheet = div()
            .relative()
            .flex_none()
            .w(px(view.width * scale))
            .h(px(view.height * scale))
            .bg(look.paper)
            .overflow_hidden();
        if let Some((bounds, text, large)) = view.title {
            sheet = sheet
                .children(self.render_title(bounds, &text, large, scale, mode, editing, &look, cx));
        }
        for (bounds, region, blocks) in view.columns {
            sheet = sheet.child(
                self.render_column(bounds, region, &blocks, scale, mode, editing, &look, cx),
            );
        }
        if let Some((bounds, slot)) = view.diagram {
            sheet = sheet.child(
                self.render_diagram_slot(bounds, slot, view.slide, scale, mode, &look, tokens, cx),
            );
        }
        if let Some((bounds, text, number)) = view.footer {
            let (x, y, w, h) = at(scale, bounds);
            sheet = sheet.child(
                div()
                    .absolute()
                    .left(x)
                    .top(y)
                    .w(w)
                    .h(h)
                    .border_t_1()
                    .border_color(look.rule)
                    .pt(px(6.0 * scale))
                    .flex()
                    .justify_between()
                    .font_family(MONO_FONT)
                    .text_size(type_px(SMALL, scale))
                    .text_color(look.muted)
                    .child(SharedString::from(text.to_uppercase()))
                    .child(SharedString::from(number)),
            );
        }
        sheet
    }

    #[allow(clippy::too_many_arguments)]
    fn render_title(
        &self,
        bounds: Rect,
        text: &RichText,
        large: bool,
        scale: f32,
        mode: Mode,
        editing: Option<Target>,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let (x, y, w, h) = at(scale, bounds);
        let (size, family) = if large {
            (LARGE_TITLE, DISPLAY_FONT)
        } else {
            (TITLE, DISPLAY_FONT)
        };
        let size = type_px(size, scale);
        let content: AnyElement = match (editing, text.text.trim().is_empty()) {
            (Some(Target::Title), _) => crate::workspace::actions::shield_canvas_keys(div())
                .w_full()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    Input::new(&self.slides.title_input)
                        .appearance(false)
                        .h(size * 1.4)
                        .aria_label(tr!("slides.title")),
                )
                .into_any_element(),
            (_, true) => div()
                .text_color(look.muted)
                .child(tr!("slides.title"))
                .into_any_element(),
            (_, false) => styled(text).into_any_element(),
        };
        let mut title = div()
            .id("slide-title")
            .absolute()
            .left(x)
            .top(y)
            .w(w)
            .h(h)
            .flex()
            .flex_col()
            .justify_end()
            .font_family(family)
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(size)
            .line_height(size * 1.15)
            .text_color(look.ink)
            .child(content);
        if mode == Mode::Editor && editing != Some(Target::Title) {
            title = title.cursor_text().on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.slides_write(Target::Title, None, window, cx);
                }),
            );
        }
        let mut parts = vec![title.into_any_element()];
        if large {
            for rule_y in [bounds.y, bounds.bottom() + RULE_GAP] {
                parts.push(
                    div()
                        .absolute()
                        .left(x)
                        .top(px(rule_y * scale))
                        .w(w)
                        .h(px(1.0))
                        .bg(look.rule)
                        .into_any_element(),
                );
            }
        }
        parts
    }

    #[allow(clippy::too_many_arguments)]
    fn render_column(
        &self,
        bounds: Rect,
        region: SlideRegion,
        blocks: &[Block],
        scale: f32,
        mode: Mode,
        editing: Option<Target>,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (x, y, w, h) = at(scale, bounds);
        let mut number = 0;
        let mut rows: Vec<AnyElement> = Vec::new();
        for block in blocks {
            number = match &block.kind {
                BlockKind::ListItem { ordered: true, .. } => number + 1,
                _ => 0,
            };
            let (size, family, weight, color) = block_type(&block.kind, look);
            let size = type_px(size, scale);
            let marker = match &block.kind {
                BlockKind::ListItem { ordered: true, .. } => Some(format!("{number}.")),
                BlockKind::ListItem { .. } => Some("–".to_string()),
                _ => None,
            };
            let indent = match &block.kind {
                BlockKind::ListItem { level, .. } => f32::from(*level) * 24.0 * scale,
                _ => 0.0,
            };
            let target = Target::Block(region, block.id);
            let content: AnyElement = if editing == Some(target) {
                crate::workspace::actions::shield_canvas_keys(div())
                    .flex_1()
                    .min_w(px(0.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .capture_action(cx.listener(|this, action: &Enter, window, cx| {
                        if !action.shift && this.slides_enter(window, cx) {
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|this, _: &Backspace, window, cx| {
                        let at_start = this.slides.block_input.read(cx).cursor() == 0;
                        if at_start && this.slides_backspace(window, cx) {
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                        this.slides.focus.focus(window, cx);
                        this.slides_commit(cx);
                        cx.stop_propagation();
                    }))
                    .child(
                        ui::inline_textarea(&self.slides.block_input)
                            .aria_label(tr!("paper.block_editor")),
                    )
                    .into_any_element()
            } else {
                match block.kind.rich() {
                    Some(rich) => div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(styled(rich))
                        .into_any_element(),
                    None => div()
                        .flex_1()
                        .child(SharedString::from(
                            block.kind.text().unwrap_or_default().to_string(),
                        ))
                        .into_any_element(),
                }
            };
            let content = match &block.kind {
                BlockKind::Callout { tone, .. } => callout(*tone, content, scale),
                _ => content,
            };
            let mut row = div()
                .id(SharedString::from(format!("slide-block-{}", block.id.0)))
                .flex()
                .gap(px(10.0 * scale))
                .pl(px(indent))
                .font_family(family)
                .font_weight(weight)
                .text_size(size)
                .line_height(size * 1.35)
                .text_color(color)
                .when(matches!(block.kind, BlockKind::Quote { .. }), |row| {
                    row.italic()
                })
                .children(marker.map(|m| div().flex_none().child(SharedString::from(m))))
                .child(content);
            if mode == Mode::Editor && editing != Some(target) && block.kind.is_text() {
                row = row.cursor_text().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.slides_write(target, None, window, cx);
                    }),
                );
            }
            rows.push(row.into_any_element());
        }
        let empty = blocks.is_empty();
        let mut column = div()
            .id(SharedString::from(format!("slide-column-{region:?}")))
            .absolute()
            .left(x)
            .top(y)
            .w(w)
            .h(h)
            .flex()
            .flex_col()
            .gap(px(BODY / POINTS * 0.5 * scale))
            .overflow_hidden()
            .children(rows);
        if mode == Mode::Editor {
            column = column
                .when(empty, |column| {
                    column
                        .font_family(UI_FONT)
                        .text_size(type_px(BODY, scale))
                        .text_color(look.muted)
                        .child(tr!("slides.text"))
                })
                .cursor_text()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.slides_write_region(region, window, cx);
                    }),
                );
        }
        column.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_diagram_slot(
        &self,
        bounds: Rect,
        slot: Slot,
        slide: SlideId,
        scale: f32,
        mode: Mode,
        look: &Look,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (x, y, w, h) = at(scale, bounds);
        let area = div().absolute().left(x).top(y).w(w).h(h);
        let (art, frame) = match slot {
            Slot::Shown { art, frame } => (art, frame),
            Slot::Missing | Slot::Empty => {
                let label = match slot {
                    Slot::Missing => tr!("paper.missing_diagram"),
                    _ => tr!("paper.empty_diagram"),
                };
                return area
                    .border_1()
                    .border_dashed()
                    .border_color(look.rule)
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family(MONO_FONT)
                    .text_size(type_px(SMALL, scale))
                    .text_color(look.muted)
                    .child(SharedString::from(label.to_uppercase()))
                    .into_any_element();
            }
        };
        let fitted = fit(frame, Rect::new(0.0, 0.0, bounds.w, bounds.h));
        let zoom = fitted.w / frame.w.max(1.0) * scale;
        let (left, top) = (
            fitted.x * scale - frame.x * zoom,
            fitted.y * scale - frame.y * zoom,
        );
        let prims = art.prims.clone();
        let drawing = canvas(
            |_, _, _| {},
            move |area, _, window, cx| {
                let view = View {
                    ox: f32::from(area.origin.x) + left,
                    oy: f32::from(area.origin.y) + top,
                    zoom,
                };
                window.with_content_mask(Some(gpui::ContentMask { bounds: area }), |window| {
                    paint::paint(&prims, &view, window, cx)
                });
            },
        )
        .absolute()
        .size_full();
        let cropping = self
            .slides
            .cropping
            .filter(|c| mode == Mode::Editor && c.slide == slide);
        let Some(cropping) = cropping else {
            return area.child(drawing).into_any_element();
        };
        let chosen = cropping
            .drag
            .map(|(from, to)| Rect::from_points(from, to))
            .or_else(|| self.slide_crop(slide));
        let to_diagram = move |position: gpui::Point<gpui::Pixels>,
                               origin: gpui::Point<gpui::Pixels>| {
            cardinal_core::Point::new(
                (f32::from(position.x - origin.x) - left) / zoom,
                (f32::from(position.y - origin.y) - top) / zoom,
            )
        };
        let origin = Rc::new(Cell::new(gpui::Point::default()));
        let (down_origin, move_origin) = (origin.clone(), origin.clone());
        area.id("slide-crop")
            .cursor_crosshair()
            .child(
                canvas(move |area, _, _| origin.set(area.origin), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(drawing)
            .children(chosen.map(|rect| {
                div()
                    .absolute()
                    .left(px(left + rect.x * zoom))
                    .top(px(top + rect.y * zoom))
                    .w(px(rect.w * zoom))
                    .h(px(rect.h * zoom))
                    .border_1()
                    .border_dashed()
                    .border_color(tokens.accent)
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let start = to_diagram(event.position, down_origin.get());
                    if let Some(cropping) = &mut this.slides.cropping {
                        cropping.drag = Some((start, start));
                    }
                    cx.notify();
                }),
            )
            .on_mouse_move(
                cx.listener(move |this, event: &gpui::MouseMoveEvent, _, cx| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        return;
                    }
                    let now = to_diagram(event.position, move_origin.get());
                    if let Some((_, to)) =
                        this.slides.cropping.as_mut().and_then(|c| c.drag.as_mut())
                    {
                        *to = now;
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.finish_crop(cx)),
            )
            .into_any_element()
    }

    /// The area slide `slide` crops its diagram to, when it crops one.
    fn slide_crop(&self, slide: SlideId) -> Option<Rect> {
        match self.presentation()?.slide(slide)?.diagram.as_ref()?.crop {
            DiagramCrop::Area(area) => Some(area),
            DiagramCrop::Whole => None,
        }
    }

    /// Ends the drag that chooses the area of the slide's diagram and keeps the area, unless it is too small to
    /// show anything.
    fn finish_crop(&mut self, cx: &mut Context<Self>) {
        let Some(cropping) = self.slides.cropping.as_mut() else {
            return;
        };
        let (slide, drag) = (cropping.slide, cropping.drag.take());
        let Some((from, to)) = drag else { return };
        let area = Rect::from_points(from, to);
        if area.w >= 8.0 && area.h >= 8.0 {
            self.slides_step(tr!("slides.edit.crop"), |presentation| {
                edit::set_crop(presentation, slide, DiagramCrop::Area(area))
            });
        }
        cx.notify();
    }

    /// The scale that fits the slide and its notes in the stage measured in the last frame.
    fn stage_scale(&self, width: f32, height: f32) -> f32 {
        let size = self.slides.stage_size.get();
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        if w <= 0.0 || h <= 0.0 {
            return 0.5;
        }
        ((w - 2.0 * STAGE_PAD) / width)
            .min((h - 2.0 * STAGE_PAD - NOTES_H) / height)
            .clamp(0.1, 2.0)
    }

    /// The zoom of the slide in the editor, as a fraction of 100%.
    pub(crate) fn stage_zoom(&self) -> f32 {
        let (width, height) = self
            .presentation()
            .map_or((1280.0, 720.0), |p| p.props.aspect.size());
        self.stage_scale(width, height)
    }

    /// The slide shown large at fit zoom, and the box of its notes under it.
    pub(crate) fn render_stage(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let size = self.slides.stage_size.clone();
        let measure = canvas(
            move |area, window, _| {
                if size.get() != area.size {
                    size.set(area.size);
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let stage = div()
            .id("slides-stage")
            .relative()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .bg(tokens.recessed)
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.slides_commit(cx);
                    this.slides.focus.focus(window, cx);
                }),
            )
            .child(measure);
        let view = self
            .slide_index()
            .and_then(|index| self.slide_view(index, Mode::Editor, self.slides.step));
        let Some(view) = view else {
            return stage.into_any_element();
        };
        let scale = self.stage_scale(view.width, view.height);
        let width = view.width * scale;
        let number = view.index + 1;
        let sheet = self
            .render_slide_view(view, scale, Mode::Editor, tokens, cx)
            .shadow(vec![crate::paper::ring(tokens.hairline, 1.0)]);
        let notes = div()
            .id("slide-notes")
            .w(px(width))
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(tr!("slides.notes_of", n = number))),
            )
            .child(
                div()
                    .p(px(inset::PANEL))
                    .rounded(ui::radius(ui::Component::ListRow))
                    .bg(tokens.panel)
                    .border_1()
                    .border_color(tokens.hairline)
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .child(
                        ui::inline_textarea(&self.slides.notes_input)
                            .aria_label(tr!("slides.notes")),
                    ),
            );
        stage
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(space::GROUPS))
                    .p(px(STAGE_PAD))
                    .child(sheet)
                    .child(notes),
            )
            .into_any_element()
    }

    /// Whether the layout of the slide shown has a region for a diagram.
    pub(crate) fn layout_shows_diagram(layout: SlideLayout) -> bool {
        matches!(
            layout,
            SlideLayout::DiagramTitle | SlideLayout::TwoColumns | SlideLayout::Blank
        )
    }
}
