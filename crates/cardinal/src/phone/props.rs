//! The sheet of properties of the selection over the canvas: text, fill, outline, type size, alignment, place and
//! size. Every change lands at once; there is nothing to apply.

use cardinal_core::extra::StrokeStyle;
use cardinal_core::{layout, Color, Course, Element, ElementId, TextAlign};
use cardinal_i18n::{tr, tr_n};
use gpui::{
    canvas, div, point, prelude::*, px, relative, AnyElement, ClickEvent, Context, Entity,
    FontWeight, MouseButton, PathBuilder, SharedString, Subscription, TouchPhase, Window,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use gpui_kit_assets::IconName;
use web_time::Instant;

use super::board::{Board, Edited};
use super::look;
use super::sheet::{self, Glide, Grasp};
use crate::canvas::LEAST_SIDE;
use crate::inspector::colors::Slot;
use crate::render::notation::Notation;
use crate::text_style::{alignable, font_size, step_font_size};
use crate::theme::tokens::{optical, space, Component, Control};
use crate::ui::{self, ButtonSize, ButtonVariant};

/// The outline widths offered, in diagram units.
const WIDTHS: [f32; 4] = [1.0, 1.5, 2.0, 3.0];

/// The ends of a line that carry an arrow, the start and the end, for each option offered.
const HEADS: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

/// The side of a color swatch, inside the room a finger needs.
const SWATCH: f32 = 32.0;
/// From the chosen swatch to its ring, and the ring's line.
const SWATCH_RING: f32 = 2.0;
/// The line across the swatch of no fill, and how far from the corners it ends.
const SLASH: f32 = 3.5;
const SLASH_IN: f32 = 2.5;

/// The sheet's height over the home indicator when it opens: up to the end of the third section.
const HALF: f32 = 380.0;

/// The width of the control that steps a number.
const STEPPER: f32 = 148.0;
/// The share of it each of its three parts takes.
const PART: f32 = 1.0 / 3.0;
/// The room the letter of a measure takes in its field.
const LETTER: f32 = 14.0;
/// From the icon of a segmented option to its word.
const OPTION_GAP: f32 = 6.0;
/// The part of the grip that takes a tap, taller than the handle drawn in it.
const GRIP: f32 = 24.0;
const GRIP_WIDE: f32 = 96.0;

/// A color offered: the one an element keeps, or `None` for the theme's own, and how its swatch looks on a light and
/// on a dark screen.
struct Offer {
    keeps: Option<Color>,
    light: u32,
    dark: u32,
}

const fn offer(light: u32, dark: u32) -> Offer {
    let [_, red, green, blue] = light.to_be_bytes();
    Offer {
        keeps: Some(Color(red, green, blue, 255)),
        light,
        dark,
    }
}

/// The fills, after no fill at all.
const FILLS: [Offer; 7] = [
    Offer {
        keeps: None,
        light: 0xFFFFFF,
        dark: 0x161616,
    },
    offer(0xEDEDED, 0x2A2A2A),
    offer(0xFCE4E6, 0x43202A),
    offer(0xFFEBD6, 0x43301A),
    offer(0xFFF6C7, 0x3D3714),
    offer(0xDFF3E4, 0x183A26),
    offer(0xDDEBFD, 0x1B3150),
];

const LINES: [Offer; 8] = [
    Offer {
        keeps: None,
        light: 0x0A0A0A,
        dark: 0xEDEDED,
    },
    offer(0x666666, 0xA1A1A1),
    offer(0xC41E3A, 0xFF5C72),
    offer(0xC2410C, 0xFF7A45),
    offer(0xB08900, 0xE2BE45),
    offer(0x1D7046, 0x5DCB8E),
    offer(0x2563EB, 0x6B9BFF),
    offer(0x7C3AED, 0xA78BFA),
];

/// What a shape without a fill keeps.
const NO_FILL: Color = Color(0, 0, 0, 0);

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

/// What the fields of the sheet show of `element`.
fn seen(element: &Element) -> (String, [f32; 4]) {
    (
        element.text.clone(),
        Measure::ALL.map(|measure| measure.of(element)),
    )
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
    /// The room of the window when the sheet was last drawn.
    room: std::cell::Cell<Room>,
    /// The selection the canvas was last moved for, so the selection stays above the sheet.
    cleared_for: Option<Vec<ElementId>>,
    /// Where the canvas stood before it moved for the sheet, and where it moved to, so closing the sheet takes it back
    /// unless the user moved it since.
    moved: Option<(f32, f32)>,
    /// The height gliding to the sheet's target since it last changed, and the height last drawn to glide from.
    glide: Glide,
    shown: std::cell::Cell<f32>,
    /// The departure under way, by number, so a close that ends after the sheet opened again does nothing.
    leaving: Option<u64>,
    departures: u64,
    filled_for: Vec<ElementId>,
    /// The text, place and size the fields show, to fill them again when something else changes the element.
    seen: Option<(String, [f32; 4])>,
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

/// A window's height, and what the status bar covers at its top and the home indicator or the keyboard at its bottom.
#[derive(Clone, Copy, Debug, Default)]
struct Room {
    height: f32,
    top: f32,
    bottom: f32,
}

impl Room {
    fn of(window: &Window) -> Self {
        let insets = super::insets(window);
        Self {
            height: f32::from(window.viewport_size().height),
            top: f32::from(insets.top),
            bottom: f32::from(insets.bottom),
        }
    }

    /// The heights the sheet rests at: enough for its first sections, or half the window when it is too short for
    /// that, and all but a gap under the status bar.
    fn rests(self) -> [f32; 2] {
        let full = self.height - self.top - space::RELATED;
        let half = HALF.min((self.height - self.bottom) * 0.5) + self.bottom;
        [half.min(full), full]
    }
}

/// Where a sheet resting at `full` height or half goes when it is let go at `height`, after moving `moved` pixels down
/// at `velocity` pixels per millisecond in a window `viewport` tall, by the rules of Vaul's snap points: a very fast
/// release goes all the way, a short fling to the next height, and anything else to the nearest height. Unlike Vaul,
/// the bottom of the window counts as a height too, so a sheet pulled down to it slowly closes.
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
    if height < half / 2.0 {
        Rest::Closed
    } else if (height - half).abs() < (height - tall).abs() {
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
        self.close_shapes(cx);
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
            room: std::cell::Cell::default(),
            cleared_for: None,
            moved: None,
            glide: Glide::new(0.0, ui::motion::now(cx), cx.reduce_motion()),
            shown: std::cell::Cell::new(0.0),
            leaving: None,
            departures: 0,
            filled_for: Vec::new(),
            seen: None,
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
        let first = self
            .doc
            .selection
            .first()
            .and_then(|id| self.doc.diagram.get(*id));
        let other = props.filled_for != self.doc.selection;
        let now = first.map(seen);
        if !other && props.seen == now {
            return;
        }
        props.filled_for = self.doc.selection.clone();
        let before = std::mem::replace(&mut props.seen, now.clone()).filter(|_| !other);
        let text = now.as_ref().map(|(text, _)| text.clone());
        if other || before.as_ref().map(|(text, _)| text) != text.as_ref() {
            let text = text.unwrap_or_default();
            props
                .text
                .update(cx, |state, cx| state.set_value(text, window, cx));
        }
        for (i, (_, input)) in props.measures.iter().enumerate() {
            let now = now.as_ref().and_then(|(_, sides)| sides.get(i).copied());
            let before = before.as_ref().and_then(|(_, sides)| sides.get(i).copied());
            if other || before != now {
                let shown = now.map(show_number).unwrap_or_default();
                input.update(cx, |state, cx| state.set_value(shown, window, cx));
            }
        }
    }

    /// The sheet's height in `room`: the height it rests at, less how far it is pulled.
    fn props_height(props: &Props, room: Room) -> f32 {
        let [half, full] = room.rests();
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
        let room = props.room.get();
        match phase {
            TouchPhase::Started => {
                props.pulled = None;
                props.pulled = Some(Pulled {
                    from: y,
                    started: now,
                    moved: 0.0,
                    short: Self::props_height(props, room) - props.shown.get(),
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
                let height = Self::props_height(props, room);
                props.pulled = None;
                if hold.moved == 0.0 && hold.short == 0.0 {
                    return;
                }
                props.glide = Glide::new(props.shown.get(), now, reduced);
                if hold.moved != 0.0 {
                    let held = now.saturating_duration_since(hold.started);
                    let velocity = sheet::velocity(hold.moved, held);
                    let heights = room.rests();
                    match settle(
                        props.full,
                        height,
                        hold.moved,
                        velocity,
                        room.height,
                        heights,
                    ) {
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
        let moved = props.moved.take();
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
        if let Some((before, _)) = moved.filter(|(_, after)| *after == self.doc.oy) {
            self.glide_oy(before, cx);
        }
        cx.notify();
    }

    /// Moves the canvas up so the selection shows above the half-tall sheet, once for each selection. The whole sheet
    /// hides the canvas, so it moves nothing.
    pub(super) fn clear_props(&mut self, window: &Window) {
        let selection = &self.doc.selection;
        let Some(props) = self
            .props
            .as_mut()
            .filter(|props| props.cleared_for.as_ref() != Some(selection))
        else {
            return;
        };
        props.cleared_for = Some(selection.clone());
        let room = Room::of(window);
        let [half, _] = room.rests();
        let origin = f32::from(self.bounds.get().origin.y);
        let before = self.doc.oy;
        self.rise_above(room.height - half - origin);
        if let Some(props) = self.props.as_mut() {
            let first = props.moved.map_or(before, |(first, _)| first);
            props.moved = (self.doc.oy != first).then_some((first, self.doc.oy));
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
            |diagram| crate::text_style::rewrite(diagram, id, text),
        );
        let text = self.only().map(|e| e.text.clone());
        let shown = self.props.as_mut().and_then(|props| props.seen.as_mut());
        if let (Some(shown), Some(text)) = (shown, text) {
            shown.0 = text;
        }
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
        let side = Measure::ALL.iter().position(|other| *other == measure);
        let now = self.only().map(|e| measure.of(e));
        let shown = self.props.as_mut().and_then(|props| props.seen.as_mut());
        let shown = shown.and_then(|(_, sides)| sides.get_mut(side?));
        if let (Some(shown), Some(now)) = (shown, now) {
            *shown = now;
        }
        cx.emit(Edited);
        cx.notify();
    }

    /// Makes the type of the selection one step bigger, or smaller when not `up`, with the room it needs.
    fn step_text_size(&mut self, up: bool, cx: &mut Context<Self>) {
        let ids = self.doc.selection.clone();
        self.doc.edit(tr!("workspace.edit.format"), |diagram| {
            for id in &ids {
                if let Some(element) = diagram.get_mut(*id) {
                    step_font_size(element, up);
                }
                crate::text_style::make_room(diagram, *id);
            }
        });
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
            .gap(px(space::RELATED))
            .child(
                div()
                    .text_size(px(look::canvas::LABEL_TEXT))
                    .line_height(px(look::canvas::LABEL_LINE))
                    .text_color(self.tokens.text_muted)
                    .child(label),
            )
            .child(body)
    }

    /// The colors of `slot`, eight across, with the one of the first selected element ringed.
    fn swatches(&self, slot: Slot, now: Option<Color>, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        let shown = |offer: &Offer| {
            let color = if tokens.dark { offer.dark } else { offer.light };
            (offer.keeps, Some(gpui::rgb(color)))
        };
        let options: Vec<_> = match slot {
            Slot::Fill => std::iter::once((Some(NO_FILL), None))
                .chain(FILLS.iter().map(shown))
                .collect(),
            Slot::Border | Slot::Text => LINES.iter().map(shown).collect(),
        };
        div()
            .flex()
            .children(options.into_iter().enumerate().map(|(i, (keeps, color))| {
                let on = keeps == now;
                let name = match keeps {
                    Some(NO_FILL) => SharedString::from(tr!("phone.no_fill")),
                    Some(color) => SharedString::from(color.to_hex()),
                    None => SharedString::from(tr!("inspector.color_default")),
                };
                let danger = tokens.danger;
                ui::plain_button(SharedString::from(format!("phone-swatch-{slot:?}-{i}")))
                    .flex_1()
                    .min_w(px(0.0))
                    .px_0()
                    .h(ui::height(Control::Touch))
                    .toggled(on)
                    .accessibility_label(name)
                    .child(
                        div()
                            .relative()
                            .size(px(SWATCH))
                            .rounded(ui::radius(Component::Control))
                            .border_1()
                            .border_color(look::canvas::swatch_edge(&tokens))
                            .map(|chip| match color {
                                Some(color) => chip.bg(color),
                                None => chip.bg(tokens.raised).child(
                                    canvas(
                                        |_, _, _| {},
                                        move |bounds, _, window, _| {
                                            let mut slash = PathBuilder::stroke(px(SLASH));
                                            let inset = px(SLASH_IN);
                                            slash.move_to(
                                                bounds.bottom_left() + point(inset, -inset),
                                            );
                                            slash
                                                .line_to(bounds.top_right() + point(-inset, inset));
                                            if let Ok(path) = slash.build() {
                                                window.paint_path(path, danger);
                                            }
                                        },
                                    )
                                    .size_full(),
                                ),
                            })
                            .when(on, |chip| {
                                let out = SWATCH_RING * 2.0 + 1.0;
                                chip.child(
                                    div()
                                        .absolute()
                                        .top(px(-out))
                                        .bottom(px(-out))
                                        .left(px(-out))
                                        .right(px(-out))
                                        .rounded(px(Component::Control.radius() + out))
                                        .border(px(SWATCH_RING))
                                        .border_color(tokens.accent),
                                )
                            }),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.set_color(slot, keeps, cx)
                    }))
            }))
            .into_any_element()
    }

    /// A row of options with the chosen one raised, for a finger. An option shows its icon beside its word, or alone
    /// when `words` is false.
    fn choices(
        &self,
        id: &'static str,
        options: Vec<(SharedString, Option<&'static str>)>,
        (words, chosen): (bool, Option<usize>),
        cx: &mut Context<Self>,
        pick: impl Fn(&mut Board, usize, &mut Context<Board>) + Clone + 'static,
    ) -> AnyElement {
        let tokens = self.tokens;
        div()
            .flex()
            .h(ui::height(Control::Touch))
            .p(px(optical::SEGMENTED_INSET))
            .gap(px(optical::SEGMENTED_INSET))
            .rounded(ui::radius(Component::Control))
            .bg(tokens.recessed)
            .children(options.into_iter().enumerate().map(|(i, (label, icon))| {
                let on = chosen == Some(i);
                let pick = pick.clone();
                let color = if on { tokens.text } else { tokens.text_muted };
                ui::control((id, i), ButtonVariant::Ghost, ButtonSize::Default)
                    .flex_1()
                    .min_w(px(0.0))
                    .px_0()
                    .h_full()
                    .rounded(ui::radius(Component::SegmentedItem))
                    .when(on, |button| {
                        button
                            .bg(look::canvas::chosen(&tokens))
                            .shadow(look::canvas::chosen_shadow(&tokens))
                    })
                    .toggled(on)
                    .accessibility_label(label.clone())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| pick(this, i, cx)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(OPTION_GAP))
                            .text_size(px(look::canvas::ACTION_TEXT))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color)
                            .children(icon.map(|name| {
                                look::canvas::icon(
                                    look::canvas::own(name),
                                    color,
                                    look::canvas::ICON_FIELD,
                                )
                            }))
                            .when(words, |option| option.child(label)),
                    )
            }))
            .into_any_element()
    }

    /// Which ends of the line `element` carry an arrow.
    fn render_heads(&self, element: &Element, cx: &mut Context<Self>) -> AnyElement {
        let now = element
            .line()
            .map(|line| (line.a.arrow, line.line_end.arrow));
        let options = [
            tr!("phone.arrows_none"),
            tr!("phone.arrows_start"),
            tr!("phone.arrows_end"),
            tr!("phone.arrows_both"),
        ];
        self.choices(
            "phone-arrows",
            options.map(|name| (name.into(), None)).to_vec(),
            (true, HEADS.iter().position(|heads| Some(*heads) == now)),
            cx,
            |this, i, cx| {
                let (start, end) = HEADS.get(i).copied().unwrap_or_default();
                this.restyle(tr!("inspector.edit.arrow"), cx, |element| {
                    if let Some(line) = element.line_mut() {
                        (line.a.arrow, line.line_end.arrow) = (start, end);
                    }
                })
            },
        )
    }

    /// How the line `element` runs between its ends.
    fn render_course(&self, element: &Element, cx: &mut Context<Self>) -> AnyElement {
        let now = element.line().map(|line| line.course());
        let options = [
            tr!("inspector.sketch.arrow_sharp"),
            tr!("inspector.sketch.arrow_curved"),
            tr!("inspector.sketch.arrow_elbow"),
        ];
        self.choices(
            "phone-course",
            options.map(|name| (name.into(), None)).to_vec(),
            (true, Course::ALL.iter().position(|c| Some(*c) == now)),
            cx,
            |this, i, cx| {
                let course = Course::ALL.get(i).copied().unwrap_or(Course::Straight);
                this.restyle(tr!("inspector.line_path"), cx, |element| {
                    if let Some(line) = element.line_mut() {
                        line.set_course(course);
                    }
                })
            },
        )
    }

    fn render_text_size(&self, size: f32, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        let step = |id: &'static str, icon: IconName, label: &'static str, up: bool| {
            look::canvas::icon_button(
                id,
                icon.path(),
                tokens.text,
                look::canvas::ICON_FIELD,
                label,
            )
            .w(relative(PART))
            .h_full()
            .rounded_none()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.step_text_size(up, cx)))
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(look::canvas::ROW_TEXT))
                    .line_height(px(look::canvas::ROW_LINE))
                    .text_color(tokens.text)
                    .child(tr!("phone.text_size")),
            )
            .child(
                div()
                    .w(px(STEPPER))
                    .h(ui::height(Control::Touch))
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .border_1()
                    .border_color(tokens.hairline_strong)
                    .rounded(ui::radius(Component::Control))
                    .child(step(
                        "phone-size-down",
                        IconName::Minus,
                        tr!("canvas.format.smaller"),
                        false,
                    ))
                    .child(
                        div()
                            .w(relative(PART))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .border_x_1()
                            .border_color(tokens.hairline_strong)
                            .font_family(crate::theme::MONO_FONT)
                            .text_size(px(look::canvas::ROW_TEXT))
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
            div()
                .flex_1()
                .min_w(px(0.0))
                .font_family(crate::theme::MONO_FONT)
                .child(
                    ui::touch_input(input)
                        .bg(tokens.chrome)
                        .px(px(space::ROWS))
                        .text_size(px(look::canvas::ROW_TEXT))
                        .prefix(
                            div()
                                .w(px(LETTER))
                                .text_size(px(look::canvas::ACTION_TEXT))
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
        let room = Room::of(window);
        props.room.set(room);
        let target = match props.leaving {
            Some(_) => 0.0,
            None => Self::props_height(props, room),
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
        // The other notations end their lines with symbols of their own.
        let headed = matches!(
            Notation::of(&self.doc.diagram),
            Notation::MinMax | Notation::Chen
        ) && element
            .line()
            .is_some_and(|line| line.a.marker.is_none() && line.line_end.marker.is_none());
        let kind = super::board::kind_name(element);
        let several = tr_n!("inspector.elements_n", self.doc.selection.len());
        let dash = element.stroke_dash();
        let width = element.stroke_width();
        let align = element.style.align.unwrap_or(TextAlign::Center);
        let grip = ui::plain_button("phone-props-grip")
            .w(px(GRIP_WIDE))
            .h(px(GRIP))
            .accessibility_label(tr!("phone.props_height"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                let (now, reduced) = (ui::motion::now(cx), cx.reduce_motion());
                if let Some(props) = this.props.as_mut().filter(|props| props.leaving.is_none()) {
                    props.glide = Glide::new(props.shown.get(), now, reduced);
                    props.full = !props.full;
                }
                cx.notify();
            }));
        let header = look::canvas::sheet_header(
            &tokens,
            tr!("side.properties"),
            if one { kind } else { Some(&*several) },
            "phone-props-close",
            Self::close_props,
            cx,
        );
        let dashes = StrokeStyle::ALL
            .iter()
            .map(|dash| {
                let (label, icon) = match dash {
                    StrokeStyle::Solid => (tr!("phone.dash_solid"), "line-solid"),
                    StrokeStyle::Dashed => (tr!("phone.dash_dashed"), "line-dashed"),
                    StrokeStyle::Dotted => (tr!("phone.dash_dotted"), "line-dotted"),
                };
                (SharedString::from(label), Some(icon))
            })
            .collect();
        let widths = WIDTHS
            .iter()
            .map(|w| (SharedString::from(show_number(*w)), None))
            .collect();
        let aligns = vec![
            (
                SharedString::from(tr!("canvas.format.align_left")),
                Some("align-left"),
            ),
            (
                SharedString::from(tr!("canvas.format.align_center")),
                Some("align-center"),
            ),
            (
                SharedString::from(tr!("canvas.format.align_right")),
                Some("align-right"),
            ),
        ];
        let body = div()
            .id("phone-props-body")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .track_scroll(props.grasp.content())
            .px(px(space::GROUPS))
            .pt(px(space::INSIDE))
            .pb(px(space::GROUPS + room.bottom))
            .flex()
            .flex_col()
            .gap(px(space::GROUPS))
            .when(one && self.writable(), |body| {
                body.child(
                    self.section(
                        tr!("phone.text"),
                        ui::touch_textarea(&props.text)
                            .bg(tokens.chrome)
                            .text_size(px(look::canvas::ROW_TEXT))
                            .line_height(px(look::canvas::ROW_LINE)),
                    ),
                )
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
                    (true, StrokeStyle::ALL.iter().position(|d| *d == dash)),
                    cx,
                    |this, i, cx| {
                        let dash = StrokeStyle::ALL.get(i).copied().unwrap_or_default();
                        this.restyle(tr!("inspector.edit.colors"), cx, |element| {
                            element.set_stroke_dash(dash)
                        })
                    },
                ),
            ))
            .when(headed, |body| {
                body.child(self.section(tr!("phone.arrows"), self.render_heads(element, cx)))
            })
            .when(line, |body| {
                body.child(
                    self.section(tr!("inspector.line_path"), self.render_course(element, cx)),
                )
            })
            .when(!element.text.is_empty() || !line, |body| {
                body.child(self.render_text_size(font_size(element), cx))
            })
            .child(self.section(
                tr!("phone.line_color"),
                self.swatches(Slot::Border, element.style.border, cx),
            ))
            .child(
                self.section(
                    tr!("canvas.format.width"),
                    div()
                        .font_family(crate::theme::MONO_FONT)
                        .child(self.choices(
                            "phone-width",
                            widths,
                            (true, WIDTHS.iter().position(|w| (w - width).abs() < 0.01)),
                            cx,
                            |this, i, cx| {
                                let width = WIDTHS.get(i).copied().unwrap_or(1.0);
                                this.restyle(tr!("inspector.edit.colors"), cx, |element| {
                                    element.set_stroke_width(width)
                                })
                            },
                        )),
                ),
            )
            .when(alignable(element), |body| {
                body.child(self.section(
                    tr!("phone.align"),
                    self.choices(
                        "phone-align",
                        aligns,
                        (false, Some(align as usize)),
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
        let [half, full] = room.rests();
        let taken = ((height - half) / (full - half).max(1.0)).clamp(0.0, 1.0);
        let resting = props.full && props.pulled.is_none() && props.leaving.is_none();
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .id("phone-props-scrim")
                        .absolute()
                        .inset_0()
                        .bg(gpui::black().opacity(taken * look::canvas::scrim(&tokens)))
                        .when(resting, |scrim| {
                            // A tap outside the sheet closes it; the sheet's own close button is the control for it.
                            scrim.occlude().on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
                                    this.close_props(cx)
                                }),
                            )
                        }),
                )
                .child(
                    div()
                        .id("phone-props")
                        .occlude()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(height))
                        .rounded_t(px(look::canvas::DOCK_RADIUS))
                        .shadow(look::canvas::sheet_shadow(&tokens))
                        .bg(tokens.raised)
                        .child(
                            div()
                                .size_full()
                                .relative()
                                .overflow_hidden()
                                .rounded_t(px(look::canvas::DOCK_RADIUS))
                                .flex()
                                .flex_col()
                                .child(sheet::grip(&props.grasp, cx.entity(), Self::pull_props))
                                .child(look::canvas::grab_bar(&tokens).flex_none())
                                .child(header)
                                .child(body)
                                .child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .left_0()
                                        .right_0()
                                        .flex()
                                        .justify_center()
                                        .child(grip),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Room = Room {
        height: 844.0,
        top: 0.0,
        bottom: 0.0,
    };

    #[test]
    fn the_sheet_rests_where_the_boards_put_it() {
        let phone = Room {
            top: 54.0,
            bottom: 34.0,
            ..ROOM
        };
        assert_eq!(phone.rests(), [414.0, 782.0]);
        let short = Room {
            height: 390.0,
            ..ROOM
        };
        assert_eq!(short.rests(), [195.0, 382.0]);
        let typing = Room {
            top: 54.0,
            bottom: 336.0,
            ..ROOM
        };
        assert_eq!(typing.rests(), [590.0, 782.0]);
    }

    #[test]
    fn every_colour_offered_is_kept_once() {
        for offers in [FILLS.as_slice(), LINES.as_slice()] {
            for (i, offer) in offers.iter().enumerate() {
                assert_eq!(offers.iter().position(|o| o.keeps == offer.keeps), Some(i));
            }
        }
    }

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
        assert_eq!(let_go(false, 200.0, 0.3), Rest::Half);
        assert_eq!(let_go(false, 300.0, 0.3), Rest::Closed);
        assert_eq!(let_go(true, 700.0, 0.3), Rest::Closed);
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
                    Board::props_height(props, ROOM)
                };
                board.doc.select(vec![id]);
                board.open_props(window, cx);
                let props = board.props.as_mut().expect("the sheet is open");
                props.room.set(ROOM);
                props.shown.set(200.0);
                board.pull_props(TouchPhase::Started, 700.0, cx);
                assert_eq!(height(board), 200.0);
                board.pull_props(TouchPhase::Moved, 750.0, cx);
                assert_eq!(height(board), 150.0);
                board.pull_props(TouchPhase::Ended, 700.0, cx);
                assert_eq!(height(board), 380.0);

                board.pull_props(TouchPhase::Started, 700.0, cx);
                board.pull_props(TouchPhase::Ended, 740.0, cx);
                let props = board.props.as_ref().expect("the sheet is leaving");
                assert!(props.leaving.is_some());
            })
        });
    }

    #[gpui::test]
    fn closing_the_sheet_takes_the_canvas_back_down_unless_it_was_moved(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(gpui_component::init);
        let (board, id) = super::super::board::tests::board(cx);
        let (_, cx) = cx.add_window_view(|_, _| gpui::Empty);
        cx.update(|window, cx| {
            board.update(cx, |board, cx| {
                board.doc.select(vec![id]);
                board.open_props(window, cx);
                let props = board.props.as_mut().expect("the sheet is open");
                props.moved = Some((0.0, -120.0));
                board.doc.oy = -120.0;
                board.close_props(cx);
                let back = board.flight.as_ref().map(|flight| flight.to.oy);
                assert_eq!(back, Some(0.0));

                board.flight = None;
                board.open_props(window, cx);
                let props = board.props.as_mut().expect("the sheet is open again");
                props.moved = Some((0.0, -120.0));
                board.doc.oy = -300.0;
                board.close_props(cx);
                assert!(board.flight.is_none(), "a canvas the user moved stays");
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
