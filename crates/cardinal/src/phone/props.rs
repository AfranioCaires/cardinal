//! The sheet of properties of the selection over the canvas: text, fill, outline, type size, alignment, place and
//! size. Every change lands at once; there is nothing to apply.

use cardinal_core::extra::StrokeStyle;
use cardinal_core::{layout, Color, Element, ElementId, TextAlign};
use cardinal_i18n::tr;
use gpui::{
    canvas, div, prelude::*, px, AnyElement, ClickEvent, Context, DispatchPhase, Entity,
    FontWeight, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    SharedString, Subscription, TouchDragEvent, TouchPhase, Window,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use gpui_kit_assets::IconName;

use super::board::{Board, Edited};
use super::home::touch_icon;
use super::sheet::{self, Glide};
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

/// How far the grip is pulled before the sheet changes height or closes on release.
const SNAP_PX: f32 = 64.0;

/// How far a finger moves on the grip before it counts as a pull rather than a tap.
const TAP_SLOP_PX: f32 = 6.0;

/// The lowest the sheet goes while it is pulled down, before it closes.
const LEAST_SHEET_PX: f32 = 96.0;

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

/// The open sheet: its fields, and the selection they were filled from.
pub(super) struct Props {
    /// Whether the sheet takes the whole height instead of the bottom half.
    full: bool,
    /// Where the finger or the pointer took the grip, while it holds it.
    pulled_from: Option<f32>,
    /// How far the grip has been pulled down from there; negative is up.
    pull: f32,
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
            pulled_from: None,
            pull: 0.0,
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

    /// The sheet's height in a window `viewport` tall under a top inset `top`: the bottom half, or all but a gap at
    /// the top, less how far the grip is pulled.
    fn props_height(props: &Props, viewport: f32, top: f32) -> f32 {
        let full = viewport - top - space::GROUPS;
        let rest = if props.full { full } else { viewport * 0.5 };
        (rest - props.pull).clamp(LEAST_SHEET_PX.min(full), full)
    }

    /// Takes, pulls or lets go of the sheet's grip at height `y` in the window. A release past [`SNAP_PX`] grows the
    /// sheet, shrinks it or closes it; a touch that did not move flips its height. `tap` is false for the mouse,
    /// whose click the grip's button already turns into a flip.
    fn pull_props(&mut self, phase: TouchPhase, y: f32, tap: bool, cx: &mut Context<Self>) {
        let (now, reduced) = (ui::motion::now(cx), cx.reduce_motion());
        let Some(props) = &mut self.props else {
            return;
        };
        match phase {
            TouchPhase::Started if props.leaving.is_none() => {
                props.pulled_from = Some(y);
                props.pull = 0.0;
            }
            TouchPhase::Started => return,
            TouchPhase::Moved => {
                let Some(from) = props.pulled_from else {
                    return;
                };
                props.pull = y - from;
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if props.pulled_from.take().is_none() {
                    return;
                }
                let pull = std::mem::take(&mut props.pull);
                props.glide = Glide::new(props.shown.get(), now, reduced);
                if pull > SNAP_PX {
                    if props.full {
                        props.full = false;
                    } else {
                        self.close_props(cx);
                        return;
                    }
                } else if pull < -SNAP_PX || (tap && pull.abs() < TAP_SLOP_PX) {
                    props.full = !props.full || pull < -SNAP_PX;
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
        props.pulled_from = None;
        props.pull = 0.0;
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
        if props.pulled_from.is_some() || props.cleared_for.as_ref() == Some(&now) {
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
        let target = match props.leaving {
            Some(_) => 0.0,
            None => Self::props_height(
                props,
                f32::from(window.viewport_size().height),
                f32::from(insets.top),
            ),
        };
        let now = ui::motion::now(cx);
        let height = match props.pulled_from {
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
            )
            .child(grip_listener(cx.entity()));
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

/// Registers, for one painted frame, the listeners that let a finger or the pointer pull the sheet by its grip.
fn grip_listener(board: Entity<Board>) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let entity = board.clone();
            let touched = hitbox.clone();
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                if event.phase == TouchPhase::Started {
                    if !touched.is_hovered(window) {
                        return;
                    }
                    window.prevent_default();
                }
                let y = f32::from(event.position.y);
                entity.update(cx, |this, cx| this.pull_props(event.phase, y, true, cx));
            });
            let entity = board.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble
                    && event.button == MouseButton::Left
                    && hitbox.is_hovered(window)
                {
                    let y = f32::from(event.position.y);
                    entity.update(cx, |this, cx| {
                        this.pull_props(TouchPhase::Started, y, false, cx)
                    });
                }
            });
            let entity = board.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && event.pressed_button == Some(MouseButton::Left)
                {
                    let y = f32::from(event.position.y);
                    entity.update(cx, |this, cx| {
                        this.pull_props(TouchPhase::Moved, y, false, cx)
                    });
                }
            });
            let entity = board;
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                    let y = f32::from(event.position.y);
                    entity.update(cx, |this, cx| {
                        this.pull_props(TouchPhase::Ended, y, false, cx)
                    });
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_with_either_decimal_mark() {
        assert_eq!(parse_number(" 1,5 "), Some(1.5));
        assert_eq!(parse_number("234"), Some(234.0));
        assert_eq!(parse_number("abc"), None);
        assert_eq!(parse_number("inf"), None);
    }
}
