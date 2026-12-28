//! What paints a diagram on screen, apart from the editor around it: the scene and the selection outlines, each in a
//! cached layer, the paths kept while the view moves, and the scene split for a move of the selection.
//!
//! The desktop canvas and the phone canvas each own a [`Surface`] and decide on their own how gestures change the
//! document; the surface only reads the document it is given.

use std::collections::HashSet;
use std::rc::Rc;

use cardinal_core::lod::Band;
use cardinal_core::{ElementId, Point};
use gpui::{App, Context, Entity, Rgba};

use super::layer::{self, SceneLayer, Sheet};
use super::moving::Travel;
use super::overlay::{outlines_fit, selection_outlines};
use crate::doc::Document;
use crate::render::lod;
use crate::render::scene::{self, Paint, Part, Prim};
use crate::settings::{Accessibility, Background};
use crate::theme::Tokens;

/// How long the view stays still before a scene panned or zoomed, painted with shifted and scaled paths and the
/// selection outlines of an earlier zoom, is painted afresh.
const MOTION_REST: std::time::Duration = std::time::Duration::from_millis(150);

/// How a surface paints the document it is given: the theme, the elements to highlight with the rest dimmed, the
/// accessibility settings and the sheet's background pattern.
pub(crate) struct Look<'a> {
    pub tokens: &'a Tokens,
    pub highlight: Option<&'a HashSet<ElementId>>,
    pub access: &'a Accessibility,
    pub background: Option<(Background, Rgba)>,
}

/// A view that owns a [`Surface`], so the surface can ask it to render again once the view stops moving.
pub(crate) trait HostsSurface: 'static {
    fn surface(&mut self) -> &mut Surface;
}

type SceneCache = Option<(u64, Rc<Vec<Prim>>, Rc<Vec<Part>>)>;
type LodCache = Option<(u64, Band, Rc<Vec<Prim>>, Rc<Vec<Part>>)>;

/// The caches and layers that paint one canvas.
#[derive(Default)]
pub(crate) struct Surface {
    scene_cache: std::cell::RefCell<SceneCache>,
    /// The band of zoom the scene was last drawn in ([`cardinal_core::lod::Band`]).
    lod_band: std::cell::Cell<Option<Band>>,
    /// The scene with the detail of a band: the scene's key, the band, its primitives and their parts.
    lod_cache: std::cell::RefCell<LodCache>,
    /// The cached view that paints the scene, replaced when the scene, the viewport or the background changes.
    scene_layer: Option<Entity<SceneLayer>>,
    /// Whether the view is being panned or zoomed, so the scene's paths are shifted and scaled rather than binned
    /// again, and the selection's outlines are kept.
    motion: cardinal_core::lod::Motion,
    /// The paths of the scene and of the selection shifted and scaled while the view moves.
    moving_paths: [Option<layer::MovingPaths>; 2],
    /// Paints the scene and the selection afresh once the view stops.
    motion_rest: Option<gpui::Task<()>>,
    /// The lock badges and selection outlines, the key they were built for and the zoom they were sized for.
    selection_cache: std::cell::RefCell<Option<(u64, f32, Rc<Vec<Prim>>)>>,
    /// The cached view that paints them.
    selection_layer: Option<Entity<SceneLayer>>,
    /// The scene split for the move of the selection in progress, if one is.
    travel: Option<Travel>,
    /// How the ring around a selected shape is drawn.
    ring: super::Ring,
}

impl Surface {
    /// A canvas that rings its selection as `ring` says.
    pub(crate) fn ringed(ring: super::Ring) -> Self {
        Self {
            ring,
            ..Self::default()
        }
    }

    /// The layers that paint `doc` from the bottom: while the selection moves by `moved`, the split scene of
    /// [`Self::begin_travel`]; otherwise the scene with the background, then the selection.
    pub(crate) fn layers<T: HostsSurface>(
        &mut self,
        doc: &Document,
        look: &Look,
        moved: Option<Point>,
        cx: &mut Context<T>,
    ) -> Vec<Entity<SceneLayer>> {
        if let Some(layers) = self.travel_layers(doc, look, moved, cx) {
            return layers;
        }
        self.scene_layers(doc, look, cx)
    }

    fn scene_layers<T: HostsSurface>(
        &mut self,
        doc: &Document,
        look: &Look,
        cx: &mut Context<T>,
    ) -> Vec<Entity<SceneLayer>> {
        let key = scene_key(doc, look);
        let prims = self.scene_prims(doc, look, key);
        let (ox, oy, zoom) = (doc.ox, doc.oy, doc.zoom);
        let moving = self.motion.frame(zoom, Point::new(ox, oy));
        if moving {
            self.rest_after_motion(cx);
        }
        let selection_prims = self.selection_prims(doc, look.tokens, key, moving);
        // Above zoom 1 the whole scene seldom fits on screen, and a cached path is binned whole rather than cut to
        // the screen: a large one off to the side would cost more than painting it cut.
        let reuse = moving && zoom < 1.0;
        let [scene_paths, selection_paths] = &mut self.moving_paths;
        let paths = layer::moving_paths(scene_paths, &prims, reuse);
        let outline_paths = layer::moving_paths(selection_paths, &selection_prims, reuse);
        let sheet = Sheet {
            prims,
            ox,
            oy,
            zoom,
            background: look.background,
            paths,
        };
        let selection = Sheet {
            prims: selection_prims,
            background: None,
            ox,
            oy,
            zoom,
            paths: outline_paths,
        };
        let scene_layer = layer::layer_for(self.scene_layer.as_ref(), sheet, cx);
        self.scene_layer = Some(scene_layer.clone());
        let selection_layer = layer::layer_for(self.selection_layer.as_ref(), selection, cx);
        self.selection_layer = Some(selection_layer.clone());
        vec![scene_layer, selection_layer]
    }

    /// Paints the scene and the selection afresh once the view has not moved for [`MOTION_REST`]. Shifted and scaled
    /// paths can differ from fresh ones by a level of antialiasing, scaled strokes are a little off in width, and
    /// the outlines were sized for another zoom, so a view at rest is always painted the plain way.
    fn rest_after_motion<T: HostsSurface>(&mut self, cx: &mut Context<T>) {
        self.motion_rest = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(MOTION_REST).await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    if this.surface().motion.rest() {
                        cx.notify();
                    }
                });
            }
        }));
    }

    /// The diagram's primitives for the current frame, reusing the cached scene while `key` matches.
    ///
    /// Every gesture that changes the diagram bumps its revision, so panning, banding, linking and drawing reuse the scene.
    pub(crate) fn scene_prims(&self, doc: &Document, look: &Look, key: u64) -> Rc<Vec<Prim>> {
        self.scene_parts(doc, look, key).0
    }

    /// [`Self::scene_prims`] with the range of them each element drew, with the detail of the zoom's band
    /// ([`crate::render::lod`]).
    pub(crate) fn scene_parts(
        &self,
        doc: &Document,
        look: &Look,
        key: u64,
    ) -> (Rc<Vec<Prim>>, Rc<Vec<Part>>) {
        let (prims, parts) = self.full_scene_parts(doc, look, key);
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
        look: &Look,
        key: u64,
    ) -> (Rc<Vec<Prim>>, Rc<Vec<Part>>) {
        let cached = self
            .scene_cache
            .borrow()
            .clone()
            .filter(|(k, _, _)| *k == key)
            .map(|(_, prims, parts)| (prims, parts));
        let (prims, parts) = cached.unwrap_or_else(|| {
            let (prims, parts) =
                with_paint(look, |paint| scene::build_parts(&doc.diagram, paint, None));
            (Rc::new(prims), Rc::new(parts))
        });
        *self.scene_cache.borrow_mut() = Some((key, prims.clone(), parts.clone()));
        (prims, parts)
    }

    /// The lock badges and the outlines of the selection, for the current frame, reusing the cached ones while the
    /// scene, the selection and the zoom stay the same, or at a zoom near theirs while the view is `moving`.
    ///
    /// They are painted by a cached layer between the scene and the rest of the overlay: with all 1 600 elements of
    /// flowchart-800 selected, building them took 10 ms and painting them 4 ms of every frame of a drag, and
    /// building them again took 4–5 ms of every step of a zoom while their outlines were only a little off in width.
    fn selection_prims(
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
            selection_outlines(doc, tokens, self.ring)
        }));
        *self.selection_cache.borrow_mut() = Some((key, doc.zoom, prims.clone()));
        prims
    }

    /// Splits the scene of `doc` for a move of its selection that is about to take its first step.
    pub(crate) fn begin_travel(&mut self, doc: &Document, look: &Look) {
        self.travel = None;
        let key = scene_key(doc, look);
        let (prims, parts) = self.scene_parts(doc, look, key);
        self.travel = Some(Travel::begin(doc, look.tokens, &prims, &parts, self.ring));
    }

    /// Records that a step of the move took the diagram from revision `from` to `rev`, or forgets the split when
    /// the diagram changed otherwise.
    pub(crate) fn travel_stepped(&mut self, from: u64, rev: Option<u64>) {
        match (self.travel.as_mut(), rev) {
            (Some(travel), Some(rev)) if travel.rev == from => travel.rev = rev,
            _ => self.travel = None,
        }
    }

    /// Forgets the split scene of a move.
    pub(crate) fn end_travel(&mut self) {
        self.travel = None;
    }

    /// The split scene of the move in progress, for what needs the moved extent without the whole scene.
    pub(crate) fn travel(&self) -> Option<&Travel> {
        self.travel.as_ref()
    }

    /// The layers that paint the scene while the selection moves by `moved`, from the bottom: what stays with the
    /// background, what is reshaped, what is carried and the outlines. `None`, and the split forgotten, when no move
    /// is in progress or the diagram changed otherwise since it began.
    pub(crate) fn travel_layers(
        &mut self,
        doc: &Document,
        look: &Look,
        moved: Option<Point>,
        cx: &mut App,
    ) -> Option<Vec<Entity<SceneLayer>>> {
        let Some(moved) = moved else {
            self.travel = None;
            return None;
        };
        if !self
            .travel
            .as_ref()
            .is_some_and(|travel| travel.follows(doc))
        {
            self.travel = None;
            return None;
        }
        self.travel.as_mut()?.layers(doc, look, moved, cx)
    }
}

/// Runs `run` with how a canvas paints its scene: highlighting `look.highlight` when given, for the screen and the
/// accessibility settings.
pub(crate) fn with_paint<R>(look: &Look, run: impl FnOnce(&Paint) -> R) -> R {
    let none = HashSet::new();
    run(&Paint {
        tokens: look.tokens,
        highlight: look.highlight.unwrap_or(&none),
        dim_others: look.highlight.is_some(),
        keep_ink: true,
        ..Paint::plain(look.tokens)
    }
    .for_screen(look.access.stroke_scale(), look.access.color_vision))
}

/// Hash that identifies a rendered scene: document, revision, active model, element count, theme and the highlighted view,
/// and the routings that arrived since.
///
/// Two calls return the same key only when the cached primitives are still valid.
pub(crate) fn scene_key(doc: &Document, look: &Look) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut default_hasher = std::collections::hash_map::DefaultHasher::new();
    doc.id.hash(&mut default_hasher);
    doc.rev.hash(&mut default_hasher);
    doc.active_model.hash(&mut default_hasher);
    doc.diagram.elements.len().hash(&mut default_hasher);
    cardinal_core::route::settled().hash(&mut default_hasher);
    format!("{:?}", look.tokens).hash(&mut default_hasher);
    (look.access.thick_lines, look.access.color_vision).hash(&mut default_hasher);
    let members = look.highlight.into_iter().flatten().fold(0u64, |acc, id| {
        let mut one = std::collections::hash_map::DefaultHasher::new();
        id.hash(&mut one);
        acc ^ one.finish()
    });
    (look.highlight.is_some(), members).hash(&mut default_hasher);
    default_hasher.finish()
}
