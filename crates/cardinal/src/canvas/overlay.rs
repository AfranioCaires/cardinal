//! Per-frame primitives of the canvas: the cached scene, the selection overlay and the cursor.
//!
//! These are the pure-ish builders [`Workspace::render_canvas`] calls before it assembles the element tree.

use std::collections::HashSet;
use std::rc::Rc;

use cardinal_core::layout::{self, Hit};
use cardinal_core::{ElementId, Rect};
use gpui::CursorStyle;

use super::{handles, ports, push_outline, resizable, resize_cursor, HANDLE, PORT_R};
use crate::doc::Document;
use crate::render::scene::{self, Paint, Prim, Stroke};
use crate::theme::Tokens;
use crate::tools::Tool;
use crate::workspace::{Drag, Workspace};

// Windows has no grab cursor (GPUI maps the open/closed hands to the arrow); the pointing hand is the closest native shape.
#[cfg(target_os = "windows")]
const GRAB: CursorStyle = CursorStyle::PointingHand;
#[cfg(target_os = "windows")]
const GRABBING: CursorStyle = CursorStyle::PointingHand;
#[cfg(not(target_os = "windows"))]
const GRAB: CursorStyle = CursorStyle::OpenHand;
#[cfg(not(target_os = "windows"))]
const GRABBING: CursorStyle = CursorStyle::ClosedHand;

impl Workspace {
    /// The diagram's primitives for the current frame, reusing the cached scene while `key` matches.
    ///
    /// During a drag the cache is bypassed and rebuilt every frame: insurance against an edit that forgot to bump the revision.
    pub(super) fn scene_prims(
        &self,
        doc: &Document,
        t: &Tokens,
        view: Option<&HashSet<ElementId>>,
        key: u64,
    ) -> Rc<Vec<Prim>> {
        let none = HashSet::new();
        let cached = matches!(self.drag, Drag::None)
            .then(|| self.scene_cache.borrow().clone())
            .flatten()
            .filter(|(k, _)| *k == key)
            .map(|(_, p)| p);
        let prims = cached.unwrap_or_else(|| {
            Rc::new(scene::build(
                &doc.diagram,
                &Paint {
                    t,
                    highlight: view.unwrap_or(&none),
                    dim_others: view.is_some(),
                    keep_ink: true,
                },
            ))
        });
        *self.scene_cache.borrow_mut() = Some((key, prims.clone()));
        prims
    }

    /// Selection outlines, hover outline, link ports, resize handles, snap guides, the rubber band and the pending link line, in diagram coordinates and drawn above the scene.
    pub(super) fn overlay_prims(&self, doc: &Document, t: &Tokens) -> Vec<Prim> {
        let mut over: Vec<Prim> = Vec::new();
        let zoom = doc.zoom;
        let sel_stroke = Some(Stroke {
            color: t.selection,
            width: 1.25 / zoom,
            dashed: false,
        });
        if let Some(Hit::Element(h) | Hit::Field(h, _)) = self.hover {
            if !doc.selection.contains(&h) && matches!(self.drag, Drag::None | Drag::Link { .. }) {
                if let Some(e) = doc.diagram.get(h) {
                    let mut c = t.selection;
                    c.a = 0.45;
                    push_outline(
                        &mut over,
                        &doc.diagram,
                        e,
                        Stroke {
                            color: c,
                            width: 1.0 / zoom,
                            dashed: false,
                        },
                    );
                }
            }
        }
        for e in doc
            .diagram
            .elements
            .iter()
            .filter(|e| e.locked && !e.kind.is_line())
        {
            lock_badge(&mut over, layout::drawn_bounds(e), zoom, t);
        }
        let show_ports = matches!(self.drag, Drag::None);
        if let Some(e) = self
            .port_owner
            .filter(|_| show_ports)
            .and_then(|id| doc.diagram.get(id))
        {
            let r = PORT_R / zoom;
            for q in ports(layout::drawn_bounds(e), zoom) {
                over.push(Prim::Ellipse {
                    r: Rect::new(q.x - r, q.y - r, r * 2.0, r * 2.0),
                    fill: Some(t.raised),
                    stroke: Some(Stroke {
                        color: t.accent,
                        width: 1.5 / zoom,
                        dashed: false,
                    }),
                });
            }
        }
        for id in &doc.selection {
            if let Some(e) = doc.diagram.get(*id) {
                let group = matches!(e.kind, cardinal_core::ElementKind::Group);
                let s = Stroke {
                    dashed: group,
                    ..sel_stroke.unwrap()
                };
                push_outline(&mut over, &doc.diagram, e, s);
            }
        }
        for (a, b) in &self.guides {
            over.push(Prim::Path {
                pts: vec![*a, *b],
                closed: false,
                fill: None,
                stroke: Some(Stroke {
                    color: t.selection,
                    width: 1.0 / zoom,
                    dashed: false,
                }),
            });
        }
        if let Some((tid, i)) = doc.field {
            if let Some(e) = doc.diagram.get(tid) {
                let b = layout::drawn_bounds(e);
                let y = b.y + layout::HEADER_H + 4.0 + i as f32 * layout::ROW_H;
                over.insert(
                    0,
                    Prim::Rect {
                        r: Rect::new(b.x + 2.0, y, b.w - 4.0, layout::ROW_H),
                        fill: Some(t.selection_wash),
                        stroke: None,
                        radius: 2.0,
                    },
                );
            }
        }
        if doc.selection.len() == 1 && self.tool == Tool::Select {
            if let Some(e) = doc
                .diagram
                .get(doc.selection[0])
                .filter(|e| resizable(&e.kind))
            {
                let r = layout::drawn_bounds(e);
                let s = HANDLE / zoom;
                for h in handles(r) {
                    over.push(Prim::Rect {
                        r: Rect::new(h.x - s / 2.0, h.y - s / 2.0, s, s),
                        fill: Some(t.sheet),
                        stroke: Some(Stroke {
                            color: t.selection,
                            width: 1.25 / zoom,
                            dashed: false,
                        }),
                        radius: 1.0 / zoom,
                    });
                }
            }
        }
        match &self.drag {
            Drag::Band { start, cur, .. } => {
                over.push(Prim::Rect {
                    r: Rect::from_points(*start, *cur),
                    fill: Some(t.selection_wash),
                    stroke: Some(Stroke {
                        color: t.selection,
                        width: 1.0 / zoom,
                        dashed: false,
                    }),
                    radius: 0.0,
                });
            }
            Drag::Move { recorded: true, .. } => {
                if let Some(c) = drop_target(doc) {
                    over.insert(
                        0,
                        Prim::Rect {
                            r: c.inflate(4.0 / zoom),
                            fill: Some(t.selection_wash),
                            stroke: Some(Stroke {
                                color: t.selection,
                                width: 1.5 / zoom,
                                dashed: true,
                            }),
                            radius: 4.0 / zoom,
                        },
                    );
                }
            }
            Drag::Link { from, cur, .. } => {
                if let Some(e) = doc.diagram.get(*from) {
                    over.push(Prim::Path {
                        pts: vec![layout::anchor(e), *cur],
                        closed: false,
                        fill: None,
                        stroke: Some(Stroke {
                            color: t.selection,
                            width: 1.5 / zoom,
                            dashed: true,
                        }),
                    });
                }
            }
            _ => {}
        }
        over
    }

    /// The mouse cursor for the current drag state, hover target and tool.
    pub(super) fn canvas_cursor(&self) -> CursorStyle {
        let on_port = matches!(self.drag, Drag::None)
            && self.port_owner.is_some()
            && self.hover_handle.is_none()
            && self.over_port;
        let resizing = match &self.drag {
            Drag::Resize { handle, .. } => Some(*handle),
            Drag::None => self.hover_handle,
            _ => None,
        };
        match (resizing, &self.drag, self.tool) {
            (Some(h), _, _) => resize_cursor(h),
            (_, Drag::Link { .. }, _) => CursorStyle::Crosshair,
            _ if on_port => CursorStyle::Crosshair,
            (_, Drag::Pan { .. }, _) => GRABBING,
            (_, _, Tool::Select) if self.space_down => GRAB,
            (_, _, Tool::Hand) => GRAB,
            (_, Drag::Move { .. }, _) => CursorStyle::Arrow,
            (_, _, Tool::Select) => CursorStyle::Arrow,
            _ => CursorStyle::Crosshair,
        }
    }
}

/// Bounds of the container the first moved shape would join if dropped now, when that is not the one already holding it.
fn drop_target(doc: &Document) -> Option<Rect> {
    let d = &doc.diagram;
    let first = doc
        .selection
        .iter()
        .filter_map(|id| d.get(*id))
        .find(|e| !e.kind.is_line() && e.parent.is_none())?;
    let mut skip: HashSet<ElementId> = doc.selection.iter().copied().collect();
    skip.extend(d.held_by(&doc.selection));
    let c = d.container_at(layout::drawn_bounds(first).center(), &skip)?;
    (Some(c) != first.owner).then(|| d.get(c).map(layout::drawn_bounds))?
}

/// A small padlock inside the top-right corner of `b`, the same size on screen at any zoom.
fn lock_badge(over: &mut Vec<Prim>, b: Rect, zoom: f32, t: &Tokens) {
    let u = 1.0 / zoom;
    let (x, y) = (b.right() - 15.0 * u, b.y + 4.0 * u);
    let mut ink = t.text_faint;
    ink.a = 0.85;
    let p = cardinal_core::Point::new;
    over.push(Prim::Path {
        pts: vec![
            p(x + 2.5 * u, y + 5.0 * u),
            p(x + 2.5 * u, y + 2.5 * u),
            p(x + 5.0 * u, y),
            p(x + 7.5 * u, y + 2.5 * u),
            p(x + 7.5 * u, y + 5.0 * u),
        ],
        closed: false,
        fill: None,
        stroke: Some(Stroke {
            color: ink,
            width: 1.4 * u,
            dashed: false,
        }),
    });
    over.push(Prim::Rect {
        r: Rect::new(x, y + 5.0 * u, 10.0 * u, 7.5 * u),
        fill: Some(ink),
        stroke: None,
        radius: 1.5 * u,
    });
}
