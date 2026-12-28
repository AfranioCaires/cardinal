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
use super::surface::{with_paint, Look};
use crate::doc::Document;
use crate::render::paint;
use crate::render::scene::{self, Prim};
use crate::theme::Tokens;
use crate::workspace::{Drag, Workspace};

/// The scene of one move of the selection, split at its first step.
pub(crate) struct Travel {
    doc: u64,
    model: ModelId,
    /// The revision the diagram reached with the last step of the move.
    pub(super) rev: u64,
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

impl Travel {
    /// Splits the scene of `doc`, `prims` with the `parts` each element drew, for a move of the selection that is
    /// about to take its first step.
    pub(super) fn begin(
        doc: &Document,
        tokens: &Tokens,
        prims: &[Prim],
        parts: &[scene::Part],
        ring: super::Ring,
    ) -> Self {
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
        still.extend(super::overlay::lock_badges(doc, tokens, |id| {
            !reach.carried.contains(&id)
        }));
        let mut outlines =
            super::overlay::lock_badges(doc, tokens, |id| reach.carried.contains(&id));
        outlines.extend(cardinal_core::route::with_routes(&doc.diagram, || {
            super::overlay::outlines(doc, tokens, ring)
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
        Travel {
            doc: doc.id,
            model: doc.active_model.clone(),
            rev: doc.rev,
            zoom: doc.zoom,
            still: Rc::new(still),
            carried: Rc::new(carried),
            outlines: Rc::new(outlines),
            paths: [Rc::default(), Rc::default()],
            reshaped: reach.reshaped,
            extents,
            nothing: Rc::new(Vec::new()),
            layers: Vec::new(),
        }
    }

    /// Whether the split still matches `doc`: the same diagram, at the revision the last step reached, at the same zoom.
    pub(super) fn follows(&self, doc: &Document) -> bool {
        self.doc == doc.id
            && self.model == doc.active_model
            && self.rev == doc.rev
            && self.zoom == doc.zoom
    }

    /// The layers that paint the scene of `doc` while the selection moves by `moved`, from the bottom: what stays
    /// with the background, what is reshaped, what is carried and the outlines.
    pub(super) fn layers(
        &mut self,
        doc: &Document,
        look: &Look,
        moved: Point,
        cx: &mut App,
    ) -> Option<Vec<Entity<SceneLayer>>> {
        let reshaped = if self.reshaped.is_empty() {
            self.nothing.clone()
        } else {
            Rc::new(cardinal_core::route::unrouted(|| {
                with_paint(look, |paint| {
                    scene::build_parts(&doc.diagram, paint, Some(&self.reshaped)).0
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
        let [carried_paths, outline_paths] = self.paths.clone();
        let sheets = [
            Sheet {
                background: look.background,
                ..at(&self.still, 0.0, 0.0)
            },
            at(&reshaped, 0.0, 0.0),
            Sheet {
                paths: Some(carried_paths),
                ..at(&self.carried, moved.x, moved.y)
            },
            Sheet {
                paths: Some(outline_paths),
                ..at(&self.outlines, moved.x, moved.y)
            },
        ];
        let layers: Vec<Entity<SceneLayer>> = sheets
            .into_iter()
            .enumerate()
            .map(|(i, sheet)| layer::layer_for(self.layers.get(i), sheet, cx))
            .collect();
        self.layers = layers.clone();
        Some(layers)
    }
}

impl Workspace {
    /// Splits the scene of the active diagram for a move of the selection that is about to take its first step.
    pub(crate) fn begin_travel(&mut self) {
        let tokens = self.tokens();
        let highlight = self.find_set().or_else(|| self.view_set());
        let Some(doc) = self
            .active
            .filter(|_| self.home.is_none())
            .and_then(|i| self.docs.get(i))
        else {
            self.surface.end_travel();
            return;
        };
        let look = Look {
            tokens: &tokens,
            highlight: highlight.as_ref(),
            access: &self.settings.accessibility,
            background: None,
        };
        self.surface.begin_travel(doc, &look);
    }

    /// The layers that paint the active diagram while its selection moves, over `background`; `None` when no move is
    /// in progress.
    #[cfg(test)]
    pub(crate) fn travel_layers(
        &mut self,
        tokens: &Tokens,
        background: Option<(crate::settings::Background, gpui::Rgba)>,
        cx: &mut App,
    ) -> Option<Vec<Entity<SceneLayer>>> {
        let moved = self.moved();
        let highlight = self.find_set().or_else(|| self.view_set());
        let Some(doc) = self
            .active
            .filter(|_| self.home.is_none())
            .and_then(|i| self.docs.get(i))
        else {
            self.surface.end_travel();
            return None;
        };
        let look = Look {
            tokens,
            highlight: highlight.as_ref(),
            access: &self.settings.accessibility,
            background,
        };
        self.surface.travel_layers(doc, &look, moved, cx)
    }

    /// Records that a step of the move took the diagram from revision `from` to the active one.
    pub(crate) fn travel_stepped(&mut self, from: u64) {
        let rev = self.doc().map(|doc| doc.rev);
        self.surface.travel_stepped(from, rev);
    }

    /// How far the selection has moved, while a move of it is in progress.
    pub(crate) fn moved(&self) -> Option<Point> {
        match self.drag {
            Drag::Move { moved, .. } => Some(moved),
            _ => None,
        }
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
                let travel = this.surface.travel().expect("the move split the scene");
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
        assert!(workspace.read_with(cx, |this, _| this.surface.travel().is_none()));
    }
}
