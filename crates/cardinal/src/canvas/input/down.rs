//! Mouse-press handling: starts the gesture for the active tool.
//!
//! A press either begins a drag (pan, move, resize, rubber band, link) or acts immediately, creating an element at the click
//! for the placement tools. Creation tools return to Select afterwards unless Ctrl is held, which keeps the tool for repeated placement.

use cardinal_i18n::tr;

use cardinal_core::layout::{self, Hit};
use cardinal_core::{edit, ElementId, ElementKind, Point};
use gpui::{Context, MouseButton, MouseDownEvent, Window};

use crate::tools::Tool;
use crate::workspace::{Drag, Tone, Workspace};

impl Workspace {
    /// Handles a mouse press on the canvas.
    ///
    /// The middle button, or the left button with the Hand tool or Space held, starts a pan. The
    /// right button opens the context menu for whatever is under the pointer. The left button depends on the tool: Select picks
    /// link ports and resize handles before elements, extends the selection with Shift or Ctrl, and a double
    /// click opens the properties; Link starts a link from the element hit; the other tools create their element
    /// at the click and put the inspector's name field in focus. A second press while a link is armed completes it.
    ///
    /// It runs under [`crate::canvas::deferring`], so a diagram whose routing changed is routed off the UI thread.
    pub fn mouse_down(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        crate::canvas::deferring(|| self.mouse_down_now(ev, window, cx));
        self.route_in_background(cx);
    }

    fn mouse_down_now(&mut self, ev: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // The side buttons go back and forward through the places visited, handled by the window.
        if matches!(ev.button, MouseButton::Navigate(_)) {
            return;
        }
        self.settle_hover(cx);
        self.canvas_focus.focus(window, cx);
        self.minimap_drag = false;
        self.format_pop = None;
        self.sprout_menu = None;
        if self.docs.is_empty() {
            return;
        }
        self.pins.open = None;
        if self.panes.pin_input.read(cx).value().trim().is_empty() {
            self.pins.draft = None;
        }
        let hand = self.tool == Tool::Hand || self.space_down;
        if ev.button == MouseButton::Middle || (ev.button == MouseButton::Left && hand) {
            crate::cursor::closed_hand();
            let Some(doc) = self.doc() else {
                return;
            };
            self.drag = Drag::Pan {
                start: ev.position,
                ox: doc.ox,
                oy: doc.oy,
            };
            cx.notify();
            return;
        }
        if ev.button == MouseButton::Right {
            let point = self.to_diagram(ev.position);
            let hit = self
                .doc()
                .and_then(|d| layout::hit_any(&d.diagram, point, crate::canvas::HIT_PX / d.zoom))
                .map(|h| h.id());
            self.drag = Drag::None;
            self.tool = Tool::Select;
            self.open_canvas_menu(ev.position, hit, window, cx);
            return;
        }
        if ev.button != MouseButton::Left {
            return;
        }
        let point = self.to_diagram(ev.position);
        if let Drag::Link {
            from, armed: true, ..
        } = self.drag
        {
            self.drag = Drag::None;
            self.finish_link(from, point, true, ev.modifiers.control);
            cx.notify();
            return;
        }
        let hit = self
            .doc()
            .and_then(|d| layout::hit(&d.diagram, point, crate::canvas::HIT_PX / d.zoom));
        let ctrl = ev.modifiers.control;
        let shift = ev.modifiers.shift;
        let tool = self.tool;
        let done = |ws: &mut Workspace, created: Vec<ElementId>| {
            if let Some(doc) = ws.doc_mut() {
                let first = created.first().copied();
                doc.select(first.into_iter().collect());
                // Part of the creation's undo step: it was recorded before the element existed.
                let layer = doc.layer.filter(|_| !doc.diagram.layers.is_empty());
                for element in doc
                    .diagram
                    .elements
                    .iter_mut()
                    .filter(|e| created.contains(&e.id))
                {
                    element.layer = layer;
                }
                doc.diagram.adopt(&created);
                doc.touch();
            }
            ws.tool_done(ctrl);
            ws.inspector.invalidate();
        };
        match tool {
            Tool::Select => {
                if let Some(id) = self.fold_badge_at(point) {
                    self.toggle_branch(id, cx);
                    return;
                }
                if let Some(from) = self.port_at(point) {
                    self.drag = Drag::Link {
                        from,
                        cur: point,
                        left: true,
                        armed: false,
                    };
                    cx.notify();
                    return;
                }
                if let Some(id) = self.link_badge_at(point) {
                    self.open_link(id, cx);
                    cx.notify();
                    return;
                }
                let follows = hit
                    .as_ref()
                    .filter(|_| ev.modifiers.secondary(cx) && !shift);
                if let Some(id) = follows.map(|target| target.id()).filter(|id| {
                    self.doc()
                        .and_then(|d| d.diagram.get(*id))
                        .is_some_and(|e| !e.link.trim().is_empty())
                }) {
                    self.open_link(id, cx);
                    cx.notify();
                    return;
                }
                if let Some((id, bend)) = self.bend_at(point) {
                    let split = matches!(bend, crate::canvas::bends::Bend::Split(_));
                    if ev.click_count >= 2 && split && self.edit_text_of(id, window, cx) {
                        return;
                    }
                    self.press_bend(id, bend, ev.click_count >= 2);
                    self.inspector.invalidate();
                    cx.notify();
                    return;
                }
                if self.crop_target().is_some() && self.handle_at(point).is_none() {
                    self.stop_crop();
                }
                if let Some((id, crate::canvas::KNOB, orig)) = self.handle_at(point) {
                    self.drag = Drag::Rotate {
                        id,
                        center: orig.center(),
                        recorded: false,
                    };
                    cx.notify();
                    return;
                }
                if let Some((id, handle, orig)) = self.handle_at(point) {
                    self.drag = Drag::Resize {
                        id,
                        handle,
                        orig,
                        start: point,
                        recorded: false,
                    };
                    cx.notify();
                    return;
                }
                if let Some(Hit::Field(tid, i)) = hit.filter(|_| !shift && !ctrl) {
                    let on = self
                        .doc()
                        .and_then(|d| d.diagram.get(tid))
                        .is_some_and(|e| layout::on_disclosure(e, i, point));
                    if on {
                        self.edit_doc(tr!("canvas.edit.toggle_nested"), cx, |diagram| {
                            edit::toggle_collapsed(diagram, tid, i)
                        });
                        return;
                    }
                }
                let Some(doc) = self.doc_mut() else {
                    return;
                };
                let Some(target) = hit else {
                    if ev.click_count >= 2 && doc.diagram.kind.spec().free_lines {
                        self.write_text_at(point, window, cx);
                        return;
                    }
                    if !(shift || ctrl) {
                        doc.select(Vec::new());
                        self.inspector.invalidate();
                    }
                    self.drag = Drag::Band {
                        start: point,
                        cur: point,
                        add: shift || ctrl,
                    };
                    cx.notify();
                    return;
                };
                let id = doc.diagram.pick_target(target.id(), &[]);
                // A press inside a group that is already selected keeps it, so the group can be dragged;
                // releasing without moving then selects the next level in.
                let inside = doc
                    .diagram
                    .owner_path(target.id())
                    .iter()
                    .skip(1)
                    .any(|p| doc.selection.contains(p));
                let mut then_pick = None;
                if shift || ctrl {
                    if doc.selection.contains(&id) {
                        doc.selection.retain(|x| *x != id);
                    } else {
                        doc.selection.push(id);
                    }
                    doc.field = None;
                } else if inside {
                    then_pick = Some(doc.diagram.pick_target(target.id(), &doc.selection));
                } else {
                    if !doc.selection.contains(&id) {
                        doc.select(vec![id]);
                    }
                    doc.field = match target {
                        Hit::Field(table, i) if table == id => Some((table, i)),
                        _ => None,
                    };
                }
                self.inspector.invalidate();
                if ev.click_count >= 2 && self.drill_down(id, cx) {
                    cx.notify();
                    return;
                }
                let on_field = self.doc().is_some_and(|d| d.field.is_some());
                if ev.click_count >= 2 && !on_field && self.edit_text_of(id, window, cx) {
                    return;
                }
                if ev.click_count >= 2 && self.start_crop(id, cx) {
                    return;
                }
                if ev.click_count >= 2 {
                    self.reveal_properties(cx);
                    self.inspector.focus_name_next(window, cx);
                    cx.notify();
                    return;
                }
                self.drag = Drag::Move {
                    start: point,
                    moved: Point::new(0.0, 0.0),
                    recorded: false,
                    then_pick,
                };
            }
            Tool::Comment => {
                self.place_pin(point, window, cx);
                return;
            }
            Tool::FreeText => {
                self.write_text_at(point, window, cx);
                self.tool_done(ctrl);
                return;
            }
            Tool::Pen => {
                self.drag = Drag::Pen { pts: vec![point] };
            }
            Tool::Eraser => self.begin_erase(point),
            Tool::Lasso => {
                self.drag = Drag::Lasso {
                    pts: vec![point],
                    add: shift || ctrl,
                };
            }
            Tool::Arrow | Tool::Line => {
                self.drag = Drag::Draw {
                    from: point,
                    start: self.glue_target(point),
                    cur: point,
                    arrow: tool == Tool::Arrow,
                };
            }
            Tool::Link => {
                if let Some(target) = hit {
                    let id = target.id();
                    let id = match self.doc().and_then(|d| d.diagram.get(id)).map(|e| &e.kind) {
                        Some(k) if k.is_connector() => {
                            self.say(
                                crate::workspace::said!(tr!("canvas.links_between_shapes")),
                                Tone::Info,
                            );
                            cx.notify();
                            return;
                        }
                        _ => id,
                    };
                    self.drag = Drag::Link {
                        from: id,
                        cur: point,
                        left: false,
                        armed: false,
                    };
                }
            }
            Tool::Attribute | Tool::Identifier => {
                let owner = hit.map(|h| h.id());
                let Some(doc) = self.doc_mut() else {
                    return;
                };
                let mut made = Vec::new();
                doc.edit(tr!("canvas.edit.create_attribute"), |diagram| {
                    made = edit::attach_attribute(diagram, owner, point, tool == Tool::Identifier)
                });
                done(self, made);
                self.inspector.focus_name_next(window, cx);
            }
            Tool::Specialization => {
                let target = hit.map(|h| h.id()).filter(|id| {
                    self.doc()
                        .and_then(|d| d.diagram.get(*id))
                        .is_some_and(|e| matches!(e.kind, ElementKind::Entity))
                });
                let Some(doc) = self.doc_mut() else {
                    return;
                };
                let mut made = Vec::new();
                doc.edit(tr!("canvas.edit.create_specialization"), |diagram| {
                    made = match target {
                        Some(parent) => edit::specialize(diagram, parent),
                        None => vec![edit::create(
                            diagram,
                            ElementKind::Specialization(Default::default()),
                            point,
                        )],
                    }
                });
                done(self, made);
            }
            Tool::Field | Tool::KeyField => {
                let table = hit.map(|h| h.id()).filter(|id| {
                    self.doc()
                        .and_then(|d| d.diagram.get(*id))
                        .is_some_and(|e| e.table().is_some())
                });
                let Some(doc) = self.doc_mut() else {
                    return;
                };
                let mut sel = None;
                doc.edit(tr!("canvas.edit.add_field"), |diagram| {
                    let element_id = table.unwrap_or_else(|| {
                        edit::create(diagram, ElementKind::Table(Default::default()), point)
                    });
                    let i = edit::add_field(diagram, element_id, tool == Tool::KeyField, false);
                    sel = i.map(|i| (element_id, i));
                });
                if let Some((element_id, i)) = sel {
                    doc.select(vec![element_id]);
                    doc.field = Some((element_id, i));
                }
                self.tool_done(ctrl);
                self.inspector.invalidate();
                self.inspector.focus_name_next(window, cx);
            }
            Tool::Shape(_) => {
                let Some(def) = tool.shape() else { return };
                let Some(doc) = self.doc_mut() else {
                    return;
                };
                let mut id = None;
                doc.edit(
                    &tr!("canvas.edit.create", kind = def.label().to_lowercase()),
                    |d| id = Some(edit::create_shape(d, def, point)),
                );
                done(self, id.into_iter().collect());
                self.inspector.focus_name_next(window, cx);
            }
            _ => {
                let kind = match tool {
                    Tool::Entity => ElementKind::Entity,
                    Tool::Relationship => ElementKind::Relationship,
                    Tool::Associative => ElementKind::AssociativeEntity,
                    Tool::Union => ElementKind::Union(Default::default()),
                    Tool::Table | Tool::Collection => ElementKind::Table(Default::default()),
                    _ => ElementKind::Text,
                };
                let label = tr!("canvas.edit.create", kind = kind.label().to_lowercase());
                let Some(doc) = self.doc_mut() else {
                    return;
                };
                let mut id = None;
                doc.edit(&label, |d| id = Some(edit::create(d, kind, point)));
                done(self, id.into_iter().collect());
                self.inspector.focus_name_next(window, cx);
            }
        }
        cx.notify();
    }
}
