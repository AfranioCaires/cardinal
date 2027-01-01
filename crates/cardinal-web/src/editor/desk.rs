//! The desktop canvas of the web app: the phone's document and typing, driven with a mouse and a keyboard by the
//! desktop's rules (`crates/cardinal/src/canvas/input`). What is drawn over the diagram (hover, ports, handles, the
//! band, guides) comes back as the same shapes the diagram is painted with.

use cardinal_core::layout::{self, Hit};
use cardinal_core::{edit, ElementId, ElementKind, Point, Rect};
use cardinal_editor::bends::{self, Bend};
use cardinal_editor::drag::Drag;
use cardinal_editor::geometry::{
    grips_fit, handle_cursor, handle_points, ports, push_outline, HandleCursor, Ring as Outline,
    HANDLE, HIT_PX, KNOB, PORT_R,
};
use cardinal_editor::gesture::{self, LinkEnd};
use cardinal_editor::hit;
use cardinal_editor::tools::{glyph_marks, Paint as MarkPaint, Tool};
use cardinal_i18n::{tr, tr_n};
use cardinal_scene::scene::{Prim, Stroke, DASH};
use cardinal_scene::Rgba;
use serde::Serialize;

use super::{Board, Mark};
use crate::{palette, shapes, Shape};

/// How far apart two pastes of the same copy land, in diagram units, as on the desktop.
pub const PASTE_STEP: f32 = 24.0;
/// What marks elements copied from Cardinal on the clipboard, as the desktop writes them.
const CLIP_MARK: &str = "cardinal-elements:";
/// The slot of a rail glyph, as the desktop's rail icons.
const RAIL_GLYPH: f32 = 16.0;
/// The slot of a glyph in a row of the wide rail, as the desktop's list rows.
const ROW_GLYPH: f32 = 15.0;

/// The keys held with a press, a move or a key.
#[derive(Clone, Copy, Debug, Default)]
pub struct Keys {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// What a message in the status bar is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Info,
    Ok,
    Error,
}

/// A message for the status bar.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Said {
    text: String,
    tone: Tone,
}

/// What a press asks the page to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Nothing,
    /// Open the text field on the selection.
    Write,
    /// Open the canvas menu for the selection, or for the canvas when nothing is selected.
    Menu,
}

/// The desktop canvas's own state beside the document.
pub(super) struct Desk {
    pub(super) tool: Tool,
    pub(super) drag: Drag,
    hover: Option<Hit>,
    hover_handle: Option<usize>,
    port_owner: Option<ElementId>,
    over_port: bool,
    guides: Vec<(Point, Point)>,
    pub(super) said: Option<Said>,
    /// Space is held: the left button pans.
    space: bool,
    /// Moving goes where the pointer goes, with no snapping to the grid or the other shapes.
    pub(super) snap_off: bool,
}

impl Default for Desk {
    fn default() -> Self {
        Desk {
            tool: Tool::Select,
            drag: Drag::None,
            hover: None,
            hover_handle: None,
            port_owner: None,
            over_port: false,
            guides: Vec::new(),
            said: None,
            space: false,
            snap_off: false,
        }
    }
}

/// A button of the tool rail.
#[derive(Serialize, Debug)]
pub struct RailTool {
    id: String,
    label: &'static str,
    /// The single key that picks it, or an empty string.
    key: &'static str,
    /// Which rule-separated group it sits in: navigate, elements, connect.
    group: usize,
    marks: Vec<Mark>,
    /// The letters a sticky note's icon carries.
    cue: Option<&'static str>,
    /// `[side, dx, dy]` of the glyph in its 16 px slot, so it looks as large as the rest of the rail.
    fit: [f32; 3],
    /// The same in the 15 px slot of a row of the wide rail.
    #[serde(rename = "rowFit")]
    row_fit: [f32; 3],
}

/// `[side, dx, dy]` of the icon at `key` (an asset path such as `icons/x.svg`, or `tools/<name>`) in a square slot
/// of `slot` pixels, as the desktop draws it.
pub(crate) fn fitted(key: &str, slot: f32) -> [f32; 3] {
    let fit = cardinal_editor::optics::optics(key).fit(slot);
    [fit.side, fit.dx, fit.dy]
}

/// The status bar: the diagram's kind, the selection, how many elements there are and the zoom.
#[derive(Serialize, Debug)]
pub struct Status {
    kind: &'static str,
    selected: Option<String>,
    count: String,
    zoom: f32,
    said: Option<Said>,
}

/// Everything the desktop canvas draws over the diagram, and the bars around it.
#[derive(Serialize, Debug)]
pub struct DeskOverlay {
    shapes: Vec<Shape>,
    cursor: &'static str,
    tool: String,
    title: String,
    /// The diagram's kind as the catalogs key it, such as `flowchart`.
    diagram: String,
    /// Whether the diagram has no elements yet.
    empty: bool,
    #[serde(rename = "canUndo")]
    can_undo: bool,
    #[serde(rename = "canRedo")]
    can_redo: bool,
    selected: usize,
    writing: bool,
    status: Status,
    bar: Option<super::side::Bar>,
    minimap: Option<super::side::Minimap>,
    snap: bool,
    dirty: bool,
}

/// The name a tool goes by between the core and the page.
fn tool_id(tool: Tool) -> String {
    match tool {
        Tool::Shape(i) => format!("shape:{i}"),
        other => format!("{other:?}").to_lowercase(),
    }
}

/// The selection colours: its line and the wash inside a band, as the desktop themes draw them.
fn selection(dark: bool) -> (Rgba, Rgba) {
    let accent = palette(dark).accent;
    (
        accent,
        Rgba {
            a: if dark { 0.14 } else { 0.08 },
            ..accent
        },
    )
}

impl Board {
    fn desk_point(&self, x: f32, y: f32) -> Point {
        self.to_diagram(Point::new(x, y))
    }

    /// The tools of the rail for this diagram's kind, in the desktop's groups.
    pub fn rail(&self) -> Vec<RailTool> {
        let tools = Tool::for_kind(self.doc.diagram.kind);
        let link_at = tools
            .iter()
            .position(|tool| matches!(tool, Tool::Link | Tool::Arrow))
            .unwrap_or(tools.len());
        let split = link_at.min(2);
        tools
            .into_iter()
            .enumerate()
            .map(|(i, tool)| RailTool {
                id: tool_id(tool),
                fit: fitted(&tool.optics_key(), RAIL_GLYPH),
                row_fit: fitted(&tool.optics_key(), ROW_GLYPH),
                label: tool.label(),
                key: tool.key(),
                group: usize::from(i >= split) + usize::from(i >= link_at),
                marks: glyph_marks(tool)
                    .into_iter()
                    .map(|mark| Mark {
                        points: mark.pts.iter().flat_map(|(x, y)| [*x, *y]).collect(),
                        closed: mark.closed,
                        fill: matches!(mark.paint, MarkPaint::Fill),
                    })
                    .collect(),
                cue: tool.cue(),
            })
            .collect()
    }

    /// Picks the rail's tool `id`. Returns whether it is one of this diagram's tools.
    pub fn set_tool(&mut self, id: &str) -> bool {
        let Some(tool) = Tool::for_kind(self.doc.diagram.kind)
            .into_iter()
            .find(|tool| tool_id(*tool) == id)
        else {
            return false;
        };
        self.desk.tool = tool;
        self.desk.drag = Drag::None;
        self.desk.said = None;
        true
    }

    /// The tool a press places with goes back to Select, unless Ctrl was held to place another.
    fn tool_done(&mut self, keep: bool) {
        if !keep {
            self.desk.tool = Tool::Select;
        }
    }

    pub(super) fn say(&mut self, text: impl Into<String>, tone: Tone) {
        self.desk.said = Some(Said {
            text: text.into(),
            tone,
        });
    }

    fn port_owner_near(&self, point: Point) -> Option<ElementId> {
        if self.desk.tool != Tool::Select || self.doc.read_only {
            return None;
        }
        hit::port_owner_near(&self.doc, point)
    }

    fn port_at(&self, point: Point) -> Option<ElementId> {
        let id = self
            .desk
            .port_owner
            .or_else(|| self.port_owner_near(point))?;
        hit::on_port(&self.doc, id, point).then_some(id)
    }

    fn handle_at(&self, point: Point) -> Option<(ElementId, usize, Rect)> {
        if self.desk.tool != Tool::Select || self.doc.read_only {
            return None;
        }
        hit::handle_at(&self.doc, point)
    }

    fn bend_at(&self, point: Point) -> Option<(ElementId, Bend)> {
        if self.desk.tool != Tool::Select || self.doc.read_only {
            return None;
        }
        let (diagram, element) = bends::bendable(&self.doc)?;
        bends::bend_at(diagram, element, self.doc.zoom, point)
    }

    /// Selects what a tool made, in the active layer and inside the container it landed in; part of its undo step.
    fn made(&mut self, created: Vec<ElementId>, keep: bool) {
        let first = created.first().copied();
        self.doc.select(first.into_iter().collect());
        let layer = self
            .doc
            .layer
            .filter(|_| !self.doc.diagram.layers.is_empty());
        for element in self
            .doc
            .diagram
            .elements
            .iter_mut()
            .filter(|e| created.contains(&e.id))
        {
            element.layer = layer;
        }
        self.doc.diagram.adopt(&created);
        self.doc.touch();
        self.tool_done(keep);
    }

    /// A press of mouse button `button` (0 left, 1 middle, 2 right) at canvas pixel (`x`, `y`), the `clicks`th in a
    /// row.
    pub fn press(&mut self, x: f32, y: f32, button: u8, keys: Keys, clicks: u32) -> Pressed {
        self.desk.said = None;
        let hand = self.desk.tool == Tool::Hand || self.desk.space;
        if button == 1 || (button == 0 && hand) {
            self.desk.drag = Drag::Pan {
                start: Point::new(x, y),
                ox: self.doc.ox,
                oy: self.doc.oy,
            };
            return Pressed::Nothing;
        }
        let point = self.desk_point(x, y);
        if button == 2 {
            self.desk.drag = Drag::None;
            self.desk.tool = Tool::Select;
            let hit = layout::hit_any(&self.doc.diagram, point, HIT_PX / self.doc.zoom)
                .map(|hit| self.doc.diagram.pick_target(hit.id(), &self.doc.selection))
                .filter(|id| self.doc.diagram.get(*id).is_some_and(|e| !e.locked));
            match hit {
                Some(id) if !self.doc.selection.contains(&id) => self.doc.select(vec![id]),
                Some(_) => {}
                None => self.doc.select(Vec::new()),
            }
            return Pressed::Menu;
        }
        if button != 0 {
            return Pressed::Nothing;
        }
        if let Drag::Link {
            from, armed: true, ..
        } = self.desk.drag
        {
            self.desk.drag = Drag::None;
            self.finish_desk_link(from, point, true, keys.ctrl);
            return Pressed::Nothing;
        }
        if self.doc.read_only && self.desk.tool != Tool::Select {
            return Pressed::Nothing;
        }
        let hit = gesture::hit_at(&self.doc, point);
        let add = keys.shift || keys.ctrl;
        match self.desk.tool {
            Tool::Select | Tool::Hand => self.press_select(point, hit, keys, clicks),
            Tool::Comment => Pressed::Nothing,
            Tool::FreeText => {
                self.write_at(point);
                self.tool_done(keys.ctrl);
                Pressed::Write
            }
            Tool::Pen => {
                self.desk.drag = Drag::Pen { pts: vec![point] };
                Pressed::Nothing
            }
            Tool::Eraser => {
                let mut doomed = Vec::new();
                gesture::catch_at(&self.doc, point, &mut doomed);
                self.desk.drag = Drag::Erase {
                    pts: vec![point],
                    doomed,
                };
                Pressed::Nothing
            }
            Tool::Lasso => {
                self.desk.drag = Drag::Lasso {
                    pts: vec![point],
                    add,
                };
                Pressed::Nothing
            }
            tool @ (Tool::Arrow | Tool::Line) => {
                self.desk.drag = Drag::Draw {
                    from: point,
                    start: gesture::glue_target(&self.doc, point),
                    cur: point,
                    arrow: tool == Tool::Arrow,
                };
                Pressed::Nothing
            }
            Tool::Link => {
                let Some(target) = hit else {
                    return Pressed::Nothing;
                };
                let id = target.id();
                if self
                    .doc
                    .diagram
                    .get(id)
                    .is_some_and(|e| e.kind.is_connector())
                {
                    self.say(tr!("canvas.links_between_shapes"), Tone::Info);
                    return Pressed::Nothing;
                }
                self.desk.drag = Drag::Link {
                    from: id,
                    cur: point,
                    left: false,
                    armed: false,
                };
                Pressed::Nothing
            }
            tool @ (Tool::Attribute | Tool::Identifier) => {
                let owner = hit.map(|h| h.id());
                let mut made = Vec::new();
                self.doc
                    .edit(tr!("canvas.edit.create_attribute"), |diagram| {
                        made =
                            edit::attach_attribute(diagram, owner, point, tool == Tool::Identifier)
                    });
                self.made(made, keys.ctrl);
                Pressed::Nothing
            }
            Tool::Specialization => {
                let target = hit.map(|h| h.id()).filter(|id| {
                    self.doc
                        .diagram
                        .get(*id)
                        .is_some_and(|e| matches!(e.kind, ElementKind::Entity))
                });
                let mut made = Vec::new();
                self.doc
                    .edit(tr!("canvas.edit.create_specialization"), |diagram| {
                        made = match target {
                            Some(parent) => edit::specialize(diagram, parent),
                            None => vec![edit::create(
                                diagram,
                                ElementKind::Specialization(Default::default()),
                                point,
                            )],
                        }
                    });
                self.made(made, keys.ctrl);
                Pressed::Nothing
            }
            tool @ (Tool::Field | Tool::KeyField) => {
                let table = hit.map(|h| h.id()).filter(|id| {
                    self.doc
                        .diagram
                        .get(*id)
                        .is_some_and(|e| e.table().is_some())
                });
                let mut chosen = None;
                self.doc.edit(tr!("canvas.edit.add_field"), |diagram| {
                    let id = table.unwrap_or_else(|| {
                        edit::create(diagram, ElementKind::Table(Default::default()), point)
                    });
                    chosen = edit::add_field(diagram, id, tool == Tool::KeyField, false)
                        .map(|i| (id, i));
                });
                if let Some((id, i)) = chosen {
                    self.doc.select(vec![id]);
                    self.doc.field = Some((id, i));
                }
                self.tool_done(keys.ctrl);
                Pressed::Nothing
            }
            tool => {
                // Every other tool makes one element; a note is the fallback, as on the desktop.
                let tool = if tool.places() { tool } else { Tool::Text };
                let label = tool.place_label();
                let mut id = None;
                self.doc
                    .edit(&label, |diagram| id = tool.place(diagram, point));
                self.made(id.into_iter().collect(), keys.ctrl);
                Pressed::Nothing
            }
        }
    }

    fn press_select(&mut self, point: Point, hit: Option<Hit>, keys: Keys, clicks: u32) -> Pressed {
        let add = keys.shift || keys.ctrl;
        if let Some(from) = self.port_at(point) {
            self.desk.drag = Drag::Link {
                from,
                cur: point,
                left: true,
                armed: false,
            };
            return Pressed::Nothing;
        }
        if let Some((id, bend)) = self.bend_at(point) {
            if let Bend::At(i) = bend {
                if clicks >= 2 {
                    bends::remove_bend(&mut self.doc, id, i);
                    return Pressed::Nothing;
                }
            }
            if clicks >= 2 && self.write() {
                return Pressed::Write;
            }
            self.desk.drag = Drag::Bend {
                id,
                bend,
                recorded: false,
            };
            return Pressed::Nothing;
        }
        if let Some((id, handle, orig)) = self.handle_at(point) {
            self.desk.drag = if handle == KNOB {
                Drag::Rotate {
                    id,
                    center: orig.center(),
                    recorded: false,
                }
            } else {
                Drag::Resize {
                    id,
                    handle,
                    orig,
                    start: point,
                    recorded: false,
                }
            };
            return Pressed::Nothing;
        }
        if let Some(Hit::Field(table, i)) = hit.filter(|_| !add) {
            let on = self
                .doc
                .diagram
                .get(table)
                .is_some_and(|e| layout::on_disclosure(e, i, point));
            if on {
                self.doc.edit(tr!("canvas.edit.toggle_nested"), |diagram| {
                    edit::toggle_collapsed(diagram, table, i)
                });
                return Pressed::Nothing;
            }
        }
        let Some(target) = hit else {
            if clicks >= 2 && self.doc.diagram.kind.spec().free_lines && !self.doc.read_only {
                self.write_at(point);
                return Pressed::Write;
            }
            if !add {
                self.doc.select(Vec::new());
            }
            self.desk.drag = Drag::Band {
                start: point,
                cur: point,
                add,
            };
            return Pressed::Nothing;
        };
        let (_, then_pick) = gesture::press_select(&mut self.doc, target, add);
        if clicks >= 2 && !self.doc.read_only && self.write() {
            return Pressed::Write;
        }
        if self.doc.read_only {
            return Pressed::Nothing;
        }
        self.desk.drag = Drag::Move {
            start: point,
            moved: Point::new(0.0, 0.0),
            recorded: false,
            then_pick,
        };
        Pressed::Nothing
    }

    /// Starts writing new bare text at `point`, as the desktop's text tool and a double click on a board do.
    fn write_at(&mut self, point: Point) {
        let mut next = self.doc.diagram.clone();
        let id = edit::create(&mut next, ElementKind::Text, point);
        let layer = self.doc.layer.filter(|_| !next.layers.is_empty());
        if let Some(element) = next.get_mut(id) {
            element.layer = layer;
            element.bounds.x = point.x;
            element.bounds.y = point.y;
            cardinal_core::extra::TextBox::None.store(&mut element.extra);
        }
        next.adopt(&[id]);
        let before = std::mem::replace(&mut self.doc.diagram, next);
        self.doc.touch();
        self.doc.select(vec![id]);
        self.begin(Some((before, tr!("canvas.edit.write_text").to_string())));
    }

    fn finish_desk_link(&mut self, from: ElementId, point: Point, deliberate: bool, keep: bool) {
        match gesture::finish_link(&mut self.doc, from, point, deliberate) {
            LinkEnd::NoTarget => self.say(tr!("canvas.link_drop_on_shape"), Tone::Info),
            LinkEnd::Ignored => {}
            LinkEnd::OnLine => self.say(tr!("canvas.links_between_shapes"), Tone::Info),
            LinkEnd::Linked { to_self, .. } => {
                if !keep && self.desk.tool == Tool::Link {
                    self.desk.tool = Tool::Select;
                }
                if to_self {
                    self.say(tr!("canvas.self_relationship"), Tone::Ok);
                }
            }
            LinkEnd::Refused(reason) => self.say(reason, Tone::Error),
        }
    }

    /// The pointer moved to canvas pixel (`x`, `y`): it advances the drag, or shows what it is over.
    pub fn pointer(&mut self, x: f32, y: f32, keys: Keys) {
        let point = self.desk_point(x, y);
        let drag = std::mem::replace(&mut self.desk.drag, Drag::None);
        self.desk.drag = match drag {
            Drag::None => {
                self.hover_at(point);
                Drag::None
            }
            Drag::Pan { start, ox, oy } => {
                (self.doc.ox, self.doc.oy) = gesture::pan_offset(ox, oy, start, Point::new(x, y));
                Drag::Pan { start, ox, oy }
            }
            Drag::Move {
                start,
                moved,
                recorded,
                then_pick,
            } => {
                let free = keys.alt || self.desk.snap_off;
                let step = gesture::move_step(&self.doc, start, moved, point, free);
                self.desk.guides = step.guides.clone();
                if step.is_still() {
                    Drag::Move {
                        start,
                        moved,
                        recorded,
                        then_pick,
                    }
                } else {
                    gesture::apply_move(&mut self.doc, step.dx, step.dy, recorded);
                    Drag::Move {
                        start,
                        moved: step.total,
                        recorded: true,
                        then_pick,
                    }
                }
            }
            Drag::Band { start, add, .. } => Drag::Band {
                start,
                cur: point,
                add,
            },
            Drag::Resize {
                id,
                handle,
                orig,
                start,
                recorded,
            } => {
                gesture::resize_step(
                    &mut self.doc,
                    id,
                    (handle, orig),
                    (start, point),
                    keys.shift,
                    recorded,
                );
                Drag::Resize {
                    id,
                    handle,
                    orig,
                    start,
                    recorded: true,
                }
            }
            Drag::Rotate {
                id,
                center,
                recorded,
            } => {
                gesture::rotate_step(&mut self.doc, id, center, point, keys.shift, recorded);
                Drag::Rotate {
                    id,
                    center,
                    recorded: true,
                }
            }
            Drag::Bend { id, bend, recorded } => {
                match bends::drag_bend(&mut self.doc, id, bend, recorded, point) {
                    Some(bend) => Drag::Bend {
                        id,
                        bend,
                        recorded: true,
                    },
                    None => Drag::Bend { id, bend, recorded },
                }
            }
            Drag::Link {
                from, left, armed, ..
            } => {
                let outside = gesture::outside_source(&self.doc, from, point);
                self.desk.hover = gesture::hit_at(&self.doc, point);
                Drag::Link {
                    from,
                    cur: point,
                    left: left || outside,
                    armed,
                }
            }
            Drag::Draw {
                from, start, arrow, ..
            } => {
                self.desk.hover = gesture::hit_at(&self.doc, point);
                Drag::Draw {
                    from,
                    start,
                    cur: point,
                    arrow,
                }
            }
            Drag::Pen { mut pts } => {
                gesture::extend_trail(&mut pts, point, self.doc.zoom);
                Drag::Pen { pts }
            }
            Drag::Lasso { mut pts, add } => {
                gesture::extend_trail(&mut pts, point, self.doc.zoom);
                Drag::Lasso { pts, add }
            }
            Drag::Erase {
                mut pts,
                mut doomed,
            } => {
                gesture::extend_erase(&self.doc, &mut pts, &mut doomed, point);
                Drag::Erase { pts, doomed }
            }
            pin @ Drag::Pin { .. } => pin,
        };
    }

    fn hover_at(&mut self, point: Point) {
        self.desk.hover =
            self.doc
                .hit_index()
                .hit(&self.doc.diagram, point, HIT_PX / self.doc.zoom);
        self.desk.hover_handle = self.handle_at(point).map(|(_, i, _)| i);
        self.desk.port_owner = self.port_owner_near(point);
        self.desk.over_port = self.port_at(point).is_some();
    }

    /// The pointer left the canvas.
    pub fn pointer_left(&mut self) {
        if matches!(self.desk.drag, Drag::None) {
            self.desk.hover = None;
            self.desk.hover_handle = None;
            self.desk.port_owner = None;
            self.desk.over_port = false;
        }
    }

    /// The button was let go at canvas pixel (`x`, `y`): the drag ends.
    pub fn let_go(&mut self, x: f32, y: f32, keys: Keys) {
        let point = self.desk_point(x, y);
        let drag = std::mem::replace(&mut self.desk.drag, Drag::None);
        self.desk.guides.clear();
        match drag {
            Drag::Pen { mut pts } => {
                pts.push(point);
                gesture::finish_stroke(&mut self.doc, pts);
            }
            Drag::Erase { doomed, .. } => {
                gesture::finish_erase(&mut self.doc, &doomed);
            }
            Drag::Lasso { pts, add } => {
                gesture::finish_lasso(&mut self.doc, &pts, add);
            }
            Drag::Draw {
                from, start, arrow, ..
            } => {
                if gesture::finish_draw(&mut self.doc, (from, start), point, arrow) {
                    self.tool_done(keys.ctrl);
                }
            }
            Drag::Band { start, cur, add } => {
                gesture::finish_band(&mut self.doc, start, cur, add);
            }
            Drag::Move { recorded: true, .. } => gesture::finish_move(&mut self.doc),
            Drag::Move {
                then_pick: Some(id),
                ..
            } => self.doc.select(vec![id]),
            Drag::Link {
                from, left, armed, ..
            } => {
                let target = gesture::hit_at(&self.doc, point).map(|h| h.id());
                if target == Some(from) && !left && !armed {
                    self.desk.drag = Drag::Link {
                        from,
                        cur: point,
                        left: false,
                        armed: true,
                    };
                    self.say(tr!("canvas.link_pick_target"), Tone::Info);
                    return;
                }
                let on_port = self.port_at(point) == Some(from);
                if on_port && !armed {
                    return;
                }
                self.finish_desk_link(from, point, left, keys.ctrl);
            }
            _ => {}
        }
        self.hover_at(point);
    }

    /// Space held down or let go: while held, the left button pans.
    pub fn space(&mut self, down: bool) {
        self.desk.space = down;
    }

    /// Scrolls the view by a wheel or trackpad step of (`dx`, `dy`) pixels at canvas pixel (`x`, `y`): with Ctrl it
    /// zooms there, up to 2x a step; with Shift a vertical step scrolls sideways.
    pub fn wheel(&mut self, x: f32, y: f32, (dx, dy): (f32, f32), keys: Keys) {
        if keys.ctrl {
            let factor = (1.0 - dy / 400.0).clamp(0.5, 2.0);
            self.zoom_at(factor, x, y);
            return;
        }
        let (dx, dy) = if keys.shift && dx.abs() < 0.01 {
            (dy, 0.0)
        } else {
            (dx, dy)
        };
        self.pan(-dx, -dy);
    }

    /// Selects every element but cardinality labels.
    pub fn select_all(&mut self) {
        let diagram = &self.doc.diagram;
        let mut ids: Vec<ElementId> = Vec::new();
        for element in diagram.elements.iter().filter(|e| diagram.selectable(e)) {
            let top = diagram.pick_target(element.id, &[]);
            if !ids.contains(&top) {
                ids.push(top);
            }
        }
        self.doc.select(ids);
    }

    /// Moves the selection by (`dx`, `dy`) diagram units; nudges in a row are one undo step.
    pub fn nudge(&mut self, dx: f32, dy: f32) {
        if self.doc.selection.is_empty() || self.doc.read_only {
            return;
        }
        let ids = self.doc.selection.clone();
        self.doc
            .edit_coalesced("nudge", tr!("workspace.edit.move"), |diagram| {
                layout::move_elements(diagram, &ids, dx, dy);
                cardinal_layout::placed_by_hand(diagram);
            });
    }

    /// The selection and what it needs (lines, labels) as the clipboard text the desktop writes; with `cut`, it is
    /// deleted too. `None` when nothing is selected.
    pub fn copy(&mut self, cut: bool) -> Option<String> {
        if self.doc.selection.is_empty() {
            return None;
        }
        let ids = layout::closure(&self.doc.diagram, &self.doc.selection);
        let elements: Vec<_> = ids
            .iter()
            .filter_map(|id| self.doc.diagram.get(*id).cloned())
            .collect();
        let json = serde_json::to_string(&elements).ok()?;
        let count = elements.len();
        if cut && !self.doc.read_only {
            self.doc.field = None;
            self.delete();
            self.say(tr_n!("workspace.cut_n", count), Tone::Info);
        } else {
            self.say(tr_n!("workspace.copied_n", count), Tone::Info);
        }
        Some(format!("{CLIP_MARK}{json}"))
    }

    /// Pastes the elements of clipboard text `text`, moved `offset` units down and to the right, and selects them.
    /// Returns whether it held Cardinal's elements.
    pub fn paste(&mut self, text: &str, offset: f32) -> bool {
        let Some(elements) = text
            .strip_prefix(CLIP_MARK)
            .and_then(|json| serde_json::from_str::<Vec<cardinal_core::Element>>(json).ok())
        else {
            self.say(tr!("workspace.clipboard_nothing"), Tone::Info);
            return false;
        };
        if self.doc.read_only {
            return false;
        }
        let mut fresh_ids = Vec::new();
        self.doc.edit(tr!("workspace.edit.paste"), |diagram| {
            let next = diagram.next_id().0;
            let fresh = layout::clone_remapped(&elements, next, offset, offset);
            fresh_ids = fresh
                .iter()
                .filter(|e| !matches!(e.kind, ElementKind::Cardinality(_)))
                .map(|e| e.id)
                .collect();
            diagram.elements.extend(fresh);
        });
        self.doc.select(fresh_ids);
        true
    }

    /// Runs the key `key` (as the browser names it) pressed on the canvas. Returns `write` when it opens the text
    /// field on the selection, `done` when it did something, or an empty string when the canvas does not use it.
    pub fn key(&mut self, key: &str, keys: Keys) -> &'static str {
        let arrow = match key {
            "ArrowLeft" => Some((-1.0, 0.0)),
            "ArrowRight" => Some((1.0, 0.0)),
            "ArrowUp" => Some((0.0, -1.0)),
            "ArrowDown" => Some((0.0, 1.0)),
            _ => None,
        };
        if let Some((dx, dy)) = arrow {
            let step = if keys.ctrl {
                1.0
            } else if keys.shift {
                10.0
            } else {
                3.0
            };
            self.nudge(dx * step, dy * step);
            return "done";
        }
        if keys.ctrl {
            let lower = key.to_lowercase();
            return match lower.as_str() {
                "z" if keys.shift => self.done(Board::redo),
                "z" => self.done(Board::undo),
                "y" => self.done(Board::redo),
                "a" => {
                    self.select_all();
                    "done"
                }
                "d" => {
                    self.duplicate();
                    "done"
                }
                _ => "",
            };
        }
        match key {
            "Delete" | "Backspace" => {
                if !self.doc.read_only {
                    self.delete();
                }
                "done"
            }
            "Escape" => {
                if !matches!(self.desk.drag, Drag::None) {
                    self.desk.drag = Drag::None;
                } else if self.desk.tool != Tool::Select {
                    self.desk.tool = Tool::Select;
                } else {
                    self.doc.select(Vec::new());
                }
                "done"
            }
            "F2" | "Enter" => {
                if self.write() {
                    "write"
                } else {
                    ""
                }
            }
            _ if keys.alt || keys.shift => "",
            _ => match Tool::from_key(self.doc.diagram.kind, key) {
                Some(tool) if !self.doc.read_only || matches!(tool, Tool::Select | Tool::Hand) => {
                    self.desk.tool = tool;
                    self.desk.drag = Drag::None;
                    "done"
                }
                _ => "",
            },
        }
    }

    fn done(&mut self, step: fn(&mut Board) -> bool) -> &'static str {
        step(self);
        "done"
    }

    /// The pointer the canvas shows, as a CSS cursor.
    pub fn cursor(&self) -> &'static str {
        let degrees = self
            .doc
            .selection
            .first()
            .and_then(|id| self.doc.diagram.get(*id))
            .filter(|e| layout::turns(e))
            .map_or(0.0, |e| e.rotation);
        let handle = match &self.desk.drag {
            Drag::Resize { handle, .. } => Some(*handle),
            Drag::Rotate { .. } => Some(KNOB),
            Drag::None => self.desk.hover_handle,
            _ => None,
        };
        if let Some(handle) = handle {
            return match handle_cursor(handle, degrees) {
                HandleCursor::Turn => "pointer",
                HandleCursor::Falling => "nwse-resize",
                HandleCursor::Rising => "nesw-resize",
                HandleCursor::Vertical => "ns-resize",
                HandleCursor::Horizontal => "ew-resize",
            };
        }
        match (&self.desk.drag, self.desk.tool) {
            (Drag::Pan { .. }, _) => "grabbing",
            (Drag::None, _) if self.desk.space => "grab",
            (_, Tool::Hand) => "grab",
            (Drag::Move { recorded: true, .. }, _) => "move",
            (Drag::Link { .. }, _) | (Drag::Draw { .. }, _) => "crosshair",
            (Drag::None, Tool::Select) if self.desk.over_port => "crosshair",
            (Drag::None, Tool::Select) => "default",
            (_, Tool::Select) => "default",
            (_, Tool::FreeText) => "text",
            _ => "crosshair",
        }
    }

    /// What the desktop canvas draws over the diagram, in diagram units: hover, ports, bends, guides, the handles,
    /// and the drag in progress; then the outlines of the selection under them.
    fn desk_prims(&self, dark: bool) -> Vec<Prim> {
        let mut over = self.selection_prims(dark);
        let doc = &self.doc;
        let zoom = doc.zoom;
        let colors = palette(dark);
        let (line, wash) = selection(dark);
        let thin = |color: Rgba, width: f32| Stroke {
            color,
            width: width / zoom,
            dash: None,
        };
        if let Some(Hit::Element(id) | Hit::Field(id, _)) = self.desk.hover {
            let hovering = matches!(self.desk.drag, Drag::None | Drag::Link { .. });
            if hovering && !doc.selection.contains(&id) {
                if let Some(element) = doc.diagram.get(id) {
                    push_outline(
                        &mut over,
                        &doc.diagram,
                        element,
                        thin(colors.edge, 1.0),
                        Outline::default(),
                    );
                }
            }
        }
        let owner = self
            .desk
            .port_owner
            .filter(|_| matches!(self.desk.drag, Drag::None))
            .and_then(|id| doc.diagram.get(id))
            .filter(|owner| grips_fit(layout::drawn_bounds(owner), zoom));
        if let Some(owner) = owner {
            let size = PORT_R * 1.5 / zoom;
            let out = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];
            for (port, (ux, uy)) in ports(layout::drawn_bounds(owner), zoom)
                .into_iter()
                .zip(out)
            {
                let world = |x, y| layout::to_world(owner, Point::new(x, y));
                let base = Point::new(port.x - ux * size * 0.6, port.y - uy * size * 0.6);
                over.push(Prim::Path {
                    pts: vec![
                        world(port.x + ux * size, port.y + uy * size),
                        world(base.x - uy * size, base.y + ux * size),
                        world(base.x + uy * size, base.y - ux * size),
                    ],
                    closed: true,
                    fill: Some(colors.accent),
                    stroke: Some(thin(colors.shape_fill, 1.0)),
                });
            }
        }
        if self.desk.tool == Tool::Select {
            if let Some((diagram, element)) = bends::bendable(doc) {
                for (at, bend) in bends::handles(diagram, element) {
                    let split = matches!(bend, Bend::Split(_));
                    let size = if split { 6.0 } else { 7.0 } / zoom;
                    let rect = Rect::new(at.x - size / 2.0, at.y - size / 2.0, size, size);
                    let stroke = Some(thin(line, 1.25));
                    over.push(if split {
                        Prim::Ellipse {
                            r: rect,
                            fill: Some(colors.sheet),
                            stroke,
                        }
                    } else {
                        Prim::Rect {
                            r: rect,
                            fill: Some(line),
                            stroke,
                            radius: 1.0 / zoom,
                        }
                    });
                }
            }
        }
        for (start, end) in &self.desk.guides {
            over.push(Prim::Path {
                pts: vec![*start, *end],
                closed: false,
                fill: None,
                stroke: Some(thin(line, 1.0)),
            });
        }
        if let Some((table, i)) = doc.field.filter(|_| self.writing.is_none()) {
            let row = doc.diagram.get(table).and_then(|element| {
                let index = element.table()?.rows().iter().position(|&r| r == i)?;
                Some((element, index))
            });
            if let Some((element, index)) = row {
                let bounds = layout::drawn_bounds(element);
                over.insert(
                    0,
                    Prim::Rect {
                        r: Rect::new(
                            bounds.x + 2.0,
                            layout::row_top(bounds, index),
                            bounds.w - 4.0,
                            layout::ROW_H,
                        ),
                        fill: Some(wash),
                        stroke: None,
                        radius: 2.0,
                    },
                );
            }
        }
        let handled = match doc.selection.as_slice() {
            [only] if self.desk.tool == Tool::Select && self.writing.is_none() => doc
                .diagram
                .get(*only)
                .filter(|e| e.kind.is_box() && grips_fit(layout::drawn_bounds(e), zoom)),
            _ => None,
        };
        if let Some(element) = handled {
            let size = HANDLE / zoom;
            let pts = handle_points(element, zoom);
            if let Some(&knob) = pts.get(KNOB) {
                let top = layout::to_world(element, {
                    let rect = layout::drawn_bounds(element).inflate(3.0);
                    Point::new(rect.x + rect.w / 2.0, rect.y)
                });
                over.push(Prim::Path {
                    pts: vec![top, knob],
                    closed: false,
                    fill: None,
                    stroke: Some(thin(line, 1.0)),
                });
                over.push(Prim::Ellipse {
                    r: Rect::new(
                        knob.x - size * 0.7,
                        knob.y - size * 0.7,
                        size * 1.4,
                        size * 1.4,
                    ),
                    fill: Some(colors.sheet),
                    stroke: Some(thin(line, 1.25)),
                });
            }
            for handle in pts.iter().take(8) {
                over.push(Prim::Rect {
                    r: Rect::new(handle.x - size / 2.0, handle.y - size / 2.0, size, size),
                    fill: Some(colors.sheet),
                    stroke: Some(thin(line, 1.25)),
                    radius: 1.0 / zoom,
                });
            }
        }
        let dashed = |from: Point, to: Point| Prim::Path {
            pts: vec![from, to],
            closed: false,
            fill: None,
            stroke: Some(Stroke {
                color: line,
                width: 1.5 / zoom,
                dash: Some(DASH),
            }),
        };
        match &self.desk.drag {
            Drag::Pen { pts } => over.push(Prim::Path {
                pts: pts.clone(),
                closed: false,
                fill: None,
                stroke: Some(Stroke {
                    color: colors.ink,
                    width: 1.5,
                    dash: None,
                }),
            }),
            Drag::Lasso { pts, .. } | Drag::Erase { pts, .. } => over.push(Prim::Path {
                pts: pts.clone(),
                closed: false,
                fill: None,
                stroke: Some(Stroke {
                    color: line,
                    width: 1.0 / zoom,
                    dash: Some(DASH),
                }),
            }),
            Drag::Band { start, cur, .. } => over.push(Prim::Rect {
                r: Rect::from_points(*start, *cur),
                fill: Some(wash),
                stroke: Some(thin(line, 1.0)),
                radius: 0.0,
            }),
            Drag::Draw { from, cur, .. } => over.push(dashed(*from, *cur)),
            Drag::Link { from, cur, .. } => {
                if let Some(element) = doc.diagram.get(*from) {
                    over.push(dashed(layout::anchor(element), *cur));
                }
            }
            _ => {}
        }
        over
    }

    /// The outlines of the selected elements, as the desktop rings them.
    fn selection_prims(&self, dark: bool) -> Vec<Prim> {
        let zoom = self.doc.zoom;
        let ring = Outline::default().at(zoom);
        let (line, _) = selection(dark);
        let mut over = Vec::new();
        for id in &self.doc.selection {
            let Some(element) = self.doc.diagram.get(*id) else {
                continue;
            };
            let group = matches!(element.kind, ElementKind::Group);
            let stroke = Stroke {
                color: line,
                width: ring.line / zoom,
                dash: group.then_some(DASH),
            };
            push_outline(&mut over, &self.doc.diagram, element, stroke, ring);
        }
        over
    }

    /// What the status bar shows.
    fn status(&self) -> Status {
        let doc = &self.doc;
        let one = match doc.selection.as_slice() {
            [id] => doc.diagram.get(*id),
            _ => None,
        };
        let selected = match one {
            Some(element) => {
                let name = element.text.trim().lines().next().unwrap_or("").trim();
                let what = element.kind.label();
                Some(if name.is_empty() || name.eq_ignore_ascii_case(what) {
                    what.to_string()
                } else {
                    format!("{what} {name}")
                })
            }
            None if doc.selection.len() > 1 => {
                Some(tr!("shell.selected_n", n = doc.selection.len()))
            }
            None => None,
        };
        let count = doc
            .diagram
            .elements
            .iter()
            .filter(|e| !e.kind.is_connector())
            .count();
        Status {
            kind: doc.diagram.kind.label(),
            selected,
            count: tr_n!("shell.elements", count),
            zoom: doc.zoom,
            said: self.desk.said.clone(),
        }
    }

    /// Everything the desktop canvas draws over the diagram, in the light or the dark theme, and its bars.
    pub fn desk_overlay(&self, dark: bool) -> DeskOverlay {
        let zoom = self.doc.zoom;
        let view = Rect::new(
            -self.doc.ox / zoom,
            -self.doc.oy / zoom,
            self.size.0 / zoom,
            self.size.1 / zoom,
        );
        let mut images = std::collections::HashMap::new();
        DeskOverlay {
            shapes: shapes(&self.desk_prims(dark), view, zoom, &mut images),
            cursor: self.cursor(),
            tool: tool_id(self.desk.tool),
            title: self.doc.title(),
            diagram: serde_json::to_value(self.doc.diagram.kind)
                .ok()
                .and_then(|value| value.as_str().map(str::to_string))
                .unwrap_or_default(),
            empty: self.doc.diagram.elements.is_empty(),
            can_undo: self.doc.can_undo(),
            can_redo: self.doc.can_redo(),
            selected: self.doc.selection.len(),
            writing: self.writing.is_some(),
            status: self.status(),
            bar: self.bar(),
            minimap: self.minimap(),
            snap: self.snaps(),
            dirty: self.dirty(),
        }
    }
}

#[cfg(test)]
mod tests;
