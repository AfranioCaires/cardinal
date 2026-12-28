use std::cell::Cell;
use std::rc::Rc;

use cardinal_core::layout::{self, guides};
use cardinal_core::{edit, ElementId, Point};
use cardinal_i18n::tr;
use gpui::{
    canvas, div, prelude::*, px, AnyElement, Bounds, ClickEvent, Context, DispatchPhase, Entity,
    EventEmitter, FontWeight, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PinchEvent, Pixels, Rgba, ScrollEvent, TouchDragEvent, TouchPhase, Window,
};
use gpui_component::input::TextareaState;
use gpui_component::Selectable as _;
use gpui_kit_assets::IconName;
use web_time::{Duration, Instant};

use super::home::{touch, touch_icon};
use super::{backdrop, TAP};
use crate::canvas::layer;
use crate::canvas::surface::{HostsSurface, Look, Surface};
use crate::doc::Document;
use crate::settings::{Accessibility, Background};
use crate::theme::tokens::{space, TextRole};
use crate::theme::Tokens;
use crate::ui::{self, ButtonSize, ButtonVariant, Face as _};

/// How far from a shape, in screen pixels, a finger still picks it: a fingertip covers far more than a pointer.
const TOUCH_HIT_PX: f32 = 12.0;

/// How long the zoom stays shown after a pinch ends.
const ZOOM_SHOWN: Duration = Duration::from_secs(1);

/// The user left the canvas for the start screen.
pub(crate) struct Closed;

/// The document changed in a way worth keeping: an edit, an undo or a redo.
pub(crate) struct Edited;

/// The user asked to read the project's documents.
pub(crate) struct Read;

/// The user asked to show the project's presentation.
pub(crate) struct Present;

/// What a finger or the mouse is doing on the canvas.
enum Gesture {
    None,
    /// Moving the selection, grabbed at `start` in diagram units and moved by `moved` so far.
    Move {
        start: Point,
        moved: Point,
        recorded: bool,
    },
    /// Moving the view with the mouse, last at `last`.
    Pan {
        last: gpui::Point<Pixels>,
        travelled: bool,
    },
}

/// Where the view was when a pinch began.
#[cfg(target_family = "wasm")]
#[derive(Clone, Copy)]
struct PinchStart {
    zoom: f32,
    ox: f32,
    oy: f32,
}

/// The view gliding on after a finger threw it, in pixels per millisecond, as of `at`.
#[cfg(target_family = "wasm")]
#[derive(Clone, Copy)]
struct Glide {
    vx: f32,
    vy: f32,
    at: Instant,
}

/// How much of its speed a thrown view keeps after each millisecond: UIKit's fast deceleration, which canvases use
/// so a throw does not carry the drawing off screen as a list's would.
#[cfg(target_family = "wasm")]
const GLIDE_KEPT_PER_MS: f32 = 0.99;

/// The fastest a throw starts, in pixels per millisecond.
#[cfg(target_family = "wasm")]
const GLIDE_MOST: f32 = 6.0;

/// Below this speed, in pixels per millisecond, a glide stops; a throw slower than it does not start one.
#[cfg(target_family = "wasm")]
const GLIDE_LEAST: f32 = 0.05;

/// How long a finger rests on a shape before the sheet of its actions opens, as the engine's own long press.
const HOLD_DELAY: Duration = Duration::from_millis(500);

/// How far, in window pixels, a resting finger may drift before it counts as a drag instead of a hold.
const HOLD_SLOP_PX: f32 = 8.0;

/// The canvas screen of the phone app: one document full screen.
pub(crate) struct Board {
    pub(super) doc: Document,
    surface: Surface,
    pub(super) tokens: Tokens,
    access: Accessibility,
    background: (Background, Rgba),
    /// Where the canvas was painted, in window pixels.
    pub(super) bounds: Rc<Cell<Bounds<Pixels>>>,
    gesture: Gesture,
    #[cfg(target_family = "wasm")]
    pinch: Option<PinchStart>,
    /// Set by a pinch: the pan the engine reads from its first finger, and that pan's momentum, are ignored until a
    /// new pan starts, so the view does not drift as the fingers lift one after the other.
    #[cfg(target_family = "wasm")]
    pan_muted: bool,
    #[cfg(target_family = "wasm")]
    glide: Option<Glide>,
    /// Until when the zoom percentage stays on screen.
    zoom_shown: Option<Instant>,
    /// Why the document could not be stored the last time it changed, until it can.
    unsaved: Option<String>,
    /// The diagram as it was when the move in progress began: the undo step is recorded only when the finger lifts,
    /// so a second finger that turns the move into a pinch puts it back without leaving one.
    before_move: Option<cardinal_core::Diagram>,
    /// The repaint that hides the zoom percentage; each frame replaces it, which cancels the one before.
    zoom_hide: Option<gpui::Task<()>>,
    /// The shape a line starts from, between a tap on Link and the tap on the shape it goes to.
    pub(super) linking: Option<ElementId>,
    /// Why the last link could not be made, until the next touch.
    refused: Option<String>,
    /// Whether the Link tool is on: the next tap on a shape starts a line, the one after ends it.
    pub(super) link_tool: bool,
    /// Whether the sheet of shapes to add is open.
    pub(super) shapes_open: bool,
    /// The element whose text is being typed, while the keyboard is up.
    writing: Option<ElementId>,
    /// The field the text is typed in, made the first time it is needed (it needs a window).
    text_input: Option<Entity<TextareaState>>,
    /// The sheet of properties, while it is open.
    pub(super) props: Option<super::props::Props>,
    /// Whether the sheet of the held shape's actions is open.
    pub(super) held: Option<super::hold::Held>,
    /// Opens that sheet if the finger that landed on a shape is still resting there when it fires.
    hold_timer: Option<gpui::Task<()>>,
}

impl EventEmitter<Closed> for Board {}
impl EventEmitter<Edited> for Board {}
impl EventEmitter<Read> for Board {}
impl EventEmitter<Present> for Board {}

impl HostsSurface for Board {
    fn surface(&mut self) -> &mut Surface {
        &mut self.surface
    }
}

impl Board {
    pub(crate) fn new(
        mut doc: Document,
        tokens: Tokens,
        access: Accessibility,
        background: (Background, Rgba),
    ) -> Self {
        #[cfg(target_family = "wasm")]
        super::fingers::install();
        doc.needs_fit = true;
        Self {
            doc,
            surface: Surface::default(),
            tokens,
            access,
            background,
            bounds: Rc::default(),
            gesture: Gesture::None,
            #[cfg(target_family = "wasm")]
            pinch: None,
            #[cfg(target_family = "wasm")]
            pan_muted: false,
            #[cfg(target_family = "wasm")]
            glide: None,
            zoom_shown: None,
            unsaved: None,
            before_move: None,
            zoom_hide: None,
            linking: None,
            refused: None,
            link_tool: false,
            shapes_open: false,
            writing: None,
            text_input: None,
            props: None,
            held: None,
            hold_timer: None,
        }
    }

    pub(crate) fn doc(&self) -> &Document {
        &self.doc
    }

    /// Shows, or clears with `None`, why the document could not be stored.
    pub(crate) fn set_unsaved(&mut self, reason: Option<String>, cx: &mut Context<Self>) {
        if self.unsaved != reason {
            self.unsaved = reason;
            cx.notify();
        }
    }

    /// Gives the document back, leaving a blank one in its place.
    pub(crate) fn take(&mut self) -> Document {
        let blank = Document::blank(self.doc.id, self.doc.diagram.kind, 1);
        std::mem::replace(&mut self.doc, blank)
    }

    /// The diagram point in the middle of the canvas.
    pub(super) fn view_center(&self) -> Point {
        let bounds = self.bounds.get();
        self.to_diagram(bounds.center())
    }

    /// The shape a finger at `point` picks, leaving out lines: what a line can start or end on.
    fn pick_shape(&self, point: gpui::Point<Pixels>) -> Option<ElementId> {
        self.pick(point)
            .filter(|id| self.doc.diagram.get(*id).is_some_and(|e| !e.kind.is_line()))
    }

    /// `point`, in window pixels, in diagram units.
    fn to_diagram(&self, point: gpui::Point<Pixels>) -> Point {
        let origin = self.bounds.get().origin;
        Point::new(
            (f32::from(point.x - origin.x) - self.doc.ox) / self.doc.zoom,
            (f32::from(point.y - origin.y) - self.doc.oy) / self.doc.zoom,
        )
    }

    /// The element a finger at `point` picks, as the selection would take it.
    fn pick(&self, point: gpui::Point<Pixels>) -> Option<cardinal_core::ElementId> {
        let at = self.to_diagram(point);
        let diagram = &self.doc.diagram;
        let hit = layout::hit_within(diagram, at, TOUCH_HIT_PX / self.doc.zoom)?;
        Some(diagram.pick_target(hit.id(), &self.doc.selection))
    }

    /// Starts a gesture at `point`: on a shape it selects the shape and starts moving the selection, elsewhere it
    /// starts moving the view.
    fn press(&mut self, point: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        self.refused = None;
        if self.writing.is_some() {
            self.finish_writing(cx);
            cx.notify();
            return;
        }
        self.shapes_open = false;
        if let Some(from) = self.linking.take() {
            if let Some(to) = self.pick_shape(point).filter(|to| *to != from) {
                self.link(from, to, cx);
            }
            self.link_tool = false;
            cx.notify();
            return;
        }
        if self.link_tool {
            if let Some(id) = self.pick_shape(point) {
                self.doc.select(vec![id]);
                self.linking = Some(id);
            }
            cx.notify();
            return;
        }
        match self.pick(point) {
            Some(id) if !self.doc.read_only => {
                if !self.doc.selection.contains(&id) {
                    self.doc.select(vec![id]);
                }
                self.gesture = Gesture::Move {
                    start: self.to_diagram(point),
                    moved: Point::default(),
                    recorded: false,
                };
            }
            _ => {
                self.gesture = Gesture::Pan {
                    last: point,
                    travelled: false,
                }
            }
        }
        cx.notify();
    }

    fn drag(&mut self, point: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        match self.gesture {
            Gesture::None => {}
            Gesture::Pan { last, .. } => {
                self.doc.ox += f32::from(point.x - last.x);
                self.doc.oy += f32::from(point.y - last.y);
                self.gesture = Gesture::Pan {
                    last: point,
                    travelled: true,
                };
                cx.notify();
            }
            Gesture::Move {
                start,
                moved,
                recorded,
            } => {
                let at = self.to_diagram(point);
                let total = Point::new(at.x - start.x, at.y - start.y);
                let (dx, dy) = (total.x - moved.x, total.y - moved.y);
                if dx.abs() + dy.abs() < 0.01 {
                    return;
                }
                let ids = self.doc.selection.clone();
                if !recorded {
                    let look = Look {
                        tokens: &self.tokens,
                        highlight: None,
                        access: &self.access,
                        background: Some(self.background),
                    };
                    self.surface.begin_travel(&self.doc, &look);
                    self.before_move = Some(self.doc.diagram.clone());
                }
                let from = self.doc.rev;
                layout::move_elements(&mut self.doc.diagram, &ids, dx, dy);
                self.doc.touch();
                self.surface.travel_stepped(from, Some(self.doc.rev));
                self.gesture = Gesture::Move {
                    start,
                    moved: total,
                    recorded: true,
                };
                cx.notify();
            }
        }
    }

    /// Ends the gesture. A move drops the selection where it is; a press on the empty canvas that did not move the
    /// view clears the selection.
    fn release(&mut self, cx: &mut Context<Self>) {
        match std::mem::replace(&mut self.gesture, Gesture::None) {
            Gesture::None => {}
            Gesture::Pan { travelled, .. } => {
                if !travelled && !self.doc.selection.is_empty() {
                    self.doc.select(Vec::new());
                }
            }
            Gesture::Move { recorded, .. } => {
                let before = self.before_move.take();
                if let (true, Some(before)) = (recorded, before) {
                    let ids = self.doc.selection.clone();
                    let mut after = std::mem::replace(&mut self.doc.diagram, before);
                    after.adopt(&ids);
                    // A node dragged by hand stays where it was dropped instead of snapping back into the layout.
                    cardinal_layout::placed_by_hand(&mut after);
                    let label = if ids.len() == 1 {
                        tr!("canvas.edit.move_element")
                    } else {
                        tr!("canvas.edit.move_elements")
                    };
                    self.doc.commit(label, after);
                    cx.emit(Edited);
                }
            }
        }
        cx.notify();
    }

    /// Waits for the finger that just landed on a shape at `point` to rest there long enough to open the sheet of its
    /// actions. The engine offers no long press once a drag has claimed the touch, so the board times it itself.
    fn arm_hold(&mut self, point: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        if !matches!(self.gesture, Gesture::Move { .. }) {
            return;
        }
        self.hold_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOLD_DELAY).await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    this.hold_timer = None;
                    let Some(id) = this.pick(point) else { return };
                    this.cancel_move();
                    this.open_hold(id, cx);
                });
            }
        }));
    }

    /// Drops the move in progress, if any, putting the shapes back where it found them.
    fn cancel_move(&mut self) {
        if let Gesture::Move { .. } = self.gesture {
            self.gesture = Gesture::None;
            if let Some(before) = self.before_move.take() {
                self.doc.diagram = before;
                self.doc.touch();
            }
            self.surface.end_travel();
        }
    }

    /// Zooms by `factor` around `point` in window pixels.
    fn zoom_by(&mut self, factor: f32, point: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        let origin = self.bounds.get().origin;
        crate::workspace::zoom_at(
            &mut self.doc,
            factor,
            f32::from(point.x - origin.x),
            f32::from(point.y - origin.y),
        );
        self.zoom_shown = Some(Instant::now() + ZOOM_SHOWN);
        cx.notify();
    }

    fn scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        // While two fingers pinch, the engine still pans with the first one; the pinch moves the view instead, on the
        // frame this asks for.
        #[cfg(target_family = "wasm")]
        {
            let pinching = super::fingers::current().is_some() || self.pinch.is_some();
            if pinching {
                self.pan_muted = true;
            } else if event.touch_phase == gpui::TouchPhase::Started
                || event.source == gpui::ScrollSource::Pointer
            {
                self.pan_muted = false;
            }
            if self.pan_muted {
                cx.notify();
                return;
            }
            if event.source == gpui::ScrollSource::Touch {
                self.pan_by_finger(event.touch_phase, cx);
                return;
            }
        }
        let delta = event.delta.pixel_delta(px(16.0));
        if event.modifiers.control || event.modifiers.platform {
            let factor = (-f32::from(delta.y) * 0.01).exp();
            self.zoom_by(factor, event.position, cx);
            return;
        }
        self.doc.ox += f32::from(delta.x);
        self.doc.oy += f32::from(delta.y);
        cx.notify();
    }

    /// Moves the view by the finger's real travel, on any diagonal, for a pan the engine saw on the canvas. The
    /// engine's own momentum after the finger lifts is locked to one axis too, so it is dropped for a glide of the
    /// app's own.
    #[cfg(target_family = "wasm")]
    fn pan_by_finger(&mut self, phase: TouchPhase, cx: &mut Context<Self>) {
        if super::fingers::down() == 0 && phase != TouchPhase::Ended {
            return;
        }
        self.glide = None;
        let (dx, dy) = super::fingers::take_pan();
        self.doc.ox += dx;
        self.doc.oy += dy;
        if phase == TouchPhase::Ended {
            self.glide = super::fingers::take_thrown()
                .filter(|(vx, vy)| vx.hypot(*vy) >= GLIDE_LEAST)
                .map(|(vx, vy)| {
                    let slower = (GLIDE_MOST / vx.hypot(vy)).min(1.0);
                    Glide {
                        vx: vx * slower,
                        vy: vy * slower,
                        at: Instant::now(),
                    }
                });
        }
        cx.notify();
    }

    /// Carries a thrown view on, slowing down, and keeps drawing frames while it moves; a finger on the page stops it.
    #[cfg(target_family = "wasm")]
    fn follow_glide(&mut self, window: &mut Window) {
        let Some(glide) = self.glide else {
            return;
        };
        if super::fingers::down() > 0 {
            self.glide = None;
            return;
        }
        let now = Instant::now();
        let ms = now.duration_since(glide.at).as_secs_f32() * 1000.0;
        let kept = GLIDE_KEPT_PER_MS.powf(ms);
        // The distance covered over `ms` of exponential decay: v * (k^t - 1) / ln k.
        let travel = (kept - 1.0) / GLIDE_KEPT_PER_MS.ln();
        self.doc.ox += glide.vx * travel;
        self.doc.oy += glide.vy * travel;
        let (vx, vy) = (glide.vx * kept, glide.vy * kept);
        self.glide = (vx.hypot(vy) >= GLIDE_LEAST * 0.4).then_some(Glide { vx, vy, at: now });
        window.request_animation_frame();
    }

    /// Follows the pinch of two fingers on the page, if one is in progress, and keeps drawing frames while it lasts.
    #[cfg(target_family = "wasm")]
    fn follow_pinch(&mut self, window: &mut Window) {
        let Some(pinch) = super::fingers::current() else {
            if self.pinch.take().is_some() {
                self.zoom_shown = Some(Instant::now() + ZOOM_SHOWN);
            }
            return;
        };
        self.cancel_move();
        self.pan_muted = true;
        let start = *self.pinch.get_or_insert(PinchStart {
            zoom: self.doc.zoom,
            ox: self.doc.ox,
            oy: self.doc.oy,
        });
        let origin = self.bounds.get().origin;
        let (fx, fy) = (
            pinch.from.0 - f32::from(origin.x),
            pinch.from.1 - f32::from(origin.y),
        );
        let (center_x, center_y) = (
            pinch.center.0 - f32::from(origin.x),
            pinch.center.1 - f32::from(origin.y),
        );
        // The diagram point that was under the fingers' center when the pinch began stays under it.
        let (anchor_x, anchor_y) = ((fx - start.ox) / start.zoom, (fy - start.oy) / start.zoom);
        let zoom = (start.zoom * pinch.scale).clamp(0.1, 4.0);
        self.doc.zoom = zoom;
        self.doc.ox = center_x - anchor_x * zoom;
        self.doc.oy = center_y - anchor_y * zoom;
        self.gesture = Gesture::None;
        self.zoom_shown = Some(Instant::now() + ZOOM_SHOWN);
        window.request_animation_frame();
    }

    fn undo(&mut self, cx: &mut Context<Self>) {
        if self.doc.undo().is_some() {
            cx.emit(Edited);
            cx.notify();
        }
    }

    fn redo(&mut self, cx: &mut Context<Self>) {
        if self.doc.redo().is_some() {
            cx.emit(Edited);
            cx.notify();
        }
    }

    pub(super) fn delete_selection(&mut self, cx: &mut Context<Self>) {
        let ids = self.doc.selection.clone();
        if ids.is_empty() {
            return;
        }
        let label = if ids.len() == 1 {
            tr!("workspace.edit.delete_element")
        } else {
            tr!("workspace.edit.delete_elements")
        };
        self.doc.edit(label, |diagram| {
            edit::delete(diagram, &ids);
            cardinal_layout::keep_arranged(diagram);
        });
        self.doc.select(Vec::new());
        cx.emit(Edited);
        cx.notify();
    }

    /// Copies the selection beside itself and selects the copies, as the desktop's duplicate does.
    pub(super) fn duplicate_selection(&mut self, cx: &mut Context<Self>) {
        let ids = self.doc.selection.clone();
        if ids.is_empty() {
            return;
        }
        let mut copies = Vec::new();
        self.doc.edit(tr!("phone.duplicate"), |diagram| {
            copies = edit::duplicate(diagram, &ids, 24.0);
        });
        self.doc.select(copies);
        cx.emit(Edited);
        cx.notify();
    }

    /// Draws a line from `from` to `to` the way the diagram's kind links shapes, and selects what it made.
    fn link(&mut self, from: ElementId, to: ElementId, cx: &mut Context<Self>) {
        let mut next = self.doc.diagram.clone();
        match edit::connect(&mut next, from, to) {
            Ok(made) => {
                self.doc.commit(tr!("phone.link"), next);
                self.doc.select(made.into_iter().take(1).collect());
                cx.emit(Edited);
            }
            Err(reason) => self.refused = Some(reason),
        }
    }

    /// Opens the keyboard on the text of the one selected element.
    pub(super) fn start_writing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let [only] = self.doc.selection.as_slice() else {
            return;
        };
        let Some(text) = self.doc.diagram.get(*only).map(|e| e.text.clone()) else {
            return;
        };
        let input = self
            .text_input
            .get_or_insert_with(|| cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 6)))
            .clone();
        input.update(cx, |state, cx| state.set_value(text, window, cx));
        // Deferred: the tap that opened the field would hand the focus back to the canvas. The caret goes to the end, where
        // a correction or an addition usually starts.
        cx.defer_in(window, move |_, window, cx| {
            input.update(cx, |state, cx| state.focus(window, cx));
            window.dispatch_action(Box::new(gpui_component::input::MoveToEnd), cx);
        });
        self.writing = Some(*only);
        cx.notify();
    }

    /// Keeps what was typed, as one undo step, and lowers the keyboard.
    fn finish_writing(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.writing.take() else {
            return;
        };
        let Some(input) = &self.text_input else {
            return;
        };
        let text = input.read(cx).value().trim_end().to_string();
        if self.doc.diagram.get(id).is_some_and(|e| e.text != text) {
            self.doc.edit(tr!("canvas.edit.write_text"), |diagram| {
                if let Some(element) = diagram.get_mut(id) {
                    element.set_text(text);
                }
            });
            cx.emit(Edited);
        }
        cx.notify();
    }

    /// The field over the keyboard where the selected element's text is typed.
    fn render_writing(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.writing?;
        let input = self.text_input.as_ref()?;
        let tokens = self.tokens;
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .p(px(space::RELATED))
                .flex()
                .items_end()
                .gap(px(space::RELATED))
                .bg(tokens.raised)
                .border_t_1()
                .border_color(tokens.hairline)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(ui::touch_textarea(input)),
                )
                .child(
                    touch(ui::control(
                        "phone-text-done",
                        ButtonVariant::Primary,
                        ButtonSize::Default,
                    ))
                    .caption(tr!("phone.done"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.finish_writing(cx))),
                )
                .into_any_element(),
        )
    }

    /// Starts a line from the one selected shape; the next tap on a shape ends it, anywhere else cancels it.
    pub(super) fn start_link(&mut self, cx: &mut Context<Self>) {
        self.linking = match self.doc.selection.as_slice() {
            [only] if self.linking.is_none() => Some(*only),
            _ => None,
        };
        cx.notify();
    }

    /// The line under the top bar saying the last change is not stored, or why a link could not be made.
    fn render_unsaved(&self) -> Option<AnyElement> {
        let reason = self.unsaved.as_ref().or(self.refused.as_ref())?;
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .px(px(space::ROWS))
                .py(px(space::RELATED))
                .bg(self.tokens.danger_wash)
                .text_color(self.tokens.danger)
                .text_size(ui::text_size(TextRole::Body))
                .child(reason.clone())
                .into_any_element(),
        )
    }

    fn render_top_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        div()
            .h(px(super::BAR))
            .px(px(space::INSIDE))
            .flex()
            .items_center()
            .gap(px(space::INSIDE))
            .bg(tokens.chrome)
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                touch_icon(ui::control(
                    "phone-back",
                    ButtonVariant::Icon,
                    ButtonSize::Bar,
                ))
                .icon(IconName::ChevronLeft)
                .tooltip(tr!("phone.back"))
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(Closed))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_size(ui::text_size(TextRole::Title))
                    .font_weight(FontWeight::SEMIBOLD)
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(self.doc.title()),
            )
            .when(!self.doc.papers().is_empty(), |bar| {
                bar.child(
                    touch_icon(ui::control(
                        "phone-read",
                        ButtonVariant::Icon,
                        ButtonSize::Bar,
                    ))
                    .icon(IconName::BookOpen)
                    .tooltip(tr!("phone.read"))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(Read))),
                )
            })
            .when(!self.doc.presentations().is_empty(), |bar| {
                bar.child(
                    touch_icon(ui::control(
                        "phone-present",
                        ButtonVariant::Icon,
                        ButtonSize::Bar,
                    ))
                    .icon(IconName::Play)
                    .tooltip(tr!("phone.present"))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(Present))),
                )
            })
            .child(
                touch_icon(ui::control(
                    "phone-undo",
                    ButtonVariant::Icon,
                    ButtonSize::Bar,
                ))
                .icon(IconName::Undo2)
                .tooltip(tr!("phone.undo"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.undo(cx))),
            )
            .child(
                touch_icon(ui::control(
                    "phone-redo",
                    ButtonVariant::Icon,
                    ButtonSize::Bar,
                ))
                .icon(IconName::Redo2)
                .tooltip(tr!("phone.redo"))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.redo(cx))),
            )
            .into_any_element()
    }

    /// The row of actions over the selection, while nothing is being dragged.
    fn render_selection_actions(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.writing.is_some()
            || self.props.is_some()
            || self.held.is_some()
            || self.doc.selection.is_empty()
            || !matches!(self.gesture, Gesture::None)
        {
            return None;
        }
        let rect = guides::selection_bounds(&self.doc.diagram, &self.doc.selection)?;
        let canvas = self.bounds.get();
        let (w, h) = (f32::from(canvas.size.width), f32::from(canvas.size.height));
        let (left, top) = (
            self.doc.ox + rect.x * self.doc.zoom,
            self.doc.oy + rect.y * self.doc.zoom,
        );
        let (right, bottom) = (left + rect.w * self.doc.zoom, top + rect.h * self.doc.zoom);
        if right < 0.0 || bottom < 0.0 || left > w || top > h {
            return None;
        }
        let row_h = TAP;
        let above = self.doc.oy + rect.y * self.doc.zoom - row_h - space::ROWS;
        let below = self.doc.oy + (rect.y + rect.h) * self.doc.zoom + space::ROWS;
        let y = if above >= space::RELATED {
            above
        } else {
            below
        }
        .clamp(
            space::RELATED,
            (h - row_h - space::RELATED).max(space::RELATED),
        );
        let tokens = self.tokens;
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(y))
                .flex()
                .justify_center()
                .child(
                    div()
                        .flex_none()
                        // A tap on the row would reach the canvas too, which would clear the selection the row acts on.
                        .occlude()
                        .rounded(ui::radius(ui::Component::Menu))
                        .bg(tokens.raised)
                        .border_1()
                        .border_color(tokens.hairline)
                        .shadow(ui::shadow(
                            &tokens,
                            crate::theme::tokens::Elevation::Floating,
                        ))
                        .flex()
                        .items_center()
                        .child(
                            pill_button(ui::control(
                                "phone-edit-text",
                                ButtonVariant::Ghost,
                                ButtonSize::Default,
                            ))
                            .caption(tr!("phone.edit_text"))
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, window, cx| this.start_writing(window, cx),
                            )),
                        )
                        .child(
                            pill_button(ui::control(
                                "phone-link",
                                ButtonVariant::Ghost,
                                ButtonSize::Default,
                            ))
                            .toggled(self.linking.is_some())
                            .selected(self.linking.is_some())
                            .caption(tr!("phone.link"))
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.start_link(cx)),
                            ),
                        )
                        .child(
                            pill_button(ui::control(
                                "phone-duplicate",
                                ButtonVariant::Ghost,
                                ButtonSize::Default,
                            ))
                            .caption(tr!("phone.duplicate"))
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| this.duplicate_selection(cx),
                            )),
                        )
                        .child(
                            pill_button(ui::control(
                                "phone-properties",
                                ButtonVariant::Ghost,
                                ButtonSize::Default,
                            ))
                            .toggled(self.props.is_some())
                            .selected(self.props.is_some())
                            .debug_selector(|| "phone-properties".into())
                            .caption(tr!("side.properties"))
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, window, cx| {
                                    if this.props.take().is_none() {
                                        this.open_props(window, cx);
                                    }
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            pill_button(ui::control(
                                "phone-delete",
                                ButtonVariant::Ghost,
                                ButtonSize::Default,
                            ))
                            .text_color(tokens.danger)
                            .caption(tr!("phone.delete"))
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.delete_selection(cx)
                                }),
                            ),
                        ),
                )
                .into_any_element(),
        )
    }

    fn render_zoom(&self) -> Option<AnyElement> {
        let until = self.zoom_shown?;
        if Instant::now() >= until {
            return None;
        }
        let tokens = self.tokens;
        Some(
            div()
                .absolute()
                .top(px(space::ROWS))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .px(px(space::RELATED))
                        .py(px(space::INSIDE))
                        .rounded(ui::radius(ui::Component::Chip))
                        .bg(tokens.raised)
                        .border_1()
                        .border_color(tokens.hairline)
                        .font_family(crate::theme::MONO_FONT)
                        .text_size(ui::text_size(TextRole::Code))
                        .child(format!("{:.0}%", self.doc.zoom * 100.0)),
                )
                .into_any_element(),
        )
    }
}

impl Render for Board {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(target_family = "wasm")]
        self.follow_pinch(window);
        #[cfg(target_family = "wasm")]
        self.follow_glide(window);
        self.fill_props(window, cx);
        self.clear_props(window);
        let canvas_size = self.bounds.get().size;
        if self.doc.needs_fit && f32::from(canvas_size.width) > 50.0 {
            crate::workspace::fit(
                &mut self.doc,
                f32::from(canvas_size.width),
                f32::from(canvas_size.height),
            );
        }
        if let Some(until) = self.zoom_shown {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                self.zoom_shown = None;
            } else {
                self.zoom_hide = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(left).await;
                    if let Some(this) = this.upgrade() {
                        this.update(cx, |_, cx| cx.notify());
                    }
                }));
            }
        }
        let moved = match self.gesture {
            Gesture::Move {
                moved,
                recorded: true,
                ..
            } => Some(moved),
            _ => None,
        };
        let look = Look {
            tokens: &self.tokens,
            highlight: None,
            access: &self.access,
            background: Some(self.background),
        };
        let layers = self.surface.layers(&self.doc, &look, moved, cx);
        let insets = window.insets().effective();
        let entity = cx.entity();
        let bounds_cell = self.bounds.clone();
        let resized = entity.clone();
        let needs_fit = self.doc.needs_fit;
        let area = div()
            .id("phone-canvas")
            .flex_1()
            .min_h(px(0.0))
            .relative()
            .overflow_hidden()
            .bg(self.tokens.sheet)
            .children(layers.into_iter().map(layer::cached))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        if bounds_cell.replace(bounds).size != bounds.size || needs_fit {
                            let board = resized;
                            cx.defer(move |cx| board.update(cx, |_, cx| cx.notify()));
                        }
                        window.insert_hitbox(bounds, HitboxBehavior::Normal)
                    },
                    move |bounds, hitbox, window, _| listen(window, &entity, hitbox, bounds),
                )
                .size_full(),
            )
            .children(self.render_unsaved())
            .children(self.render_zoom())
            .children(self.render_selection_actions(cx))
            .children(self.render_writing(cx));
        let screen = div()
            .size_full()
            .flex()
            .flex_col()
            .pt(insets.top)
            .pb(insets.bottom)
            .bg(self.tokens.chrome)
            .relative()
            .child(self.render_top_bar(cx))
            .child(area)
            .when(self.writing.is_none(), |this| {
                this.child(self.render_toolbar(cx))
            })
            .children(self.render_shapes(cx))
            .children(self.render_props(window, cx));
        let sheet = self.held.as_ref().map(|held| &held.sheet);
        div()
            .size_full()
            .relative()
            .child(backdrop::behind(screen, sheet, window, cx))
            .children(self.render_hold(insets.bottom, window, cx))
    }
}

/// A button of the row over the selection: a finger's height, in the list text, its inset trimmed so four fit across.
fn pill_button(button: gpui_component::button::Button) -> gpui_component::button::Button {
    button
        .h(ui::height(crate::theme::tokens::Control::Touch))
        .px(px(space::RELATED))
        .text_size(ui::text_size(TextRole::Control))
}

/// Registers the canvas's listeners for one painted frame.
///
/// A finger that lands on a shape claims the touch as a drag that moves it; anywhere else the engine turns the touch
/// into a pan, delivered as scrolling. The mouse, and the taps the engine reports as clicks, go through the same
/// press, drag and release.
fn listen(
    window: &mut Window,
    entity: &gpui::Entity<Board>,
    hitbox: gpui::Hitbox,
    bounds: Bounds<Pixels>,
) {
    let board = entity.clone();
    let canvas_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble {
            return;
        }
        board.update(cx, |this, cx| match event.phase {
            TouchPhase::Started => {
                if canvas_hitbox.is_hovered(window) && this.pick(event.start_position).is_some() {
                    window.prevent_default();
                    this.press(event.start_position, cx);
                    this.arm_hold(event.start_position, cx);
                }
            }
            TouchPhase::Moved => {
                let (dx, dy) = (
                    f32::from(event.position.x - event.start_position.x),
                    f32::from(event.position.y - event.start_position.y),
                );
                if dx.hypot(dy) > HOLD_SLOP_PX {
                    this.hold_timer = None;
                }
                this.drag(event.position, cx)
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                this.hold_timer = None;
                this.release(cx)
            }
        });
    });
    let board = entity.clone();
    let canvas_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble
            && event.button == MouseButton::Left
            && canvas_hitbox.is_hovered(window)
        {
            board.update(cx, |this, cx| this.press(event.position, cx));
        }
    });
    let board = entity.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble && event.pressed_button == Some(MouseButton::Left) {
            board.update(cx, |this, cx| this.drag(event.position, cx));
        }
    });
    let board = entity.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
            board.update(cx, |this, cx| {
                if !matches!(this.gesture, Gesture::None) {
                    this.release(cx);
                }
            });
        }
    });
    let board = entity.clone();
    let canvas_hitbox = hitbox.clone();
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && canvas_hitbox.is_hovered(window) {
            board.update(cx, |this, cx| this.scroll(event, cx));
        }
    });
    let board = entity.clone();
    window.on_mouse_event(move |event: &PinchEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble
            && hitbox.is_hovered(window)
            && bounds.contains(&event.position)
        {
            board.update(cx, |this, cx| {
                this.cancel_move();
                this.zoom_by(1.0 + event.delta, event.position, cx)
            });
        }
    });
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use cardinal_core::{Diagram, DiagramKind, ElementKind, Rect};
    use gpui::{point, size, TestAppContext};

    /// A board showing one box at 0,0–100×60 at zoom 1, with the canvas at the window's origin.
    pub(in crate::phone) fn board(
        cx: &mut TestAppContext,
    ) -> (gpui::Entity<Board>, cardinal_core::ElementId) {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "Phone");
        let id = diagram.add(
            ElementKind::Shape {
                shape: "rect".into(),
            },
            Rect::new(0.0, 0.0, 100.0, 60.0),
            "",
        );
        let mut doc = Document::new(1, diagram);
        let board = cx.update(|cx| {
            cx.new(|_| {
                let mut board = Board::new(
                    std::mem::replace(&mut doc, Document::blank(0, DiagramKind::Flowchart, 1)),
                    Tokens::light(),
                    Accessibility::default(),
                    (Background::Plain, Tokens::light().grid),
                );
                board.doc.needs_fit = false;
                board.doc.zoom = 1.0;
                board.doc.ox = 0.0;
                board.doc.oy = 0.0;
                board.bounds.set(Bounds::new(
                    point(px(0.0), px(0.0)),
                    size(px(390.0), px(700.0)),
                ));
                board
            })
        });
        (board, id)
    }

    /// A tap of a finger at `position`, as the platform reports it.
    fn tap(cx: &mut gpui::VisualTestContext, position: gpui::Point<Pixels>) {
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            cx.update(|window, cx| {
                window.dispatch_event(
                    gpui::PlatformInput::Touch(gpui::TouchEvent {
                        id: gpui::TouchId(1),
                        phase,
                        position,
                        ..Default::default()
                    }),
                    cx,
                )
            });
        }
        cx.run_until_parked();
    }

    /// The board in a window as tall as a phone's, with one box selected in the middle and `over` boxes under its row
    /// of actions.
    fn shown(cx: &mut TestAppContext, over: bool) -> (Entity<Board>, &mut gpui::VisualTestContext) {
        cx.update(gpui_component::init);
        let (board, cx) = cx.add_window_view(|_, _| {
            let mut diagram = Diagram::new(DiagramKind::Flowchart, "Phone");
            let shape = || ElementKind::Shape {
                shape: "rect".into(),
            };
            let id = diagram.add(shape(), Rect::new(100.0, 300.0, 190.0, 60.0), "");
            if over {
                diagram.add(shape(), Rect::new(0.0, 200.0, 390.0, 90.0), "");
            }
            let mut board = Board::new(
                Document::new(1, diagram),
                Tokens::light(),
                Accessibility::default(),
                (Background::Plain, Tokens::light().grid),
            );
            board.doc.needs_fit = false;
            (board.doc.zoom, board.doc.ox, board.doc.oy) = (1.0, 0.0, 0.0);
            board.doc.select(vec![id]);
            board
        });
        cx.simulate_resize(size(px(390.0), px(844.0)));
        cx.run_until_parked();
        (board, cx)
    }

    #[gpui::test]
    fn a_tap_on_properties_opens_the_sheet_and_keeps_the_selection(cx: &mut TestAppContext) {
        for over in [false, true] {
            let (board, cx) = shown(cx, over);
            let selected = board.read_with(cx, |board, _| board.doc.selection.clone());
            let button = cx
                .debug_bounds("phone-properties")
                .expect("the row of actions is over the selection");
            tap(cx, button.center());
            board.read_with(cx, |board, _| {
                assert!(board.props.is_some(), "a box under the row: {over}");
                assert_eq!(board.doc.selection, selected);
            });
        }
    }

    #[gpui::test]
    fn dragging_a_shape_moves_it_in_one_undo_step(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            board.press(point(px(50.0), px(30.0)), cx);
            board.drag(point(px(70.0), px(40.0)), cx);
            board.drag(point(px(90.0), px(50.0)), cx);
            board.release(cx);
            let moved = board.doc.diagram.get(id).map(|e| (e.bounds.x, e.bounds.y));
            assert_eq!(moved, Some((40.0, 20.0)));
            assert_eq!(board.doc.selection, vec![id]);
            board.undo(cx);
            let back = board.doc.diagram.get(id).map(|e| (e.bounds.x, e.bounds.y));
            assert_eq!(back, Some((0.0, 0.0)));
        });
    }

    #[gpui::test]
    fn a_tap_on_the_empty_canvas_clears_the_selection_and_a_drag_there_pans(
        cx: &mut TestAppContext,
    ) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            board.press(point(px(50.0), px(30.0)), cx);
            board.release(cx);
            assert_eq!(board.doc.selection, vec![id]);
            board.press(point(px(300.0), px(400.0)), cx);
            board.release(cx);
            assert!(board.doc.selection.is_empty());
            board.press(point(px(300.0), px(400.0)), cx);
            board.drag(point(px(280.0), px(350.0)), cx);
            board.release(cx);
            assert_eq!((board.doc.ox, board.doc.oy), (-20.0, -50.0));
        });
    }

    #[gpui::test]
    fn a_tap_inside_a_box_near_its_edge_picks_the_box_and_not_its_line(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, _| {
            let below = board.doc.diagram.add(
                ElementKind::Shape {
                    shape: "rect".into(),
                },
                Rect::new(0.0, 160.0, 100.0, 60.0),
                "",
            );
            let line = cardinal_core::edit::connect(&mut board.doc.diagram, id, below);
            assert!(line.is_ok());
            assert_eq!(board.pick(point(px(50.0), px(55.0))), Some(id));
        });
    }

    #[gpui::test]
    fn a_move_turned_into_a_pinch_puts_the_shape_back_and_leaves_no_undo_step(
        cx: &mut TestAppContext,
    ) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            board.press(point(px(50.0), px(30.0)), cx);
            board.drag(point(px(90.0), px(50.0)), cx);
            board.cancel_move();
            board.release(cx);
            let at = board.doc.diagram.get(id).map(|e| (e.bounds.x, e.bounds.y));
            assert_eq!(at, Some((0.0, 0.0)));
            assert_eq!(board.doc.undo(), None);
        });
    }

    #[gpui::test]
    fn duplicate_selects_the_copy_and_undoes_in_one_step(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            board.doc.select(vec![id]);
            board.duplicate_selection(cx);
            assert_eq!(board.doc.diagram.elements.len(), 2);
            assert!(!board.doc.selection.contains(&id));
            assert!(board.doc.undo().is_some());
            assert_eq!(board.doc.diagram.elements.len(), 1);
        });
    }

    #[gpui::test]
    fn link_then_a_tap_on_another_shape_draws_a_line_between_them(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            let below = board.doc.diagram.add(
                ElementKind::Shape {
                    shape: "rect".into(),
                },
                Rect::new(0.0, 160.0, 100.0, 60.0),
                "",
            );
            board.doc.select(vec![id]);
            board.start_link(cx);
            board.press(point(px(50.0), px(190.0)), cx);
            board.release(cx);
            let line = board.doc.diagram.elements.iter().find_map(|e| e.line());
            let ends = line.map(|line| (line.a.element, line.line_end.element));
            assert_eq!(ends, Some((Some(id), Some(below))));
            assert!(board.linking.is_none());
        });
    }

    #[gpui::test]
    fn typed_text_is_kept_in_one_undo_step_when_writing_ends(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            board.update(cx, |board, cx| {
                board.doc.select(vec![id]);
                board.start_writing(window, cx);
                if let Some(input) = board.text_input.clone() {
                    input.update(cx, |state, cx| state.set_value("Approve", window, cx));
                }
                board.finish_writing(cx);
                assert_eq!(
                    board.doc.diagram.get(id).map(|e| e.text.as_str()),
                    Some("Approve")
                );
                assert!(board.doc.undo().is_some());
                assert_eq!(board.doc.diagram.get(id).map(|e| e.text.as_str()), Some(""));
            });
        });
    }

    #[gpui::test]
    fn a_shape_from_the_sheet_lands_in_the_middle_of_the_view_selected(cx: &mut TestAppContext) {
        let (board, _) = board(cx);
        board.update(cx, |board, cx| {
            let Some(tool) = board.placeable().into_iter().find(|t| t.shape().is_some()) else {
                panic!("a flowchart offers shapes");
            };
            board.place(tool, cx);
            let [made] = board.doc.selection.as_slice() else {
                panic!("the new shape is selected");
            };
            let center = board.doc.diagram.get(*made).map(|e| e.bounds.center());
            assert_eq!(
                center.map(|c| (c.x.round(), c.y.round())),
                Some((195.0, 350.0))
            );
        });
    }

    #[gpui::test]
    fn the_link_tool_joins_the_two_shapes_tapped_after_it(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            let below = board.doc.diagram.add(
                ElementKind::Shape {
                    shape: "rect".into(),
                },
                Rect::new(0.0, 160.0, 100.0, 60.0),
                "",
            );
            board.link_tool = true;
            board.press(point(px(50.0), px(30.0)), cx);
            board.release(cx);
            board.press(point(px(50.0), px(190.0)), cx);
            board.release(cx);
            let line = board.doc.diagram.elements.iter().find_map(|e| e.line());
            let ends = line.map(|line| (line.a.element, line.line_end.element));
            assert_eq!(ends, Some((Some(id), Some(below))));
            assert!(!board.link_tool);
        });
    }

    #[gpui::test]
    fn a_finger_picks_a_shape_a_little_outside_its_edge(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, _| {
            assert_eq!(board.pick(point(px(108.0), px(30.0))), Some(id));
            assert_eq!(board.pick(point(px(130.0), px(30.0))), None);
        });
    }

    #[gpui::test]
    fn typed_sizes_and_a_new_dash_each_undo_in_one_step(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            board.doc.select(vec![id]);
            board.measure(super::super::props::Measure::Width, "1", cx);
            board.measure(super::super::props::Measure::Width, "15", cx);
            board.measure(super::super::props::Measure::Width, "150,5", cx);
            board.measure(super::super::props::Measure::X, "40", cx);
            let bounds = board.doc.diagram.get(id).map(|e| e.bounds);
            assert_eq!(bounds.map(|b| (b.x, b.w)), Some((40.0, 150.5)));
            board.restyle("dash", cx, |element| {
                element.set_stroke_dash(cardinal_core::extra::StrokeStyle::Dotted)
            });
            board.undo(cx);
            assert_eq!(
                board.doc.diagram.get(id).map(|e| e.stroke_dash()),
                Some(cardinal_core::extra::StrokeStyle::Solid)
            );
            board.undo(cx);
            let bounds = board.doc.diagram.get(id).map(|e| e.bounds);
            assert_eq!(bounds.map(|b| (b.x, b.w)), Some((0.0, 100.0)));
        });
    }
}
