//! Per-frame primitives of the canvas: the cached scene, the selection overlay and the cursor.
//!
//! These are the pure-ish builders [`Workspace::render_canvas`] calls before it assembles the element tree.

use std::collections::HashSet;
use std::rc::Rc;

use cardinal_core::layout::{self, Hit};
use cardinal_core::lod::Band;
use cardinal_core::{ElementId, Rect};
use gpui::CursorStyle;

use super::{grips_fit, handle_cursor, handle_points, ports, push_outline, HANDLE, KNOB, PORT_R};
use crate::doc::Document;
use crate::render::lod;
use crate::render::scene::{self, Paint, Prim, Stroke, DASH};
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
    /// Every gesture that changes the diagram bumps its revision, so panning, banding, linking and drawing reuse the scene.
    pub(super) fn scene_prims(
        &self,
        doc: &Document,
        tokens: &Tokens,
        view: Option<&HashSet<ElementId>>,
        key: u64,
    ) -> Rc<Vec<Prim>> {
        self.scene_parts(doc, tokens, view, key).0
    }

    /// [`Self::scene_prims`] with the range of them each element drew, with the detail of the zoom's band
    /// ([`crate::render::lod`]).
    pub(super) fn scene_parts(
        &self,
        doc: &Document,
        tokens: &Tokens,
        view: Option<&HashSet<ElementId>>,
        key: u64,
    ) -> (Rc<Vec<Prim>>, Rc<Vec<scene::Part>>) {
        let (prims, parts) = self.full_scene_parts(doc, tokens, view, key);
        let band = Band::of(self.lod_band.get(), doc.zoom);
        self.lod_band.set(band);
        let Some(band) = band else {
            return (prims, parts);
        };
        let cached = self
            .lod_cache
            .borrow()
            .clone()
            .filter(|(k, b, _, _)| *k == key && *b == band)
            .map(|(_, _, prims, parts)| (prims, parts));
        let (prims, parts) = cached.unwrap_or_else(|| {
            let connectors: HashSet<ElementId> = doc
                .diagram
                .elements
                .iter()
                .filter(|e| e.kind.is_connector())
                .map(|e| e.id)
                .collect();
            let (prims, parts) = lod::reduce(&prims, &parts, band, lod::Sizes::default(), |id| {
                !connectors.contains(&id)
            });
            (Rc::new(prims), Rc::new(parts))
        });
        *self.lod_cache.borrow_mut() = Some((key, band, prims.clone(), parts.clone()));
        (prims, parts)
    }

    /// The whole scene and its parts, built again only when `key` changes.
    fn full_scene_parts(
        &self,
        doc: &Document,
        tokens: &Tokens,
        view: Option<&HashSet<ElementId>>,
        key: u64,
    ) -> (Rc<Vec<Prim>>, Rc<Vec<scene::Part>>) {
        let cached = self
            .scene_cache
            .borrow()
            .clone()
            .filter(|(k, _, _)| *k == key)
            .map(|(_, prims, parts)| (prims, parts));
        let (prims, parts) = cached.unwrap_or_else(|| {
            let (prims, parts) = self.with_scene_paint(tokens, view, |paint| {
                scene::build_parts(&doc.diagram, paint, None)
            });
            (Rc::new(prims), Rc::new(parts))
        });
        *self.scene_cache.borrow_mut() = Some((key, prims.clone(), parts.clone()));
        (prims, parts)
    }

    /// Runs `run` with how the canvas paints its scene: highlighting `view` when given, for the screen and the
    /// accessibility settings.
    pub(super) fn with_scene_paint<R>(
        &self,
        tokens: &Tokens,
        view: Option<&HashSet<ElementId>>,
        run: impl FnOnce(&Paint) -> R,
    ) -> R {
        let none = HashSet::new();
        run(&Paint {
            tokens,
            highlight: view.unwrap_or(&none),
            dim_others: view.is_some(),
            keep_ink: true,
            ..Paint::plain(tokens)
        }
        .for_screen(
            self.settings.accessibility.stroke_scale(),
            self.settings.accessibility.color_vision,
        ))
    }

    /// The lock badges and the outlines of the selection, for the current frame, reusing the cached ones while the
    /// scene, the selection and the zoom stay the same, or at a zoom near theirs while the view is `moving`.
    ///
    /// They are painted by a cached layer between the scene and the rest of the overlay: with all 1 600 elements of
    /// flowchart-800 selected, building them took 10 ms and painting them 4 ms of every frame of a drag, and
    /// building them again took 4–5 ms of every step of a zoom while their outlines were only a little off in width.
    pub(super) fn selection_prims(
        &self,
        doc: &Document,
        tokens: &Tokens,
        scene_key: u64,
        moving: bool,
    ) -> Rc<Vec<Prim>> {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        (scene_key, &doc.selection).hash(&mut hasher);
        let key = hasher.finish();
        if let Some((_, _, prims)) = self
            .selection_cache
            .borrow()
            .as_ref()
            .filter(|(cached, zoom, _)| outlines_fit(*cached, *zoom, key, doc.zoom, moving))
        {
            return prims.clone();
        }
        let prims = Rc::new(cardinal_core::route::with_routes(&doc.diagram, || {
            selection_outlines(doc, tokens)
        }));
        *self.selection_cache.borrow_mut() = Some((key, doc.zoom, prims.clone()));
        prims
    }

    /// Hover outline, link ports, resize handles, snap guides, the rubber band and the pending link line, in diagram coordinates and drawn above the scene and the selection.
    pub(super) fn overlay_prims(&self, doc: &Document, tokens: &Tokens) -> Vec<Prim> {
        cardinal_core::route::with_routes(&doc.diagram, || self.overlay_prims_routed(doc, tokens))
    }

    fn overlay_prims_routed(&self, doc: &Document, tokens: &Tokens) -> Vec<Prim> {
        let mut over: Vec<Prim> = Vec::new();
        let zoom = doc.zoom;
        if let Some(Hit::Element(element_id) | Hit::Field(element_id, _)) = self.hover {
            if !doc.selection.contains(&element_id)
                && matches!(self.drag, Drag::None | Drag::Link { .. })
            {
                if let Some(element) = doc.diagram.get(element_id) {
                    let outline = tokens.edge;
                    push_outline(
                        &mut over,
                        &doc.diagram,
                        element,
                        Stroke {
                            color: outline,
                            width: 1.0 / zoom,
                            dash: None,
                        },
                    );
                }
            }
        }
        let show_ports = matches!(self.drag, Drag::None);
        if let Some(owner) = self
            .port_owner
            .filter(|_| show_ports)
            .and_then(|id| doc.diagram.get(id))
            .filter(|owner| grips_fit(layout::drawn_bounds(owner), zoom))
        {
            // Arrows pointing away from the shape: click one for a linked copy on that side, drag it for a link.
            let size = PORT_R * 1.5 / zoom;
            let out = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];
            for (port, (ux, uy)) in ports(layout::drawn_bounds(owner), zoom)
                .into_iter()
                .zip(out)
            {
                let world = |x, y| layout::to_world(owner, cardinal_core::Point::new(x, y));
                let base =
                    cardinal_core::Point::new(port.x - ux * size * 0.6, port.y - uy * size * 0.6);
                over.push(Prim::Path {
                    pts: vec![
                        world(port.x + ux * size, port.y + uy * size),
                        world(base.x - uy * size, base.y + ux * size),
                        world(base.x + uy * size, base.y - ux * size),
                    ],
                    closed: true,
                    fill: Some(tokens.accent),
                    stroke: Some(Stroke {
                        color: tokens.raised,
                        width: 1.0 / zoom,
                        dash: None,
                    }),
                });
            }
        }
        fold_buttons(&mut over, doc, zoom, tokens);
        for element in doc.diagram.elements.iter().filter(|e| {
            !e.link.is_empty()
                && !matches!(e.kind, cardinal_core::ElementKind::Line(_))
                && doc.diagram.shown(e)
        }) {
            link_badge(&mut over, layout::drawn_bounds(element), zoom, tokens);
        }
        for (handle, bend) in self.bend_handles() {
            let split = matches!(bend, super::bends::Bend::Split(_));
            let size = [7.0, 6.0][split as usize] / zoom;
            let rect = Rect::new(handle.x - size / 2.0, handle.y - size / 2.0, size, size);
            let stroke = Some(Stroke {
                color: tokens.selection,
                width: 1.25 / zoom,
                dash: None,
            });
            over.push(if split {
                Prim::Ellipse {
                    r: rect,
                    fill: Some(tokens.sheet),
                    stroke,
                }
            } else {
                Prim::Rect {
                    r: rect,
                    fill: Some(tokens.selection),
                    stroke,
                    radius: 1.0 / zoom,
                }
            });
        }
        for (start, point) in &self.guides {
            over.push(Prim::Path {
                pts: vec![*start, *point],
                closed: false,
                fill: None,
                stroke: Some(Stroke {
                    color: tokens.selection,
                    width: 1.0 / zoom,
                    dash: None,
                }),
            });
        }
        if let Some((tid, i)) = doc.field {
            let row = doc.diagram.get(tid).and_then(|element| {
                let index = element.table()?.rows().iter().position(|&r| r == i)?;
                Some((element, index))
            });
            if let Some((element, index)) = row {
                let bounds = layout::drawn_bounds(element);
                let y = layout::row_top(bounds, index);
                over.insert(
                    0,
                    Prim::Rect {
                        r: Rect::new(bounds.x + 2.0, y, bounds.w - 4.0, layout::ROW_H),
                        fill: Some(tokens.selection_wash),
                        stroke: None,
                        radius: 2.0,
                    },
                );
            }
        }
        self.crop_prims(&mut over, tokens, zoom);
        if doc.selection.len() == 1 && self.tool == Tool::Select {
            if let Some(element) = doc
                .diagram
                .get(doc.selection[0])
                .filter(|e| e.kind.is_box() && grips_fit(layout::drawn_bounds(e), zoom))
            {
                let size = HANDLE / zoom;
                let pts = handle_points(element, zoom);
                if let Some(&knob) = pts.get(KNOB) {
                    let top = layout::to_world(element, {
                        let rect = layout::drawn_bounds(element).inflate(3.0);
                        cardinal_core::Point::new(rect.x + rect.w / 2.0, rect.y)
                    });
                    over.push(Prim::Path {
                        pts: vec![top, knob],
                        closed: false,
                        fill: None,
                        stroke: Some(Stroke {
                            color: tokens.selection,
                            width: 1.0 / zoom,
                            dash: None,
                        }),
                    });
                    over.push(Prim::Ellipse {
                        r: Rect::new(
                            knob.x - size * 0.7,
                            knob.y - size * 0.7,
                            size * 1.4,
                            size * 1.4,
                        ),
                        fill: Some(tokens.sheet),
                        stroke: Some(Stroke {
                            color: tokens.selection,
                            width: 1.25 / zoom,
                            dash: None,
                        }),
                    });
                }
                for &handle in pts.iter().take(8) {
                    over.push(Prim::Rect {
                        r: Rect::new(handle.x - size / 2.0, handle.y - size / 2.0, size, size),
                        fill: Some(tokens.sheet),
                        stroke: Some(Stroke {
                            color: tokens.selection,
                            width: 1.25 / zoom,
                            dash: None,
                        }),
                        radius: 1.0 / zoom,
                    });
                }
            }
        }
        self.trace_prims(&mut over, tokens, zoom);
        match &self.drag {
            Drag::Pen { pts } => {
                over.push(Prim::Path {
                    pts: pts.clone(),
                    closed: false,
                    fill: None,
                    stroke: Some(Stroke {
                        color: tokens.ink,
                        width: 1.5,
                        dash: None,
                    }),
                });
            }
            Drag::Band { start, cur, .. } => {
                over.push(Prim::Rect {
                    r: Rect::from_points(*start, *cur),
                    fill: Some(tokens.selection_wash),
                    stroke: Some(Stroke {
                        color: tokens.selection,
                        width: 1.0 / zoom,
                        dash: None,
                    }),
                    radius: 0.0,
                });
            }
            Drag::Move { recorded: true, .. } => {
                if let Some(rect) = drop_target(doc) {
                    over.insert(
                        0,
                        Prim::Rect {
                            r: rect.inflate(4.0 / zoom),
                            fill: Some(tokens.selection_wash),
                            stroke: Some(Stroke {
                                color: tokens.selection,
                                width: 1.5 / zoom,
                                dash: Some(DASH),
                            }),
                            radius: 4.0 / zoom,
                        },
                    );
                }
            }
            Drag::Draw { from, cur, .. } => {
                over.push(Prim::Path {
                    pts: vec![*from, *cur],
                    closed: false,
                    fill: None,
                    stroke: Some(Stroke {
                        color: tokens.selection,
                        width: 1.5 / zoom,
                        dash: Some(DASH),
                    }),
                });
            }
            Drag::Link { from, cur, .. } => {
                if let Some(element) = doc.diagram.get(*from) {
                    over.push(Prim::Path {
                        pts: vec![layout::anchor(element), *cur],
                        closed: false,
                        fill: None,
                        stroke: Some(Stroke {
                            color: tokens.selection,
                            width: 1.5 / zoom,
                            dash: Some(DASH),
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
            Drag::Rotate { .. } => Some(KNOB),
            Drag::None => self.hover_handle,
            _ => None,
        };
        let degrees = self
            .doc()
            .and_then(|d| d.selection.first().and_then(|id| d.diagram.get(*id)))
            .filter(|e| layout::turns(e))
            .map_or(0.0, |e| e.rotation);
        match (resizing, &self.drag, self.tool) {
            (Some(handle), _, _) => handle_cursor(handle, degrees),
            (_, Drag::Link { .. }, _) => CursorStyle::Crosshair,
            _ if on_port => CursorStyle::Crosshair,
            (_, Drag::None, Tool::Select) if self.over_link => CursorStyle::PointingHand,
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
    let diagram = &doc.diagram;
    let first = doc
        .selection
        .iter()
        .filter_map(|id| diagram.get(*id))
        .find(|e| !e.kind.is_line() && e.parent.is_none())?;
    let mut skip: HashSet<ElementId> = doc.selection.iter().copied().collect();
    skip.extend(diagram.held_by(&doc.selection));
    let element_id = diagram.container_at(layout::drawn_bounds(first).center(), &skip)?;
    (Some(element_id) != first.owner).then(|| diagram.get(element_id).map(layout::drawn_bounds))?
}

/// The fold buttons of selected mind map topics whose branch is open: a ring with a minus sign.
fn fold_buttons(over: &mut Vec<Prim>, doc: &Document, zoom: f32, tokens: &Tokens) {
    let diagram = &doc.diagram;
    if diagram.kind != cardinal_core::DiagramKind::MindMap {
        return;
    }
    let links = cardinal_core::mind::parents(diagram);
    let open = doc.selection.iter().filter(|id| {
        diagram
            .get(**id)
            .is_some_and(|e| !cardinal_core::extra::collapsed(&e.extra))
    });
    for rect in open.filter_map(|id| cardinal_core::mind::fold_badge(diagram, &links, *id)) {
        let stroke = Some(Stroke {
            color: tokens.selection,
            width: 1.25 / zoom,
            dash: None,
        });
        over.push(Prim::Ellipse {
            r: rect,
            fill: Some(tokens.raised),
            stroke,
        });
        let point = rect.center();
        over.push(Prim::Path {
            pts: vec![
                cardinal_core::Point::new(point.x - 3.5, point.y),
                cardinal_core::Point::new(point.x + 3.5, point.y),
            ],
            closed: false,
            fill: None,
            stroke,
        });
    }
}

/// The link badge of a box `bounds`: a small square with an arrow leaving its corner, the same size on screen at any
/// zoom.
fn link_badge(over: &mut Vec<Prim>, bounds: Rect, zoom: f32, tokens: &Tokens) {
    let rect = crate::workspace::links::badge_rect(bounds, zoom);
    let unit = 1.0 / zoom;
    let stroke = Some(Stroke {
        color: tokens.accent_text,
        width: 1.3 * unit,
        dash: None,
    });
    over.push(Prim::Rect {
        r: rect,
        fill: Some(tokens.raised),
        stroke: Some(Stroke {
            color: tokens.hairline_strong,
            width: unit,
            dash: None,
        }),
        radius: 3.0 * unit,
    });
    let point = cardinal_core::Point::new;
    let (x, y, side) = (
        rect.x + 3.5 * unit,
        rect.y + 3.5 * unit,
        rect.w - 7.0 * unit,
    );
    let open = |pts| Prim::Path {
        pts,
        closed: false,
        fill: None,
        stroke,
    };
    over.push(open(vec![
        point(x + side * 0.45, y),
        point(x, y),
        point(x, y + side),
        point(x + side, y + side),
        point(x + side, y + side * 0.55),
    ]));
    over.push(open(vec![
        point(x + side * 0.4, y + side * 0.6),
        point(x + side, y),
    ]));
    over.push(open(vec![
        point(x + side * 0.6, y),
        point(x + side, y),
        point(x + side, y + side * 0.4),
    ]));
}

/// How far, as a factor either way, the zoom goes while the view moves before outlines sized for another zoom are
/// built again: their width on screen is off by that factor.
const OUTLINES_RESCALE_WITHIN: f32 = std::f32::consts::SQRT_2;

/// Whether outlines built for `cached` at `built_zoom` still serve `key` at `zoom`: the same scene and selection, at the
/// zoom their widths were sized for, or near it while the view is `moving`, to be built again at rest.
fn outlines_fit(cached: u64, built_zoom: f32, key: u64, zoom: f32, moving: bool) -> bool {
    let near =
        (1.0 / OUTLINES_RESCALE_WITHIN..=OUTLINES_RESCALE_WITHIN).contains(&(zoom / built_zoom));
    cached == key && (built_zoom == zoom || (moving && near))
}

/// The lock badges of locked shapes, then the outlines of the selected elements.
fn selection_outlines(doc: &Document, tokens: &Tokens) -> Vec<Prim> {
    let mut over = lock_badges(doc, tokens, |_| true);
    over.extend(outlines(doc, tokens));
    over
}

/// The lock badges of the locked shapes that `keep` accepts.
pub(super) fn lock_badges(
    doc: &Document,
    tokens: &Tokens,
    keep: impl Fn(ElementId) -> bool,
) -> Vec<Prim> {
    let mut over: Vec<Prim> = Vec::new();
    for element in doc
        .diagram
        .elements
        .iter()
        .filter(|e| e.locked && !e.kind.is_line() && keep(e.id))
    {
        lock_badge(&mut over, layout::drawn_bounds(element), doc.zoom, tokens);
    }
    over
}

/// The outlines of the selected elements.
pub(super) fn outlines(doc: &Document, tokens: &Tokens) -> Vec<Prim> {
    let mut over: Vec<Prim> = Vec::new();
    let zoom = doc.zoom;
    let selected = Stroke {
        color: tokens.selection,
        width: 1.25 / zoom,
        dash: None,
    };
    for id in &doc.selection {
        if let Some(element) = doc.diagram.get(*id) {
            let group = matches!(element.kind, cardinal_core::ElementKind::Group);
            let stroke = Stroke {
                dash: group.then_some(DASH),
                ..selected
            };
            push_outline(&mut over, &doc.diagram, element, stroke);
        }
    }
    over
}

/// A small padlock inside the top-right corner of `bounds`, the same size on screen at any zoom.
fn lock_badge(over: &mut Vec<Prim>, bounds: Rect, zoom: f32, tokens: &Tokens) {
    let unit = 1.0 / zoom;
    let (x, y) = (bounds.right() - 15.0 * unit, bounds.y + 4.0 * unit);
    let mut ink = tokens.text_faint;
    ink.a = 0.85;
    let point = cardinal_core::Point::new;
    over.push(Prim::Path {
        pts: vec![
            point(x + 2.5 * unit, y + 5.0 * unit),
            point(x + 2.5 * unit, y + 2.5 * unit),
            point(x + 5.0 * unit, y),
            point(x + 7.5 * unit, y + 2.5 * unit),
            point(x + 7.5 * unit, y + 5.0 * unit),
        ],
        closed: false,
        fill: None,
        stroke: Some(Stroke {
            color: ink,
            width: 1.4 * unit,
            dash: None,
        }),
    });
    over.push(Prim::Rect {
        r: Rect::new(x, y + 5.0 * unit, 10.0 * unit, 7.5 * unit),
        fill: Some(ink),
        stroke: None,
        radius: 1.5 * unit,
    });
}

#[cfg(test)]
mod tests {
    use super::outlines_fit;

    #[test]
    fn selection_outlines_are_kept_across_zoom_only_while_the_view_moves() {
        assert!(outlines_fit(7, 0.5, 7, 0.5, false));
        assert!(!outlines_fit(7, 0.5, 7, 0.6, false), "at rest, sized again");
        assert!(outlines_fit(7, 0.5, 7, 0.6, true), "zooming");
        assert!(outlines_fit(7, 0.5, 7, 0.4, true));
        assert!(
            !outlines_fit(7, 0.5, 7, 0.75, true),
            "too far from the zoom they were sized for"
        );
        assert!(!outlines_fit(7, 0.5, 7, 0.3, true));
        assert!(
            !outlines_fit(7, 0.5, 8, 0.5, true),
            "a new selection, edit or theme"
        );
    }
}
