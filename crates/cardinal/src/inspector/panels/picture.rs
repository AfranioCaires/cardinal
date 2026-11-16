use super::*;
use cardinal_i18n::tr;

use cardinal_core::Element;
use gpui::{AnyElement, Context, IntoElement};

use crate::theme::Tokens;
use crate::workspace::Workspace;

impl Workspace {
    /// The format of an image shape's image, with buttons replacing it and giving the shape its proportions back;
    /// empty for anything else.
    pub(super) fn section_picture(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(pic) = &element.picture else {
            return Vec::new();
        };
        let format = pic
            .mime()
            .trim_start_matches("image/")
            .trim_end_matches("+xml")
            .to_uppercase();
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap(px(6.0))
            .pb(px(6.0))
            .child(
                ui::button(
                    tokens,
                    "picture-replace",
                    tr!("inspector.picture_replace"),
                    ui::Kind::Quiet,
                )
                .on_click(cx.listener(|this, _, _, cx| this.replace_picture(cx))),
            )
            .child(
                ui::button(
                    tokens,
                    "picture-crop",
                    tr!("inspector.picture_crop"),
                    ui::Kind::Quiet,
                )
                .on_click(cx.listener(|this, _, _, cx| this.crop_selected(cx))),
            )
            .when(element.crop.is_some(), |b| {
                b.child(
                    ui::button(
                        tokens,
                        "picture-uncrop",
                        tr!("inspector.picture_uncrop"),
                        ui::Kind::Quiet,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.uncrop_selected(cx))),
                )
            })
            .child(
                ui::button(
                    tokens,
                    "picture-restore",
                    tr!("inspector.picture_restore"),
                    ui::Kind::Quiet,
                )
                .on_click(cx.listener(|this, _, _, cx| this.restore_picture_shape(cx))),
            );
        vec![
            row(tokens, tr!("inspector.picture"), muted(tokens, &format)),
            buttons.into_any_element(),
            muted(tokens, tr!("inspector.picture_hint"))
                .pb(px(6.0))
                .into_any_element(),
        ]
    }
}
