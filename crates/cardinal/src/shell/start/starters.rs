use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use cardinal_core::Diagram;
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
        let mut b = b.borrow_mut();
        if let Some((_, all)) = b.as_ref().filter(|(l, _)| *l == lang) {
            return all.clone();
        }
        let all = Rc::new(
            Template::ALL
                .iter()
                .map(|t| (*t, t.build()))
                .collect::<Vec<_>>(),
        );
        *b = Some((lang, all.clone()));
        all
    })
}

/// Scales and centers diagram `d` inside `b`, never past its real size.
fn fit(d: &Diagram, b: Bounds<Pixels>) -> View {
    let r = scene::bounds(d);
    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
    let pad = 10.0;
    let z = ((w - pad * 2.0) / r.w.max(1.0))
        .min((h - pad * 2.0) / r.h.max(1.0))
        .min(1.0);
    View {
        ox: f32::from(b.origin.x) + (w - r.w * z) / 2.0 - r.x * z,
        oy: f32::from(b.origin.y) + (h - r.h * z) / 2.0 - r.y * z,
        zoom: z,
    }
}

/// The cover of template `s`: its diagram drawn small in the three tones of theme `t`, whatever its own colors.
pub(super) fn cover(s: Template, t: &Tokens) -> AnyElement {
    let all = built();
    let Some((_, d)) = all.iter().find(|(x, _)| *x == s) else {
        return div().into_any_element();
    };
    picture(d, t)
}

/// Diagram `d` drawn small in the three tones of theme `t`, whatever its own colors.
pub(super) fn picture(d: &Diagram, t: &Tokens) -> AnyElement {
    let none = HashSet::new();
    let light = Tokens::light();
    let mut prims = scene::build(
        d,
        &Paint {
            t: &light,
            highlight: &none,
            dim_others: false,
            keep_ink: false,
        },
    );
    mono::monochrome(&mut prims, &mono::Tones::of(t));
    let prims = Rc::new(prims);
    let d = d.clone();
    canvas(
        |_, _, _| {},
        move |b, _, window, cx| {
            let v = fit(&d, b);
            window.with_content_mask(Some(gpui::ContentMask { bounds: b }), |window| {
                paint::paint(&prims, &v, window, cx)
            });
        },
    )
    .size_full()
    .into_any_element()
}
