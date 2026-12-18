use crate::theme::tokens::space;
use cardinal_core::{extra, Element};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, IntoElement, Styled};

use super::row;
use super::sketch::{dash_of, index_of, set_dash, set_width, width_of, STROKES, WIDTHS};
use crate::inspector::colors::swatch;
use crate::theme::Tokens;
use crate::workspace::Workspace;
use cardinal_core::extra::StrokeStyle;

impl Workspace {
    /// The frame of an image: a border in one of the quick colors or none, its width and dash while there is one, and
    /// sharp or round corners, each showing the value of `element`, the first selected element.
    pub(super) fn section_frame(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let current = element.style.border;
        let colors = std::iter::once(None).chain(STROKES.iter().copied().map(Some));
        let swatches = div()
            .flex()
            .gap(px(space::TIGHT))
            .children(colors.enumerate().map(|(i, c)| {
                swatch(
                    tokens,
                    format!("frame-{i}"),
                    c,
                    None,
                    c == current,
                    20.0,
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.restyle_each(cx, move |e| e.style.border = c);
                }))
            }))
            .into_any_element();
        let mut out = vec![
            crate::ui::section_label(tokens, tr!("inspector.frame")).into_any_element(),
            row(tokens, tr!("inspector.frame_border"), swatches),
        ];
        if current.is_some() {
            out.push(self.sketch_pick(
                tokens,
                "frame-width",
                tr!("inspector.sketch.width"),
                &[
                    tr!("inspector.sketch.width_thin"),
                    tr!("inspector.sketch.width_bold"),
                    tr!("inspector.sketch.width_extra"),
                ],
                index_of(&WIDTHS, &width_of(element), 1),
                cx,
                |e, i| set_width(e, WIDTHS[i]),
            ));
            out.push(self.sketch_pick(
                tokens,
                "frame-dash",
                tr!("inspector.sketch.dash"),
                &[
                    tr!("inspector.sketch.dash_solid"),
                    tr!("inspector.sketch.dash_dashed"),
                    tr!("inspector.sketch.dash_dotted"),
                ],
                index_of(&StrokeStyle::ALL, &dash_of(element), 0),
                cx,
                |e, i| set_dash(e, StrokeStyle::ALL[i]),
            ));
        }
        let round = extra::rounded(&element.extra);
        out.push(self.sketch_pick(
            tokens,
            "frame-edges",
            tr!("inspector.sketch.edges"),
            &[
                tr!("inspector.sketch.edges_sharp"),
                tr!("inspector.sketch.edges_round"),
            ],
            round as usize,
            cx,
            |element, i| {
                element.style.corner_radius = None;
                extra::set_rounded(&mut element.extra, i == 1);
            },
        ));
        out
    }
}
