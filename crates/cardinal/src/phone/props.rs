//! The sheet of properties of the selection over the canvas: text, fill, outline, type size, alignment, place and
//! size. Every change lands at once; there is nothing to apply.

use cardinal_core::extra::StrokeStyle;
use cardinal_core::{layout, Color, Element, ElementId, TextAlign};
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, ClickEvent, Context, Entity, FontWeight, SharedString,
    Subscription, TouchPhase, Window,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use gpui_kit_assets::IconName;
use web_time::Instant;

use super::board::{Board, Edited};
use super::home::touch_icon;
use super::sheet::{self, Glide, Grasp};
use crate::inspector::colors::{swatch, Slot};
use crate::text_style::{alignable, font_size, step_font_size};
use crate::theme::tokens::{optical, space, Control, Region, TextRole};
use crate::ui::{self, ButtonSize, ButtonVariant};

/// The outline widths offered, in diagram units.
const WIDTHS: [f32; 4] = [1.0, 1.5, 2.0, 3.0];

/// The side of a color swatch, small enough for the theme default and eight colors across a phone.
const SWATCH: f32 = 28.0;

/// The smallest side a shape can be given, as on the desktop canvas.
const LEAST_SIDE: f32 = 14.0;

/// A release faster than this, in pixels per millisecond, skips to the end it heads for: closed downward, the whole
/// height upward (Vaul's snap points).
const SKIP: f32 = 2.0;

/// The share of the window's height under which a fling goes to the next height instead of the nearest one (Vaul's
/// snap points).
const SHORT_PULL: f32 = 0.4;

/// One of the numeric fields of place and size.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Measure {
    X,
    Y,
    Width,
    Height,
}

impl Measure {
    const ALL: [Measure; 4] = [Measure::X, Measure::Y, Measure::Width, Measure::Height];

    fn of(self, element: &Element) -> f32 {
        let bounds = element.bounds;
        match self {
            Measure::X => bounds.x,
            Measure::Y => bounds.y,
            Measure::Width => bounds.w,
            Measure::Height => bounds.h,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Measure::X => tr!("phone.x"),
            Measure::Y => tr!("phone.y"),
            Measure::Width => tr!("phone.w"),
            Measure::Height => tr!("phone.h"),
        }
    }
}

/// A hold on the sheet.
#[derive(Clone, Copy)]
struct Pulled {
    from: f32,
    started: Instant,
    /// How far the hold moved down; negative is up.
    moved: f32,
    /// How far under its resting height the sheet was when it was taken, which is not 0 while it glides.
    short: f32,
}

/// The open sheet: its fields, and the selection they were filled from.
pub(super) struct Props {
    /// Whether the sheet takes the whole height instead of the bottom half.
    full: bool,
    /// The hold of the finger or the pointer pulling the sheet.
    pulled: Option<Pulled>,
    grasp: Grasp,
    /// The window's height and top inset when the sheet was last drawn.
    room: std::cell::Cell<(f32, f32)>,
    /// The selection and height the canvas was last moved for, so the selection stays above the sheet.
    cleared_for: Option<(Vec<ElementId>, bool)>,
    /// Where the canvas stood before the sheet moved it for this selection, so a lower sheet can give it back.
    resting_oy: Option<f32>,
    /// The height gliding to the sheet's target since it last changed, and the height last drawn to glide from.
    glide: Glide,
    shown: std::cell::Cell<f32>,
    /// The departure under way, by number, so a close that ends after the sheet opened again does nothing.
    leaving: Option<u64>,
    departures: u64,
    filled_for: Vec<ElementId>,
    text: Entity<TextareaState>,
    measures: Vec<(Measure, Entity<InputState>)>,
    _subscriptions: Vec<Subscription>,
}

/// `text` as a number, taking a comma as the decimal mark as Portuguese, Spanish and Italian write it.
fn parse_number(text: &str) -> Option<f32> {
    text.trim()
        .replace(',', ".")
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}

/// `v` without trailing zeros, with the decimal mark of the language.
fn show_number(v: f32) -> String {
    let text = format!("{}", (v * 10.0).round() / 10.0);
    if cardinal_i18n::language() == "en" {
        text
    } else {
        text.replace('.', ",")
    }
}

/// Where a released sheet goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rest {
    Closed,
    Half,
    Full,
}

/// The heights the sheet rests at in a window `viewport` tall under a top inset `top`: the bottom half, and all but a
/// gap at the top.
fn rests(viewport: f32, top: f32) -> [f32; 2] {
    [viewport * 0.5, viewport - top - space::GROUPS]
}

/// Where a sheet resting at `full` height or half goes when it is let go at `height`, after moving `moved` pixels down
/// at `velocity` pixels per millisecond in a window `viewport` tall, by the rules of Vaul's snap points: a very fast
/// release goes all the way, a short fling to the next height, and anything else to the nearest height.
fn settle(
    full: bool,
    height: f32,
    moved: f32,
    velocity: f32,
    viewport: f32,
    [half, tall]: [f32; 2],
) -> Rest {
    let down = moved > 0.0;
    if velocity.abs() > SKIP {
        return if down { Rest::Closed } else { Rest::Full };
    }
    if velocity.abs() > sheet::FLING && moved.abs() < viewport * SHORT_PULL {
        return match (down, full) {
            (true, false) => Rest::Closed,
            (true, true) => Rest::Half,
            (false, _) => Rest::Full,
        };
    }
    if (height - half).abs() < (height - tall).abs() {
        Rest::Half
    } else {
        Rest::Full
    }
}

impl Board {
    /// Opens the sheet on the selection.
    pub(super) fn open_props(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.doc.selection.is_empty() {
            return;
        }
        self.shapes_open = false;
        let text = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 4));
        let mut subscriptions = vec![cx.subscribe_in(
            &text,
            window,
            |this: &mut Board, state, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let value = state.read(cx).value().to_string();
                    this.retext(value, cx);
                }
            },
        )];
        let mut measures = Vec::new();
        for measure in Measure::ALL {
            let input = cx.new(|cx| InputState::new(window, cx));
            subscriptions.push(cx.subscribe_in(
                &input,
                window,
                move |this: &mut Board, state, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        let value = state.read(cx).value().to_string();
                        this.measure(measure, &value, cx);
                    }
                },
            ));
            measures.push((measure, input));
        }
        self.props = Some(Props {
            full: false,
            pulled: None,
            grasp: Grasp::new(),
            room: std::cell::Cell::new((0.0, 0.0)),
            cleared_for: None,
            resting_oy: None,
            glide: Glide::new(0.0, ui::motion::now(cx), cx.reduce_motion()),
            shown: std::cell::Cell::new(0.0),
            leaving: None,
            departures: 0,
            filled_for: Vec::new(),
            text,
            measures,
            _subscriptions: subscriptions,
        });
        self.fill_props(window, cx);
        cx.notify();
    }

    /// Puts the selection's text, place and size in the fields when the selection is not the one they show.
    pub(super) fn fill_props(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(props) = &mut self.props else {
            return;
        };
        if self.doc.selection.is_empty() {
            self.props = None;
            return;
        }
        if props.filled_for == self.doc.selection {
            return;
        }
        props.filled_for = self.doc.selection.clone();
        let first = self
            .doc
            .selection
            .first()
            .and_then(|id| self.doc.diagram.get(*id));
        let text = first.map(|e| e.text.clone()).unwrap_or_default();
        props
            .text
            .update(cx, |state, cx| state.set_value(text, window, cx));
        for (measure, input) in &props.measures {
            let shown = first
                .map(|e| show_number(measure.of(e)))
                .unwrap_or_default();
            input.update(cx, |state, cx| state.set_value(shown, window, cx));
        }
    }

    /// The sheet's height in a window `viewport` tall under a top inset `top`: the height it rests at, less how far
    /// it is pulled.
    fn props_height(props: &Props, viewport: f32, top: f32) -> f32 {
        let [half, full] = rests(viewport, top);
        let rest = if props.full { full } else { half };
        let pull = props.pulled.map_or(0.0, |hold| hold.short + hold.moved);
        (rest - pull).clamp(0.0, full.max(0.0))
    }

    /// Takes, pulls or lets go of the sheet at height `y` in the window. A release sends it where [`settle`] says.
    fn pull_props(&mut self, phase: TouchPhase, y: f32, cx: &mut Context<Self>) {
        let (now, reduced) = (ui::motion::now(cx), cx.reduce_motion());
        let Some(props) = self.props.as_mut().filter(|props| props.leaving.is_none()) else {
            return;
        };
        let (viewport, top) = props.room.get();
        match phase {
            TouchPhase::Started => {
                props.pulled = None;
                props.pulled = Some(Pulled {
                    from: y,
                    started: now,
                    moved: 0.0,
                    short: Self::props_height(props, viewport, top) - props.shown.get(),
                });
            }
            TouchPhase::Moved => {
                let Some(hold) = &mut props.pulled else {
                    return;
                };
                hold.moved = y - hold.from;
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let Some(hold) = &mut props.pulled else {
                    return;
                };
                hold.moved = y - hold.from;
                let hold = *hold;
                let height = Self::props_height(props, viewport, top);
                props.pulled = None;
                if hold.moved == 0.0 && hold.short == 0.0 {
                    return;
                }
                props.glide = Glide::new(props.shown.get(), now, reduced);
                if hold.moved != 0.0 {
                    let held = now.saturating_duration_since(hold.started);
                    let velocity = sheet::velocity(hold.moved, held);
                    let heights = rests(viewport, top);
                    match settle(props.full, height, hold.moved, velocity, viewport, heights) {
                        Rest::Closed => {
                            self.close_props(cx);
                            return;
                        }
                        Rest::Half => props.full = false,
                        Rest::Full => props.full = true,
                    }
                }
            }
        }
        cx.notify();
    }

    /// Lowers the sheet of properties, and drops it once it is down.
    pub(super) fn close_props(&mut self, cx: &mut Context<Self>) {
        let (now, reduced) = (ui::motion::now(cx), cx.reduce_motion());
        let Some(props) = self.props.as_mut().filter(|props| props.leaving.is_none()) else {
            return;
        };
        props.pulled = None;
        props.glide = Glide::new(props.shown.get(), now, reduced);
        props.departures += 1;
        let number = props.departures;
        props.leaving = Some(number);
        sheet::after_close(
            props.glide.duration(),
            move |this: &Self| {
                this.props
                    .as_ref()
                    .is_some_and(|props| props.leaving == Some(number))
            },
            |this, cx| {
                this.props = None;
                cx.notify();
            },
            cx,
        );
        cx.notify();
    }

    /// Moves the canvas up so the selection shows above the sheet when the selection or the sheet's height changed,
    /// starting from where the canvas stood before the sheet moved it, and without pushing the selection's top off
    /// the canvas.
    pub(super) fn clear_props(&mut self, window: &Window) {
        let Some(props) = &self.props else {
            return;
        };
        let now = (self.doc.selection.clone(), props.full);
        if props.pulled.is_some() || props.cleared_for.as_ref() == Some(&now) {
            return;
        }
        let viewport = f32::from(window.viewport_size().height);
        let top = f32::from(window.insets().effective().top);
        let height = Self::props_height(props, viewport, top);
        let same_selection = props
            .cleared_for
            .as_ref()
            .is_some_and(|(selection, _)| *selection == now.0);
        if let Some(props) = &mut self.props {
            match props.resting_oy.filter(|_| same_selection) {
                Some(resting) => self.doc.oy = resting,
                None => props.resting_oy = Some(self.doc.oy),
            }
            props.cleared_for = Some(now);
        }
        let Some(rect) = layout::guides::selection_bounds(&self.doc.diagram, &self.doc.selection)
        else {
            return;
        };
        let origin = f32::from(self.bounds.get().origin.y);
        let sheet_top = viewport - height - origin - space::ROWS;
        let (top, bottom) = (
            self.doc.oy + rect.y * self.doc.zoom,
            self.doc.oy + (rect.y + rect.h) * self.doc.zoom,
        );
        let shift = (bottom - sheet_top).min(top - space::ROWS);
        if shift > 0.0 {
            self.doc.oy -= shift;
        }
    }

    /// The one selected element, when only one is.
    fn only(&self) -> Option<&Element> {
        match self.doc.selection.as_slice() {
            [only] => self.doc.diagram.get(*only),
            _ => None,
        }
    }

    /// Gives the one selected element `text`, typing into the same undo step.
    fn retext(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(id) = self.only().filter(|e| e.text != text).map(|e| e.id) else {
            return;
        };
        self.doc.edit_coalesced(
            &format!("phone-text-{}", id.0),
            tr!("canvas.edit.write_text"),
            |diagram| {
                if let Some(element) = diagram.get_mut(id) {
                    element.set_text(text);
                }
            },
        );
        cx.emit(Edited);
        cx.notify();
    }

    /// Moves or sizes the one selected shape from a typed number, typing into the same undo step.
    pub(super) fn measure(&mut self, measure: Measure, text: &str, cx: &mut Context<Self>) {
        let Some(v) = parse_number(text) else {
            return;
        };
        let Some(element) = self.only().filter(|e| e.line().is_none()) else {
            return;
        };
        let (id, now) = (element.id, measure.of(element));
        let v = match measure {
            Measure::Width | Measure::Height => v.max(LEAST_SIDE),
            Measure::X | Measure::Y => v,
        };
        if (v - now).abs() < 0.05 {
            return;
        }
        let label = match measure {
            Measure::X | Measure::Y => tr!("canvas.edit.move_element"),
            Measure::Width | Measure::Height => tr!("canvas.edit.resize"),
        };
        self.doc.edit_coalesced(
            &format!("phone-measure-{}", id.0),
            label,
            |diagram| match measure {
                Measure::X => layout::move_elements(diagram, &[id], v - now, 0.0),
                Measure::Y => layout::move_elements(diagram, &[id], 0.0, v - now),
                Measure::Width | Measure::Height => {
                    if let Some(element) = diagram.get_mut(id) {
                        match measure {
                            Measure::Width => element.bounds.w = v,
                            _ => element.bounds.h = v,
                        }
                    }
                }
            },
        );
        cx.emit(Edited);
        cx.notify();
    }

    /// Runs `change` on every selected element as one undo step named `label`.
    pub(super) fn restyle(
        &mut self,
        label: &str,
        cx: &mut Context<Self>,
        change: impl Fn(&mut Element),
    ) {
        let ids = self.doc.selection.clone();
        if ids.is_empty() {
            return;
        }
        self.doc.edit(label, |diagram| {
            for id in &ids {
                if let Some(element) = diagram.get_mut(*id) {
                    change(element);
                }
            }
        });
        cx.emit(Edited);
        cx.notify();
    }

    fn set_color(&mut self, slot: Slot, color: Option<Color>, cx: &mut Context<Self>) {
        self.restyle(tr!("inspector.edit.colors"), cx, |element| match slot {
            Slot::Fill => element.style.fill = color,
            Slot::Border => element.style.border = color,
            Slot::Text => element.style.text_color = color,
        });
    }

    fn section(&self, label: &'static str, body: impl IntoElement) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap(px(space::LABEL))
            .child(
                div()
                    .text_size(ui::text_size(TextRole::Label))
                    .text_color(self.tokens.text_muted)
                    .child(label),
            )
            .child(body)
    }

    /// The theme default and the palette of `slot`, the one of the first selected element ringed.
    fn swatches(&self, slot: Slot, now: Option<Color>, cx: &mut Context<Self>) -> AnyElement {
        let options = std::iter::once(None).chain(slot.palette().iter().copied().map(Some));
        div()
            .flex()
            .justify_between()
            .children(options.enumerate().map(|(i, color)| {
                swatch(
                    &self.tokens,
                    SharedString::from(format!("phone-swatch-{slot:?}-{i}")),
                    color,
                    None,
                    color == now,
                    SWATCH,
                    false,
                )
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.set_color(slot, color, cx)),
                )
            }))
            .into_any_element()
    }

    /// A row of options with the chosen one raised, for a finger: each option is a touch-tall kit button.
    fn choices(
        &self,
        id: &'static str,
        options: Vec<(SharedString, Option<IconName>)>,
        chosen: Option<usize>,
        cx: &mut Context<Self>,
        pick: impl Fn(&mut Board, usize, &mut Context<Board>) + Clone + 'static,
    ) -> AnyElement {
        let tokens = self.tokens;
        div()
            .flex()
            .p(px(optical::SEGMENTED_INSET))
            .gap(px(optical::SEGMENTED_INSET))
            .rounded(ui::radius(ui::Component::Control))
            .bg(tokens.recessed)
            .children(options.into_iter().enumerate().map(|(i, (label, icon))| {
                let on = chosen == Some(i);
                let pick = pick.clone();
                let button = ui::control((id, i), ButtonVariant::Ghost, ButtonSize::Default)
                    .flex_1()
                    .h(ui::height(Control::Touch))
                    .rounded(ui::radius(ui::Component::SegmentedItem))
                    .when(on, |button| {
                        button.bg(tokens.raised).border_color(tokens.hairline)
                    })
                    .accessibility_label(label.clone())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| pick(this, i, cx)));
                let color = if on { tokens.text } else { tokens.text_muted };
                match icon {
                    Some(icon) => button.child(ui::icon_sized(icon, color, Region::Button)),
                    None => button.child(
                        div()
                            .text_size(ui::text_size(TextRole::Body))
                            .text_color(color)
                            .child(label),
                    ),
                }
            }))
            .into_any_element()
    }

    fn render_text_size(&self, size: f32, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        let step = |id: &'static str, icon: IconName, label: &'static str, up: bool| {
            touch_icon(ui::control(id, ButtonVariant::Icon, ButtonSize::Default))
                .icon(icon)
                .tooltip(label)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.restyle(tr!("workspace.edit.format"), cx, |element| {
                        step_font_size(element, up)
                    })
                }))
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(ui::text_size(TextRole::Title))
                    .text_color(tokens.text)
                    .child(tr!("phone.text_size")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .border_1()
                    .border_color(tokens.hairline)
                    .rounded(ui::radius(ui::Component::Control))
                    .child(step(
                        "phone-size-down",
                        IconName::Minus,
                        tr!("canvas.format.smaller"),
                        false,
                    ))
                    .child(
                        div()
                            .w(ui::height(Control::Touch))
                            .flex()
                            .justify_center()
                            .text_size(ui::text_size(TextRole::Title))
                            .text_color(tokens.text)
                            .child(show_number(size)),
                    )
                    .child(step(
                        "phone-size-up",
                        IconName::Plus,
                        tr!("canvas.format.bigger"),
                        true,
                    )),
            )
            .into_any_element()
    }

    fn render_measures(&self, props: &Props) -> AnyElement {
        let tokens = self.tokens;
        let field = |measure: Measure, input: &Entity<InputState>| {
            div().flex_1().min_w(px(0.0)).child(
                ui::touch_input(input).prefix(
                    div()
                        .pr(px(space::RELATED))
                        .text_color(tokens.text_muted)
                        .child(measure.label()),
                ),
            )
        };
        let mut fields = props.measures.iter().map(|(m, input)| field(*m, input));
        let mut row = || {
            div()
                .flex()
                .gap(px(space::RELATED))
                .children(fields.next())
                .children(fields.next())
        };
        let (top, bottom) = (row(), row());
        div()
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(top)
            .child(bottom)
            .into_any_element()
    }

    /// The sheet over the canvas, while it is open and something is selected.
    pub(super) fn render_props(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let props = self.props.as_ref()?;
        let insets = window.insets().effective();
        let viewport = f32::from(window.viewport_size().height);
        let top = f32::from(insets.top);
        props.room.set((viewport, top));
        let target = match props.leaving {
            Some(_) => 0.0,
            None => Self::props_height(props, viewport, top),
        };
        let now = ui::motion::now(cx);
        let height = match props.pulled {
            Some(_) => target,
            None => props.glide.at(target, now),
        };
        if props.glide.moving(now) {
            window.request_animation_frame();
        }
        props.shown.set(height);
        let element = self
            .doc
            .selection
            .first()
            .and_then(|id| self.doc.diagram.get(*id))?;
        let tokens = self.tokens;
        let line = element.line().is_some();
        let one = self.doc.selection.len() == 1;
        let kind = element
            .shape_def()
            .map(|def| cardinal_i18n::get(def.label_key));
        let dash = element.stroke_dash();
        let width = element.stroke_width();
        let align = element.style.align.unwrap_or(TextAlign::Center);
        let grip = ui::plain_button("phone-props-grip")
            .w_full()
            .h(ui::height(Control::Chip))
            .accessibility_label(tr!("phone.props_height"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                let (now, reduced) = (ui::motion::now(cx), cx.reduce_motion());
                if let Some(props) = this.props.as_mut().filter(|props| props.leaving.is_none()) {
                    props.glide = Glide::new(props.shown.get(), now, reduced);
                    props.full = !props.full;
                }
                cx.notify();
            }))
            .child(
                div()
                    .w(px(36.0))
                    .h(px(4.0))
                    .rounded_full()
                    .bg(tokens.hairline_strong),
            );
        let header = div()
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_baseline()
                    .gap(px(space::INSIDE))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(
                        div()
                            .text_size(ui::text_size(TextRole::Title))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.text)
                            .child(tr!("side.properties")),
                    )
                    .when_some(kind, |row, kind| {
                        row.child(
                            div()
                                .text_size(ui::text_size(TextRole::Label))
                                .text_color(tokens.text_muted)
                                .child(format!("· {kind}")),
                        )
                    }),
            )
            .child(
                touch_icon(ui::control(
                    "phone-props-close",
                    ButtonVariant::Icon,
                    ButtonSize::Default,
                ))
                .icon(IconName::X)
                .tooltip(tr!("phone.close"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_props(cx))),
            );
        let dashes = StrokeStyle::ALL
            .iter()
            .map(|dash| {
                let label = match dash {
                    StrokeStyle::Solid => tr!("phone.dash_solid"),
                    StrokeStyle::Dashed => tr!("phone.dash_dashed"),
                    StrokeStyle::Dotted => tr!("phone.dash_dotted"),
                };
                (SharedString::from(label), None)
            })
            .collect();
        let widths = WIDTHS
            .iter()
            .map(|w| (SharedString::from(show_number(*w)), None))
            .collect();
        let aligns = vec![
            (
                SharedString::from(tr!("canvas.format.align_left")),
                Some(IconName::TextAlignStart),
            ),
            (
                SharedString::from(tr!("canvas.format.align_center")),
                Some(IconName::TextAlignCenter),
            ),
            (
                SharedString::from(tr!("canvas.format.align_right")),
                Some(IconName::TextAlignEnd),
            ),
        ];
        let body = div()
            .id("phone-props-body")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .track_scroll(props.grasp.content())
            .px(px(space::GROUPS))
            .pb(px(space::GROUPS))
            .flex()
            .flex_col()
            .gap(px(space::GROUPS))
            .when(one, |body| {
                body.child(self.section(tr!("phone.text"), ui::touch_textarea(&props.text)))
            })
            .when(!line, |body| {
                body.child(self.section(
                    tr!("inspector.color_fill"),
                    self.swatches(Slot::Fill, element.style.fill, cx),
                ))
            })
            .child(self.section(
                tr!("phone.line"),
                self.choices(
                    "phone-dash",
                    dashes,
                    StrokeStyle::ALL.iter().position(|d| *d == dash),
                    cx,
                    |this, i, cx| {
                        let dash = StrokeStyle::ALL.get(i).copied().unwrap_or_default();
                        this.restyle(tr!("inspector.edit.colors"), cx, |element| {
                            element.set_stroke_dash(dash)
                        })
                    },
                ),
            ))
            .when(!element.text.is_empty() || !line, |body| {
                body.child(self.render_text_size(font_size(element), cx))
            })
            .child(self.section(
                tr!("phone.line_color"),
                self.swatches(Slot::Border, element.style.border, cx),
            ))
            .child(self.section(
                tr!("canvas.format.width"),
                self.choices(
                    "phone-width",
                    widths,
                    WIDTHS.iter().position(|w| (w - width).abs() < 0.01),
                    cx,
                    |this, i, cx| {
                        let width = WIDTHS.get(i).copied().unwrap_or(1.0);
                        this.restyle(tr!("inspector.edit.colors"), cx, |element| {
                            element.set_stroke_width(width)
                        })
                    },
                ),
            ))
            .when(alignable(element), |body| {
                body.child(self.section(
                    tr!("phone.align"),
                    self.choices(
                        "phone-align",
                        aligns,
                        Some(align as usize),
                        cx,
                        |this, i, cx| {
                            let align = [TextAlign::Left, TextAlign::Center, TextAlign::Right]
                                .get(i)
                                .copied()
                                .unwrap_or(TextAlign::Center);
                            this.restyle(tr!("workspace.edit.format"), cx, |element| {
                                if alignable(element) {
                                    element.style.align = Some(align);
                                }
                            })
                        },
                    ),
                ))
            })
            .when(one && !line, |body| {
                body.child(self.section(tr!("phone.place_and_size"), self.render_measures(props)))
            });
        Some(
            div()
                .id("phone-props")
                .occlude()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(height))
                .overflow_hidden()
                .pb(insets.bottom)
                .flex()
                .flex_col()
                .bg(tokens.raised)
                .rounded_t(ui::radius(ui::Component::Dialog))
                .shadow(ui::shadow(
                    &tokens,
                    crate::theme::tokens::Elevation::Floating,
                ))
                .child(sheet::grip(&props.grasp, cx.entity(), Self::pull_props))
                .child(grip)
                .child(
                    div()
                        .px(px(space::GROUPS))
                        .pb(px(space::RELATED))
                        .child(header),
                )
                .child(body)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a sheet let go in a window 844 px tall goes; its heights are 422 and 780 px.
    fn let_go(full: bool, pull: f32, velocity: f32) -> Rest {
        let rest = if full { 780.0 } else { 422.0 };
        settle(full, rest - pull, pull, velocity, 844.0, [422.0, 780.0])
    }

    #[test]
    fn a_very_fast_release_skips_to_the_end_it_heads_for() {
        assert_eq!(let_go(true, 60.0, 2.1), Rest::Closed);
        assert_eq!(let_go(false, 60.0, 2.1), Rest::Closed);
        assert_eq!(let_go(false, -60.0, -2.1), Rest::Full);
    }

    #[test]
    fn a_short_fling_goes_to_the_next_height() {
        assert_eq!(let_go(true, 30.0, 0.5), Rest::Half);
        assert_eq!(let_go(false, 30.0, 0.5), Rest::Closed);
        assert_eq!(let_go(false, -30.0, -0.5), Rest::Full);
        assert_eq!(let_go(true, -30.0, -0.5), Rest::Full);
    }

    #[test]
    fn a_slow_release_or_a_long_fling_goes_to_the_nearest_height() {
        assert_eq!(let_go(false, -100.0, -0.2), Rest::Half);
        assert_eq!(let_go(false, -200.0, -0.2), Rest::Full);
        assert_eq!(let_go(true, 100.0, 0.3), Rest::Full);
        assert_eq!(let_go(true, 200.0, 0.3), Rest::Half);
        assert_eq!(let_go(false, 300.0, 0.3), Rest::Half);
        assert_eq!(let_go(true, 340.0, 0.5), Rest::Half);
    }

    #[gpui::test]
    fn a_sheet_caught_while_it_rises_follows_the_finger_from_there(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let (board, id) = super::super::board::tests::board(cx);
        let (_, cx) = cx.add_window_view(|_, _| gpui::Empty);
        cx.update(|window, cx| {
            board.update(cx, |board, cx| {
                let height = |board: &Board| {
                    let props = board.props.as_ref().expect("the sheet is open");
                    Board::props_height(props, 844.0, 0.0)
                };
                board.doc.select(vec![id]);
                board.open_props(window, cx);
                let props = board.props.as_mut().expect("the sheet is open");
                props.room.set((844.0, 0.0));
                props.shown.set(200.0);
                board.pull_props(TouchPhase::Started, 700.0, cx);
                assert_eq!(height(board), 200.0);
                board.pull_props(TouchPhase::Moved, 750.0, cx);
                assert_eq!(height(board), 150.0);
                board.pull_props(TouchPhase::Ended, 700.0, cx);
                assert_eq!(height(board), 422.0);

                board.pull_props(TouchPhase::Started, 700.0, cx);
                board.pull_props(TouchPhase::Ended, 740.0, cx);
                let props = board.props.as_ref().expect("the sheet is leaving");
                assert!(props.leaving.is_some());
            })
        });
    }

    #[test]
    fn numbers_are_read_with_either_decimal_mark() {
        assert_eq!(parse_number(" 1,5 "), Some(1.5));
        assert_eq!(parse_number("234"), Some(234.0));
        assert_eq!(parse_number("abc"), None);
        assert_eq!(parse_number("inf"), None);
    }
}
