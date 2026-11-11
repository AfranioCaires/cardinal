use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use cardinal_core::Diagram;
use cardinal_i18n::tr;
use gpui::{
    canvas, div, prelude::*, px, Bounds, Context, FontWeight, IntoElement, ParentElement, Pixels,
    SharedString, Styled,
};

use super::{Category, CARD_W};
use crate::render::paint::{self, View};
use crate::render::scene::{self, Paint};
use crate::templates::Template;
use crate::theme::Tokens;
use crate::workspace::Workspace;

/// Height of a starter's preview box.
const PREVIEW_H: f32 = 120.0;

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

impl Workspace {
    /// The ready-made diagrams of the selected category, each drawn small on a card that opens a copy of it. `None` when the category has none.
    pub(super) fn render_starters(
        &self,
        t: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let accent = t.accent;
        let filter = self.start_filter;
        let none = HashSet::new();
        let cards: Vec<_> = built()
            .iter()
            .filter(|(s, _)| filter.is_none_or(|c| Category::of(s.kind()) == c))
            .map(|(s, d)| {
                let s = *s;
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
                div()
                    .id(SharedString::from(format!("starter-{s:?}")))
                    .w(px(CARD_W))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.new_from_template(s, cx)))
                    .child(
                        div()
                            .id(SharedString::from(format!("starter-preview-{s:?}")))
                            .h(px(PREVIEW_H))
                            .rounded(px(6.0))
                            .bg(t.sheet)
                            .border_1()
                            .border_color(t.hairline)
                            .hover(move |st| st.border_color(accent))
                            .overflow_hidden()
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |b, _, window, cx| {
                                        let v = fit(&d, b);
                                        window.with_content_mask(
                                            Some(gpui::ContentMask { bounds: b }),
                                            |window| paint::paint(&prims, &v, window, cx),
                                        );
                                    },
                                )
                                .size_full(),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(s.label()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(t.text_muted)
                                    .child(s.detail()),
                            ),
                    )
            })
            .collect();
        if cards.is_empty() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr!("start.starters")),
                )
                .child(div().flex().flex_wrap().gap(px(14.0)).children(cards)),
        )
    }
}
