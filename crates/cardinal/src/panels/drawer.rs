use crate::theme::tokens::{inset, optical};
use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, Styled};
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

pub const DRAWER_W: f32 = 280.0;

/// A panel of things to add to the diagram, opened from the tool rail beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawer {
    /// The saved pieces of diagram.
    Library,
    /// Service icons; system design and free diagrams only.
    Icons,
}

impl Drawer {
    /// Every drawer, in rail order.
    pub const ALL: [Drawer; 2] = [Drawer::Library, Drawer::Icons];

    pub fn label(self) -> &'static str {
        match self {
            Drawer::Library => tr!("side.library"),
            Drawer::Icons => tr!("side.icons"),
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Drawer::Library => IconName::Shapes,
            Drawer::Icons => IconName::Server,
        }
    }

    /// Whether the drawer is offered for diagrams of `kind`.
    pub fn fits(self, kind: DiagramKind) -> bool {
        match self {
            Drawer::Library => true,
            Drawer::Icons => crate::kinds::ui(kind).services != crate::kinds::Services::None,
        }
    }
}

impl Workspace {
    /// The drawer actually shown: the open one if it fits the active diagram kind.
    pub fn shown_drawer(&self) -> Option<Drawer> {
        let kind = self.doc()?.diagram.kind;
        self.drawer.filter(|d| d.fits(kind))
    }

    /// Opens `drawer`, or closes it when it is already open, panning every document by the change in width so
    /// diagrams stay put on screen.
    pub fn toggle_drawer(&mut self, drawer: Drawer, cx: &mut Context<Self>) {
        let before = self.shown_drawer().is_some();
        self.drawer = (self.drawer != Some(drawer)).then_some(drawer);
        if self.drawer == Some(Drawer::Library) {
            self.reload_library();
        }
        let after = self.shown_drawer().is_some();
        let shift = (after as i32 - before as i32) as f32 * DRAWER_W;
        for doc in &mut self.docs {
            doc.ox -= shift;
        }
        cx.notify();
    }

    /// The open drawer between the tool rail and the canvas, with its name and a close button on top.
    pub fn render_drawer(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> Option<AnyElement> {
        let drawer = self.shown_drawer()?;
        let body = match drawer {
            Drawer::Library => self.render_library(tokens, cx).into_any_element(),
            Drawer::Icons => self.render_icons(tokens, cx).into_any_element(),
        };
        let head = div()
            .h(px(36.0))
            .flex_none()
            .pl(px(inset::PANEL))
            .pr(px(inset::PANEL - optical::GLYPH_INSET))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .flex_1()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(drawer.label()),
            )
            .child(
                ui::icon_button(tokens, "drawer-close", IconName::Close, false)
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_drawer(drawer, cx))),
            );
        Some(
            div()
                .w(px(DRAWER_W))
                .flex_none()
                .h_full()
                .flex()
                .flex_col()
                .bg(tokens.panel)
                .border_r_1()
                .border_color(tokens.hairline)
                .child(head)
                .child(div().flex_1().min_h(px(0.0)).flex().flex_col().child(body))
                .into_any_element(),
        )
    }
}
