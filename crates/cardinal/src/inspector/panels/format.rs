use super::*;
use crate::theme::tokens::space;
use crate::ui;
use cardinal_i18n::tr;

use gpui::{div, px, AnyElement, Context, IntoElement, ParentElement, Styled};

use crate::canvas::format_bar::{
    align_buttons, clear_button, flag_buttons, size_buttons, swatches, HIGHLIGHTS, TEXT_COLORS,
};
use crate::theme::Tokens;
use crate::workspace::Workspace;

/// A line of controls in the field row beside its caption.
fn line(
    tokens: &Tokens,
    caption: &str,
    controls: impl IntoIterator<Item = AnyElement>,
) -> AnyElement {
    super::row(
        tokens,
        caption,
        div()
            .min_h(ui::height(ui::Control::Input))
            .flex()
            .items_center()
            .gap(px(space::TIGHT))
            .children(controls),
    )
}

impl Workspace {
    /// The formatting section under the name: style toggles, text and highlight colors, size and alignment.
    ///
    /// It formats the stretch selected in the name box, or the whole text when nothing there is selected.
    pub(super) fn section_format(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(look) = self.text_look(cx) else {
            return Vec::new();
        };
        let head = div()
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .child(crate::ui::section_label(tokens, tr!("inspector.format"))),
            )
            .when(look.stretch, |head| {
                head.child(
                    div()
                        .pt(px(space::LABEL))
                        .text_size(ui::text_size(ui::TextRole::Chip))
                        .text_color(tokens.text_muted)
                        .child(tr!("inspector.format_stretch")),
                )
            });
        let mut style = flag_buttons(tokens, "ifmt", &look, cx);
        style.push(clear_button(tokens, "ifmt", cx));
        let mut out = vec![
            head.into_any_element(),
            line(tokens, tr!("inspector.format_style"), style),
            line(
                tokens,
                tr!("inspector.format_color"),
                [swatches(
                    tokens,
                    "ifmt-c",
                    &TEXT_COLORS,
                    look.color,
                    false,
                    cx,
                )],
            ),
            line(
                tokens,
                tr!("inspector.format_highlight"),
                [swatches(tokens, "ifmt-h", &HIGHLIGHTS, None, true, cx)],
            ),
            line(
                tokens,
                tr!("inspector.format_size"),
                size_buttons(tokens, "ifmt", &look, cx),
            ),
        ];
        if look.alignable {
            out.push(line(
                tokens,
                tr!("inspector.format_align"),
                align_buttons(tokens, "ifmt", &look, cx),
            ));
        }
        out
    }
}
