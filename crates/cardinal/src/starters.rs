use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use cardinal_core::{Diagram, Rect};
use gpui::{canvas, div, point, prelude::*, px, size, AnyElement, Bounds, Pixels};

use crate::render::paint::{self, View};
use crate::render::scene::{self, mono, Paint};
use crate::templates::Template;
use crate::theme::Tokens;

thread_local! {
    /// Each starter's diagram in the language it was built in; rebuilt when the language changes.
    static BUILT: RefCell<Option<(&'static str, Rc<Vec<(Template, Diagram)>>)>> = const { RefCell::new(None) };
    /// Each starter's cover as drawn: its primitives in a theme's tones and the paths they were binned into, by
    /// starter, language and tones. A start screen redrawn on every frame of a scroll would otherwise build every
    /// cover's scene and bin every path again each frame.
    static COVERS: RefCell<HashMap<(String, &'static str, [u32; 2], Look), Rc<Drawn>>> = RefCell::new(HashMap::new());
}

/// How a starter's cover is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Look {
    /// In the three tones of the theme.
    Tones,
    /// In the three tones, for the preview, which draws it at another size.
    LargeTones,
    /// In the diagram's own colors, for a space this many pixels wide and high.
    Colors(u16, u16),
}

/// How a picture sits in the space it is given.
#[derive(Clone, Copy)]
enum Fit {
    /// Whole, with this margin around it.
    Whole(f32),
}

/// The margin around a picture drawn whole.
const MARGIN: f32 = 10.0;

/// The margin around a diagram in a file's thumbnail, in pixels.
const THUMB_MARGIN: f32 = 4.0;

/// The margin around a diagram in its own colors, in diagram units, as in an exported picture.
const EDGE: f32 = 24.0;

impl Fit {
    fn view(self, rect: Rect, bounds: Bounds<Pixels>) -> View {
        match self {
            Fit::Whole(margin) => View::fit(rect, bounds, margin, f32::MIN..=1.0),
        }
    }
}

/// Fades each stroke that at `zoom` is thinner than the painter goes, by as much as the painter widens it, so a small
/// picture is as light as the diagram it shows.
fn thin_strokes(prims: &mut [scene::Prim], zoom: f32) {
    for prim in prims {
        let (scene::Prim::Rect { stroke, .. }
        | scene::Prim::Ellipse { stroke, .. }
        | scene::Prim::Path { stroke, .. }) = prim
        else {
            continue;
        };
        if let Some(stroke) = stroke {
            stroke.color.a *= (stroke.width * zoom / paint::MIN_STROKE).clamp(0.0, 1.0);
        }
    }
}

/// A diagram's primitives, drawn small in a theme's tones, with the paths they were binned into.
struct Drawn {
    prims: Vec<scene::Prim>,
    rect: Rect,
    paths: paint::PathCache,
}

/// Every starter's diagram in the current language.
fn built() -> Rc<Vec<(Template, Diagram)>> {
    let lang = cardinal_i18n::language();
    BUILT.with(|b| {
        let mut ref_mut = b.borrow_mut();
        if let Some((_, all)) = ref_mut.as_ref().filter(|(l, _)| *l == lang) {
            return all.clone();
        }
        #[cfg(feature = "perf")]
        crate::perf::startup::mark("starters_begin");
        let all = Rc::new(
            Template::ALL
                .iter()
                .map(|t| (*t, t.build()))
                .collect::<Vec<_>>(),
        );
        #[cfg(feature = "perf")]
        crate::perf::startup::mark("starters");
        *ref_mut = Some((lang, all.clone()));
        all
    })
}

/// The cover of template `template`: its diagram drawn small in the three tones of theme `tokens`, whatever its own
/// colors. `large` is for the preview, which keeps its own paths because it draws the cover at another size.
pub(crate) fn cover(template: Template, tokens: &Tokens, large: bool) -> AnyElement {
    let look = if large { Look::LargeTones } else { Look::Tones };
    cover_as(template, tokens, look, Fit::Whole(MARGIN))
}

/// The cover of template `template` in the colors its diagram has on the canvas of theme `tokens`, for a space `w` by
/// `h` pixels, up to its edges.
pub(crate) fn color_cover(template: Template, tokens: &Tokens, w: u16, h: u16) -> AnyElement {
    cover_as(template, tokens, Look::Colors(w, h), Fit::Whole(0.0))
}

fn cover_as(template: Template, tokens: &Tokens, look: Look, fit: Fit) -> AnyElement {
    let tones = mono::Tones::of(&tokens.palette());
    let key = (
        format!("{template:?}"),
        cardinal_i18n::language(),
        [rgba_key(tones.paper), rgba_key(tones.ink)],
        look,
    );
    if let Some(drawn) = COVERS.with(|covers| covers.borrow().get(&key).cloned()) {
        return show(drawn, fit);
    }
    let all = built();
    let Some((_, diagram)) = all.iter().find(|(x, _)| *x == template) else {
        return div().into_any_element();
    };
    let drawn = Rc::new(match look {
        Look::Colors(w, h) => draw_in_color(diagram, tokens, fit, f32::from(w), f32::from(h)),
        Look::Tones | Look::LargeTones => draw(diagram, tokens),
    });
    COVERS.with(|covers| {
        let mut covers = covers.borrow_mut();
        covers.retain(|(_, language, _, _), _| *language == key.1);
        covers.insert(key, drawn.clone());
    });
    show(drawn, fit)
}

/// How many shapes and how many lines starter `template` holds, counted on the diagram built for the covers.
pub(crate) fn counts(template: Template) -> (usize, usize) {
    let all = built();
    let Some((_, diagram)) = all.iter().find(|(x, _)| *x == template) else {
        return (0, 0);
    };
    let lines = diagram.elements.iter().filter(|e| e.kind.is_line()).count();
    (diagram.elements.len() - lines, lines)
}

fn rgba_key(color: cardinal_scene::Rgba) -> u32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    byte(color.r) << 24 | byte(color.g) << 16 | byte(color.b) << 8 | byte(color.a)
}

/// Diagram `diagram` drawn small in the three tones of theme `tokens`, whatever its own colors.
pub(crate) fn picture(diagram: &Diagram, tokens: &Tokens) -> AnyElement {
    show(Rc::new(draw(diagram, tokens)), Fit::Whole(MARGIN))
}

/// A diagram drawn once to be shown small on many frames, in the colors it has on the canvas.
#[derive(Clone)]
pub(crate) struct Thumbnail(Rc<Drawn>);

impl Thumbnail {
    /// The picture of `diagram` for a square `side` pixels wide.
    pub(crate) fn new(diagram: &Diagram, tokens: &Tokens, side: f32) -> Self {
        Self(Rc::new(draw_in_color(
            diagram,
            tokens,
            Fit::Whole(THUMB_MARGIN),
            side,
            side,
        )))
    }

    /// An element that shows the whole diagram, centred, so a lone wide shape keeps its sides.
    pub(crate) fn whole(&self) -> AnyElement {
        show(self.0.clone(), Fit::Whole(THUMB_MARGIN))
    }
}

/// `diagram` in the colors it has on the canvas, to be shown by `fit` in a space `w` by `h` pixels.
fn draw_in_color(diagram: &Diagram, tokens: &Tokens, fit: Fit, w: f32, h: f32) -> Drawn {
    let mut prims = scene::build(diagram, &Paint::plain(tokens.palette()));
    let rect = scene::bounds_of(diagram, &prims).inflate(EDGE);
    let space = Bounds::new(point(px(0.0), px(0.0)), size(px(w), px(h)));
    thin_strokes(&mut prims, fit.view(rect, space).zoom);
    Drawn {
        prims,
        rect,
        paths: paint::PathCache::default(),
    }
}

fn draw(diagram: &Diagram, tokens: &Tokens) -> Drawn {
    let light = cardinal_scene::Palette::light();
    let mut prims = scene::build(diagram, &Paint::plain(light));
    let rect = scene::bounds_of(diagram, &prims);
    mono::monochrome(&mut prims, &mono::Tones::of(&tokens.palette()));
    Drawn {
        prims,
        rect,
        paths: paint::PathCache::default(),
    }
}

/// An element that paints `drawn` fitted to its bounds, reusing its binned paths while it only moves, as when the
/// start screen scrolls.
fn show(drawn: Rc<Drawn>, fit: Fit) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            if !window.content_mask().bounds.intersects(&bounds) {
                return;
            }
            let view = fit.view(drawn.rect, bounds);
            window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                paint::paint_with(&drawn.prims, &view, Some(&drawn.paths), window, cx)
            });
        },
    )
    .size_full()
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{cover, thin_strokes, COVERS};
    use crate::render::scene::{Prim, Stroke};
    use crate::templates::Template;
    use crate::theme::Tokens;

    #[test]
    fn a_cover_is_drawn_once_for_each_theme() {
        let count = || COVERS.with(|covers| covers.borrow().len());
        let template = Template::ALL[0];
        drop(cover(template, &Tokens::light(), false));
        let first = count();
        drop(cover(template, &Tokens::light(), false));
        assert_eq!(count(), first, "drawing it again reuses the cover");
        drop(cover(template, &Tokens::dark(), false));
        assert_eq!(count(), first + 1, "another theme has its own tones");
    }

    #[test]
    fn a_stroke_too_thin_to_paint_fades_instead() {
        let alpha_at = |zoom: f32| {
            let mut prims = [Prim::Ellipse {
                r: cardinal_core::Rect::new(0.0, 0.0, 10.0, 10.0),
                fill: None,
                stroke: Some(Stroke {
                    color: cardinal_scene::rgb(0),
                    width: 1.5,
                    dash: None,
                }),
            }];
            thin_strokes(&mut prims, zoom);
            match prims {
                [Prim::Ellipse {
                    stroke: Some(stroke),
                    ..
                }] => stroke.color.a,
                _ => f32::NAN,
            }
        };
        assert!((alpha_at(1.0) - 1.0).abs() < 0.001);
        assert!((alpha_at(0.1) - 0.2).abs() < 0.001);
    }
}
