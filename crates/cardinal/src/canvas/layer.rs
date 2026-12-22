//! The sheet's background and the diagram's scene, and the selection over them, each painted by a cached view.
//!
//! The workspace renders again on every keystroke, pointer move and panel scroll, and painting a large scene costs
//! far more than the rest of a frame: typing a table's name over logical-300 spent 14 ms (p50) of every frame
//! painting a scene that had not changed. GPUI replays a cached view's previous paint until the view is notified, so
//! the scene lives in a [`SceneLayer`] that is replaced only when what it shows changes.

use std::rc::Rc;

use gpui::{canvas, prelude::*, App, Context, Entity, Rgba, StyleRefinement, Window};

use crate::render::paint::{self, View};
use crate::render::scene::Prim;

/// What a layer paints: primitives in diagram units, where the diagram sits in the canvas, and the background
/// pattern with its color under them, if any.
#[derive(Clone)]
pub(crate) struct Sheet {
    pub prims: Rc<Vec<Prim>>,
    pub ox: f32,
    pub oy: f32,
    pub zoom: f32,
    pub background: Option<(crate::settings::Background, Rgba)>,
    /// The paths of `prims` binned once, for a sheet that is painted again shifted on every frame.
    pub paths: Option<Rc<paint::PathCache>>,
}

impl Sheet {
    /// Whether `other` paints the same picture: the very same scene, at the same place, over the same background,
    /// with the same paths.
    fn same(&self, other: &Sheet) -> bool {
        Rc::ptr_eq(&self.prims, &other.prims)
            && (self.ox, self.oy, self.zoom) == (other.ox, other.oy, other.zoom)
            && self.background == other.background
            && self.paths.as_ref().map(Rc::as_ptr) == other.paths.as_ref().map(Rc::as_ptr)
    }
}

/// The paths of a sheet binned while the view moved, with the primitives they belong to.
pub(crate) type MovingPaths = (Rc<Vec<Prim>>, Rc<paint::PathCache>);

/// The paths for a sheet of `prims` to shift and scale instead of binning them again, when `moving`
/// ([`cardinal_core::lod::Motion`]). `kept` holds them from one pan or zoom to the next while the primitives stay;
/// holding the primitives keeps the addresses the cache is keyed by from being reused.
pub(crate) fn moving_paths(
    kept: &mut Option<MovingPaths>,
    prims: &Rc<Vec<Prim>>,
    moving: bool,
) -> Option<Rc<paint::PathCache>> {
    if kept
        .as_ref()
        .is_some_and(|(scene, _)| !Rc::ptr_eq(scene, prims))
    {
        *kept = None;
    }
    if !moving {
        return None;
    }
    let (_, paths) = kept.get_or_insert_with(|| (prims.clone(), Rc::default()));
    Some(paths.clone())
}

/// The view that paints one [`Sheet`]. It never changes: a different sheet gets a new layer, whose fresh view id
/// starts with no cached paint.
pub(crate) struct SceneLayer {
    sheet: Sheet,
    /// The [`crate::render::picture::generation`] it was made at: a later one may paint its pictures smaller.
    pictures: u64,
}

/// The layer for `sheet`: `current` when it already paints the same picture, else a new one.
pub(crate) fn layer_for(
    current: Option<&Entity<SceneLayer>>,
    sheet: Sheet,
    cx: &mut App,
) -> Entity<SceneLayer> {
    let pictures = crate::render::picture::generation();
    match current {
        Some(layer) if layer.read(cx).sheet.same(&sheet) && layer.read(cx).pictures == pictures => {
            layer.clone()
        }
        _ => cx.new(|_| SceneLayer { sheet, pictures }),
    }
}

/// The cached element of `layer`, covering its parent.
pub(crate) fn cached(layer: Entity<SceneLayer>) -> impl IntoElement {
    layer.cached(
        StyleRefinement::default()
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
    )
}

impl Render for SceneLayer {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let sheet = self.sheet.clone();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let view = View {
                    ox: f32::from(bounds.origin.x) + sheet.ox,
                    oy: f32::from(bounds.origin.y) + sheet.oy,
                    zoom: sheet.zoom,
                };
                window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                    if let Some((background, color)) = sheet.background {
                        // Its dots or lines share one color and never hide one another, so one layer draws them
                        // as painted; outside a layer GPUI placed each of the thousands of dots of a fitted view
                        // on its own (the cost is measured at `render::paint::layers`).
                        window.paint_layer(|window| {
                            super::paint_background(background, &view, bounds, color, window)
                        });
                    }
                    paint::paint_with(&sheet.prims, &view, sheet.paths.as_deref(), window, cx);
                });
                paint::free_old_icons(cx);
            },
        )
        .size_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Background;

    fn sheet(prims: &Rc<Vec<Prim>>) -> Sheet {
        Sheet {
            prims: prims.clone(),
            ox: 10.0,
            oy: 20.0,
            zoom: 1.0,
            background: Some((Background::Dots, gpui::rgb(0x808080))),
            paths: None,
        }
    }

    #[test]
    fn a_sheet_is_the_same_only_for_the_very_same_scene_at_the_same_place() {
        let prims = Rc::new(Vec::new());
        let current = sheet(&prims);
        assert!(current.same(&sheet(&prims)));
        assert!(!current.same(&sheet(&Rc::new(Vec::new()))));
        assert!(!current.same(&Sheet {
            ox: 11.0,
            ..sheet(&prims)
        }));
        assert!(!current.same(&Sheet {
            zoom: 2.0,
            ..sheet(&prims)
        }));
        assert!(!current.same(&Sheet {
            background: Some((Background::Grid, gpui::rgb(0x808080))),
            ..sheet(&prims)
        }));
        assert!(!current.same(&Sheet {
            background: None,
            ..sheet(&prims)
        }));
        assert!(!current.same(&Sheet {
            paths: Some(Rc::default()),
            ..sheet(&prims)
        }));
    }

    #[test]
    fn a_moving_view_keeps_the_paths_until_the_primitives_change() {
        let mut kept = None;
        let scene = Rc::new(Vec::new());
        assert!(moving_paths(&mut kept, &scene, false).is_none());
        let first = moving_paths(&mut kept, &scene, true).unwrap();
        let again = moving_paths(&mut kept, &scene, true).unwrap();
        assert!(Rc::ptr_eq(&first, &again), "across pans and zooms");
        assert!(
            moving_paths(&mut kept, &scene, false).is_none(),
            "at rest the sheet is painted afresh"
        );
        let after_rest = moving_paths(&mut kept, &scene, true).unwrap();
        assert!(Rc::ptr_eq(&first, &after_rest));
        let edited = Rc::new(Vec::new());
        let fresh = moving_paths(&mut kept, &edited, true).unwrap();
        assert!(
            !Rc::ptr_eq(&first, &fresh),
            "an edit, theme, band or selection builds new primitives"
        );
        moving_paths(&mut kept, &scene, false);
        assert!(
            kept.is_none(),
            "other primitives drop the paths even at rest"
        );
    }
}
