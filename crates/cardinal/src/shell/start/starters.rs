use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use cardinal_core::{Diagram, Rect};
use gpui::{canvas, div, prelude::*, AnyElement, Bounds, Pixels};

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
    static COVERS: RefCell<HashMap<(String, &'static str, [u32; 2], bool), Rc<Drawn>>> = RefCell::new(HashMap::new());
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

/// Scales and centers drawing area `rect` inside `bounds`, never past its real size.
fn fit(rect: Rect, bounds: Bounds<Pixels>) -> View {
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let pad = 10.0;
    let zoom = ((w - pad * 2.0) / rect.w.max(1.0))
        .min((h - pad * 2.0) / rect.h.max(1.0))
        .min(1.0);
    View {
        ox: f32::from(bounds.origin.x) + (w - rect.w * zoom) / 2.0 - rect.x * zoom,
        oy: f32::from(bounds.origin.y) + (h - rect.h * zoom) / 2.0 - rect.y * zoom,
        zoom,
    }
}

/// The cover of template `template`: its diagram drawn small in the three tones of theme `tokens`, whatever its own
/// colors. `large` is for the preview, which keeps its own paths because it draws the cover at another size.
pub(super) fn cover(template: Template, tokens: &Tokens, large: bool) -> AnyElement {
    let tones = mono::Tones::of(tokens);
    let key = (
        format!("{template:?}"),
        cardinal_i18n::language(),
        [rgba_key(tones.paper), rgba_key(tones.ink)],
        large,
    );
    if let Some(drawn) = COVERS.with(|covers| covers.borrow().get(&key).cloned()) {
        return show(drawn);
    }
    let all = built();
    let Some((_, diagram)) = all.iter().find(|(x, _)| *x == template) else {
        return div().into_any_element();
    };
    let drawn = Rc::new(draw(diagram, tokens));
    COVERS.with(|covers| {
        let mut covers = covers.borrow_mut();
        covers.retain(|(_, language, _, _), _| *language == key.1);
        covers.insert(key, drawn.clone());
    });
    show(drawn)
}

/// How many shapes and how many lines starter `template` holds, counted on the diagram built for the covers.
pub(super) fn counts(template: Template) -> (usize, usize) {
    let all = built();
    let Some((_, diagram)) = all.iter().find(|(x, _)| *x == template) else {
        return (0, 0);
    };
    let lines = diagram.elements.iter().filter(|e| e.kind.is_line()).count();
    (diagram.elements.len() - lines, lines)
}

fn rgba_key(color: gpui::Rgba) -> u32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    byte(color.r) << 24 | byte(color.g) << 16 | byte(color.b) << 8 | byte(color.a)
}

/// Diagram `diagram` drawn small in the three tones of theme `tokens`, whatever its own colors.
pub(crate) fn picture(diagram: &Diagram, tokens: &Tokens) -> AnyElement {
    show(Rc::new(draw(diagram, tokens)))
}

fn draw(diagram: &Diagram, tokens: &Tokens) -> Drawn {
    let light = Tokens::light();
    let mut prims = scene::build(diagram, &Paint::plain(&light));
    let rect = scene::bounds_of(diagram, &prims);
    mono::monochrome(&mut prims, &mono::Tones::of(tokens));
    Drawn {
        prims,
        rect,
        paths: paint::PathCache::default(),
    }
}

/// An element that paints `drawn` fitted to its bounds, reusing its binned paths while it only moves, as when the
/// start screen scrolls.
fn show(drawn: Rc<Drawn>) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            if !window.content_mask().bounds.intersects(&bounds) {
                return;
            }
            let view = fit(drawn.rect, bounds);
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
    use super::{cover, COVERS};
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
}
