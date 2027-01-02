//! The phone canvas of the web app: one diagram edited with the fingers, by the rules of the phone app
//! (`crates/cardinal/src/phone`). The page sends pointer events in canvas pixels and paints what comes back: the
//! diagram's shapes, and the rings, handles and row of actions over them, as JSON.

use std::collections::HashMap;

use cardinal_core::extra::StrokeStyle;
use cardinal_core::layout::{self, Hit};
use cardinal_core::project::{ModelId, Project};
use cardinal_core::{edit, Color, Course, Diagram, Element, ElementId, ElementKind, Point, Rect};
use cardinal_core::{format, TextAlign};
use cardinal_editor::doc::Document;
use cardinal_editor::geometry::{grips_fit, resized};
use cardinal_editor::props::{self, Measure, FILLS, HEADS, LINES, NO_FILL, WIDTHS};
use cardinal_editor::text_style::{alignable, font_size, make_room, rewrite, step_font_size};
use cardinal_editor::tools::{glyph_marks, Paint as MarkPaint, Tool};
use cardinal_editor::touch::{
    self, nudge, DOUBLE_TAP_PX, HOLD_SLOP_PX, TAP_SLOP_PX, TOUCH_HIT_PX, TOUCH_LINE_PX,
};
use cardinal_editor::{place, view};
use cardinal_i18n::tr;
use cardinal_scene::notation::Notation;
use cardinal_scene::scene::{self, Paint, Prim};
use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::{json, palette, shapes, Shape};

mod compare;
mod desk;
mod drawers;
mod find;
mod panels;
mod prefs;
mod project;
mod review;
mod side;

pub use desk::{Keys, Pressed};

/// The height of a control a finger taps.
const TAP: f32 = 44.0;
/// What the row of actions keeps from the bars and the sides of the screen.
const RELATED: f32 = 8.0;
/// What the shapes added from the sheet keep from the edges of the view.
const GROUPS: f32 = 16.0;
/// What the selection keeps from the edges when the view moves to show it: a row's gap and a handle.
const REVEAL_MARGIN: f32 = 12.0 + HANDLE;
/// The ring around a selected shape: how far out it is drawn, in pixels.
const RING_OUT: f32 = 4.0;
/// A handle of the ring, its line included.
const HANDLE: f32 = 13.5;
/// The stroke the arrowheads of a selected line are asked for with; the page strokes them itself, so only their
/// corners are kept.
const HEAD_STROKE: scene::Stroke = scene::Stroke {
    color: cardinal_scene::Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    },
    width: 1.0,
    dash: None,
};

/// The gesture of the finger on the canvas.
#[derive(Clone, Copy, Debug, Default)]
enum Gesture {
    #[default]
    None,
    /// Moving the selection, which began at `start` in diagram units and has gone `moved` so far.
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
    /// Moving the view, last at `last`, or tapping `picked`, a line that cannot be dragged.
    Pan {
        last: Point,
        travelled: bool,
        picked: Option<ElementId>,
    },
    /// Linking with the finger pressed at `start` on the shape `pressed`, now at `at`.
    Link {
        pressed: Option<ElementId>,
        start: Point,
        at: Point,
        dragged: bool,
    },
}

/// What a finger landed on, before it is known whether it taps or drags.
#[derive(Clone, Copy, Debug, Default)]
struct Landed {
    chosen: bool,
    row: Option<(ElementId, usize)>,
    leaves: Option<ElementId>,
}

/// The text being typed over the canvas.
struct Writing {
    was: Element,
    /// The diagram as it was, since a longer name also moves what is beside its element.
    start: Diagram,
    row: Option<usize>,
    /// When the element was made to be written, the diagram without it and the name of the step that makes it.
    made: Option<(Diagram, String)>,
}

/// What lifting the finger asks the page to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifted {
    Nothing,
    /// Open the keyboard on the selection: the second of two quick taps on it.
    Write,
}

/// What the end of typing did to the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    Nothing,
    Kept,
    /// The element made to be written was left empty and is gone.
    Dropped,
}

/// The ring drawn around a selected shape, in canvas pixels, turned by `turn` degrees about its middle.
#[derive(Serialize, Debug, PartialEq)]
pub struct Ring {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    turn: f32,
}

/// The line being dragged out of a shape, and the ring around the shape it would end on.
#[derive(Serialize, Debug, PartialEq)]
pub struct NewLine {
    from: [f32; 2],
    to: [f32; 2],
    ring: Option<Ring>,
}

/// The row of actions over the selection.
#[derive(Serialize, Debug, PartialEq)]
pub struct Row {
    y: f32,
    w: f32,
    #[serde(rename = "editText")]
    edit_text: bool,
    link: bool,
    duplicate: bool,
}

/// An arrowhead drawn over a selected line: its corners in canvas pixels, filled when `closed`.
#[derive(Serialize, Debug)]
pub struct Head {
    points: Vec<f32>,
    closed: bool,
}

/// Everything the page draws over the diagram.
#[derive(Serialize, Debug)]
pub struct Overlay {
    rings: Vec<Ring>,
    /// The selected lines, as x and y in turn, in canvas pixels.
    lines: Vec<Vec<f32>>,
    /// The arrowheads of the selected lines, outlined again in the accent.
    heads: Vec<Head>,
    grips: Vec<[f32; 2]>,
    #[serde(rename = "newLine")]
    new_line: Option<NewLine>,
    row: Option<Row>,
    /// The table field selected, as a band in canvas pixels.
    field: Option<[f32; 4]>,
    title: String,
    #[serde(rename = "canUndo")]
    can_undo: bool,
    #[serde(rename = "canRedo")]
    can_redo: bool,
    #[serde(rename = "linkTool")]
    link_tool: bool,
    linking: bool,
    gathering: bool,
    writing: bool,
    refused: Option<String>,
    zoom: f32,
}

/// A shape the sheet offers.
#[derive(Serialize, Debug)]
pub struct Offered {
    index: usize,
    label: &'static str,
    /// The icon on an 18-unit grid: each mark's points as x and y in turn.
    marks: Vec<Mark>,
}

#[derive(Serialize, Debug)]
pub struct Mark {
    points: Vec<f32>,
    closed: bool,
    fill: bool,
}

/// One colour of a row of swatches.
#[derive(Serialize, Debug)]
pub struct Swatch {
    /// What choosing it keeps: `default`, `none` or `#rrggbb`.
    value: String,
    /// How it shows, or nothing for no fill.
    color: Option<String>,
    name: String,
}

/// What the sheet of properties shows for the selection.
#[derive(Serialize, Debug)]
pub struct Properties {
    kind: Option<String>,
    count: usize,
    text: Option<String>,
    fills: Option<Vec<Swatch>>,
    fill: Option<String>,
    dash: Option<usize>,
    /// Left out for what has no arrowheads; `null` when the arrowheads are none of the choices.
    #[serde(skip_serializing_if = "Option::is_none")]
    heads: Option<Option<usize>>,
    /// Left out for what is not a line; `null` when its path is none of the choices.
    #[serde(skip_serializing_if = "Option::is_none")]
    course: Option<Option<usize>>,
    size: Option<f32>,
    borders: Vec<Swatch>,
    border: String,
    widths: Vec<String>,
    width: Option<usize>,
    align: Option<usize>,
    measures: Option<[String; 4]>,
    /// What the one selected element is, as the inspector heads it.
    heading: Option<String>,
    /// How the inspector edits the one element's text: `class` (the whole box as a tall area), `label` (a UML
    /// line's), `text`, `name`, or left out for a connector, which has none.
    naming: Option<&'static str>,
    /// The turn of the one selected shape, in degrees, for the shapes that turn.
    rotation: Option<f32>,
    link: Option<String>,
    notes: Option<String>,
    dictionary: Option<String>,
    /// The colour of the text: `default` or `#rrggbb`.
    #[serde(rename = "textColor")]
    text_color: Option<String>,
}

/// What the sheet of a held shape shows.
#[derive(Serialize, Debug)]
pub struct Held {
    title: String,
    kind: Option<String>,
    locked: bool,
    #[serde(rename = "editText")]
    edit_text: bool,
    link: bool,
    duplicate: bool,
    lock: bool,
}

/// Where the text being typed goes, in canvas pixels.
#[derive(Serialize, Debug)]
pub struct Field {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    size: f32,
    align: &'static str,
    text: String,
    kind: String,
    /// Whether the text was made with the element, so typing replaces it whole.
    fresh: bool,
}

/// The phone canvas over one document, with no JavaScript in its types so it can be tested natively.
pub struct Board {
    doc: Document,
    size: (f32, f32),
    /// How much of the canvas the bars over it cover, at its top and at its bottom.
    covered: (f32, f32),
    gesture: Gesture,
    before_move: Option<Diagram>,
    link_tool: bool,
    linking: Option<ElementId>,
    refused: Option<String>,
    gathering: bool,
    landed: Landed,
    /// Where the press landed, until it wanders past [`TAP_SLOP_PX`] and starts moving something.
    pressed_at: Option<Point>,
    /// What was last tapped, `None` for the empty canvas, where and when in milliseconds.
    tapped: Option<(Option<ElementId>, Point, f64)>,
    selected_before: Option<Vec<ElementId>>,
    writing: Option<Writing>,
    /// The primitives drawn for one revision of the document in one theme.
    prims: Option<(u64, bool, Vec<Prim>)>,
    images: HashMap<String, String>,
    /// The mouse and keyboard side of the canvas, on a wide screen.
    desk: desk::Desk,
    /// The style last copied with Copy style.
    style_clip: Option<cardinal_core::edit::ElementStyle>,
    /// How lines are drawn on screen for the accessibility settings: their thickness and the colour vision.
    access: prefs::Access,
    /// The conversion to a logical model being reviewed before it is applied.
    review: Option<review::Review>,
    /// The open comparison with another version of the model.
    compare: Option<compare::Compare>,
    /// The project as it was opened or last saved, the first version a comparison offers.
    saved: Project,
    find: Option<find::Find>,
    /// The shape whose service the icons drawer picks.
    icon_target: Option<ElementId>,
    /// Tells this board's own icons from another open board's.
    stamp: u64,
    /// The document a followed link leads to, for the page to open in the board's place.
    opening: Option<String>,
}

impl Board {
    /// Opens the bytes of a `.cardinal` file on model `model`, or on its first model when that is empty or unknown.
    pub fn open(bytes: &[u8], model: &str) -> Result<Board, String> {
        let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
        let project = format::read(text).map_err(|error| error.to_string())?;
        let saved = project.clone();
        let mut doc = Document::from_project(1, project);
        if !model.is_empty() {
            doc.switch_model(&ModelId(model.to_string()));
        }
        doc.needs_fit = true;
        doc.dirty = false;
        Ok(Board {
            doc,
            size: (0.0, 0.0),
            covered: (0.0, 0.0),
            gesture: Gesture::None,
            before_move: None,
            link_tool: false,
            linking: None,
            refused: None,
            gathering: false,
            landed: Landed::default(),
            pressed_at: None,
            tapped: None,
            selected_before: None,
            writing: None,
            prims: None,
            images: HashMap::new(),
            desk: desk::Desk::default(),
            style_clip: None,
            access: prefs::Access::default(),
            review: None,
            compare: None,
            saved,
            find: None,
            icon_target: None,
            stamp: drawers::board_stamp(),
            opening: None,
        })
    }

    /// The document as `.cardinal` bytes, without the text being typed.
    pub fn save(&self) -> Result<Vec<u8>, String> {
        let mut project = self.doc.project();
        if let Some(writing) = &self.writing {
            if let Some(model) = project.model_mut(&self.doc.active_model) {
                model.diagram = writing.start.clone();
            }
        }
        format::write(&project)
            .map(String::into_bytes)
            .map_err(|error| error.to_string())
    }

    pub fn doc(&self) -> &Document {
        &self.doc
    }

    /// Whether the document changed since it was opened or last saved.
    pub fn dirty(&self) -> bool {
        self.doc.dirty
    }

    pub fn saved(&mut self) {
        self.doc.dirty = false;
        self.keep_saved();
    }

    /// Takes the canvas's size and the room its bars cover; the first size fits the diagram in the rest.
    pub fn set_room(&mut self, size: (f32, f32), covered: (f32, f32)) {
        self.size = size;
        self.covered = covered;
        if self.doc.needs_fit && size.0 > 0.0 && size.1 > 0.0 {
            self.fit();
        }
    }

    /// Fits the view shown, or the whole diagram, in the room the bars leave.
    pub fn fit(&mut self) {
        let (top, bottom) = self.covered;
        let extent = match self.view_set() {
            Some(set) => self
                .doc
                .diagram
                .elements
                .iter()
                .filter(|e| set.contains(&e.id))
                .map(|e| layout::element_rect(&self.doc.diagram, e))
                .reduce(|a, b| a.union(&b)),
            None => layout::extent(&self.doc.diagram),
        };
        view::fit_rect(
            &mut self.doc,
            extent,
            self.size.0,
            self.size.1 - top - bottom,
        );
        self.doc.oy += top;
    }

    /// `[ox, oy, zoom]`: a diagram point (x, y) is drawn at (ox + x * zoom, oy + y * zoom).
    pub fn view(&self) -> [f32; 3] {
        [self.doc.ox, self.doc.oy, self.doc.zoom]
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.doc.ox += dx;
        self.doc.oy += dy;
    }

    pub fn zoom_at(&mut self, factor: f32, x: f32, y: f32) {
        view::zoom_at(&mut self.doc, factor, x, y);
    }

    fn to_diagram(&self, point: Point) -> Point {
        Point::new(
            (point.x - self.doc.ox) / self.doc.zoom,
            (point.y - self.doc.oy) / self.doc.zoom,
        )
    }

    fn on_canvas(&self, point: Point) -> Point {
        Point::new(
            self.doc.ox + point.x * self.doc.zoom,
            self.doc.oy + point.y * self.doc.zoom,
        )
    }

    fn on_canvas_rect(&self, rect: Rect) -> Rect {
        let corner = self.on_canvas(Point::new(rect.x, rect.y));
        Rect::new(
            corner.x,
            corner.y,
            rect.w * self.doc.zoom,
            rect.h * self.doc.zoom,
        )
    }

    /// Places image `bytes` named `name`, whose pixels measure `w` by `h`, in the middle of the view, selected.
    /// Returns whether it was an image.
    pub fn insert_picture(&mut self, name: &str, bytes: &[u8], pixels: (f32, f32)) -> bool {
        let Some(picture) = cardinal_editor::pictures::read(bytes, name, pixels) else {
            self.say(tr!("workspace.picture_unreadable"), desk::Tone::Error);
            return false;
        };
        let middle = self.view_center();
        cardinal_editor::pictures::insert(&mut self.doc, vec![picture], middle);
        true
    }

    /// The middle of the room the bars leave, in diagram units.
    fn view_center(&self) -> Point {
        let (top, bottom) = self.covered;
        let center = Point::new(self.size.0 / 2.0, self.size.1 / 2.0 + (top - bottom) / 2.0);
        self.to_diagram(center)
    }

    /// The part of the diagram the bars leave uncovered, less a margin.
    fn free_view(&self) -> Rect {
        let (top, bottom) = self.covered;
        let zoom = self.doc.zoom.max(f32::EPSILON);
        let w = (self.size.0 - 2.0 * GROUPS).max(0.0) / zoom;
        let h = (self.size.1 - top - bottom - 2.0 * GROUPS).max(0.0) / zoom;
        let center = self.view_center();
        Rect::new(center.x - w / 2.0, center.y - h / 2.0, w, h)
    }

    fn locked_under(&self, point: Point) -> Option<ElementId> {
        if self.doc.read_only {
            return None;
        }
        let diagram = &self.doc.diagram;
        let hit = layout::hit_any(diagram, self.to_diagram(point), 1.0)?;
        diagram.get(hit.id()).filter(|e| e.locked).map(|e| e.id)
    }

    fn row_under(&self, point: Point) -> Option<(ElementId, usize)> {
        let reach = layout::Reach {
            shape: 1.0,
            line: 1.0,
        };
        match layout::hit_within(&self.doc.diagram, self.to_diagram(point), reach)? {
            Hit::Field(table, i) => Some((table, i)),
            _ => None,
        }
    }

    fn pick_near(&self, point: Point, line_px: f32) -> Option<ElementId> {
        if self.locked_under(point).is_some() {
            return None;
        }
        let diagram = &self.doc.diagram;
        let reach = layout::Reach {
            shape: TOUCH_HIT_PX / self.doc.zoom,
            line: line_px / self.doc.zoom,
        };
        let hit = layout::hit_within(diagram, self.to_diagram(point), reach)?;
        Some(diagram.pick_target(hit.id(), &self.doc.selection))
    }

    fn pick(&self, point: Point) -> Option<ElementId> {
        self.pick_near(point, TOUCH_LINE_PX)
    }

    fn pick_shape(&self, point: Point) -> Option<ElementId> {
        self.pick_near(point, 0.0)
            .filter(|id| self.doc.diagram.get(*id).is_some_and(|e| !e.kind.is_line()))
    }

    fn draggable(&self, id: ElementId) -> bool {
        !self.doc.read_only
            && self
                .doc
                .diagram
                .get(id)
                .is_some_and(|element| !touch::attached(element))
    }

    fn sizable(&self) -> Option<&Element> {
        if self.link_tool || self.writing.is_some() {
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
                && grips_fit(layout::drawn_bounds(element), self.doc.zoom)
        })
    }

    fn grips(&self, element: &Element) -> [(usize, Point); 4] {
        let ring = layout::drawn_bounds(element).inflate(RING_OUT / self.doc.zoom);
        let at = |corner: Point| self.on_canvas(layout::to_world(element, corner));
        [
            (0, at(Point::new(ring.x, ring.y))),
            (2, at(Point::new(ring.right(), ring.y))),
            (4, at(Point::new(ring.right(), ring.bottom()))),
            (6, at(Point::new(ring.x, ring.bottom()))),
        ]
    }

    fn grip_under(&self, point: Point) -> Option<(usize, Rect)> {
        let element = self.sizable()?;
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
            .map(|(handle, at)| (handle, (at.x - point.x).abs(), (at.y - point.y).abs()))
            .filter(|(_, dx, dy)| *dx <= reach_x && *dy <= reach_y)
            .min_by(|a, b| (a.1 + a.2).total_cmp(&(b.1 + b.2)))
            .map(|(handle, ..)| (handle, bounds))
    }

    /// Whether a finger landing at `point` holds something it can drag; elsewhere its drag moves the view. The page
    /// asks before it lets the browser scroll.
    pub fn grabs(&self, x: f32, y: f32) -> bool {
        let point = Point::new(x, y);
        if self.link_tool {
            return self.pick_shape(point).is_some();
        }
        self.grip_under(point).is_some() || self.pick(point).is_some_and(|id| self.draggable(id))
    }

    /// A finger lands at (`x`, `y`): on a shape it selects it and starts moving the selection, elsewhere it starts
    /// moving the view.
    pub fn down(&mut self, x: f32, y: f32) {
        let point = Point::new(x, y);
        self.refused = None;
        self.landed = Landed::default();
        self.pressed_at = Some(point);
        if self.writing.is_some() {
            return;
        }
        self.selected_before = Some(self.doc.selection.clone());
        if self.link_tool {
            self.gesture = Gesture::Link {
                pressed: self.pick_shape(point),
                start: point,
                at: point,
                dragged: false,
            };
            return;
        }
        if let Some((handle, orig)) = self.grip_under(point) {
            self.gesture = Gesture::Resize {
                handle,
                orig,
                start: self.to_diagram(point),
                recorded: false,
            };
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
    }

    /// The finger moves to (`x`, `y`).
    pub fn drag(&mut self, x: f32, y: f32) {
        let point = Point::new(x, y);
        let steady = matches!(
            self.gesture,
            Gesture::Pan { .. } | Gesture::Move { .. } | Gesture::Resize { .. }
        );
        if let Some(at) = self.pressed_at.filter(|_| steady) {
            if (point.x - at.x).hypot(point.y - at.y) <= TAP_SLOP_PX {
                return;
            }
            self.pressed_at = None;
        }
        match self.gesture {
            Gesture::None => {}
            Gesture::Pan { last, picked, .. } => {
                self.doc.ox += point.x - last.x;
                self.doc.oy += point.y - last.y;
                self.gesture = Gesture::Pan {
                    last: point,
                    travelled: true,
                    picked,
                };
            }
            Gesture::Link {
                pressed,
                start,
                dragged,
                ..
            } => {
                let away = (point.x - start.x).hypot(point.y - start.y);
                let dragged = dragged || (pressed.is_some() && away > HOLD_SLOP_PX);
                if let (true, None, Some(id)) = (dragged, self.linking, pressed) {
                    self.linking = Some(id);
                    self.doc.select(vec![id]);
                }
                self.gesture = Gesture::Link {
                    pressed,
                    start,
                    at: point,
                    dragged,
                };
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
                    element.bounds = resized(element, orig, handle, (start, at), ratio);
                }
                self.doc.touch();
                self.gesture = Gesture::Resize {
                    handle,
                    orig,
                    start,
                    recorded: true,
                };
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
                if !recorded {
                    self.before_move = Some(self.doc.diagram.clone());
                }
                let ids = self.doc.selection.clone();
                layout::move_elements(&mut self.doc.diagram, &ids, dx, dy);
                self.doc.touch();
                self.gesture = Gesture::Move {
                    start,
                    moved: total,
                    recorded: true,
                };
            }
        }
    }

    /// Ends the gesture: a move drops the selection where it is, a tap on the empty canvas clears the selection.
    fn release(&mut self) {
        self.selected_before = None;
        match std::mem::take(&mut self.gesture) {
            Gesture::None => {}
            Gesture::Pan {
                travelled, picked, ..
            } => {
                if travelled {
                    return;
                }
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
            Gesture::Link {
                pressed,
                at,
                dragged,
                ..
            } => self.end_link(pressed, at, dragged),
            Gesture::Move { recorded, .. } => {
                if let (true, Some(before)) = (recorded, self.before_move.take()) {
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
                }
            }
            Gesture::Resize { recorded, .. } => {
                if let (true, Some(before)) = (recorded, self.before_move.take()) {
                    let after = std::mem::replace(&mut self.doc.diagram, before);
                    self.doc.commit(tr!("canvas.edit.resize"), after);
                }
            }
        }
    }

    /// The finger lifts at (`x`, `y`) at `now` milliseconds. The second of two quick taps on a shape asks for its
    /// text; on the empty canvas it shows the whole diagram.
    pub fn up(&mut self, x: f32, y: f32, now: f64) -> Lifted {
        let point = Point::new(x, y);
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
        self.release();
        let before = self.tapped.take();
        let landed = std::mem::take(&mut self.landed);
        if self.gathering {
            if let Some(id) = landed.leaves.filter(|_| still) {
                let rest = self.doc.selection.iter().copied();
                self.doc.select(rest.filter(|other| *other != id).collect());
                self.gathering = !self.doc.selection.is_empty();
            }
            return Lifted::Nothing;
        }
        if !still {
            return Lifted::Nothing;
        }
        let only = match self.doc.selection.as_slice() {
            [] => None,
            [only] => Some(*only),
            _ => return Lifted::Nothing,
        };
        let double = touch::DOUBLE_TAP.as_secs_f64() * 1000.0;
        let again = before.is_some_and(|(tapped, at, when)| {
            let apart = (point.x - at.x).hypot(point.y - at.y);
            tapped == only && (only.is_some() || apart <= DOUBLE_TAP_PX) && now - when <= double
        });
        match (again, only) {
            (true, Some(_)) => {
                self.doc.field = landed.row;
                Lifted::Write
            }
            (true, None) => {
                self.fit();
                Lifted::Nothing
            }
            (false, _) => {
                self.doc.field = landed.row.filter(|_| landed.chosen);
                self.tapped = Some((only, point, now));
                Lifted::Nothing
            }
        }
    }

    /// Drops the move, the sizing or the link in progress, putting the shapes and the selection back: a second finger
    /// turned the touch into a pinch, or the finger rested long enough to open the shape's actions.
    pub fn cancel(&mut self) {
        self.tapped = None;
        if let Some(before) = self.selected_before.take() {
            self.doc.select(before);
        }
        match self.gesture {
            Gesture::Link { dragged, .. } => {
                if dragged {
                    self.linking = None;
                }
            }
            Gesture::Move { .. } | Gesture::Resize { .. } => {
                if let Some(before) = self.before_move.take() {
                    self.doc.diagram = before;
                    self.doc.touch();
                }
            }
            Gesture::Pan { .. } | Gesture::None => {}
        }
        self.gesture = Gesture::None;
    }

    /// Whether a finger resting where it landed would open a sheet of actions: it landed on a shape, or on a locked
    /// one.
    pub fn holds(&self, x: f32, y: f32) -> bool {
        match self.gesture {
            Gesture::Move { .. } => true,
            Gesture::Pan { .. } => self.locked_under(Point::new(x, y)).is_some(),
            _ => false,
        }
    }

    /// The finger rested at (`x`, `y`): drops what it began and selects the shape under it for its sheet. Returns
    /// whether there is one.
    pub fn hold(&mut self, x: f32, y: f32) -> bool {
        let point = Point::new(x, y);
        let Some(id) = self.pick(point).or_else(|| self.locked_under(point)) else {
            return false;
        };
        self.cancel();
        if !self.doc.selection.contains(&id) {
            self.gathering = false;
            self.doc.select(vec![id]);
        }
        true
    }

    /// What the sheet of the held selection shows.
    pub fn held(&self) -> Option<Held> {
        let first = self.doc.selection.first()?;
        let element = self.doc.diagram.get(*first)?;
        let one = self.doc.selection.len() == 1;
        let kind = touch::kind_name(element).filter(|_| one);
        let several =
            (!one).then(|| cardinal_i18n::tr_n!("inspector.elements_n", self.doc.selection.len()));
        let name = element
            .text
            .lines()
            .next()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_string)
            .or_else(|| kind.map(str::to_string));
        let attached = touch::attached(element);
        let trimmed = element.text.trim();
        Some(Held {
            title: several.or(name).unwrap_or_default(),
            kind: kind
                .filter(|kind| trimmed != *kind && !trimmed.is_empty())
                .map(str::to_string),
            locked: element.locked,
            edit_text: one && self.writable(),
            link: one && !element.kind.is_line(),
            duplicate: !attached,
            lock: !attached,
        })
    }

    /// Lets go of a shape that is locked: it was selected only for its sheet.
    pub fn drop_locked(&mut self) {
        let diagram = &self.doc.diagram;
        self.doc
            .selection
            .retain(|id| diagram.get(*id).is_some_and(|e| !e.locked));
    }

    fn arrange(&mut self, label: &str, change: fn(&mut Diagram, &[ElementId])) {
        let ids = self.doc.selection.clone();
        if ids.is_empty() {
            return;
        }
        self.doc.edit(label, |diagram| change(diagram, &ids));
    }

    pub fn to_front(&mut self) {
        self.arrange(tr!("phone.to_front"), edit::bring_to_front);
    }

    pub fn to_back(&mut self) {
        self.arrange(tr!("phone.to_back"), edit::send_to_back);
    }

    /// Locks the selection in place and lets go of it.
    pub fn lock(&mut self) {
        self.arrange(tr!("workspace.edit.lock"), |diagram, ids| {
            edit::set_locked(diagram, ids, true)
        });
        self.drop_locked();
    }

    pub fn unlock(&mut self) {
        let Some(id) = self.doc.selection.first().copied() else {
            return;
        };
        self.doc.edit(tr!("workspace.edit.unlock"), |diagram| {
            edit::set_locked(diagram, &[id], false)
        });
        self.drop_locked();
    }

    /// Taps from now on add to the selection or take out of it.
    pub fn gather(&mut self) {
        self.gathering = true;
    }

    fn end_link(&mut self, pressed: Option<ElementId>, at: Point, dragged: bool) {
        let target = if dragged {
            self.pick_shape(at)
        } else {
            pressed
        };
        match (self.linking, target) {
            (Some(from), Some(to)) if from != to => self.link(from, to),
            (Some(_), _) if dragged => self.linking = None,
            (Some(_), _) => self.stop_linking(),
            (None, Some(from)) => {
                self.doc.select(vec![from]);
                self.linking = Some(from);
            }
            (None, None) => {}
        }
    }

    fn link(&mut self, from: ElementId, to: ElementId) {
        let mut next = self.doc.diagram.clone();
        match edit::connect(&mut next, from, to) {
            Ok(made) => {
                self.doc.commit(tr!("phone.link"), next);
                self.doc.select(made.into_iter().take(1).collect());
                self.stop_linking();
            }
            Err(reason) => self.refused = Some(reason),
        }
    }

    /// Lets go of the link tool.
    pub fn stop_linking(&mut self) {
        self.link_tool = false;
        self.linking = None;
    }

    /// Takes the link tool, or lets go of it. The one selected shape is where the line starts.
    pub fn toggle_link(&mut self) {
        if self.link_tool {
            self.stop_linking();
            return;
        }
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

    pub fn undo(&mut self) -> bool {
        self.stop_linking();
        let undone = self.doc.undo().is_some();
        if undone {
            self.drop_locked();
        }
        undone
    }

    pub fn redo(&mut self) -> bool {
        self.stop_linking();
        let redone = self.doc.redo().is_some();
        if redone {
            self.drop_locked();
        }
        redone
    }

    pub fn delete(&mut self) {
        let ids = self.doc.selection.clone();
        if ids.is_empty() {
            return;
        }
        if let Some((table, i)) = self.doc.field.take() {
            self.doc
                .edit(tr!("workspace.edit.delete_field"), |diagram| {
                    edit::remove_field(diagram, table, i)
                });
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
    }

    /// Copies the selection beside itself and selects the copies.
    pub fn duplicate(&mut self) {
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
    }

    /// Moves the view the least that brings the whole selection out from under the bars and in from the sides.
    fn reveal_selection(&mut self) {
        let Some(rect) = layout::guides::drawn_extent(&self.doc.diagram, &self.doc.selection)
        else {
            return;
        };
        let (width, height) = self.size;
        let (top, bottom) = self.covered;
        let on = self.on_canvas_rect(rect);
        self.doc.ox += nudge((on.x, on.right()), (REVEAL_MARGIN, width - REVEAL_MARGIN));
        self.doc.oy += nudge(
            (on.y, on.bottom()),
            (top + REVEAL_MARGIN, height - bottom - REVEAL_MARGIN),
        );
    }

    /// The shapes of the sheet, in the desktop rail's order.
    pub fn offered(&self) -> Vec<Offered> {
        place::offered_for(self.doc.diagram.kind)
            .into_iter()
            .enumerate()
            .map(|(index, tool)| Offered {
                index,
                label: tool.label(),
                marks: glyph_marks(tool)
                    .into_iter()
                    .map(|mark| Mark {
                        points: mark.pts.iter().flat_map(|(x, y)| [*x, *y]).collect(),
                        closed: mark.closed,
                        fill: matches!(mark.paint, MarkPaint::Fill),
                    })
                    .collect(),
            })
            .collect()
    }

    /// Adds shape `index` of the sheet where the view shows, selected; the note when `index` is `None`. Returns
    /// whether the page should open the keyboard on it: a note, an attribute or a field is added to be written.
    pub fn place(&mut self, index: Option<usize>) -> bool {
        self.stop_linking();
        self.gathering = false;
        if self.doc.read_only {
            return false;
        }
        let tool = match index {
            Some(index) => place::offered_for(self.doc.diagram.kind)
                .get(index)
                .copied(),
            None => Some(Tool::Text),
        };
        let Some(tool) = tool else {
            return false;
        };
        let selected = match self.doc.selection.as_slice() {
            [only] => Some(*only),
            _ => None,
        };
        let mut next = self.doc.diagram.clone();
        let Some(added) = place::add(&mut next, tool, selected, self.free_view()) else {
            return false;
        };
        let label = tool.place_label();
        let before = std::mem::replace(&mut self.doc.diagram, next);
        self.doc.touch();
        self.doc.select(vec![added.id]);
        self.doc.field = added.field.map(|i| (added.id, i));
        self.reveal_selection();
        if added.named {
            self.begin(Some((before, label)));
            return true;
        }
        let next = std::mem::replace(&mut self.doc.diagram, before);
        self.doc.commit(&label, next);
        false
    }

    /// Whether the selection is one element whose text is written on the canvas.
    fn writable(&self) -> bool {
        let [only] = self.doc.selection.as_slice() else {
            return false;
        };
        self.doc.diagram.get(*only).is_some_and(touch::writable)
    }

    /// Starts typing the text of the one selected element, or of its selected field. Returns whether it started.
    pub fn write(&mut self) -> bool {
        self.begin(None)
    }

    fn begin(&mut self, made: Option<(Diagram, String)>) -> bool {
        let [only] = self.doc.selection.as_slice() else {
            return false;
        };
        if !self.writable() {
            return false;
        }
        let Some(was) = self.doc.diagram.get(*only).cloned() else {
            return false;
        };
        self.stop_linking();
        let row = self
            .doc
            .field
            .filter(|(table, _)| *table == was.id)
            .map(|(_, i)| i);
        self.writing = Some(Writing {
            was,
            start: self.doc.diagram.clone(),
            row,
            made,
        });
        true
    }

    /// Where the text being typed goes, and what it starts as.
    pub fn field(&self) -> Option<Field> {
        let writing = self.writing.as_ref()?;
        let element = self.doc.diagram.get(writing.was.id)?;
        let field = writing.row.and_then(|i| writing.was.table()?.fields.get(i));
        let text = field.map_or_else(|| writing.was.text.clone(), edit::field_text);
        let place = if element.kind.is_line() {
            layout::line_text_slot(&layout::drawn_route(&self.doc.diagram, element))
                .map(|(place, _)| place)
                .unwrap_or_else(|| layout::drawn_bounds(element))
        } else {
            match writing.row {
                Some(i) => {
                    let bounds = layout::drawn_bounds(element);
                    let row = element.table()?.rows().iter().position(|r| *r == i)?;
                    Rect::new(
                        bounds.x,
                        layout::row_top(bounds, row),
                        bounds.w,
                        layout::ROW_H,
                    )
                }
                None => layout::drawn_bounds(element),
            }
        };
        let on = self.on_canvas_rect(place);
        let align = match element.style.align {
            Some(TextAlign::Left) => "left",
            Some(TextAlign::Right) => "right",
            _ if writing.row.is_some() => "left",
            _ => "center",
        };
        Some(Field {
            x: on.x,
            y: on.y,
            w: on.w,
            h: on.h,
            size: font_size(element) * self.doc.zoom,
            align,
            text,
            kind: match writing.row {
                Some(_) => tr!("tools.label.field"),
                None => touch::kind_name(&writing.was).unwrap_or_default(),
            }
            .to_string(),
            fresh: writing.made.is_some(),
        })
    }

    /// Gives the element being written `text` as it is typed, so it grows to fit it.
    pub fn typed(&mut self, text: &str) {
        let Some(writing) = &self.writing else {
            return;
        };
        let (id, row) = (writing.was.id, writing.row);
        self.doc.diagram = writing.start.clone();
        if row.is_none() {
            rewrite(&mut self.doc.diagram, id, text.to_string());
        }
        self.doc.touch();
    }

    /// Keeps `text` as the element's, as one undo step, and ends the typing. A new note left empty goes away.
    pub fn finish(&mut self, text: &str) -> Written {
        let Some(writing) = self.writing.take() else {
            return Written::Nothing;
        };
        self.doc.diagram = writing.start.clone();
        self.doc.touch();
        let text = text.trim_end().to_string();
        let (id, row) = (writing.was.id, writing.row);
        let note = matches!(writing.was.kind, ElementKind::Text);
        let bare = note && edit::bare_text(&self.doc.diagram, &writing.was);
        let empty = text.trim().is_empty();
        let change = |diagram: &mut Diagram| match row {
            Some(i) => edit::write_field(diagram, id, i, &text),
            None if bare && empty => edit::delete(diagram, &[id]),
            None => rewrite(diagram, id, text.clone()),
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
        Written::Kept
    }

    /// The diagram as the canvas draws it: without the text being typed, which the page's field shows instead.
    fn drawn(&self) -> std::borrow::Cow<'_, Diagram> {
        let Some(writing) = &self.writing else {
            return std::borrow::Cow::Borrowed(&self.doc.diagram);
        };
        let mut diagram = self.doc.diagram.clone();
        if let Some(element) = diagram.get_mut(writing.was.id) {
            if let (ElementKind::Table(table), Some(i)) = (&mut element.kind, writing.row) {
                if let Some(field) = table.fields.get_mut(i) {
                    field.name.clear();
                    field.data_type.clear();
                }
            } else {
                element.text.clear();
                element.rich = None;
            }
        }
        std::borrow::Cow::Owned(diagram)
    }

    /// The shapes in view, in the light or the dark theme.
    pub fn scene(&mut self, dark: bool) -> Vec<Shape> {
        let fresh = self
            .prims
            .as_ref()
            .is_some_and(|(rev, theme, _)| (*rev, *theme) == (self.doc.rev, dark));
        if !fresh {
            let lit = self.highlight();
            let none = std::collections::HashSet::new();
            let paint = Paint {
                keep_ink: true,
                highlight: lit.as_ref().unwrap_or(&none),
                dim_others: lit.is_some(),
                ..Paint::plain(palette(dark))
            }
            .for_screen(self.access.stroke_scale, self.access.vision);
            self.own_icons();
            let prims = scene::build(&self.drawn(), &paint);
            self.prims = Some((self.doc.rev, dark, prims));
        }
        let zoom = self.doc.zoom;
        let view = Rect::new(
            -self.doc.ox / zoom,
            -self.doc.oy / zoom,
            self.size.0 / zoom,
            self.size.1 / zoom,
        );
        let mut images = std::mem::take(&mut self.images);
        let drawn = self
            .prims
            .as_ref()
            .map(|(_, _, prims)| shapes(prims, view, zoom, &mut images))
            .unwrap_or_default();
        self.images = images;
        drawn
    }

    pub fn image(&self, key: &str) -> Option<&str> {
        self.images.get(key).map(String::as_str)
    }

    fn ring_of(&self, element: &Element) -> Ring {
        let rect = self
            .on_canvas_rect(layout::drawn_bounds(element))
            .inflate(RING_OUT);
        Ring {
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
            turn: layout::turn(element).to_degrees(),
        }
    }

    /// The row of actions over the selection, while nothing is being dragged or typed.
    fn row(&self) -> Option<Row> {
        if self.writing.is_some()
            || self.link_tool
            || self.doc.selection.is_empty()
            || !matches!(self.gesture, Gesture::None)
        {
            return None;
        }
        let rect = touch::actions_clear_of(&self.doc.diagram, &self.doc.selection)?;
        let offered = touch::actions(&self.doc.diagram, &self.doc.selection, self.gathering);
        let place = touch::row_place(
            self.on_canvas_rect(rect),
            self.size,
            self.covered,
            offered.only_attached,
            (TAP, RELATED),
        )?;
        Some(Row {
            y: place.y,
            w: place.w,
            edit_text: offered.edit_text,
            link: offered.link,
            duplicate: offered.duplicate,
        })
    }

    fn new_line(&self) -> Option<NewLine> {
        let Gesture::Link {
            at, dragged: true, ..
        } = self.gesture
        else {
            return None;
        };
        let from = self.doc.diagram.get(self.linking?)?;
        let target = self
            .pick_shape(at)
            .filter(|id| *id != from.id)
            .and_then(|id| self.doc.diagram.get(id));
        let start = self.on_canvas(layout::anchor(from));
        let end = target.map_or(at, |target| self.on_canvas(layout::anchor(target)));
        let ring = target.map(|target| {
            let rect = self
                .on_canvas_rect(layout::element_rect(&self.doc.diagram, target))
                .inflate(RING_OUT);
            Ring {
                x: rect.x,
                y: rect.y,
                w: rect.w,
                h: rect.h,
                turn: 0.0,
            }
        });
        Some(NewLine {
            from: [start.x, start.y],
            to: [end.x, end.y],
            ring,
        })
    }

    /// Everything drawn over the diagram.
    pub fn overlay(&self) -> Overlay {
        let diagram = &self.doc.diagram;
        let selected: Vec<&Element> = self
            .doc
            .selection
            .iter()
            .filter_map(|id| diagram.get(*id))
            .collect();
        let rings = selected
            .iter()
            .filter(|element| !element.kind.is_line())
            .map(|element| self.ring_of(element))
            .collect();
        let on_canvas = |points: &[Point]| -> Vec<f32> {
            points
                .iter()
                .flat_map(|point| {
                    let on = self.on_canvas(*point);
                    [on.x, on.y]
                })
                .collect()
        };
        let routes: Vec<(&Element, Vec<Point>)> = selected
            .iter()
            .filter(|element| element.kind.is_line())
            .map(|element| (*element, layout::drawn_route(diagram, element)))
            .collect();
        let lines = routes.iter().map(|(_, route)| on_canvas(route)).collect();
        // A whiteboard's arrow stops short of its shape, so its head is not at the end of the route.
        let heads = routes
            .iter()
            .filter(|_| !diagram.kind.spec().whiteboard)
            .flat_map(|(element, route)| scene::arrowheads(element, route, HEAD_STROKE))
            .filter_map(|prim| match prim {
                Prim::Path { pts, closed, .. } => Some(Head {
                    points: on_canvas(&pts),
                    closed,
                }),
                _ => None,
            })
            .collect();
        let grips = self
            .sizable()
            .map(|element| self.grips(element).map(|(_, at)| [at.x, at.y]).to_vec())
            .unwrap_or_default();
        let field = self
            .doc
            .field
            .filter(|_| self.writing.is_none())
            .and_then(|(table, i)| {
                let element = diagram.get(table)?;
                let row = element.table()?.rows().iter().position(|r| *r == i)?;
                let bounds = layout::drawn_bounds(element);
                let band = Rect::new(
                    bounds.x,
                    layout::row_top(bounds, row),
                    bounds.w,
                    layout::ROW_H,
                );
                let on = self.on_canvas_rect(band);
                Some([on.x, on.y, on.w, on.h])
            });
        Overlay {
            rings,
            lines,
            heads,
            grips,
            new_line: self.new_line(),
            row: self.row(),
            field,
            title: self.doc.title(),
            can_undo: self.doc.can_undo(),
            can_redo: self.doc.can_redo(),
            link_tool: self.link_tool,
            linking: self.linking.is_some(),
            gathering: self.gathering,
            writing: self.writing.is_some(),
            refused: self.refused.clone(),
            zoom: self.doc.zoom,
        }
    }

    /// The first selected element, which the sheet of properties shows.
    fn first(&self) -> Option<&Element> {
        self.doc
            .selection
            .first()
            .and_then(|id| self.doc.diagram.get(*id))
    }

    /// What the sheet of properties shows for the selection, or nothing when nothing is selected.
    pub fn properties(&self, dark: bool) -> Option<Properties> {
        let element = self.first()?;
        let line = element.line().is_some();
        let one = self.doc.selection.len() == 1;
        let headed = matches!(
            Notation::of(&self.doc.diagram),
            Notation::MinMax | Notation::Chen
        ) && element
            .line()
            .is_some_and(|line| line.a.marker.is_none() && line.line_end.marker.is_none());
        let swatch = |offer: &props::Offer| Swatch {
            value: offer
                .keeps
                .map_or_else(|| "default".to_string(), |color| color.to_hex()),
            color: Some(format!(
                "#{:06x}",
                if dark { offer.dark } else { offer.light }
            )),
            name: offer.keeps.map_or_else(
                || tr!("inspector.color_default").to_string(),
                |color| color.to_hex(),
            ),
        };
        let fills = std::iter::once(Swatch {
            value: "none".to_string(),
            color: None,
            name: tr!("phone.no_fill").to_string(),
        })
        .chain(FILLS.iter().map(swatch))
        .collect();
        let kept = |color: Option<Color>| match color {
            None => "default".to_string(),
            Some(NO_FILL) => "none".to_string(),
            Some(color) => color.to_hex(),
        };
        let heads = element
            .line()
            .map(|line| (line.a.arrow, line.line_end.arrow));
        let width = element.stroke_width();
        Some(Properties {
            kind: if one {
                touch::kind_name(element).map(str::to_string)
            } else {
                Some(cardinal_i18n::tr_n!(
                    "inspector.elements_n",
                    self.doc.selection.len()
                ))
            },
            count: self.doc.selection.len(),
            text: (one && self.writable()).then(|| element.text.clone()),
            fills: (!line).then_some(fills),
            fill: (!line).then(|| kept(element.style.fill)),
            dash: StrokeStyle::ALL
                .iter()
                .position(|d| *d == element.stroke_dash()),
            heads: headed.then(|| HEADS.iter().position(|h| Some(*h) == heads)),
            course: line.then(|| {
                let now = element.line().map(|line| line.course());
                Course::ALL.iter().position(|c| Some(*c) == now)
            }),
            size: (!element.text.is_empty() || !line).then(|| font_size(element)),
            borders: LINES.iter().map(swatch).collect(),
            border: kept(element.style.border),
            widths: WIDTHS.iter().map(|w| props::show_number(*w)).collect(),
            width: WIDTHS.iter().position(|w| (w - width).abs() < 0.01),
            align: alignable(element)
                .then(|| element.style.align.unwrap_or(TextAlign::Center) as usize),
            measures: (one && !line)
                .then(|| Measure::ALL.map(|m| props::show_number(m.of(element)))),
            heading: one.then(|| element.kind.label().to_string()),
            naming: one.then(|| naming(element, &self.doc.diagram)).flatten(),
            rotation: (one && layout::turns(element)).then_some(element.rotation),
            link: one.then(|| element.link.clone()),
            notes: one.then(|| element.notes.clone()),
            dictionary: one.then(|| element.dictionary.clone()),
            text_color: Some(kept(element.style.text_color)),
        })
    }

    fn restyle(&mut self, label: &str, change: impl Fn(&mut Element)) -> bool {
        let ids = self.doc.selection.clone();
        if ids.is_empty() {
            return false;
        }
        self.doc.edit(label, |diagram| {
            for id in &ids {
                if let Some(element) = diagram.get_mut(*id) {
                    change(element);
                }
            }
        });
        true
    }

    /// Sets property `name` of the selection to `value`, as the sheet's controls do. Returns whether it changed
    /// anything.
    pub fn set(&mut self, name: &str, value: &str) -> bool {
        let index = value.parse::<usize>().ok();
        let color = || -> Option<Option<Color>> {
            match value {
                "default" => Some(None),
                "none" => Some(Some(NO_FILL)),
                hex => Color::from_hex(hex).map(Some),
            }
        };
        match name {
            "text" => self.retext(value),
            "fill" => color().is_some_and(|color| {
                self.restyle(tr!("inspector.edit.colors"), |e| e.style.fill = color)
            }),
            "border" => color().is_some_and(|color| {
                self.restyle(tr!("inspector.edit.colors"), |e| e.style.border = color)
            }),
            "dash" => index
                .and_then(|i| StrokeStyle::ALL.get(i).copied())
                .is_some_and(|dash| {
                    self.restyle(tr!("inspector.edit.colors"), |e| e.set_stroke_dash(dash))
                }),
            "width" => index
                .and_then(|i| WIDTHS.get(i).copied())
                .is_some_and(|width| {
                    self.restyle(tr!("inspector.edit.colors"), |e| e.set_stroke_width(width))
                }),
            "heads" => index
                .and_then(|i| HEADS.get(i).copied())
                .is_some_and(|(start, end)| {
                    self.restyle(tr!("inspector.edit.arrow"), |e| {
                        if let Some(line) = e.line_mut() {
                            (line.a.arrow, line.line_end.arrow) = (start, end);
                        }
                    })
                }),
            "course" => index
                .and_then(|i| Course::ALL.get(i).copied())
                .is_some_and(|course| {
                    self.restyle(tr!("inspector.line_path"), |e| {
                        if let Some(line) = e.line_mut() {
                            line.set_course(course);
                        }
                    })
                }),
            "align" => index
                .and_then(|i| {
                    [TextAlign::Left, TextAlign::Center, TextAlign::Right]
                        .get(i)
                        .copied()
                })
                .is_some_and(|align| {
                    self.restyle(tr!("workspace.edit.format"), |e| {
                        if alignable(e) {
                            e.style.align = Some(align);
                        }
                    })
                }),
            "size" => {
                let up = value == "up";
                let ids = self.doc.selection.clone();
                self.doc.edit(tr!("workspace.edit.format"), |diagram| {
                    for id in &ids {
                        if let Some(element) = diagram.get_mut(*id) {
                            step_font_size(element, up);
                        }
                        make_room(diagram, *id);
                    }
                });
                !ids.is_empty()
            }
            "textColor" => color().is_some_and(|color| {
                self.restyle(tr!("inspector.edit.colors"), |e| e.style.text_color = color)
            }),
            "rotation" => props::parse_number(value).is_some_and(|degrees| {
                self.restyle(tr!("inspector.rotation"), |e| {
                    if layout::turns(e) {
                        e.rotation = degrees.rem_euclid(360.0);
                    }
                })
            }),
            "link" => self.rewrite_one("link", value, |e| &mut e.link),
            "notes" => self.rewrite_one("notes", value, |e| &mut e.notes),
            "dictionary" => self.rewrite_one("dictionary", value, |e| &mut e.dictionary),
            "x" | "y" | "w" | "h" => {
                let measure = match name {
                    "x" => Measure::X,
                    "y" => Measure::Y,
                    "w" => Measure::Width,
                    _ => Measure::Height,
                };
                props::parse_number(value)
                    .is_some_and(|v| props::set_measure(&mut self.doc, measure, v))
            }
            _ => self.set_desk(name, value).unwrap_or(false),
        }
    }

    /// Gives the one selected element's string field `field` the text `value`, typing into the same undo step.
    fn rewrite_one(
        &mut self,
        field: &str,
        value: &str,
        place: impl Fn(&mut Element) -> &mut String,
    ) -> bool {
        let [id] = self.doc.selection.as_slice() else {
            return false;
        };
        let id = *id;
        let same = self
            .doc
            .diagram
            .get_mut(id)
            .is_none_or(|element| place(element) == value);
        if same {
            return false;
        }
        self.doc.edit_coalesced(
            &format!("desk-{field}-{}", id.0),
            tr!("inspector.edit.rename"),
            |diagram| {
                if let Some(element) = diagram.get_mut(id) {
                    *place(element) = value.to_string();
                }
            },
        );
        true
    }

    /// Gives the one selected element `text`, typing into the same undo step.
    fn retext(&mut self, text: &str) -> bool {
        let Some(id) = self.first().filter(|e| e.text != text).map(|e| e.id) else {
            return false;
        };
        if self.doc.selection.len() != 1 {
            return false;
        }
        self.doc.edit_coalesced(
            &format!("phone-text-{}", id.0),
            tr!("canvas.edit.write_text"),
            |diagram| rewrite(diagram, id, text.to_string()),
        );
        true
    }

    /// Selects nothing, as a tap on the empty canvas does.
    pub fn select_none(&mut self) {
        self.gathering = false;
        self.doc.select(Vec::new());
    }
}

/// A diagram open on the web's phone canvas.
#[wasm_bindgen]
pub struct Editor(Board);

#[wasm_bindgen]
impl Editor {
    /// Opens the bytes of a `.cardinal` file on model `model`, or on its first model when `model` is empty.
    pub fn open(bytes: &[u8], model: &str) -> Result<Editor, JsError> {
        Board::open(bytes, model)
            .map(Editor)
            .map_err(|error| JsError::new(&error))
    }

    /// The document as `.cardinal` bytes.
    pub fn save(&mut self) -> Result<Vec<u8>, JsError> {
        let bytes = self.0.save().map_err(|error| JsError::new(&error))?;
        self.0.saved();
        Ok(bytes)
    }

    pub fn dirty(&self) -> bool {
        self.0.dirty()
    }

    /// The document the last followed link leads to, which the board does not show; taking it clears it.
    pub fn take_opening(&mut self) -> Option<String> {
        self.0.opening.take()
    }

    /// The short code of what the board shows, for its tab.
    pub fn chip(&self) -> String {
        cardinal_editor::kinds::open_chip(self.0.doc()).to_string()
    }

    /// The canvas's size and how much of its top and bottom the bars cover, in CSS pixels.
    pub fn set_room(&mut self, w: f32, h: f32, top: f32, bottom: f32) {
        self.0.set_room((w, h), (top, bottom));
    }

    pub fn fit(&mut self) {
        self.0.fit();
    }

    /// `[ox, oy, zoom]`.
    pub fn view(&self) -> Vec<f32> {
        self.0.view().to_vec()
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.0.pan(dx, dy);
    }

    pub fn zoom_at(&mut self, factor: f32, x: f32, y: f32) {
        self.0.zoom_at(factor, x, y);
    }

    pub fn grabs(&self, x: f32, y: f32) -> bool {
        self.0.grabs(x, y)
    }

    pub fn down(&mut self, x: f32, y: f32) {
        self.0.down(x, y);
    }

    pub fn drag(&mut self, x: f32, y: f32) {
        self.0.drag(x, y);
    }

    /// Ends the touch; returns `write` when it asks for the keyboard on the selection, or an empty string.
    pub fn up(&mut self, x: f32, y: f32, now: f64) -> String {
        match self.0.up(x, y, now) {
            Lifted::Write => "write".to_string(),
            Lifted::Nothing => String::new(),
        }
    }

    pub fn cancel(&mut self) {
        self.0.cancel();
    }

    pub fn holds(&self, x: f32, y: f32) -> bool {
        self.0.holds(x, y)
    }

    pub fn hold(&mut self, x: f32, y: f32) -> bool {
        self.0.hold(x, y)
    }

    /// JSON of the held selection's sheet, or `null`.
    pub fn held(&self) -> Result<String, JsError> {
        json(&self.0.held())
    }

    /// Runs action `name` of the held sheet or the row: `front`, `back`, `lock`, `unlock`, `gather`, `delete`,
    /// `duplicate`, `link`, `select`, `none`, `dropLocked`.
    pub fn act(&mut self, name: &str) {
        match name {
            "front" => self.0.to_front(),
            "back" => self.0.to_back(),
            "lock" => self.0.lock(),
            "unlock" => self.0.unlock(),
            "gather" => self.0.gather(),
            "delete" => self.0.delete(),
            "duplicate" => self.0.duplicate(),
            "link" => self.0.toggle_link(),
            "select" => self.0.stop_linking(),
            "none" => self.0.select_none(),
            "dropLocked" => self.0.drop_locked(),
            _ => {}
        }
    }

    pub fn undo(&mut self) -> bool {
        self.0.undo()
    }

    pub fn redo(&mut self) -> bool {
        self.0.redo()
    }

    /// JSON array of the shapes the sheet offers: `{index, label, marks}`.
    pub fn offered(&self) -> Result<String, JsError> {
        json(&self.0.offered())
    }

    /// Adds shape `index` of the sheet, or a note when `index` is negative; returns whether to open the keyboard.
    pub fn place(&mut self, index: i32) -> bool {
        self.0.place(usize::try_from(index).ok())
    }

    pub fn write(&mut self) -> bool {
        self.0.write()
    }

    /// JSON of where the text being typed goes, or `null`.
    pub fn field(&self) -> Result<String, JsError> {
        json(&self.0.field())
    }

    pub fn typed(&mut self, text: &str) {
        self.0.typed(text);
    }

    /// Ends typing with `text`; returns `kept`, `dropped` or an empty string.
    pub fn finish(&mut self, text: &str) -> String {
        match self.0.finish(text) {
            Written::Kept => "kept".to_string(),
            Written::Dropped => "dropped".to_string(),
            Written::Nothing => String::new(),
        }
    }

    /// JSON array of the shapes in view.
    pub fn scene(&mut self, dark: bool) -> Result<String, JsError> {
        json(&self.0.scene(dark))
    }

    pub fn image(&self, key: &str) -> Option<String> {
        self.0.image(key).map(str::to_string)
    }

    /// JSON of what is drawn over the diagram.
    pub fn overlay(&self) -> Result<String, JsError> {
        json(&self.0.overlay())
    }

    /// JSON of the sheet of properties, or `null`.
    pub fn properties(&self, dark: bool) -> Result<String, JsError> {
        json(&self.0.properties(dark))
    }

    pub fn set(&mut self, name: &str, value: &str) -> bool {
        self.0.set(name, value)
    }

    /// JSON array of the rail's tools for this diagram: `{id, label, key, group, marks, cue}`.
    pub fn rail(&self) -> Result<String, JsError> {
        json(&self.0.rail())
    }

    pub fn set_tool(&mut self, id: &str) -> bool {
        self.0.set_tool(id)
    }

    /// A mouse press of `button` (0 left, 1 middle, 2 right); returns `write`, `menu` or an empty string.
    #[allow(clippy::too_many_arguments)] // The browser's pointer event, taken apart for wasm-bindgen.
    pub fn press(
        &mut self,
        x: f32,
        y: f32,
        button: u8,
        shift: bool,
        ctrl: bool,
        alt: bool,
        clicks: u32,
    ) -> String {
        let keys = Keys { shift, ctrl, alt };
        match self.0.press(x, y, button, keys, clicks) {
            Pressed::Write => "write".to_string(),
            Pressed::Menu => "menu".to_string(),
            Pressed::Nothing => String::new(),
        }
    }

    pub fn pointer(&mut self, x: f32, y: f32, shift: bool, ctrl: bool, alt: bool) {
        self.0.pointer(x, y, Keys { shift, ctrl, alt });
    }

    pub fn pointer_left(&mut self) {
        self.0.pointer_left();
    }

    pub fn release(&mut self, x: f32, y: f32, shift: bool, ctrl: bool, alt: bool) {
        self.0.let_go(x, y, Keys { shift, ctrl, alt });
    }

    pub fn space(&mut self, down: bool) {
        self.0.space(down);
    }

    /// A wheel or trackpad step of (`dx`, `dy`) pixels at (`x`, `y`).
    #[allow(clippy::too_many_arguments)] // The browser's wheel event, taken apart for wasm-bindgen.
    pub fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32, shift: bool, ctrl: bool) {
        let keys = Keys {
            shift,
            ctrl,
            alt: false,
        };
        self.0.wheel(x, y, (dx, dy), keys);
    }

    /// Runs key `key`; returns `write`, `done` or an empty string.
    pub fn key(&mut self, key: &str, code: &str, shift: bool, ctrl: bool, alt: bool) -> String {
        self.0.key(key, code, Keys { shift, ctrl, alt }).to_string()
    }

    pub fn select_all(&mut self) {
        self.0.select_all();
    }

    /// JSON array of the ids of the selected elements, for exports and templates of the selection.
    pub fn selected(&self) -> Result<String, JsError> {
        json(&self.0.doc.selection)
    }

    /// The clipboard text of the selection, or `undefined` when nothing is selected; with `cut`, deletes it.
    pub fn copy(&mut self, cut: bool) -> Option<String> {
        self.0.copy(cut)
    }

    /// Pastes clipboard text `text` a step from where it was copied.
    pub fn paste(&mut self, text: &str) -> bool {
        self.0.paste(text, desk::PASTE_STEP)
    }

    /// JSON of what the desktop canvas draws over the diagram, and its bars.
    pub fn desk_overlay(&self, dark: bool) -> Result<String, JsError> {
        json(&self.0.desk_overlay(dark))
    }

    /// `[side, dx, dy]` of the icon at `key` in a square slot of `slot` pixels, as the desktop draws it.
    pub fn icon_fit(key: &str, slot: f32) -> Vec<f32> {
        desk::fitted(key, slot).to_vec()
    }

    /// JSON of the colours the format bar and the inspector offer.
    pub fn palettes() -> Result<String, JsError> {
        json(&side::palettes())
    }

    /// JSON of the inspector's sections past the phone sheet's, or `null` when nothing is selected.
    pub fn sections(&self, dark: bool) -> Result<String, JsError> {
        json(&self.0.sections(dark))
    }

    /// Runs field operation `op` on the one selected table; see [`Board::edit_field`].
    pub fn edit_field(&mut self, op: &str, value: &str) -> bool {
        self.0.edit_field(op, value)
    }

    /// JSON of the diagram's own properties, for the inspector when nothing is selected.
    pub fn diagram_props(&self) -> Result<String, JsError> {
        json(&self.0.diagram_props())
    }

    /// JSON of the rail's Diagram and Add groups: `{organize, presets, preset}`.
    pub fn rail_extras(&self) -> Result<String, JsError> {
        json(&self.0.rail_extras())
    }

    /// JSON of what the canvas menu offers for the selection.
    pub fn menu(&self) -> Result<String, JsError> {
        json(&self.0.menu())
    }

    /// Runs command `name` of the canvas menu with `arg`; returns the text it puts on the clipboard or the address
    /// to open, when it has one.
    pub fn command(&mut self, name: &str, arg: &str) -> Option<String> {
        self.0.command(name, arg)
    }

    /// Adds what tool `tool` makes at canvas point (`x`, `y`), as the canvas menu's Insert here does.
    pub fn insert_at(&mut self, tool: &str, x: f32, y: f32) -> bool {
        self.0.insert_at(tool, x, y)
    }

    /// Says the minimap is hidden, after its menu hid it.
    pub fn minimap_hidden(&mut self) {
        self.0.minimap_hidden();
    }

    /// Adds the SVG files `names`, with texts `texts`, to the project's own icons; see [`Board::import_icons`].
    pub fn import_icons(&mut self, names: Vec<String>, texts: Vec<String>) -> bool {
        self.0.import_icons(&names, texts)
    }

    /// Moves the view so diagram point (`x`, `y`) is in its middle.
    pub fn center_on(&mut self, x: f32, y: f32) {
        self.0.center_on(x, y);
    }

    pub fn toggle_snap(&mut self) {
        self.0.toggle_snap();
    }

    /// Draws lines thicker with `thick`, and the colours for colour vision `vision` (`protanopia`, `deuteranopia`,
    /// `tritanopia` or anything else for standard).
    pub fn set_access(&mut self, thick: bool, vision: &str) -> bool {
        self.0.set_access(thick, vision)
    }

    pub fn set_snap(&mut self, on: bool) {
        self.0.set_snap(on);
    }

    /// Gives a blank project with no SQL dialect the dialect `name`.
    pub fn seed_dialect(&mut self, name: &str) -> bool {
        self.0.seed_dialect(name)
    }

    /// The words of the title bar's main action, or `undefined` for a kind without one.
    pub fn primary_label(&self, sql_shown: bool) -> Option<String> {
        self.0.primary_label(sql_shown)
    }

    /// Opens the comparison of the open model with its saved version.
    pub fn open_compare(&mut self) -> bool {
        self.0.open_compare()
    }

    pub fn comparing(&self) -> bool {
        self.0.comparing()
    }

    /// Compares with source number `index` of the comparison's menu.
    pub fn compare_with(&mut self, index: usize) -> bool {
        self.0.compare_with(index)
    }

    /// Compares with the same model in the file `name` of `bytes`; `false`, saying why, when it cannot be read.
    pub fn compare_file(&mut self, name: &str, bytes: Vec<u8>) -> bool {
        self.0.compare_file(name, bytes)
    }

    pub fn set_compare_pane(&mut self, w: f32, h: f32) {
        self.0.set_compare_pane(w, h);
    }

    /// JSON of the comparison screen, or `null` when no comparison is open.
    pub fn compare_sheet(&self, dark: bool) -> Result<String, JsError> {
        json(&self.0.compare_sheet(dark))
    }

    /// Chooses difference number `index` to be undone, or takes it back.
    pub fn compare_pick(&mut self, index: usize) -> bool {
        self.0.compare_pick(index)
    }

    /// Lights the element of difference `index`, or nothing for a negative one; `true` when that changes.
    pub fn compare_hover_row(&mut self, index: i32) -> bool {
        self.0.compare_hover_row(index)
    }

    /// Lights the element under pixel (`x`, `y`) of the older pane (`left`) or the current one.
    pub fn compare_hover(&mut self, left: bool, x: f32, y: f32) -> bool {
        self.0.compare_hover(left, x, y)
    }

    /// Undoes the chosen differences as one step.
    pub fn revert_compared(&mut self) -> bool {
        self.0.revert_compared()
    }

    /// Shows the migration script in the comparison's middle column, or the list again.
    pub fn compare_migration(&mut self, shown: bool) -> bool {
        self.0.compare_migration(shown)
    }

    /// Writes the comparison's migration script in the dialect named `name`.
    pub fn compare_dialect(&mut self, name: &str) -> bool {
        self.0.compare_dialect(name)
    }

    /// The comparison's migration script, saying it was copied when `copied`; `undefined` when it is empty.
    pub fn compare_script(&mut self, copied: bool) -> Option<String> {
        self.0.compare_script(copied)
    }

    pub fn close_compare(&mut self) {
        self.0.close_compare();
    }

    /// Opens the review of the conversion to a logical model; `false` when there is nothing to convert.
    pub fn open_review(&mut self) -> bool {
        self.0.open_review()
    }

    pub fn reviewing(&self) -> bool {
        self.0.reviewing()
    }

    pub fn set_review_pane(&mut self, w: f32, h: f32) {
        self.0.set_review_pane(w, h);
    }

    /// JSON of the review screen, or `null` when no review is open.
    pub fn review_sheet(&self, dark: bool) -> Result<String, JsError> {
        json(&self.0.review_sheet(dark))
    }

    pub fn review_choose(&mut self, decision: usize, choice: usize) -> bool {
        self.0.review_choose(decision, choice)
    }

    /// Lights decision or rule (`step`) number `index` of the review's list, or nothing for a negative one.
    pub fn review_focus_row(&mut self, step: bool, index: i32) -> bool {
        self.0.review_focus_row(step, index)
    }

    /// Lights what is under pixel (`x`, `y`) of the conceptual pane (`left`) or the logical one.
    pub fn review_hover(&mut self, left: bool, x: f32, y: f32) -> bool {
        self.0.review_hover(left, x, y)
    }

    pub fn close_review(&mut self) {
        self.0.close_review();
    }

    /// Commits the review to the project and shows the logical model.
    pub fn apply_review(&mut self) -> bool {
        self.0.apply_review()
    }

    /// Searches for every word of `query`, in every model with `all`; JSON of what the find bar shows.
    pub fn find(&mut self, query: &str, all: bool) -> Result<String, JsError> {
        json(&self.0.find(query, all))
    }

    pub fn find_step(&mut self, delta: i32) -> Result<String, JsError> {
        json(&self.0.find_step(delta))
    }

    pub fn close_find(&mut self) {
        self.0.close_find();
    }

    pub fn replace_one(&mut self, with: &str) -> Result<String, JsError> {
        json(&self.0.replace_one(with))
    }

    pub fn replace_all(&mut self, with: &str) -> Result<String, JsError> {
        json(&self.0.replace_all(with))
    }

    /// JSON rows of the project panel.
    pub fn project_rows(&self) -> Result<String, JsError> {
        json(&self.0.project_rows())
    }

    /// Shows diagram `id`, or its view `view`; `false` when `id` is a document or a presentation.
    pub fn open_model(&mut self, id: &str, view: &str) -> bool {
        self.0.open_model(id, view)
    }

    pub fn rename_item(&mut self, id: &str, name: &str) -> bool {
        self.0.rename_item(id, name)
    }

    /// The id of the copy of item `id`.
    pub fn duplicate_item(&mut self, id: &str) -> Option<String> {
        self.0.duplicate_item(id)
    }

    /// The id of a new item of `kind`: a diagram kind, `paper` or `presentation`.
    pub fn add_item(&mut self, kind: &str) -> Option<String> {
        self.0.add_item(kind)
    }

    /// JSON `{title, detail}` that removing item `id` asks, or `null` when it cannot be removed.
    pub fn removal(&mut self, id: &str) -> Result<String, JsError> {
        json(&self.0.removal(id))
    }

    pub fn remove_item(&mut self, id: &str) -> bool {
        self.0.remove_item(id)
    }

    /// JSON of the views of the shown diagram.
    pub fn views(&self) -> Result<String, JsError> {
        json(&self.0.views())
    }

    /// Shows view `id`, or the whole diagram for an empty one.
    pub fn set_view(&mut self, id: &str) {
        self.0.set_view(id);
    }

    pub fn remove_view(&mut self) -> bool {
        self.0.remove_view()
    }

    /// JSON of the drawers the rail offers for the shown diagram.
    pub fn drawers(&self) -> Result<String, JsError> {
        json(&self.0.drawers())
    }

    /// JSON of the icons drawer for `query` in set `set`, with the recent icon ids `recent`, comma separated.
    pub fn icons(&self, query: &str, set: usize, recent: &str) -> Result<String, JsError> {
        let recent: Vec<String> = recent
            .split(',')
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .collect();
        json(&self.0.icons(query, set, &recent))
    }

    pub fn icon_svg(&self, id: &str) -> Option<String> {
        self.0.icon_svg(id)
    }

    /// Adds icon `id`, or binds it to the shape picking its service; whether an element was added.
    pub fn insert_icon(&mut self, id: &str) -> bool {
        self.0.insert_icon(id)
    }

    /// Makes the icons drawer pick the service of shape `id`.
    pub fn pick_service(&mut self, id: u32) {
        self.0.pick_service(ElementId(id));
    }

    pub fn cancel_pick_service(&mut self) {
        self.0.cancel_pick_service();
    }

    /// JSON of the rows of the library stored as `text`, with previews in the light or the dark theme.
    pub fn library_rows(&self, text: &str, dark: bool) -> Result<String, JsError> {
        json(&self.0.library_rows(text, dark))
    }

    /// Adds a copy of item `index` of the library stored as `text` in the middle of the canvas.
    pub fn insert_library(&mut self, text: &str, index: usize) -> bool {
        self.0.insert_library(text, index)
    }

    /// JSON of the names of the panels the right strip offers.
    pub fn side_panels(&self) -> Result<String, JsError> {
        json(&self.0.side_panels())
    }

    /// JSON of the layers, front first.
    pub fn layers(&self) -> Result<String, JsError> {
        json(&self.0.layers())
    }

    /// Runs `op` of the Layers panel on layer `id`, see [`Board::layer`].
    pub fn layer(&mut self, op: &str, id: u32, value: &str) -> bool {
        self.0.layer(op, id, value)
    }

    /// JSON of the Comments panel at Unix second `now`.
    pub fn comments(&self, show_resolved: bool, now: f64) -> Result<String, JsError> {
        json(&self.0.comments(show_resolved, now.max(0.0) as u64))
    }

    /// Runs `op` of the Comments panel, see [`Board::comment`].
    pub fn comment(&mut self, op: &str, id: u32, text: &str, author: &str, now: f64) -> bool {
        self.0.comment(op, id, text, author, now.max(0.0) as u64)
    }

    /// JSON of the Check panel.
    pub fn check(&self) -> Result<String, JsError> {
        json(&self.0.check())
    }

    pub fn check_select(&mut self, index: usize) {
        self.0.check_select(index);
    }

    pub fn check_fix(&mut self, index: usize, data_type: &str) -> bool {
        self.0.check_fix(index, data_type)
    }

    pub fn check_rule(&mut self, id: &str) -> bool {
        self.0.check_rule(id)
    }

    /// JSON of the SQL panel, with `migration` the changes since the version last marked.
    pub fn sql(&self, migration: bool) -> Result<String, JsError> {
        json(&self.0.sql(migration))
    }

    /// Runs fix `fix` of the SQL panel's problem `index`; see [`Board::sql_fix`].
    pub fn sql_fix(&mut self, index: usize, migration: bool, fix: &str) -> bool {
        self.0.sql_fix(index, migration, fix)
    }

    /// Places image `bytes` named `name`, `w` by `h` pixels, in the middle of the view; false when it is no image.
    pub fn insert_picture(&mut self, name: &str, bytes: &[u8], w: f32, h: f32) -> bool {
        self.0.insert_picture(name, bytes, (w, h))
    }

    /// JSON `{table, text}` the normalization workbench starts from for the selected table, or `null`.
    pub fn fds_start(&self) -> Result<String, JsError> {
        json(&self.0.fds_start())
    }

    /// JSON of the normalization workbench's analysis of `text`, kept for table `table` when it is one.
    pub fn fds(&mut self, text: &str, table: Option<u32>) -> Result<String, JsError> {
        json(&self.0.fds(text, table))
    }

    /// Splits table `table` into the 3NF relations of `text`.
    pub fn fds_apply(&mut self, table: u32, text: &str) -> bool {
        self.0.fds_apply(table, text)
    }

    /// Marks the model as the version the SQL panel's migrations start from.
    pub fn sql_mark(&mut self) {
        self.0.sql_mark();
    }

    /// Sets Prisma's `version` or `provider` for the SQL panel.
    pub fn set_prisma(&mut self, option: &str, value: &str) -> bool {
        self.0.set_prisma(option, value)
    }

    pub fn set_sql_target(&mut self, name: &str) -> bool {
        self.0.set_sql_target(name)
    }

    /// JSON of the Text panel in `language`.
    pub fn text_form(&self, language: &str) -> Result<String, JsError> {
        json(&self.0.text_form(language))
    }

    /// Reads `text` in `language` back into the diagram; JSON of the reasons it cannot, empty when it applied.
    pub fn apply_text(&mut self, language: &str, text: &str) -> Result<String, JsError> {
        json(&self.0.apply_text(language, text))
    }
}

#[cfg(test)]
mod tests;

/// How the desktop inspector edits an element's text (crates/cardinal/src/inspector/panels/element.rs).
fn naming(element: &Element, diagram: &Diagram) -> Option<&'static str> {
    if cardinal_core::uml::is_class_box(element) {
        return Some("class");
    }
    if element.kind.is_line() && diagram.kind.is_uml() {
        return Some("label");
    }
    if element.kind.is_connector() {
        return None;
    }
    Some(if matches!(element.kind, ElementKind::Text) {
        "text"
    } else {
        "name"
    })
}
