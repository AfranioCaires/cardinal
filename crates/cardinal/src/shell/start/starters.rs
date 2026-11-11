use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use cardinal_core::{Diagram, DiagramKind};
use gpui::{canvas, div, prelude::*, px, AnyElement, Bounds, IntoElement, Pixels, Styled};

use crate::render::paint::{self, View};
use crate::render::scene::{self, Paint};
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

/// The example that opens from the card of `kind`, if it has one.
pub(super) fn example_of(kind: DiagramKind) -> Option<Template> {
    Template::ALL.into_iter().find(|t| t.kind() == kind)
}

/// The card picture of `kind`: its example drawn small when it has one, the kind's sketch otherwise.
pub(super) fn preview(kind: DiagramKind, t: &Tokens) -> AnyElement {
    let all = built();
    let Some((_, d)) = all.iter().find(|(s, _)| s.kind() == kind) else {
        return div()
            .size_full()
            .p(px(10.0))
            .child(super::thumb::thumbnail(kind, t.text_muted, t.panel))
            .into_any_element();
    };
    let none = HashSet::new();
    let prims = Rc::new(scene::build(
        d,
        &Paint {
            t,
            highlight: &none,
            dim_others: false,
            keep_ink: false,
        },
    ));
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
