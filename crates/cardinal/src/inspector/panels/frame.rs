use cardinal_core::{extra, Element};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, IntoElement, Styled};

use super::row;
use super::sketch::{dash_of, index_of, set_dash, set_width, width_of, DASHES, STROKES, WIDTHS};
use crate::inspector::colors::swatch;
use crate::theme::Tokens;
use crate::workspace::Workspace;

impl Workspace {
    /// The frame of an image: a border in one of the quick colors or none, its width and dash while there is one, and
    /// sharp or round corners, each showing the value of `e`, the first selected element.
    pub(super) fn section_frame(
        &self,
        t: &Tokens,
        e: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let current = e.style.border;
        let colors = std::iter::once(None).chain(STROKES.iter().copied().map(Some));
        let swatches = div()
            .flex()
            .gap(px(2.0))
            .children(colors.enumerate().map(|(i, c)| {
                swatch(t, format!("frame-{i}"), c, None, c == current, 20.0, false).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.restyle_each(cx, move |e| e.style.border = c);
                    }),
                )
            }))
            .into_any_element();
        let mut out = vec![
            crate::ui::section_label(t, tr!("inspector.frame")).into_any_element(),
            row(t, tr!("inspector.frame_border"), swatches),
        ];
        if current.is_some() {
            out.push(self.sketch_pick(
                t,
                "frame-width",
                tr!("inspector.sketch.width"),
                &[
                    tr!("inspector.sketch.width_thin"),
                    tr!("inspector.sketch.width_bold"),
                    tr!("inspector.sketch.width_extra"),
                ],
                index_of(&WIDTHS, &width_of(e), 1),
                cx,
                |e, i| set_width(e, WIDTHS[i]),
            ));
            out.push(self.sketch_pick(
                t,
                "frame-dash",
                tr!("inspector.sketch.dash"),
                &[
                    tr!("inspector.sketch.dash_solid"),
                    tr!("inspector.sketch.dash_dashed"),
                    tr!("inspector.sketch.dash_dotted"),
                ],
                index_of(&DASHES, &dash_of(e), 0),
                cx,
                |e, i| set_dash(e, DASHES[i]),
            ));
        }
        let round = e.extra.get(extra::EDGES).is_some_and(|v| v == "round");
        out.push(self.sketch_pick(
            t,
            "frame-edges",
            tr!("inspector.sketch.edges"),
            &[
                tr!("inspector.sketch.edges_sharp"),
                tr!("inspector.sketch.edges_round"),
            ],
            round as usize,
            cx,
            |e, i| {
                e.style.corner_radius = None;
                if i == 1 {
                    e.extra.insert(extra::EDGES.into(), "round".into());
                } else {
                    e.extra.remove(extra::EDGES);
                }
            },
        ));
        out
    }
}
