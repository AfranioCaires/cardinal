use std::cell::RefCell;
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
/// colors.
pub(super) fn cover(template: Template, tokens: &Tokens) -> AnyElement {
    let all = built();
    let Some((_, diagram)) = all.iter().find(|(x, _)| *x == template) else {
        return div().into_any_element();
    };
    picture(diagram, tokens)
}

/// Diagram `diagram` drawn small in the three tones of theme `tokens`, whatever its own colors.
pub(crate) fn picture(diagram: &Diagram, tokens: &Tokens) -> AnyElement {
    let light = Tokens::light();
    let mut prims = scene::build(diagram, &Paint::plain(&light));
    let rect = scene::bounds_of(diagram, &prims);
    mono::monochrome(&mut prims, &mono::Tones::of(tokens));
    let prims = Rc::new(prims);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let view = fit(rect, bounds);
            window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                paint::paint(&prims, &view, window, cx)
            });
        },
    )
    .size_full()
    .into_any_element()
}
