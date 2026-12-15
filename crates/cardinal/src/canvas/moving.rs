//! Moving the selection without building and placing the whole scene again on every frame.
//!
//! On the first step of a move the scene splits into what stays, what the move carries and what it reshapes
//! ([`cardinal_core::layout::move_reach`]). Each frame then replays what stays, paints what is carried shifted by
//! the distance moved, its paths binned on the first frame and only moved after, and builds only what is reshaped,
//! its lines on their plain routes. Releasing the move builds
//! the whole scene again.

use std::collections::HashSet;
use std::rc::Rc;

use cardinal_core::layout;
use cardinal_core::project::ModelId;
use cardinal_core::{Diagram, ElementId, Point, Rect};
use gpui::{App, Entity};

use super::layer::{self, SceneLayer, Sheet};
use crate::render::paint;
use crate::render::scene::{self, Prim};
use crate::theme::Tokens;
use crate::workspace::{Drag, Workspace};

/// The scene of one move of the selection, split at its first step.
pub(crate) struct Travel {
    doc: u64,
    model: ModelId,
    /// The revision the diagram reached with the last step of the move.
    rev: u64,
    zoom: f32,
    /// The scene of what stays, with the lock badges of what stays.
    still: Rc<Vec<Prim>>,
    /// The scene of what the move carries, where it was before the move.
    carried: Rc<Vec<Prim>>,
    /// The outlines of the selection and the lock badges of what is carried, where they were before the move.
    outlines: Rc<Vec<Prim>>,
    /// The paths of `carried` and of `outlines`, binned on the first frame and shifted on the next ones.
    paths: [Rc<paint::PathCache>; 2],
    /// What is drawn again on every frame.
    reshaped: HashSet<ElementId>,
    /// The extents, lines on their plain routes, of what stays and of what is carried, where they were before the
    /// move.
    extents: (Option<Rect>, Option<Rect>),
    /// The scene of a move that reshapes nothing, kept so its layer is reused.
    nothing: Rc<Vec<Prim>>,
    layers: Vec<Entity<SceneLayer>>,
}

impl Travel {
    /// The extent of `diagram` once the move has taken what it carries by `moved`, its lines on their plain routes:
    /// what [`layout::extent`] gives under [`cardinal_core::route::unrouted`], without measuring what did not change.
    pub(crate) fn extent(&self, diagram: &Diagram, moved: Point) -> Option<Rect> {
        let (still, carried) = self.extents;
        let carried = carried.map(|rect| rect.translate(moved.x, moved.y));
        let reshaped = cardinal_core::route::unrouted(|| {
            diagram
                .elements
                .iter()
                .filter(|element| self.reshaped.contains(&element.id))
                .map(|element| layout::element_rect(diagram, element))
                .reduce(|sum, rect| sum.union(&rect))
        });
        [still, carried, reshaped]
            .into_iter()
            .flatten()
            .reduce(|sum, rect| sum.union(&rect))
    }
}

impl Workspace {
    /// Splits the scene of the active diagram for a move of the selection that is about to take its first step.
    pub(crate) fn begin_travel(&mut self) {
        self.travel = None;
        let tokens = self.tokens();
        let Some(doc) = self.doc() else {
            return;
        };
        let view = self.find_set().or_else(|| self.view_set());
        let key = super::scene_key(doc, &tokens, view.as_ref(), &self.settings.accessibility);
        let (prims, parts) = self.scene_parts(doc, &tokens, view.as_ref(), key);
        let reach = layout::move_reach(&doc.diagram, &doc.selection);
        let mut still = Vec::new();
        let mut carried = Vec::new();
        for (id, range) in parts.iter() {
            let Some(piece) = prims.get(range.clone()) else {
                continue;
            };
            if reach.carried.contains(id) {
                carried.extend_from_slice(piece);
            } else if !reach.reshaped.contains(id) {
                still.extend_from_slice(piece);
            }
        }
        still.extend(super::overlay::lock_badges(doc, &tokens, |id| {
            !reach.carried.contains(&id)
        }));
        let mut outlines =
            super::overlay::lock_badges(doc, &tokens, |id| reach.carried.contains(&id));
        outlines.extend(cardinal_core::route::with_routes(&doc.diagram, || {
            super::overlay::outlines(doc, &tokens)
        }));
        let extents = cardinal_core::route::unrouted(|| {
            let (mut still, mut carried) = (None, None);
            for element in &doc.diagram.elements {
                if reach.reshaped.contains(&element.id) {
                    continue;
                }
                let rect = layout::element_rect(&doc.diagram, element);
                let extent = if reach.carried.contains(&element.id) {
                    &mut carried
                } else {
                    &mut still
                };
                *extent = Some(extent.map_or(rect, |sum: Rect| sum.union(&rect)));
            }
            (still, carried)
        });
        self.travel = Some(Travel {
            doc: doc.id,
            model: doc.active_model.clone(),
            rev: doc.rev,
            zoom: doc.zoom,
            still: Rc::new(still),
            carried: Rc::new(carried),
            outlines: Rc::new(outlines),
            paths: [
                Rc::new(paint::PathCache::new(doc.zoom)),
                Rc::new(paint::PathCache::new(doc.zoom)),
            ],
            reshaped: reach.reshaped,
            extents,
            nothing: Rc::new(Vec::new()),
            layers: Vec::new(),
        });
    }

    /// Records that a step of the move took the diagram from revision `from` to the active one.
    pub(crate) fn travel_stepped(&mut self, from: u64) {
        let rev = self.doc().map(|doc| doc.rev);
        match (self.travel.as_mut(), rev) {
            (Some(travel), Some(rev)) if travel.rev == from => travel.rev = rev,
            _ => self.travel = None,
        }
    }

    /// The layers that paint the scene while the selection moves, from the bottom: what stays with the background,
    /// what is reshaped, what is carried and the outlines. `None`, and the split forgotten, when no move is in
    /// progress or the diagram changed otherwise since it began.
    pub(crate) fn travel_layers(
        &mut self,
        tokens: &Tokens,
        background: Option<(crate::io::Background, gpui::Rgba)>,
        cx: &mut App,
    ) -> Option<Vec<Entity<SceneLayer>>> {
        let Drag::Move { moved, .. } = self.drag else {
            self.travel = None;
            return None;
        };
        let current = match (self.doc(), self.travel.as_ref()) {
            (Some(doc), Some(travel)) => {
                travel.doc == doc.id
                    && travel.model == doc.active_model
                    && travel.rev == doc.rev
                    && travel.zoom == doc.zoom
            }
            _ => false,
        };
        if !current {
            self.travel = None;
            return None;
        }
        let doc = self.doc()?;
        let travel = self.travel.as_ref()?;
        let reshaped = if travel.reshaped.is_empty() {
            travel.nothing.clone()
        } else {
            let view = self.find_set().or_else(|| self.view_set());
            Rc::new(cardinal_core::route::unrouted(|| {
                self.with_scene_paint(tokens, view.as_ref(), |paint| {
                    scene::build_parts(&doc.diagram, paint, Some(&travel.reshaped)).0
                })
            }))
        };
        let at = |prims: &Rc<Vec<Prim>>, dx: f32, dy: f32| Sheet {
            prims: prims.clone(),
            ox: doc.ox + dx * doc.zoom,
            oy: doc.oy + dy * doc.zoom,
            zoom: doc.zoom,
            background: None,
            paths: None,
        };
        let [carried_paths, outline_paths] = travel.paths.clone();
        let sheets = [
            Sheet {
                background,
                ..at(&travel.still, 0.0, 0.0)
            },
            at(&reshaped, 0.0, 0.0),
            Sheet {
                paths: Some(carried_paths),
                ..at(&travel.carried, moved.x, moved.y)
            },
            Sheet {
                paths: Some(outline_paths),
                ..at(&travel.outlines, moved.x, moved.y)
            },
        ];
        let travel = self.travel.as_mut()?;
        let layers: Vec<Entity<SceneLayer>> = sheets
            .into_iter()
            .enumerate()
            .map(|(i, sheet)| layer::layer_for(travel.layers.get(i), sheet, cx))
            .collect();
        travel.layers = layers.clone();
        Some(layers)
    }
}

#[cfg(test)]
mod tests {
    use crate::doc::Document;
    use crate::shell::modal::tests::{settle, window};
    use crate::workspace::Drag;
    use cardinal_core::{Diagram, DiagramKind, ElementKind, Line, LineEnd, Rect};
    use gpui::{point, px, Modifiers, MouseButton, MouseMoveEvent, TestAppContext};

    #[gpui::test]
    fn a_move_carries_the_selection_and_draws_again_only_the_lines_it_bends(
        cx: &mut TestAppContext,
    ) {
        let (cx, workspace) = window(cx);
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "Moves");
        let shape = |diagram: &mut Diagram, x: f32| {
            diagram.add(
                ElementKind::Shape {
                    shape: "rect".into(),
                },
                Rect::new(x, 0.0, 100.0, 60.0),
                "",
            )
        };
        let (moved, still) = (shape(&mut diagram, 0.0), shape(&mut diagram, 300.0));
        let line = diagram.add(
            ElementKind::Line(Line {
                a: LineEnd {
                    element: Some(moved),
                    ..Default::default()
                },
                line_end: LineEnd {
                    element: Some(still),
                    ..Default::default()
                },
                ..Line::default()
            }),
            Rect::default(),
            "",
        );
        cx.update(|_, cx| {
            workspace.update(cx, |this, cx| {
                let id = this.new_doc_id();
                this.add_doc(Document::new(id, diagram), cx);
            })
        });
        settle(cx);
        let from = point(px(100.0), px(100.0));
        workspace.update(cx, |this, _| {
            let start = this.to_diagram(from);
            if let Some(doc) = this.doc_mut() {
                doc.select(vec![moved]);
            }
            this.drag = Drag::Move {
                start,
                moved: cardinal_core::Point::default(),
                recorded: false,
                then_pick: None,
            };
        });
        let step = MouseMoveEvent {
            position: from + point(px(40.0), px(0.0)),
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::alt(),
        };
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.mouse_move(&step, window, cx)));
        let layers = cx.update(|_, cx| {
            workspace.update(cx, |this, cx| {
                let tokens = this.tokens();
                let travel = this.travel.as_ref().expect("the move split the scene");
                assert_eq!(travel.reshaped, [line].into_iter().collect());
                assert!(!travel.carried.is_empty() && !travel.still.is_empty());
                this.travel_layers(&tokens, None, cx)
                    .map(|layers| layers.len())
            })
        });
        assert_eq!(layers, Some(4));
        workspace.update(cx, |this, _| this.drag = Drag::None);
        let layers = cx.update(|_, cx| {
            workspace.update(cx, |this, cx| {
                let tokens = this.tokens();
                this.travel_layers(&tokens, None, cx)
                    .map(|layers| layers.len())
            })
        });
        assert_eq!(layers, None);
        assert!(workspace.read_with(cx, |this, _| this.travel.is_none()));
    }
}
