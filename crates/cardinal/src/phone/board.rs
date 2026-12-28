use std::cell::Cell;
use std::rc::Rc;

use cardinal_core::layout::{self, guides, Hit};
use cardinal_core::{edit, Diagram, Element, ElementId, ElementKind, Point, Rect};
use cardinal_i18n::tr;
use gpui::{
    canvas, div, prelude::*, px, AnyElement, Bounds, ClickEvent, Context, DispatchPhase, Entity,
    EventEmitter, FontWeight, HitboxBehavior, LongPressEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels, Rgba, ScrollEvent, SharedString,
    TouchDragEvent, TouchPhase, Window,
};
use gpui_component::input::{InputEvent, Position, SelectAll, TextareaState};
use gpui_component::Disableable as _;
use gpui_kit_assets::IconName;
use web_time::{Duration, Instant};

use super::{backdrop, look, TAP};
use crate::canvas::layer;
use crate::canvas::surface::{HostsSurface, Look, Surface};
use crate::doc::Document;
use crate::render::scene::Align;
use crate::settings::{Accessibility, Background};
use crate::theme::tokens::{space, Control, TextRole};
use crate::theme::Tokens;
use crate::ui::{self, ButtonSize, ButtonVariant};

/// How far from a shape, in screen pixels, a finger still picks it: a fingertip covers far more than a pointer.
const TOUCH_HIT_PX: f32 = 12.0;
/// The same for a line, which has no inside to land on.
const TOUCH_LINE_PX: f32 = 20.0;

/// How long after a tap on a shape a second one on it opens its text.
const DOUBLE_TAP: Duration = Duration::from_millis(350);
/// How far apart, in screen pixels, two taps on the empty canvas still count as one double tap.
const DOUBLE_TAP_PX: f32 = 40.0;

/// How long the view takes to fly back to the whole diagram.
const FLIGHT: Duration = Duration::from_millis(280);

/// How near an edge of the canvas, in screen pixels, a finger that carries a shape starts moving the view, and the
/// fastest it moves, in pixels per millisecond.
const EDGE_PX: f32 = 36.0;
const EDGE_MOST: f32 = 0.6;

/// From a selected shape to the row of actions over it, clear of its ring and handles.
const ACTIONS_OUT: f32 = 40.0;
/// How wide the row of actions gets: past it, its words would drift apart.
const ACTIONS_MOST: f32 = 412.0;
/// The same for a line between two shapes, which has fewer.
const LINE_ACTIONS_MOST: f32 = 300.0;
/// The least width the text of a line is typed in.
const LEAST_EDITOR: f32 = 120.0;
/// The least room under the floating bar of tools, for a phone without a home indicator.
const LEAST_LIFT: f32 = space::GROUPS;
/// What the canvas keeps free beside a shape's text, both sides together, in diagram units.
const TEXT_MARGINS: f32 = 8.0;
/// What the kit keeps between a field's edge and its text, and past the end of a line for the caret.
const FIELD_INSET: f32 = 10.0;
const CARET_ROOM: f32 = 12.0;
/// How much of a disabled step of the history shows.
const FAINT: f32 = 0.55;
/// How tall a line of the text being typed is, in times its size, in a note and in any other shape: as they are drawn.
const NOTE_LEADING: f32 = 16.0 / 12.0;
const TYPED_LEADING: f32 = 15.0 / 12.0;
/// From the top of the field to its first line.
const FIELD_ABOVE: f32 = 8.0;
/// From the corner of a note to its text, in diagram units.
const NOTE_INSET: (f32, f32) = (8.0, 6.0);
/// From the left of a table to its name, in diagram units.
const TABLE_NAME_INSET: f32 = 10.0;
/// From the left of a table to the names of its fields, in diagram units.
const FIELD_NAMES: f32 = 30.0;
/// The most lines the text being typed shows before it scrolls.
const TYPED_LINES: usize = 40;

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
    /// Sizing the selected shape, `orig` when its handle `handle` was grabbed at `start` in diagram units.
    Resize {
        handle: usize,
        orig: Rect,
        start: Point,
        recorded: bool,
    },
    /// Moving the view with the mouse, last at `last`, or tapping `picked`, a line that cannot be dragged.
    Pan {
        last: gpui::Point<Pixels>,
        travelled: bool,
        picked: Option<ElementId>,
    },
    /// Linking with the finger pressed at `start` on the shape `pressed`, now at `at`; `dragged` once it drew a line
    /// out of it instead of tapping it.
    Link {
        pressed: Option<ElementId>,
        start: gpui::Point<Pixels>,
        at: gpui::Point<Pixels>,
        dragged: bool,
    },
}

/// The text being typed on the canvas.
struct Writing {
    /// The element as it was: its text is taken off the diagram while the field shows it in its place.
    was: Element,
    /// The diagram as it was, since a longer name also moves what is beside its element.
    start: Diagram,
    /// The field of the table `was` being written, instead of the table's name.
    row: Option<usize>,
    /// When the element or the row was made to be written, the diagram without it and the name of the step that
    /// makes it, so making and writing undo together.
    made: Option<(Diagram, String)>,
    /// Where the canvas stood before it moved to keep the element over the keyboard, and the room it moved for.
    resting_oy: f32,
    cleared_for: Option<f32>,
}

/// What a finger landed on, before it is known whether it taps or drags.
#[derive(Clone, Copy, Default)]
struct Landed {
    /// The shape was the whole selection already.
    chosen: bool,
    /// The field of a table under the finger.
    row: Option<(ElementId, usize)>,
    /// The shape to take out of a selection of several if this is a tap.
    leaves: Option<ElementId>,
}

/// Where the view of the canvas is: the zoom, and the place of the diagram's origin in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct View {
    zoom: f32,
    ox: f32,
    pub(super) oy: f32,
}

impl View {
    fn of(doc: &Document) -> Self {
        Self {
            zoom: doc.zoom,
            ox: doc.ox,
            oy: doc.oy,
        }
    }

    fn show(self, doc: &mut Document) {
        (doc.zoom, doc.ox, doc.oy) = (self.zoom, self.ox, self.oy);
    }

    /// The view the share `t` of the way to `to`.
    fn toward(self, to: View, t: f32) -> View {
        let mix = |from: f32, to: f32| from + (to - from) * t;
        View {
            zoom: mix(self.zoom, to.zoom),
            ox: mix(self.ox, to.ox),
            oy: mix(self.oy, to.oy),
        }
    }
}

/// The view flying from one place to another since `started`.
#[derive(Clone, Copy)]
pub(super) struct Flight {
    from: View,
    pub(super) to: View,
    started: Instant,
}

/// How fast, in pixels per millisecond, the view moves along one axis for a finger at `at` between the edges `first`
/// and `last` of the canvas: nothing in the middle, faster the nearer it gets to an edge.
fn edge_speed(at: f32, first: f32, last: f32) -> f32 {
    let into = |gap: f32| ((EDGE_PX - gap) / EDGE_PX).clamp(0.0, 1.0);
    (into(at - first) - into(last - at)) * EDGE_MOST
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
    before_move: Option<Diagram>,
    /// The repaint that hides the zoom percentage; each frame replaces it, which cancels the one before.
    zoom_hide: Option<gpui::Task<()>>,
    /// The shape a line starts from, between a tap on Link and the tap on the shape it goes to.
    pub(super) linking: Option<ElementId>,
    /// Why the last link could not be made, until the next touch.
    refused: Option<String>,
    /// Whether the Link tool is on: the next tap on a shape starts a line, the one after ends it.
    pub(super) link_tool: bool,
    /// The sheet of shapes to add, while it is open.
    pub(super) shapes: Option<super::sheet::Drawer>,
    /// Whether a tap on a shape adds it to the selection or takes it out, instead of selecting it alone.
    pub(super) gathering: bool,
    /// What the finger landed on, for the tap it may turn out to be.
    landed: Landed,
    /// The text being typed, while the keyboard is up.
    writing: Option<Writing>,
    /// The field the text is typed in, made the first time it is needed (it needs a window).
    text_input: Option<Entity<TextareaState>>,
    typing: Option<gpui::Subscription>,
    /// The sheet of properties, while it is open.
    pub(super) props: Option<super::props::Props>,
    /// Whether the sheet of the held shape's actions is open.
    pub(super) held: Option<super::hold::Held>,
    /// Opens that sheet if the finger that landed on a shape is still resting there when it fires.
    hold_timer: Option<gpui::Task<()>>,
    /// What was last tapped, `None` for the empty canvas, where and when.
    tapped: Option<(Option<ElementId>, gpui::Point<Pixels>, Instant)>,
    /// The selection as the finger found it, to give back when its touch turns into a pinch.
    selected_before: Option<Vec<ElementId>>,
    /// The view flying back to the whole diagram.
    pub(super) flight: Option<Flight>,
    /// The view the diagram was last fitted in, to tell whether the user moved it since.
    fitted: Option<View>,
    /// The size of the canvas and the room the bars covered when the view was last placed in it.
    placed_in: Option<(gpui::Size<Pixels>, (f32, f32))>,
    /// Where the finger that carries a shape or a new line is, and when the view last moved for it.
    carrying: Option<(gpui::Point<Pixels>, Instant)>,
    /// Whether the menu of the top bar is open, and how many times it opened, which numbers its arrival.
    menu_open: bool,
    menu_openings: u64,
    /// How much of the canvas the bars over it cover, at its top and at its bottom.
    pub(super) covered: (f32, f32),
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
            surface: Surface::ringed(crate::canvas::Ring {
                line: look::canvas::RING_LINE,
                out: look::canvas::RING_OUT,
                radius: look::canvas::RING_RADIUS,
                grows: false,
                heads: true,
            }),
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
            shapes: None,
            gathering: false,
            landed: Landed::default(),
            writing: None,
            text_input: None,
            typing: None,
            props: None,
            held: None,
            hold_timer: None,
            tapped: None,
            selected_before: None,
            flight: None,
            fitted: None,
            placed_in: None,
            carrying: None,
            menu_open: false,
            menu_openings: 0,
            covered: (0.0, 0.0),
        }
    }

    pub(crate) fn doc(&self) -> &Document {
        &self.doc
    }

    /// Paints the canvas and its bars with `tokens` from now on.
    pub(super) fn set_look(
        &mut self,
        tokens: Tokens,
        background: (Background, Rgba),
        cx: &mut Context<Self>,
    ) {
        self.tokens = tokens;
        self.background = background;
        cx.notify();
    }

    /// Closes what is open over the canvas, or leaves it when nothing is.
    #[cfg(any(target_family = "wasm", test))]
    pub(super) fn step_back(&mut self, cx: &mut Context<Self>) {
        if self.writing.is_some() {
            self.finish_writing(cx);
        } else if self.held.is_some() {
            self.close_hold(cx);
        } else if self.props.is_some() {
            self.close_props(cx);
        } else if self.shapes.as_ref().is_some_and(|sheet| !sheet.closing()) {
            self.close_shapes(cx);
        } else if self.menu_open {
            self.menu_open = false;
            cx.notify();
        } else {
            cx.emit(Closed);
        }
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
        if let Some((before, _)) = self.put_text_back().and_then(|writing| writing.made) {
            self.doc.diagram = before;
        }
        let blank = Document::blank(self.doc.id, self.doc.diagram.kind, 1);
        std::mem::replace(&mut self.doc, blank)
    }

    /// The diagram point in the middle of the canvas the bars leave uncovered.
    pub(super) fn view_center(&self) -> Point {
        let (top, bottom) = self.covered;
        let mut center = self.bounds.get().center();
        center.y += px((top - bottom) / 2.0);
        self.to_diagram(center)
    }

    /// The part of the diagram the bars leave uncovered, less a margin.
    pub(super) fn free_view(&self) -> Rect {
        let size = self.bounds.get().size;
        let (top, bottom) = self.covered;
        let margin = space::GROUPS;
        let zoom = self.doc.zoom.max(f32::EPSILON);
        let (w, h) = (
            f32::from(size.width) - 2.0 * margin,
            f32::from(size.height) - top - bottom - 2.0 * margin,
        );
        let center = self.view_center();
        let (w, h) = (w.max(0.0) / zoom, h.max(0.0) / zoom);
        Rect::new(center.x - w / 2.0, center.y - h / 2.0, w, h)
    }

    /// The shape a finger at `point` picks, leaving out lines: what a line can start or end on.
    fn pick_shape(&self, point: gpui::Point<Pixels>) -> Option<ElementId> {
        self.pick_near(point, 0.0)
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

    /// `point`, in diagram units, in pixels from the canvas's corner.
    fn on_canvas(&self, point: Point) -> (f32, f32) {
        (
            self.doc.ox + point.x * self.doc.zoom,
            self.doc.oy + point.y * self.doc.zoom,
        )
    }

    /// The one selected element that can be sized, when its handles have room.
    fn sizable(&self) -> Option<&Element> {
        if self.link_tool {
            return None;
        }
        let [only] = self.doc.selection.as_slice() else {
            return None;
        };
        self.doc.diagram.get(*only).filter(|element| {
            element.kind.is_box()
                && !element.locked
                && !self.doc.read_only
                && !self.gathering
                && crate::canvas::grips_fit(layout::drawn_bounds(element), self.doc.zoom)
        })
    }

    /// The four handles on the corners of the ring around `element`, each with its number among
    /// [`crate::canvas::handles`] and its place in pixels from the canvas's corner.
    fn grips(&self, element: &Element) -> [(usize, (f32, f32)); 4] {
        let ring = layout::drawn_bounds(element).inflate(look::canvas::RING_OUT / self.doc.zoom);
        let at = |corner: Point| self.on_canvas(layout::to_world(element, corner));
        [
            (0, at(Point::new(ring.x, ring.y))),
            (2, at(Point::new(ring.right(), ring.y))),
            (4, at(Point::new(ring.right(), ring.bottom()))),
            (6, at(Point::new(ring.x, ring.bottom()))),
        ]
    }

    /// The handle of the selected shape a finger at `point` grabs, and the shape's bounds. Inside the shape a handle
    /// gives way to the middle of it, so a small shape can still be moved.
    fn grip_under(&self, point: gpui::Point<Pixels>) -> Option<(usize, Rect)> {
        let element = self.sizable()?;
        let origin = self.bounds.get().origin;
        let (x, y) = (f32::from(point.x - origin.x), f32::from(point.y - origin.y));
        let inside = layout::drawn_bounds(element)
            .contains(layout::to_local(element, self.to_diagram(point)));
        let bounds = element.bounds;
        let reach = |side: f32| {
            let most = TAP / 2.0;
            if inside {
                most.min(side * self.doc.zoom / 4.0)
            } else {
                most
            }
        };
        let (reach_x, reach_y) = (reach(bounds.w), reach(bounds.h));
        self.grips(element)
            .into_iter()
            .map(|(handle, (hx, hy))| (handle, (hx - x).abs(), (hy - y).abs()))
            .filter(|(_, dx, dy)| *dx <= reach_x && *dy <= reach_y)
            .min_by(|a, b| (a.1 + a.2).total_cmp(&(b.1 + b.2)))
            .map(|(handle, ..)| (handle, bounds))
    }

    /// The locked element a finger at `point` is on, when nothing that can be picked is over it.
    fn locked_under(&self, point: gpui::Point<Pixels>) -> Option<ElementId> {
        if self.doc.read_only {
            return None;
        }
        let diagram = &self.doc.diagram;
        let hit = layout::hit_any(diagram, self.to_diagram(point), 1.0)?;
        diagram.get(hit.id()).filter(|e| e.locked).map(|e| e.id)
    }

    /// The field of a table under a finger at `point`.
    fn row_under(&self, point: gpui::Point<Pixels>) -> Option<(ElementId, usize)> {
        let reach = layout::Reach {
            shape: 1.0,
            line: 1.0,
        };
        match layout::hit_within(&self.doc.diagram, self.to_diagram(point), reach)? {
            Hit::Field(table, i) => Some((table, i)),
            _ => None,
        }
    }

    /// The element a finger at `point` picks, as the selection would take it. A locked one under the finger hides what
    /// is behind it.
    fn pick(&self, point: gpui::Point<Pixels>) -> Option<ElementId> {
        self.pick_near(point, TOUCH_LINE_PX)
    }

    /// [`Self::pick`], taking lines up to `line_px` screen pixels away.
    fn pick_near(&self, point: gpui::Point<Pixels>, line_px: f32) -> Option<ElementId> {
        if self.locked_under(point).is_some() {
            return None;
        }
        let at = self.to_diagram(point);
        let diagram = &self.doc.diagram;
        let reach = layout::Reach {
            shape: TOUCH_HIT_PX / self.doc.zoom,
            line: line_px / self.doc.zoom,
        };
        let hit = layout::hit_within(diagram, at, reach)?;
        Some(diagram.pick_target(hit.id(), &self.doc.selection))
    }

    /// Whether dragging `id` moves it. A line between two shapes goes where they go, so a drag on it moves the view.
    fn draggable(&self, id: ElementId) -> bool {
        !self.doc.read_only
            && self
                .doc
                .diagram
                .get(id)
                .is_some_and(|element| !attached(element))
    }

    /// Whether a finger that lands at `point` holds something it can drag; elsewhere its drag moves the view.
    fn grabs(&self, point: gpui::Point<Pixels>) -> bool {
        if self.link_tool {
            return self.pick_shape(point).is_some();
        }
        self.grip_under(point).is_some() || self.pick(point).is_some_and(|id| self.draggable(id))
    }

    /// Starts a gesture at `point`: on a shape it selects the shape and starts moving the selection, elsewhere it
    /// starts moving the view.
    fn press(&mut self, point: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        self.refused = None;
        self.hold_timer = None;
        self.landed = Landed::default();
        if self.writing.is_some() {
            self.finish_writing(cx);
            cx.notify();
            return;
        }
        self.close_shapes(cx);
        self.flight = None;
        self.selected_before = Some(self.doc.selection.clone());
        if self.link_tool {
            self.gesture = Gesture::Link {
                pressed: self.pick_shape(point),
                start: point,
                at: point,
                dragged: false,
            };
            cx.notify();
            return;
        }
        if let Some((handle, orig)) = self.grip_under(point) {
            self.gesture = Gesture::Resize {
                handle,
                orig,
                start: self.to_diagram(point),
                recorded: false,
            };
            cx.notify();
            return;
        }
        match self.pick(point) {
            Some(id) if self.draggable(id) => {
                self.landed = Landed {
                    chosen: self.doc.selection == [id],
                    row: self.row_under(point).filter(|(table, _)| *table == id),
                    leaves: (self.gathering && self.doc.selection.contains(&id)).then_some(id),
                };
                if !self.doc.selection.contains(&id) {
                    let mut chosen = Vec::new();
                    if self.gathering {
                        chosen = self.doc.selection.clone();
                    }
                    chosen.push(id);
                    self.doc.select(chosen);
                }
                self.gesture = Gesture::Move {
                    start: self.to_diagram(point),
                    moved: Point::default(),
                    recorded: false,
                };
            }
            picked => {
                self.gesture = Gesture::Pan {
                    last: point,
                    travelled: false,
                    picked: picked.filter(|_| !self.doc.read_only),
                }
            }
        }
        cx.notify();
    }

    fn drag(&mut self, point: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        match self.gesture {
            Gesture::None => {}
            Gesture::Pan { last, picked, .. } => {
                self.doc.ox += f32::from(point.x - last.x);
                self.doc.oy += f32::from(point.y - last.y);
                self.gesture = Gesture::Pan {
                    last: point,
                    travelled: true,
                    picked,
                };
                cx.notify();
            }
            Gesture::Link {
                pressed,
                start,
                dragged,
                ..
            } => {
                let away = f32::from(point.x - start.x).hypot(f32::from(point.y - start.y));
                let dragged = dragged || (pressed.is_some() && away > HOLD_SLOP_PX);
                if let (true, None, Some(id)) = (dragged, self.linking, pressed) {
                    self.linking = Some(id);
                    self.doc.select(vec![id]);
                }
                self.carry(point);
                self.gesture = Gesture::Link {
                    pressed,
                    start,
                    at: point,
                    dragged,
                };
                cx.notify();
            }
            Gesture::Resize {
                handle,
                orig,
                start,
                recorded,
            } => {
                let at = self.to_diagram(point);
                let Some(id) = self.doc.selection.first().copied() else {
                    return;
                };
                if !recorded {
                    self.before_move = Some(self.doc.diagram.clone());
                }
                if let Some(element) = self.doc.diagram.get_mut(id) {
                    let ratio = element.picture.is_some();
                    element.bounds =
                        crate::canvas::resized(element, orig, handle, (start, at), ratio);
                }
                self.doc.touch();
                self.gesture = Gesture::Resize {
                    handle,
                    orig,
                    start,
                    recorded: true,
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
                self.carry(point);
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

    /// Remembers where the finger that carries something is, for [`Self::follow_edge`].
    fn carry(&mut self, point: gpui::Point<Pixels>) {
        let since = self.carrying.map_or_else(Instant::now, |(_, since)| since);
        self.carrying = Some((point, since));
    }

    /// Moves the view while the finger carries something near an edge of the canvas, so it can go further than the
    /// screen, and asks for the next step.
    fn follow_edge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let carries = matches!(
            self.gesture,
            Gesture::Move { recorded: true, .. } | Gesture::Link { dragged: true, .. }
        );
        let Some((point, since)) = self.carrying.filter(|_| carries) else {
            self.carrying = None;
            return;
        };
        let now = Instant::now();
        self.carrying = Some((point, now));
        let canvas = self.bounds.get();
        let (top, bottom) = self.covered;
        let (left, right) = (f32::from(canvas.left()), f32::from(canvas.right()));
        let (above, below) = (
            f32::from(canvas.top()) + top,
            f32::from(canvas.bottom()) - bottom,
        );
        let vx = edge_speed(f32::from(point.x), left, right);
        let vy = edge_speed(f32::from(point.y), above, below);
        if vx == 0.0 && vy == 0.0 {
            return;
        }
        // A finger that waited in the middle, or a slow frame, must not make the view jump.
        let ms = (now.saturating_duration_since(since).as_secs_f32() * 1000.0).min(32.0);
        cx.on_next_frame(window, move |this, _, cx| {
            this.doc.ox += vx * ms;
            this.doc.oy += vy * ms;
            this.drag(point, cx);
            cx.notify();
        });
    }

    /// Ends the gesture. A move drops the selection where it is; a press on the empty canvas that did not move the
    /// view clears the selection.
    fn release(&mut self, cx: &mut Context<Self>) {
        self.selected_before = None;
        self.carrying = None;
        match std::mem::replace(&mut self.gesture, Gesture::None) {
            Gesture::None => {}
            Gesture::Pan {
                travelled, picked, ..
            } => {
                if !travelled {
                    let mut chosen = Vec::new();
                    match picked {
                        None => self.gathering = false,
                        Some(id) if self.gathering => {
                            chosen = self.doc.selection.clone();
                            match chosen.iter().position(|other| *other == id) {
                                Some(i) => {
                                    chosen.remove(i);
                                }
                                None => chosen.push(id),
                            }
                            self.gathering = !chosen.is_empty();
                        }
                        Some(id) => chosen.push(id),
                    }
                    if self.doc.selection != chosen {
                        self.doc.select(chosen);
                    }
                }
            }
            Gesture::Link {
                pressed,
                at,
                dragged,
                ..
            } => self.end_link(pressed, at, dragged, cx),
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
            Gesture::Resize { recorded, .. } => {
                if let (true, Some(before)) = (recorded, self.before_move.take()) {
                    let after = std::mem::replace(&mut self.doc.diagram, before);
                    self.doc.commit(tr!("canvas.edit.resize"), after);
                    cx.emit(Edited);
                }
            }
        }
        cx.notify();
    }

    /// Ends the gesture of a finger or the mouse at `point` as [`Self::release`] does; the second of two quick taps
    /// opens the text of what it hits, or shows the whole diagram on the empty canvas.
    fn lift(&mut self, point: gpui::Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let still = matches!(
            self.gesture,
            Gesture::Move {
                recorded: false,
                ..
            } | Gesture::Resize {
                recorded: false,
                ..
            } | Gesture::Pan {
                travelled: false,
                ..
            }
        );
        self.release(cx);
        let before = self.tapped.take();
        let landed = std::mem::take(&mut self.landed);
        if self.gathering {
            if let Some(id) = landed.leaves.filter(|_| still) {
                let rest = self.doc.selection.iter().copied();
                self.doc.select(rest.filter(|other| *other != id).collect());
                self.gathering = !self.doc.selection.is_empty();
                cx.notify();
            }
            return;
        }
        if !still {
            return;
        }
        let only = match self.doc.selection.as_slice() {
            [] => None,
            [only] => Some(*only),
            _ => return,
        };
        let now = Instant::now();
        let again = before.is_some_and(|(tapped, at, when)| {
            let apart = f32::from(point.x - at.x).hypot(f32::from(point.y - at.y));
            tapped == only
                && (only.is_some() || apart <= DOUBLE_TAP_PX)
                && now.saturating_duration_since(when) <= DOUBLE_TAP
        });
        match (again, only) {
            (true, Some(_)) => {
                self.doc.field = landed.row;
                self.start_writing(window, cx);
            }
            (true, None) => self.show_all(cx),
            (false, _) => {
                self.doc.field = landed.row.filter(|_| landed.chosen);
                self.tapped = Some((only, point, now));
            }
        }
    }

    /// Flies the view to the whole diagram, in the room the bars leave.
    fn show_all(&mut self, cx: &mut Context<Self>) {
        let from = View::of(&self.doc);
        self.fit();
        let to = View::of(&self.doc);
        if !cx.reduce_motion() {
            from.show(&mut self.doc);
            self.flight = Some(Flight {
                from,
                to,
                started: Instant::now(),
            });
        }
        cx.notify();
    }

    /// Glides the view up or down until its top offset is `oy`.
    pub(super) fn glide_oy(&mut self, oy: f32, cx: &mut Context<Self>) {
        let from = View::of(&self.doc);
        let to = View { oy, ..from };
        if cx.reduce_motion() {
            to.show(&mut self.doc);
        } else {
            self.flight = Some(Flight {
                from,
                to,
                started: Instant::now(),
            });
        }
        cx.notify();
    }

    /// Fits the whole diagram in the room the bars leave.
    fn fit(&mut self) {
        let size = self.bounds.get().size;
        let (top, bottom) = self.covered;
        let height = f32::from(size.height) - top - bottom;
        crate::workspace::fit(&mut self.doc, f32::from(size.width), height);
        self.doc.oy += top;
        self.fitted = Some(View::of(&self.doc));
    }

    /// Moves the view along its flight, if it is in one, and asks for the next frame.
    fn follow_flight(&mut self, window: &mut Window) {
        let Some(flight) = self.flight else {
            return;
        };
        let elapsed = Instant::now().saturating_duration_since(flight.started);
        let t = (elapsed.as_secs_f32() / FLIGHT.as_secs_f32()).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        flight.from.toward(flight.to, eased).show(&mut self.doc);
        if t < 1.0 {
            window.request_animation_frame();
        } else {
            flight.to.show(&mut self.doc);
            self.flight = None;
        }
    }

    /// Places the view again after the phone turned: a diagram shown whole is shown whole again, any other view keeps
    /// what was in its middle there.
    fn follow_turn(&mut self) {
        let size = self.bounds.get().size;
        if self.placed_in.is_some_and(|(before, _)| before == size) {
            return;
        }
        let placed = self.placed_in.replace((size, self.covered));
        // The keyboard changes only the height.
        let Some((before, covered)) = placed.filter(|(before, _)| {
            before.width != size.width && before.width > px(0.0) && self.writing.is_none()
        }) else {
            return;
        };
        self.flight = None;
        if self.fitted == Some(View::of(&self.doc)) {
            self.fit();
        } else {
            let middle = |size: gpui::Size<Pixels>, (top, bottom): (f32, f32)| {
                (
                    f32::from(size.width) / 2.0,
                    (f32::from(size.height) + top - bottom) / 2.0,
                )
            };
            let (from, to) = (middle(before, covered), middle(size, self.covered));
            self.doc.ox += to.0 - from.0;
            self.doc.oy += to.1 - from.1;
        }
    }

    /// Waits for the finger that just landed on a shape at `point` to rest there long enough to open the sheet of its
    /// actions. The engine offers no long press once a drag has claimed the touch, so the board times it itself.
    fn arm_hold(&mut self, point: gpui::Point<Pixels>, cx: &mut Context<Self>) {
        let on_shape = matches!(self.gesture, Gesture::Move { .. });
        let on_locked =
            matches!(self.gesture, Gesture::Pan { .. }) && self.locked_under(point).is_some();
        if !on_shape && !on_locked {
            return;
        }
        self.hold_timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOLD_DELAY).await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    this.hold_timer = None;
                    let Some(id) = this.pick(point).or_else(|| this.locked_under(point)) else {
                        return;
                    };
                    this.cancel_move();
                    this.gesture = Gesture::None;
                    this.open_hold(id, cx);
                });
            }
        }));
    }

    /// Drops the move, the sizing or the link in progress, if any, putting the shapes and the selection back as it
    /// found them, and stops waiting for the finger to rest long enough to open the shape's actions.
    fn cancel_move(&mut self) {
        self.hold_timer = None;
        self.tapped = None;
        if let Some(before) = self.selected_before.take() {
            self.doc.select(before);
        }
        if let Gesture::Link { dragged, .. } = self.gesture {
            self.gesture = Gesture::None;
            if dragged {
                self.linking = None;
            }
        }
        if let Gesture::Move { .. } | Gesture::Resize { .. } = self.gesture {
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
        self.flight = None;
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
        if self.held.is_some() || self.menu_open {
            return;
        }
        let Some(pinch) = super::fingers::current() else {
            if self.pinch.take().is_some() {
                self.zoom_shown = Some(Instant::now() + ZOOM_SHOWN);
            }
            return;
        };
        self.cancel_move();
        self.flight = None;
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

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        if self.finish_writing(cx) == Written::Dropped {
            return;
        }
        self.stop_linking();
        if self.doc.undo().is_some() {
            self.drop_locked();
            cx.emit(Edited);
            cx.notify();
        }
    }

    fn redo(&mut self, cx: &mut Context<Self>) {
        self.finish_writing(cx);
        self.stop_linking();
        if self.doc.redo().is_some() {
            self.drop_locked();
            cx.emit(Edited);
            cx.notify();
        }
    }

    pub(super) fn delete_selection(&mut self, cx: &mut Context<Self>) {
        let ids = self.doc.selection.clone();
        if ids.is_empty() {
            return;
        }
        if let Some((table, i)) = self.doc.field.take() {
            self.doc
                .edit(tr!("workspace.edit.delete_field"), |diagram| {
                    edit::remove_field(diagram, table, i)
                });
            cx.emit(Edited);
            cx.notify();
            return;
        }
        self.gathering = false;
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
        self.reveal_selection();
        cx.emit(Edited);
        cx.notify();
    }

    /// Ends a touch of the link tool at `at` that began on `pressed`. A tap picks the shape the line starts from, then
    /// the one it goes to; a drag draws it from one to the other. A tap on nothing, or on the first shape again, lets
    /// go of the tool.
    fn end_link(
        &mut self,
        pressed: Option<ElementId>,
        at: gpui::Point<Pixels>,
        dragged: bool,
        cx: &mut Context<Self>,
    ) {
        let target = if dragged {
            self.pick_shape(at)
        } else {
            pressed
        };
        match (self.linking, target) {
            (Some(from), Some(to)) if from != to => self.link(from, to, cx),
            (Some(_), _) if dragged => self.linking = None,
            (Some(_), _) => self.stop_linking(),
            (None, Some(from)) => {
                self.doc.select(vec![from]);
                self.linking = Some(from);
            }
            (None, None) => {}
        }
    }

    /// Draws a line from `from` to `to` the way the diagram's kind links shapes, and selects what it made. When the
    /// kind does not link them it says why, and the tool stays on for another shape.
    fn link(&mut self, from: ElementId, to: ElementId, cx: &mut Context<Self>) {
        let mut next = self.doc.diagram.clone();
        match edit::connect(&mut next, from, to) {
            Ok(made) => {
                self.doc.commit(tr!("phone.link"), next);
                self.doc.select(made.into_iter().take(1).collect());
                self.stop_linking();
                cx.emit(Edited);
            }
            Err(reason) => self.refused = Some(reason),
        }
    }

    /// Whether the selection is one element whose text is written on the canvas.
    pub(super) fn writable(&self) -> bool {
        let [only] = self.doc.selection.as_slice() else {
            return false;
        };
        self.doc.diagram.get(*only).is_some_and(|e| {
            crate::canvas::text_edit::editable_in_place(e) || cardinal_core::uml::is_class_box(e)
        })
    }

    /// Lets go of the link tool.
    pub(super) fn stop_linking(&mut self) {
        self.link_tool = false;
        self.linking = None;
    }

    /// Takes the link tool, or lets go of it. The one selected shape is where the line starts.
    pub(super) fn toggle_link(&mut self, cx: &mut Context<Self>) {
        if self.link_tool {
            self.stop_linking();
        } else {
            self.link_tool = true;
            self.linking = match self.doc.selection.as_slice() {
                [only] => Some(*only),
                _ => None,
            }
            .filter(|id| {
                let element = self.doc.diagram.get(*id);
                element.is_some_and(|e| !e.kind.is_line() && !e.locked)
            });
            if self.linking.is_none() {
                self.doc.select(Vec::new());
            }
        }
        cx.notify();
    }

    /// Opens the keyboard on the text of the one selected element, or of the field of it that is selected.
    pub(super) fn start_writing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.write(None, window, cx);
    }

    /// Opens the keyboard as [`Self::start_writing`] does, on what was `made` to be written: the diagram without it
    /// and the name of the step that makes it.
    pub(super) fn write(
        &mut self,
        made: Option<(Diagram, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let [only] = self.doc.selection.as_slice() else {
            return;
        };
        if !self.writable() {
            return;
        }
        let Some(was) = self.doc.diagram.get(*only).cloned() else {
            return;
        };
        self.stop_linking();
        let row = self
            .doc
            .field
            .filter(|(table, _)| *table == was.id)
            .map(|(_, i)| i);
        let field = row.and_then(|i| was.table()?.fields.get(i));
        let text = field.map_or_else(|| was.text.clone(), edit::field_text);
        let last = text.matches('\n').count() as u32;
        let replaces = made.is_some();
        let input = self.text_input.clone().unwrap_or_else(|| {
            let input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, TYPED_LINES));
            self.typing = Some(cx.subscribe(
                &input,
                |this: &mut Self, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.follow_typing(cx);
                    }
                },
            ));
            self.text_input = Some(input.clone());
            input
        });
        input.update(cx, |state, cx| state.set_value(text, window, cx));
        // Deferred: the tap that opened the field would hand the focus back to the canvas. The caret goes to the end, where
        // a correction or an addition usually starts; the field stops it at the end of the line. The name a new element
        // starts with is selected whole, for the first letter typed to replace it.
        cx.defer_in(window, move |_, window, cx| {
            input.update(cx, |state, cx| {
                state.set_cursor_position(Position::new(last, u32::MAX), window, cx)
            });
            if replaces {
                window.dispatch_action(Box::new(SelectAll), cx);
            }
        });
        self.close_shapes(cx);
        self.writing = Some(Writing {
            was,
            start: self.doc.diagram.clone(),
            row,
            made,
            resting_oy: self.doc.oy,
            cleared_for: None,
        });
        self.hide_written();
        cx.notify();
    }

    /// Takes the text being written off the diagram, where the field stands in for it.
    fn hide_written(&mut self) {
        let Some((id, row)) = self.writing.as_ref().map(|w| (w.was.id, w.row)) else {
            return;
        };
        let Some(element) = self.doc.diagram.get_mut(id) else {
            return;
        };
        if let (ElementKind::Table(table), Some(i)) = (&mut element.kind, row) {
            if let Some(field) = table.fields.get_mut(i) {
                field.name.clear();
                field.data_type.clear();
            }
        } else {
            if cardinal_core::uml::is_class_box(element) {
                // The lines between its parts are typed too, which makes the text taller than the box.
                let lines = element.text.split('\n').count() as f32;
                let line = crate::text_style::font_size(element) * TYPED_LEADING;
                let typed = lines * line + 2.0 * NOTE_INSET.1;
                element.bounds.h = element.bounds.h.max(typed.ceil());
            }
            element.text.clear();
            element.rich = None;
        }
        self.doc.touch();
    }

    /// Gives the element the size its text needs as it is typed, so the text never runs out of its shape.
    fn follow_typing(&mut self, cx: &mut Context<Self>) {
        let (Some(writing), Some(input)) = (&self.writing, &self.text_input) else {
            return;
        };
        let (id, row) = (writing.was.id, writing.row);
        let text = input.read(cx).value().to_string();
        let before = self.doc.diagram.get(id).map(|e| e.bounds);
        self.doc.diagram = writing.start.clone();
        if row.is_none() {
            crate::text_style::rewrite(&mut self.doc.diagram, id, text);
        }
        self.hide_written();
        let grew = self.doc.diagram.get(id).map(|e| e.bounds) != before;
        if let Some(writing) = self.writing.as_mut().filter(|_| grew) {
            writing.cleared_for = None;
        }
        cx.notify();
    }

    /// Gives the element being written the text it had, and the canvas its place, ending the writing.
    fn put_text_back(&mut self) -> Option<Writing> {
        let writing = self.writing.take()?;
        self.doc.diagram = writing.start.clone();
        self.doc.touch();
        self.doc.oy = writing.resting_oy;
        Some(writing)
    }

    /// Moves the canvas up so what is being written shows over the keyboard, again when the room over it changes.
    fn clear_writing(&mut self) {
        let height = f32::from(self.bounds.get().size.height);
        let room = height - self.covered.1;
        let Some(writing) = self
            .writing
            .as_mut()
            .filter(|writing| writing.cleared_for != Some(room))
        else {
            return;
        };
        writing.cleared_for = Some(room);
        self.doc.oy = writing.resting_oy;
        self.rise_above(room);
    }

    /// Moves the canvas up so the selection, or the text being written on a line, shows above `room` pixels from its
    /// top, without pushing its top under the top bar.
    pub(super) fn rise_above(&mut self, room: f32) {
        let diagram = &self.doc.diagram;
        let written = self
            .writing
            .as_ref()
            .filter(|writing| writing.was.kind.is_line())
            .and_then(|writing| layout::line_text_slot(&layout::drawn_route(diagram, &writing.was)))
            .map(|(place, _)| place);
        let Some(rect) = written.or_else(|| guides::drawn_extent(diagram, &self.doc.selection))
        else {
            return;
        };
        let clear = space::ROWS + look::canvas::HANDLE;
        let (_, top) = self.on_canvas(Point::new(rect.x, rect.y));
        let (_, bottom) = self.on_canvas(Point::new(rect.x, rect.bottom()));
        let shift = (bottom + clear - room).min(top - clear - self.covered.0);
        if shift > 0.0 {
            self.doc.oy -= shift;
        }
    }

    /// Keeps what was typed, as one undo step, and lowers the keyboard. A new note left empty goes away.
    pub(super) fn finish_writing(&mut self, cx: &mut Context<Self>) -> Written {
        let Some(writing) = self.put_text_back() else {
            return Written::Nothing;
        };
        let Some(input) = &self.text_input else {
            return Written::Nothing;
        };
        cx.notify();
        let text = input.read(cx).value().trim_end().to_string();
        let (id, row) = (writing.was.id, writing.row);
        let note = matches!(writing.was.kind, ElementKind::Text);
        let bare = note && edit::bare_text(&self.doc.diagram, &writing.was);
        let empty = text.trim().is_empty();
        let change = |diagram: &mut Diagram| match row {
            Some(i) => edit::write_field(diagram, id, i, &text),
            None if bare && empty => edit::delete(diagram, &[id]),
            None => crate::text_style::rewrite(diagram, id, text.clone()),
        };
        if let Some((before, label)) = writing.made {
            if note && empty {
                self.doc.diagram = before;
                self.doc.touch();
                self.doc.select(Vec::new());
                return Written::Dropped;
            }
            let mut after = std::mem::replace(&mut self.doc.diagram, before);
            change(&mut after);
            self.doc.commit(&label, after);
            self.reveal_selection();
            cx.emit(Edited);
            return Written::Kept;
        }
        let same = match row.and_then(|i| writing.was.table()?.fields.get(i)) {
            Some(field) => edit::field_text(field) == text,
            None => writing.was.text == text,
        };
        if same {
            return Written::Nothing;
        }
        self.doc.edit(tr!("canvas.edit.write_text"), change);
        let diagram = &self.doc.diagram;
        self.doc.selection.retain(|id| diagram.get(*id).is_some());
        self.reveal_selection();
        cx.emit(Edited);
        Written::Kept
    }

    /// Moves the view the least that brings the whole selection out from under the bars and in from the sides, when it
    /// fits there.
    pub(super) fn reveal_selection(&mut self) {
        let Some(rect) = guides::drawn_extent(&self.doc.diagram, &self.doc.selection) else {
            return;
        };
        let size = self.bounds.get().size;
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        let margin = space::ROWS + look::canvas::HANDLE;
        let (covered_top, covered_bottom) = self.covered;
        let (left, top) = self.on_canvas(Point::new(rect.x, rect.y));
        let (right, bottom) = self.on_canvas(Point::new(rect.right(), rect.bottom()));
        self.doc.ox += nudge((left, right), (margin, width - margin));
        self.doc.oy += nudge(
            (top, bottom),
            (covered_top + margin, height - covered_bottom - margin),
        );
    }

    /// The field where the text is typed, over the place it has on the canvas.
    fn render_field(&self, window: &Window, cx: &gpui::App) -> Option<AnyElement> {
        let writing = self.writing.as_ref()?;
        let was = &writing.was;
        let input = self.text_input.as_ref()?;
        let element = self.doc.diagram.get(was.id)?;
        let note = matches!(was.kind, ElementKind::Text);
        let table = matches!(was.kind, ElementKind::Table(_));
        let class = cardinal_core::uml::is_class_box(was);
        let label = (!note && !table && !class && was.line().is_none())
            .then_some(element)
            .and_then(|e| super::label::label_of(&self.doc.diagram, e, &self.tokens));
        let units = label.map_or_else(|| crate::text_style::font_size(was), |label| label.size);
        let leading = if note { NOTE_LEADING } else { TYPED_LEADING };
        let down = note || class || label.is_some_and(|label| label.down);
        // The text of a line is typed where it is drawn, beside its path.
        let slot = was
            .kind
            .is_line()
            .then(|| layout::drawn_route(&self.doc.diagram, was))
            .and_then(|route| layout::line_text_slot(&route));
        let bounds = element.bounds;
        let inside = |(x, y): (f32, f32)| {
            Rect::new(
                bounds.x + x,
                bounds.y + y,
                bounds.w - 2.0 * x,
                bounds.h - 2.0 * y,
            )
        };
        let place = match (writing.row, label, slot) {
            (_, _, Some((place, _))) => place,
            (Some(i), _, None) => {
                let row = was.table()?.rows().iter().position(|r| *r == i)?;
                let bounds = layout::drawn_bounds(element);
                let top = layout::row_top(bounds, row);
                Rect::new(
                    bounds.x + FIELD_NAMES,
                    top,
                    bounds.w - FIELD_NAMES,
                    layout::ROW_H,
                )
            }
            (None, Some(label), None) => {
                let middle = label.line.center().y;
                let (top, h) = if down {
                    let top = middle - units * leading / 2.0;
                    (top, bounds.bottom() - top)
                } else {
                    (middle - bounds.h / 2.0, bounds.h)
                };
                Rect::new(label.line.x, top, label.line.w, h)
            }
            (None, None, None) if note || class => inside(NOTE_INSET),
            (None, None, None) => crate::canvas::text_edit::text_place(&self.doc.diagram, element),
        };
        let (x, y) = self.on_canvas(Point::new(place.x, place.y));
        let (w, h) = (place.w * self.doc.zoom, place.h * self.doc.zoom);
        let size = units * self.doc.zoom;
        let color = was
            .style
            .text_color
            .map_or(self.tokens.ink, crate::inspector::colors::rgba);
        let align = match (slot, label, was.style.align) {
            (Some((_, align)), _, _) => align.into(),
            (None, Some(label), _) => label.align,
            (None, None, Some(align)) => align.into(),
            (None, None, None) if note || table || class => Align::Left,
            (None, None, None) => Align::Center,
        };
        let name = table && writing.row.is_none();
        let bold = name || label.is_some_and(|label| label.bold);
        let weight = if bold {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        };
        // The kit aligns only one-line fields, so the field is as wide as its longest line and sits where the text goes.
        let text = input.read(cx).value();
        let room = match label {
            Some(_) => w - TEXT_MARGINS * self.doc.zoom,
            None if note => w,
            None => w.max(LEAST_EDITOR),
        };
        let lines = crate::render::scene::wrap(&text, room / self.doc.zoom, units);
        let longest = if slot.is_some() {
            text.split('\n')
                .map(|line| text_width(line, size, weight, window))
                .fold(0.0, f32::max)
                .min(f32::from(self.bounds.get().size.width))
        } else if note && lines.len() <= text.lines().count() {
            w
        } else if writing.row.is_some() || crate::text_style::named(&was.kind) {
            text_width(&text, size, weight, window)
        } else {
            lines
                .iter()
                .map(|line| text_width(line, size, weight, window))
                .fold(0.0, f32::max)
        };
        let name = if name {
            TABLE_NAME_INSET * self.doc.zoom
        } else {
            0.0
        };
        let left = match align {
            Align::Left => x + name,
            Align::Right => x + w - longest,
            Align::Center => x + (w - longest) / 2.0,
        };
        // The kit breaks a line when the space after its last word does not fit.
        let caret = CARET_ROOM + text_width(" ", size, weight, window);
        let above = if down { FIELD_ABOVE } else { 0.0 };
        Some(
            div()
                .id("phone-text-field")
                .occlude()
                .absolute()
                .left(px(left - FIELD_INSET))
                .top(px(y - above))
                .w(px(longest + 2.0 * FIELD_INSET + caret))
                .h(px(h + 2.0 * above))
                .flex()
                .items_center()
                .when(down, |field| field.items_start())
                .font_family(crate::theme::UI_FONT)
                .font_weight(weight)
                .text_color(color)
                .child(
                    ui::inline_textarea_sized(input, size, leading)
                        .aria_label(tr!("canvas.text_edit")),
                )
                .into_any_element(),
        )
    }

    /// The bar over the keyboard while a text is typed: the kind of shape it is on, and the button that ends it.
    fn render_writing(&self, bottom: Pixels, cx: &mut Context<Self>) -> Option<AnyElement> {
        let writing = self.writing.as_ref()?;
        let name = match writing.row {
            Some(_) => tr!("tools.label.field"),
            None => kind_name(&writing.was).unwrap_or_default(),
        };
        let tokens = self.tokens;
        Some(
            div()
                .occlude()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .pb(bottom)
                .bg(tokens.chrome)
                .border_t_1()
                .border_color(tokens.hairline)
                .child(
                    div()
                        .h(px(look::canvas::ROW))
                        .pl(px(space::GROUPS))
                        .pr(px(space::RELATED))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(look::canvas::ACTION_TEXT))
                                .text_color(tokens.text_muted)
                                .child(name),
                        )
                        .child(
                            ui::control(
                                "phone-text-done",
                                ButtonVariant::Primary,
                                ButtonSize::Default,
                            )
                            .h(px(look::canvas::DONE))
                            .px(px(space::ROWS))
                            .accessibility_label(tr!("phone.done"))
                            .child(
                                div()
                                    .text_size(px(look::canvas::ACTION_TEXT))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(tr!("phone.done")),
                            )
                            .on_click(cx.listener(
                                |this, _: &ClickEvent, _, cx| {
                                    this.finish_writing(cx);
                                },
                            )),
                        ),
                )
                .into_any_element(),
        )
    }

    /// The line under the top bar saying the last change is not stored, or why a link could not be made.
    fn render_unsaved(&self) -> Option<AnyElement> {
        let reason = self.unsaved.as_ref().or(self.refused.as_ref())?;
        Some(
            div()
                .absolute()
                .top(px(self.covered.0))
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

    fn render_top_bar(&self, top: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let tokens = self.tokens;
        let step = |id: &'static str, icon: IconName, name: &'static str, on: bool| {
            let color = if on {
                tokens.text
            } else {
                tokens.text_faint.opacity(FAINT)
            };
            look::canvas::icon_button(id, icon.path(), color, look::canvas::ICON, name)
                .disabled(!on)
        };
        let more = !self.doc.papers().is_empty() || !self.doc.presentations().is_empty();
        div()
            .occlude()
            .absolute()
            .top(top)
            .left_0()
            .right_0()
            .h(px(super::BAR))
            .px(px(space::INSIDE))
            .flex()
            .items_center()
            .bg(tokens.chrome)
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                look::canvas::icon_button(
                    "phone-back",
                    IconName::ChevronLeft.path(),
                    tokens.text,
                    look::canvas::ICON_BACK,
                    tr!("phone.back"),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.finish_writing(cx);
                    cx.emit(Closed)
                })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .px(px(space::INSIDE))
                    .text_size(px(look::canvas::ROW_TEXT))
                    .line_height(px(look::canvas::ROW_LINE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(self.doc.title()),
            )
            .child(
                step(
                    "phone-undo",
                    IconName::Undo2,
                    tr!("phone.undo"),
                    self.doc.can_undo(),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.undo(cx))),
            )
            .child(
                step(
                    "phone-redo",
                    IconName::Redo2,
                    tr!("phone.redo"),
                    self.doc.can_redo(),
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.redo(cx))),
            )
            .when(more, |bar| {
                bar.child(
                    look::canvas::icon_button(
                        "phone-more",
                        IconName::Ellipsis.path(),
                        tokens.text,
                        look::canvas::ICON,
                        tr!("phone.more"),
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.finish_writing(cx);
                        this.menu_open = !this.menu_open;
                        this.menu_openings += u64::from(this.menu_open);
                        cx.notify();
                    })),
                )
            })
            .into_any_element()
    }

    /// The menu under the top bar's last button: the documents and the presentation of the project.
    fn render_menu(
        &self,
        top: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.menu_open {
            return None;
        }
        let tokens = self.tokens;
        let frame = ui::motion::popover_arrival(
            SharedString::from(format!("phone-board-menu-{}", self.menu_openings)),
            window,
            cx,
        );
        let row = |id: &'static str, icon: IconName, label: &'static str| {
            look::canvas::row(
                id,
                icon.path(),
                label,
                (tokens.text_muted, tokens.text),
                TAP,
                space::ROWS,
            )
            .px(px(look::canvas::MENU_INSET))
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .id("phone-board-menu-scrim")
                        .occlude()
                        .absolute()
                        .inset_0()
                        // A tap outside the menu closes it; the menu's items are its controls.
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                this.menu_open = false;
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    look::canvas::float(&tokens, look::canvas::FLOAT_RADIUS)
                        .id("phone-board-menu")
                        .occlude()
                        .absolute()
                        .top(top + px(super::BAR - frame.offset))
                        .right(px(space::RELATED))
                        .w(px(look::canvas::MENU))
                        .p(px(space::INSIDE))
                        .opacity(frame.shown)
                        .shadow(ui::motion::fade_shadows(
                            look::canvas::float_shadow(&tokens),
                            frame.shown,
                        ))
                        .flex()
                        .flex_col()
                        .when(!self.doc.papers().is_empty(), |menu| {
                            menu.child(
                                row("phone-read", IconName::BookOpen, tr!("phone.read")).on_click(
                                    cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(Read)),
                                ),
                            )
                        })
                        .when(!self.doc.presentations().is_empty(), |menu| {
                            menu.child(
                                row("phone-present", IconName::Play, tr!("phone.present"))
                                    .on_click(
                                        cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(Present)),
                                    ),
                            )
                        }),
                )
                .into_any_element(),
        )
    }

    /// The handles on the corners of the ring around the selected shape.
    fn render_grips(&self) -> Vec<AnyElement> {
        let Some(element) = self.sizable().filter(|_| self.writing.is_none()) else {
            return Vec::new();
        };
        let half = look::canvas::HANDLE / 2.0;
        self.grips(element)
            .into_iter()
            .map(|(_, (x, y))| {
                div()
                    .absolute()
                    .left(px(x - half))
                    .top(px(y - half))
                    .size(px(look::canvas::HANDLE))
                    .rounded(px(look::canvas::HANDLE_RADIUS))
                    .bg(self.tokens.sheet)
                    .border(px(look::canvas::RING_LINE))
                    .border_color(self.tokens.selection)
                    .into_any_element()
            })
            .collect()
    }

    /// The wash over the selected field of the selected table.
    fn render_row(&self) -> Option<AnyElement> {
        let (table, i) = self.doc.field.filter(|_| self.writing.is_none())?;
        let element = self.doc.diagram.get(table)?;
        let row = element.table()?.rows().iter().position(|r| *r == i)?;
        let bounds = layout::drawn_bounds(element);
        let (x, y) = self.on_canvas(Point::new(bounds.x, layout::row_top(bounds, row)));
        Some(
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(bounds.w * self.doc.zoom))
                .h(px(layout::ROW_H * self.doc.zoom))
                .bg(self.tokens.selection_wash)
                .into_any_element(),
        )
    }

    /// The row of actions over the selection, while nothing is being dragged.
    fn render_selection_actions(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.writing.is_some()
            || self.props.is_some()
            || self.held.is_some()
            || self.link_tool
            || self.doc.selection.is_empty()
            || !matches!(self.gesture, Gesture::None)
        {
            return None;
        }
        let rect = self.actions_clear_of()?;
        let one = self.doc.selection.len() == 1 && !self.gathering;
        let writable = one && self.writable();
        let linkable = one
            && self.doc.selection.iter().any(|id| {
                self.doc
                    .diagram
                    .get(*id)
                    .is_some_and(|element| !element.kind.is_line())
            });
        let only_attached = self
            .doc
            .selection
            .iter()
            .all(|id| self.doc.diagram.get(*id).is_some_and(attached));
        let most = if only_attached {
            LINE_ACTIONS_MOST
        } else {
            ACTIONS_MOST
        };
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
        let (covered_top, covered_bottom) = self.covered;
        let first = covered_top + space::RELATED;
        let last = (h - covered_bottom - space::RELATED - TAP).max(first);
        let above = top - ACTIONS_OUT - TAP;
        let y = if above >= first {
            above
        } else {
            bottom + ACTIONS_OUT
        }
        .clamp(first, last);
        let tokens = self.tokens;
        // The words share the row's width, so they stay evenly apart in every language.
        let action = |id: &'static str, label: &'static str, color: Rgba| {
            ui::control(id, ButtonVariant::Ghost, ButtonSize::Default)
                .h(ui::height(Control::Touch))
                .flex_auto()
                .px_0()
                .debug_selector(move || id.into())
                .accessibility_label(label)
                .child(
                    div()
                        .text_size(px(look::canvas::ACTION_TEXT))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(color)
                        .child(label),
                )
        };
        let line = || {
            div()
                .flex_none()
                .w(px(1.0))
                .h_full()
                .bg(look::canvas::floating_line(&tokens))
        };
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(y))
                .flex()
                .justify_center()
                .child(
                    look::canvas::float(&tokens, look::canvas::FLOAT_RADIUS)
                        .flex_none()
                        // A tap on the row would reach the canvas too, which would clear the selection the row acts on.
                        .occlude()
                        .w(px((w - 2.0 * space::RELATED).min(most)))
                        .h(px(TAP))
                        .px(px(space::INSIDE))
                        .flex()
                        .items_center()
                        .when(writable, |row| {
                            row.child(
                                action("phone-edit-text", tr!("phone.edit_text"), tokens.text)
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                        this.start_writing(window, cx)
                                    })),
                            )
                            .child(line())
                        })
                        .when(linkable, |row| {
                            row.child(
                                action("phone-link", tr!("phone.link"), tokens.text).on_click(
                                    cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_link(cx)),
                                ),
                            )
                            .child(line())
                        })
                        .when(!only_attached, |row| {
                            row.child(
                                action("phone-duplicate", tr!("phone.duplicate"), tokens.text)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.duplicate_selection(cx)
                                    })),
                            )
                            .child(line())
                        })
                        .child(
                            action("phone-properties", tr!("side.properties"), tokens.text)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                    this.open_props(window, cx)
                                })),
                        )
                        .child(line())
                        .child(
                            action("phone-delete", tr!("phone.delete"), tokens.danger).on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.delete_selection(cx)
                                }),
                            ),
                        ),
                )
                .into_any_element(),
        )
    }

    /// The line being dragged out of a shape, and the ring around the shape it would end on.
    fn render_new_line(&self) -> Option<AnyElement> {
        let Gesture::Link {
            at, dragged: true, ..
        } = self.gesture
        else {
            return None;
        };
        let from = self.linking?;
        let element = self.doc.diagram.get(from)?;
        let target = self
            .pick_shape(at)
            .filter(|id| *id != from)
            .and_then(|id| self.doc.diagram.get(id));
        let color = self.tokens.selection;
        let start = self.on_canvas(layout::anchor(element));
        let origin = self.bounds.get().origin;
        let end = target.map_or(
            (f32::from(at.x - origin.x), f32::from(at.y - origin.y)),
            |target| self.on_canvas(layout::anchor(target)),
        );
        let ring = target.map(|target| {
            let rect = layout::element_rect(&self.doc.diagram, target)
                .inflate(look::canvas::RING_OUT / self.doc.zoom);
            let (x, y) = self.on_canvas(Point::new(rect.x, rect.y));
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(rect.w * self.doc.zoom))
                .h(px(rect.h * self.doc.zoom))
                .rounded(px(look::canvas::RING_RADIUS))
                .border(px(look::canvas::RING_LINE))
                .border_color(color)
        });
        let line = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let place = |(x, y): (f32, f32)| bounds.origin + gpui::point(px(x), px(y));
                let mut path = gpui::PathBuilder::stroke(px(look::canvas::NEW_LINE)).dash_array(&[
                    px(look::canvas::NEW_LINE_DASH),
                    px(look::canvas::NEW_LINE_GAP),
                ]);
                path.move_to(place(start));
                path.line_to(place(end));
                // A line without length has no path to paint.
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            },
        )
        .absolute()
        .inset_0();
        Some(
            div()
                .absolute()
                .inset_0()
                .child(line)
                .children(ring)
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
                .top(px(self.covered.0 + space::GROUPS))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    look::canvas::float(&tokens, look::canvas::ZOOM / 2.0)
                        .h(px(look::canvas::ZOOM))
                        .px(px(look::canvas::ROW_GAP))
                        .flex()
                        .items_center()
                        .font_family(crate::theme::MONO_FONT)
                        .text_size(px(look::canvas::ZOOM_TEXT))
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
        let insets = super::insets(window);
        let bar = if self.writing.is_some() {
            look::canvas::ROW
        } else {
            look::canvas::DOCK + look::canvas::DOCK_LIFT.max(LEAST_LIFT - f32::from(insets.bottom))
        };
        self.covered = (
            f32::from(insets.top) + super::BAR,
            f32::from(insets.bottom) + bar,
        );
        self.fill_props(window, cx);
        self.clear_props(window);
        self.clear_writing();
        self.follow_turn();
        self.follow_flight(window);
        self.follow_edge(window, cx);
        if self.doc.needs_fit && self.bounds.get().size.width > px(50.0) {
            self.fit();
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
        let entity = cx.entity();
        let bounds_cell = self.bounds.clone();
        let resized = entity.clone();
        let needs_fit = self.doc.needs_fit;
        let area = div()
            .id("phone-canvas")
            .absolute()
            .inset_0()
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
            .children(self.render_row())
            .children(self.render_new_line())
            .children(self.render_grips())
            .children(self.render_field(window, cx));
        let screen = div()
            .size_full()
            .relative()
            .bg(self.tokens.chrome)
            .child(area)
            .children(self.render_selection_actions(cx))
            .children(self.render_zoom())
            .children(self.render_unsaved())
            .child(self.render_top_bar(insets.top, cx))
            .when(self.writing.is_none(), |this| {
                this.child(self.render_toolbar(cx))
            })
            .children(self.render_writing(insets.bottom, cx))
            .children(self.render_props(window, cx))
            .children(self.render_menu(insets.top, window, cx));
        let held = self.held.as_ref().map(|held| &held.sheet);
        let sheet = held.or(self.shapes.as_ref());
        div()
            .size_full()
            .relative()
            .font_family(look::canvas::FONT)
            .child(backdrop::behind(screen, sheet, window, cx))
            .children(self.render_shapes(insets.bottom, window, cx))
            .children(self.render_hold(insets.bottom, window, cx))
    }
}

/// How far to move a span from `start` to `end` so it lies between `least` and `most`; nothing when it is longer.
fn nudge((start, end): (f32, f32), (least, most): (f32, f32)) -> f32 {
    if end - start > most - least {
        return 0.0;
    }
    (least - start).max(0.0) + (most - end).min(0.0)
}

/// What the end of a text did to the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Written {
    Nothing,
    Kept,
    /// The element made to be written was left empty and is gone.
    Dropped,
}

/// How wide `line` is in the canvas's type at `size` pixels.
pub(super) fn text_width(line: &str, size: f32, weight: FontWeight, window: &Window) -> f32 {
    let run = gpui::TextRun {
        len: line.len(),
        font: gpui::Font {
            weight,
            ..gpui::font(crate::theme::UI_FONT)
        },
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text = SharedString::from(line.to_string());
    let shaped = window
        .text_system()
        .shape_line(text, px(size), &[run], None);
    f32::from(shaped.width())
}

impl Board {
    /// What the row of actions keeps clear of: the selection, and for lines alone the shapes they join too, so the
    /// row never covers the shape a selected line starts from.
    fn actions_clear_of(&self) -> Option<Rect> {
        let diagram = &self.doc.diagram;
        let rect = guides::drawn_extent(diagram, &self.doc.selection)?;
        let lines: Vec<&Element> = self
            .doc
            .selection
            .iter()
            .filter_map(|id| diagram.get(*id))
            .collect();
        if !lines.iter().all(|element| element.kind.is_line()) {
            return Some(rect);
        }
        let ends = lines
            .iter()
            .filter_map(|element| element.line())
            .flat_map(|line| [line.a.element, line.line_end.element])
            .flatten()
            .filter_map(|id| diagram.get(id))
            .map(|element| element.bounds);
        Some(ends.fold(rect, |all, bounds| all.union(&bounds)))
    }
}

/// Whether `element` is a line between two shapes, which has no place of its own.
pub(super) fn attached(element: &Element) -> bool {
    element
        .line()
        .is_some_and(|line| line.a.element.is_some() && line.line_end.element.is_some())
}

/// What the shape `element` is called, such as "Process".
pub(super) fn kind_name(element: &Element) -> Option<&'static str> {
    match &element.kind {
        ElementKind::Text => Some(tr!("tools.label.text")),
        ElementKind::Entity => Some(tr!("tools.label.entity")),
        ElementKind::AssociativeEntity => Some(tr!("tools.label.associative")),
        ElementKind::Relationship => Some(tr!("tools.label.relationship")),
        ElementKind::Attribute(attribute) if attribute.identifier => {
            Some(tr!("tools.label.identifier"))
        }
        ElementKind::Attribute(_) => Some(tr!("tools.label.attribute")),
        ElementKind::Specialization(_) => Some(tr!("tools.label.specialization")),
        ElementKind::Union(_) => Some(tr!("tools.label.union")),
        ElementKind::Table(_) => Some(tr!("tools.label.table")),
        ElementKind::Line(_) => Some(tr!("phone.line")),
        _ => element
            .shape_def()
            .map(|def| cardinal_i18n::get(def.label_key)),
    }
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
                let position = event.start_position;
                if canvas_hitbox.is_hovered(window)
                    && (this.grabs(position) || this.locked_under(position).is_some())
                {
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
                this.lift(event.position, window, cx)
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
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
            board.update(cx, |this, cx| {
                if !matches!(this.gesture, Gesture::None) {
                    this.lift(event.position, window, cx);
                }
            });
        }
    });
    let board = entity.clone();
    let canvas_hitbox = hitbox.clone();
    // What a drag does not hold, a line between two shapes or a locked shape, still answers to a long press.
    window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
        if phase != DispatchPhase::Bubble
            || event.phase != TouchPhase::Started
            || !canvas_hitbox.is_hovered(window)
        {
            return;
        }
        let held = board.update(cx, |this, cx| {
            if this.link_tool || this.writing.is_some() || this.doc.read_only {
                return false;
            }
            let point = event.start_position;
            let Some(id) = this.pick(point).or_else(|| this.locked_under(point)) else {
                return false;
            };
            this.open_hold(id, cx);
            true
        });
        if held {
            window.prevent_default();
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
            board.doc.select(vec![id]);
            board
        });
        cx.simulate_resize(size(px(390.0), px(844.0)));
        cx.run_until_parked();
        board.update(cx, |board, cx| {
            (board.doc.zoom, board.doc.ox, board.doc.oy) = (1.0, 0.0, 0.0);
            cx.notify();
        });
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
    fn the_row_over_a_selected_line_keeps_clear_of_the_shapes_it_joins(cx: &mut TestAppContext) {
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
            let Ok(line) = line else {
                panic!("the shapes join");
            };
            board.doc.select(line);
            let clear = board.actions_clear_of().map(|rect| (rect.y, rect.bottom()));
            assert_eq!(clear, Some((0.0, 220.0)));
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
    fn dragging_a_corner_of_the_ring_sizes_the_shape_in_one_undo_step(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            let bounds = |board: &Board| board.doc.diagram.get(id).map(|e| e.bounds);
            let corner = point(px(104.0), px(64.0));
            board.press(corner, cx);
            board.release(cx);
            board.doc.select(vec![id]);
            board.press(corner, cx);
            board.drag(point(px(114.0), px(70.0)), cx);
            board.drag(point(px(144.0), px(84.0)), cx);
            board.release(cx);
            assert_eq!(bounds(board), Some(Rect::new(0.0, 0.0, 140.0, 80.0)));
            board.undo(cx);
            assert_eq!(bounds(board), Some(Rect::new(0.0, 0.0, 100.0, 60.0)));
            assert_eq!(board.doc.undo(), None);

            board.press(corner, cx);
            board.drag(point(px(144.0), px(84.0)), cx);
            board.cancel_move();
            assert_eq!(bounds(board), Some(Rect::new(0.0, 0.0, 100.0, 60.0)));
        });
    }

    #[gpui::test]
    fn the_middle_of_a_small_selected_shape_moves_it(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            if let Some(element) = board.doc.diagram.get_mut(id) {
                element.bounds = Rect::new(0.0, 0.0, 40.0, 40.0);
            }
            board.doc.select(vec![id]);
            board.press(point(px(20.0), px(20.0)), cx);
            assert!(matches!(board.gesture, Gesture::Move { .. }));
        });
    }

    #[gpui::test]
    fn two_quick_taps_on_a_shape_open_its_text_and_two_slow_ones_do_not(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            board.update(cx, |board, cx| {
                let mut tap = |board: &mut Board, cx: &mut Context<Board>| {
                    board.press(point(px(50.0), px(30.0)), cx);
                    board.lift(point(px(50.0), px(30.0)), window, cx);
                };
                tap(board, cx);
                board.tapped = Instant::now()
                    .checked_sub(DOUBLE_TAP * 2)
                    .map(|long_ago| (Some(id), point(px(50.0), px(30.0)), long_ago));
                tap(board, cx);
                assert!(board.writing.is_none());
                tap(board, cx);
                assert_eq!(board.writing.as_ref().map(|w| w.was.id), Some(id));
            });
        });
    }

    #[gpui::test]
    fn a_text_being_typed_leaves_the_diagram_until_it_ends_and_an_unchanged_one_is_no_edit(
        cx: &mut TestAppContext,
    ) {
        let (board, id) = board(cx);
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            board.update(cx, |board, cx| {
                let text = |board: &Board| board.doc.diagram.get(id).map(|e| e.text.clone());
                if let Some(element) = board.doc.diagram.get_mut(id) {
                    element.text = "Approve".into();
                }
                board.doc.select(vec![id]);
                board.start_writing(window, cx);
                assert_eq!(text(board).as_deref(), Some(""));
                board.finish_writing(cx);
                assert_eq!(text(board).as_deref(), Some("Approve"));
                assert_eq!(board.doc.undo(), None);

                board.start_writing(window, cx);
                let taken = board.take();
                let kept = taken.diagram.get(id).map(|e| e.text.clone());
                assert_eq!(kept.as_deref(), Some("Approve"));
            });
        });
    }

    #[gpui::test]
    fn a_finger_that_rests_on_a_shape_opens_its_actions_unless_a_pinch_begins(
        cx: &mut TestAppContext,
    ) {
        for pinched in [false, true] {
            let (board, _) = board(cx);
            board.update(cx, |board, cx| {
                let finger = point(px(50.0), px(30.0));
                board.press(finger, cx);
                board.arm_hold(finger, cx);
                if pinched {
                    board.cancel_move();
                }
            });
            cx.executor().advance_clock(HOLD_DELAY * 2);
            cx.run_until_parked();
            board.read_with(cx, |board, _| assert_eq!(board.held.is_some(), !pinched));
        }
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
            board.toggle_link(cx);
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
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            board.update(cx, |board, cx| {
                let Some(tool) = board.placeable().into_iter().find(|t| t.shape().is_some()) else {
                    panic!("a flowchart offers shapes");
                };
                board.place(tool, window, cx);
                let [made] = board.doc.selection.as_slice() else {
                    panic!("the new shape is selected");
                };
                let center = board.doc.diagram.get(*made).map(|e| e.bounds.center());
                assert_eq!(
                    center.map(|c| (c.x.round(), c.y.round())),
                    Some((195.0, 350.0))
                );
            });
        });
    }

    /// Opens the keyboard on a new field of the diagram of `board`, which becomes a logical one.
    fn write_field(
        board: &mut Board,
        window: &mut Window,
        cx: &mut Context<Board>,
    ) -> (ElementId, usize) {
        board.doc.diagram = Diagram::new(DiagramKind::Logical, "Tables");
        board.place(crate::tools::Tool::Field, window, cx);
        board.doc.field.expect("the new field is selected")
    }

    fn type_in(board: &Board, text: &str, window: &mut Window, cx: &mut Context<Board>) {
        let input = board.text_input.clone().expect("the keyboard is open");
        input.update(cx, |state, cx| state.set_value(text, window, cx));
    }

    #[gpui::test]
    fn a_field_made_and_named_is_one_undo_step(cx: &mut TestAppContext) {
        let (board, _) = board(cx);
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            board.update(cx, |board, cx| {
                let (table, i) = write_field(board, window, cx);
                type_in(board, "price: DECIMAL", window, cx);
                assert_eq!(board.finish_writing(cx), Written::Kept);
                let element = board.doc.diagram.get(table).expect("the table stays");
                let field = &element.table().expect("a table").fields[i];
                assert_eq!((&*field.name, &*field.data_type), ("price", "DECIMAL"));
                assert!(board.doc.undo().is_some());
                assert!(board.doc.diagram.elements.is_empty());
                assert!(board.doc.undo().is_none());
            });
        });
    }

    #[gpui::test]
    fn deleting_with_a_field_selected_takes_only_the_field(cx: &mut TestAppContext) {
        let (board, _) = board(cx);
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            board.update(cx, |board, cx| {
                let (table, i) = write_field(board, window, cx);
                board.finish_writing(cx);
                board.doc.field = Some((table, i));
                board.delete_selection(cx);
                let element = board.doc.diagram.get(table).expect("the table stays");
                assert_eq!(element.table().expect("a table").fields.len(), i);
                assert_eq!(board.doc.selection, vec![table]);
            });
        });
    }

    #[gpui::test]
    fn taps_gather_shapes_until_one_lands_on_nothing(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            board.update(cx, |board, cx| {
                let below = board.doc.diagram.add(
                    ElementKind::Entity,
                    Rect::new(0.0, 160.0, 100.0, 60.0),
                    "",
                );
                let mut tap = |board: &mut Board, y: f32| {
                    let at = point(px(50.0), px(y));
                    board.press(at, cx);
                    board.lift(at, window, cx);
                };
                tap(board, 30.0);
                board.gathering = true;
                tap(board, 190.0);
                assert_eq!(board.doc.selection, vec![id, below]);
                assert!(!board.writable());
                tap(board, 30.0);
                assert_eq!(board.doc.selection, vec![below]);
                tap(board, 400.0);
                assert!(board.doc.selection.is_empty() && !board.gathering);
            });
        });
    }

    #[gpui::test]
    fn a_locked_shape_hides_the_one_behind_it_and_is_found_by_a_hold(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, _| {
            let over =
                board
                    .doc
                    .diagram
                    .add(ElementKind::Entity, Rect::new(20.0, 10.0, 60.0, 40.0), "");
            edit::set_locked(&mut board.doc.diagram, &[over], true);
            let at = point(px(50.0), px(30.0));
            assert_eq!((board.pick(at), board.locked_under(at)), (None, Some(over)));
            let beside = point(px(8.0), px(30.0));
            assert_eq!(board.pick(beside), Some(id));
        });
    }

    #[test]
    fn a_nudge_is_the_least_that_brings_a_span_in() {
        assert_eq!(nudge((-10.0, 50.0), (20.0, 300.0)), 30.0);
        assert_eq!(nudge((280.0, 340.0), (20.0, 300.0)), -40.0);
        assert_eq!(nudge((30.0, 90.0), (20.0, 300.0)), 0.0);
        assert_eq!(nudge((-10.0, 500.0), (20.0, 300.0)), 0.0);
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
            board.toggle_link(cx);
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

    /// A second box under the first one, 100 px below it.
    fn below(board: &mut Board) -> ElementId {
        let shape = ElementKind::Shape {
            shape: "rect".into(),
        };
        let place = Rect::new(0.0, 160.0, 100.0, 60.0);
        board.doc.diagram.add(shape, place, "")
    }

    fn ends(board: &Board) -> Option<(Option<ElementId>, Option<ElementId>)> {
        let line = board.doc.diagram.elements.iter().find_map(|e| e.line())?;
        Some((line.a.element, line.line_end.element))
    }

    #[gpui::test]
    fn the_link_tool_draws_a_line_dragged_from_one_shape_to_another(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            let to = below(board);
            board.toggle_link(cx);
            board.press(point(px(50.0), px(30.0)), cx);
            board.drag(point(px(200.0), px(120.0)), cx);
            board.release(cx);
            assert_eq!(ends(board), None, "let go on nothing");
            assert!(board.link_tool && board.linking.is_none());
            board.press(point(px(50.0), px(30.0)), cx);
            board.drag(point(px(50.0), px(190.0)), cx);
            board.release(cx);
            assert_eq!(ends(board), Some((Some(id), Some(to))));
            assert!(!board.link_tool);
        });
    }

    #[gpui::test]
    fn the_link_tool_starts_from_the_selected_shape_and_a_pinch_links_nothing(
        cx: &mut TestAppContext,
    ) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            let to = below(board);
            board.doc.select(vec![id]);
            board.toggle_link(cx);
            assert_eq!(board.linking, Some(id));
            board.press(point(px(50.0), px(190.0)), cx);
            board.cancel_move();
            board.release(cx);
            assert_eq!(ends(board), None);
            board.press(point(px(50.0), px(190.0)), cx);
            board.release(cx);
            assert_eq!(ends(board), Some((Some(id), Some(to))));
        });
    }

    #[gpui::test]
    fn a_tap_on_nothing_or_an_undo_lets_go_of_the_link_tool(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            board.doc.select(vec![id]);
            board.toggle_link(cx);
            board.press(point(px(300.0), px(400.0)), cx);
            board.release(cx);
            assert!(!board.link_tool && board.linking.is_none());
            assert_eq!(board.doc.selection, vec![id]);
            board.toggle_link(cx);
            board.undo(cx);
            assert!(!board.link_tool && board.linking.is_none());
        });
    }

    #[gpui::test]
    fn a_drag_on_a_line_between_two_shapes_moves_the_view_and_a_tap_selects_it(
        cx: &mut TestAppContext,
    ) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            let to = below(board);
            let made = edit::connect(&mut board.doc.diagram, id, to).unwrap_or_default();
            let middle = point(px(50.0), px(110.0));
            assert!(!board.grabs(middle));
            board.press(middle, cx);
            board.drag(point(px(70.0), px(140.0)), cx);
            board.release(cx);
            assert_eq!((board.doc.ox, board.doc.oy), (20.0, 30.0));
            assert!(board.doc.selection.is_empty() && !board.doc.can_undo());
            board.press(point(px(70.0), px(140.0)), cx);
            board.release(cx);
            assert_eq!(board.doc.selection, made);
        });
    }

    #[gpui::test]
    fn a_pinch_gives_the_selection_back(cx: &mut TestAppContext) {
        let (board, id) = board(cx);
        board.update(cx, |board, cx| {
            let other = below(board);
            board.doc.select(vec![other]);
            board.press(point(px(50.0), px(30.0)), cx);
            assert_eq!(board.doc.selection, vec![id]);
            board.cancel_move();
            assert_eq!(board.doc.selection, vec![other]);
        });
    }

    #[gpui::test]
    fn two_quick_taps_on_the_empty_canvas_show_the_whole_diagram(cx: &mut TestAppContext) {
        let (board, _) = board(cx);
        let window = cx.add_empty_window();
        window.update(|window, cx| {
            board.update(cx, |board, cx| {
                (board.doc.ox, board.doc.oy) = (900.0, 900.0);
                let mut tap = |board: &mut Board, x: f32| {
                    let at = point(px(x), px(400.0));
                    board.press(at, cx);
                    board.lift(at, window, cx);
                };
                tap(board, 300.0);
                tap(board, 100.0);
                assert!(
                    board.flight.is_none() && board.fitted.is_none(),
                    "far apart"
                );
                tap(board, 110.0);
                let end = board.flight.map(|flight| flight.to);
                assert_eq!(end.or(board.fitted), board.fitted);
                assert!(board.fitted.is_some_and(|view| view.ox < 390.0));
            });
        });
    }

    #[gpui::test]
    fn turning_the_phone_keeps_the_middle_of_the_view_or_the_whole_diagram(
        cx: &mut TestAppContext,
    ) {
        let (board, _) = board(cx);
        board.update(cx, |board, _| {
            let turn = |board: &mut Board, w: f32, h: f32| {
                let size = size(px(w), px(h));
                board.bounds.set(Bounds::new(point(px(0.0), px(0.0)), size));
                board.follow_turn();
            };
            turn(board, 390.0, 700.0);
            let middle = board.view_center();
            turn(board, 700.0, 390.0);
            assert_eq!(board.view_center(), middle);
            board.fit();
            let wide = View::of(&board.doc);
            turn(board, 390.0, 700.0);
            assert_ne!(View::of(&board.doc), wide);
            assert_eq!(board.fitted, Some(View::of(&board.doc)));
        });
    }

    #[test]
    fn the_view_follows_a_finger_only_near_an_edge() {
        assert_eq!(edge_speed(200.0, 0.0, 390.0), 0.0);
        assert_eq!(edge_speed(0.0, 0.0, 390.0), EDGE_MOST);
        assert_eq!(edge_speed(420.0, 0.0, 390.0), -EDGE_MOST);
        assert!(edge_speed(20.0, 0.0, 390.0) < edge_speed(10.0, 0.0, 390.0));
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

    #[gpui::test]
    fn the_text_of_a_line_rises_over_the_keyboard(cx: &mut TestAppContext) {
        let (board, from) = board(cx);
        board.update(cx, |board, cx| {
            let shape = ElementKind::Shape {
                shape: "rect".into(),
            };
            let to = board
                .doc
                .diagram
                .add(shape, Rect::new(0.0, 600.0, 100.0, 60.0), "");
            board.link_tool = true;
            board.link(from, to, cx);
            let [line] = board.doc.selection.as_slice() else {
                panic!("the new line is selected");
            };
            let was = board.doc.diagram.get(*line).cloned();
            let route = was
                .as_ref()
                .map(|line| layout::drawn_route(&board.doc.diagram, line));
            let (text, _) = route
                .and_then(|route| layout::line_text_slot(&route))
                .expect("the line has room for a text");
            let start = board.doc.diagram.clone();
            board.writing = was.map(|was| Writing {
                was,
                start,
                row: None,
                made: None,
                resting_oy: 0.0,
                cleared_for: None,
            });
            board.rise_above(300.0);
            assert!(text.bottom() > 300.0);
            assert!(text.bottom() + board.doc.oy < 300.0);
        });
    }
}
