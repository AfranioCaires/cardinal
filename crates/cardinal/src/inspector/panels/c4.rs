use super::*;
use cardinal_i18n::tr;

use cardinal_core::c4::{kind_of, level_below};
use cardinal_core::shapes::C4;
use cardinal_core::Element;
use gpui::{AnyElement, Context, IntoElement};

use crate::theme::Tokens;
use crate::workspace::Workspace;

impl Workspace {
    /// The technology box of a C4 system, container or component, a reminder of how its text is read, and a
    /// button opening the level below for systems and containers; empty for anything else.
    pub(super) fn section_c4(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(k) = kind_of(element) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if !matches!(k, C4::Person | C4::Boundary) {
            out.push(row(tokens, tr!("inspector.c4_tech"), self.input(Key::Tech)));
        }
        out.push(
            muted(tokens, tr!("inspector.c4_text_hint"))
                .pb(px(6.0))
                .into_any_element(),
        );
        if let Some(level) = level_below(k) {
            let id = element.id;
            out.push(
                ui::button(
                    tokens,
                    "c4-zoom",
                    tr!("inspector.c4_zoom", level = level),
                    ui::Kind::Quiet,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.drill_down(id, cx);
                }))
                .into_any_element(),
            );
        }
        out
    }
}
