//! The vertical tool rail and the theme menu opened from its bottom button.
//!
//! The tools offered come from [`crate::tools::Tool::for_kind`], so each diagram kind gets its own rail.
use crate::workspace::*;
use cardinal_i18n::tr;

use cardinal_core::DiagramKind;
use gpui::{
    deferred, div, prelude::*, px, Context, IntoElement, MouseButton, ParentElement, SharedString,
    Styled,
};

use crate::theme::{Tokens, RAIL_W};
use crate::tools::Tool;

impl Workspace {
    /// Renders one button per tool of the active diagram kind, with the theme menu button at the bottom.
    pub(crate) fn render_rail(&mut self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = self
            .doc()
            .map(|d| d.diagram.kind)
            .unwrap_or(DiagramKind::Conceptual);
        let mut rail = div()
            .w(px(RAIL_W))
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(2.0))
            .pt(px(8.0))
            .bg(t.chrome)
            .border_r_1()
            .border_color(t.hairline);
        for (i, tool) in Tool::for_kind(kind).into_iter().enumerate() {
            if i == 2 || tool == Tool::Link || tool == Tool::Comment {
                rail = rail.child(div().w(px(20.0)).h(px(1.0)).my(px(4.0)).bg(t.hairline));
            }
            let active = self.tool == tool;
            let color = if active { t.accent_text } else { t.text_muted };
            let hov = t.hover;
            let label = format!("{}  {}", tool.label(), tool.key());
            rail = rail.child(
                div()
                    .id(SharedString::from(format!("tool-{i}")))
                    .size(px(32.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .when(active, |d| d.bg(t.accent_wash))
                    .when(!active, |d| d.hover(move |s| s.bg(hov)))
                    .tooltip(move |w, cx| {
                        gpui_component::tooltip::Tooltip::new(label.clone()).build(w, cx)
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_tool(tool, cx);
                        this.canvas_focus.focus(window, cx);
                    }))
                    .child(
                        gpui::canvas(
                            |_, _, _| {},
                            move |b, _, window, cx| {
                                crate::tools::paint_glyph(tool, b, color, window, cx)
                            },
                        )
                        .size(px(18.0)),
                    ),
            );
        }
        let open = self.rail_menu;
        let toggle = move |menu: RailMenu| {
            move |this: &mut Workspace,
                  _: &gpui::ClickEvent,
                  _: &mut gpui::Window,
                  cx: &mut Context<Workspace>| {
                if this.rail_menu == Some(menu) {
                    this.rail_menu = None;
                } else {
                    this.rail_menu = Some(menu);
                }
                cx.notify();
            }
        };
        let theme = crate::ui::icon_button(
            t,
            "rail-theme",
            gpui_kit_assets::IconName::Palette,
            open == Some(RailMenu::Theme),
        )
        .when(open != Some(RailMenu::Theme), |b| {
            b.tooltip(|w, cx| {
                gpui_component::tooltip::Tooltip::new(tr!("shell.rail_theme_tip")).build(w, cx)
            })
        })
        .on_click(cx.listener(toggle(RailMenu::Theme)));
        let menu = open.map(|_| self.theme_menu(&t, cx).into_any_element());
        rail.children(menu).child(div().flex_1()).child(
            div()
                .pb(px(10.0))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(theme)
                .child(
                    crate::ui::icon_button(
                        t,
                        "organize",
                        gpui_kit_assets::IconName::LayoutDashboard,
                        false,
                    )
                    .tooltip(|w, cx| {
                        gpui_component::tooltip::Tooltip::new(tr!("shell.organize_tip"))
                            .build(w, cx)
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.organize(cx);
                        this.canvas_focus.focus(window, cx);
                    })),
                ),
        )
    }
}

fn menu_row(
    t: &Tokens,
    id: impl Into<gpui::ElementId>,
    on: bool,
    lead: Option<gpui::AnyElement>,
    label: impl Into<SharedString>,
) -> gpui::Stateful<gpui::Div> {
    let hov = t.hover;
    div()
        .id(id)
        .h(px(28.0))
        .px(px(8.0))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.0))
        .rounded(px(4.0))
        .text_size(px(12.5))
        .text_color(t.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hov))
        .child(div().size(px(14.0)).flex_none().when(on, |d| {
            d.child(crate::ui::icon(
                gpui_kit_assets::IconName::Check,
                t.accent_text,
                14.0,
            ))
        }))
        .children(lead)
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
}

fn menu_heading(t: &Tokens, label: &'static str) -> gpui::Div {
    div()
        .px(px(8.0))
        .pt(px(6.0))
        .pb(px(2.0))
        .flex_none()
        .text_size(px(11.0))
        .text_color(t.text_muted)
        .child(label)
}

fn menu_box(t: &Tokens, bottom: f32) -> gpui::Div {
    div()
        .absolute()
        .left(px(RAIL_W + 6.0))
        .bottom(px(bottom))
        .w(px(190.0))
        .p(px(4.0))
        .flex()
        .flex_col()
        .rounded(px(6.0))
        .bg(t.raised)
        .border_1()
        .border_color(t.hairline)
        .shadow_md()
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

impl Workspace {
    fn theme_menu(&self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        use crate::themes::{Mode, FAMILIES};
        let look = self.theme.appearance.clone();
        let families = FAMILIES.iter().map(|f| {
            let id = f.id;
            let first = f.accents[0];
            let dot = if t.dark {
                first.dark.accent
            } else {
                first.light.accent
            };
            family_row(
                t,
                SharedString::from(format!("family-{id}")),
                id == look.family,
                f.neutrals(false).sheet,
                f.neutrals(true).sheet,
                gpui::rgb(dot),
                f.name,
            )
            .on_click(cx.listener(move |this, _, window, cx| this.set_family(id, window, cx)))
        });
        let hov = t.hover;
        let modes = Mode::ALL.into_iter().map(|m| {
            let on = m == look.mode;
            div()
                .id(SharedString::from(format!("mode-{}", m.id())))
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .text_size(px(12.0))
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(t.raised)
                        .text_color(t.text)
                        .border_1()
                        .border_color(t.hairline_strong)
                })
                .when(!on, |d| d.text_color(t.text_muted))
                .child(m.name())
                .on_click(cx.listener(move |this, _, window, cx| this.set_mode(m, window, cx)))
        });
        let current_bg = self.settings.background();
        let backgrounds = crate::io::Background::ALL.into_iter().map(|b| {
            let on = b == current_bg;
            div()
                .id(SharedString::from(format!("bg-{}", b.label())))
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .text_size(px(12.0))
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(t.raised)
                        .text_color(t.text)
                        .border_1()
                        .border_color(t.hairline_strong)
                })
                .when(!on, |d| d.text_color(t.text_muted))
                .child(b.short_label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings.set_background(b);
                    cx.notify();
                }))
        });
        let segment = || {
            div()
                .mx(px(8.0))
                .mt(px(2.0))
                .mb(px(6.0))
                .h(px(26.0))
                .p(px(2.0))
                .flex()
                .flex_none()
                .gap(px(2.0))
                .rounded(px(5.0))
                .bg(hov)
        };
        let fam = look.family();
        let current = look.accent_def();
        let dots = fam.accents.iter().map(|a| {
            let id = a.id;
            let name = a.label();
            let c = gpui::rgb(if t.dark {
                a.dark.accent
            } else {
                a.light.accent
            });
            let on = a.id == current.id;
            div()
                .id(SharedString::from(format!("accent-{id}")))
                .size(px(20.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(if on {
                    c
                } else {
                    gpui::transparent_black().into()
                })
                .cursor_pointer()
                .child(div().size(px(14.0)).rounded_full().bg(c))
                .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(name).build(w, cx))
                .on_click(cx.listener(move |this, _, window, cx| this.set_accent(id, window, cx)))
        });
        let rule = || div().h(px(1.0)).my(px(4.0)).flex_none().bg(t.hairline);
        deferred(
            menu_box(t, 40.0)
                .child(menu_heading(t, tr!("shell.theme")))
                .children(families)
                .child(rule())
                .child(menu_heading(t, tr!("shell.mode")))
                .child(segment().children(modes))
                .child(rule())
                .child(
                    div()
                        .px(px(8.0))
                        .pt(px(6.0))
                        .pb(px(2.0))
                        .flex()
                        .flex_none()
                        .justify_between()
                        .text_size(px(11.0))
                        .text_color(t.text_muted)
                        .child(tr!("shell.accent"))
                        .child(current.label()),
                )
                .child(
                    div()
                        .px(px(6.0))
                        .pt(px(4.0))
                        .pb(px(6.0))
                        .flex()
                        .flex_none()
                        .children(dots),
                )
                .child(rule())
                .child(menu_heading(t, tr!("shell.drawing_background")))
                .child(segment().children(backgrounds)),
        )
        .with_priority(1)
    }
}

fn family_row(
    t: &Tokens,
    id: impl Into<gpui::ElementId>,
    on: bool,
    light: gpui::Rgba,
    dark: gpui::Rgba,
    accent: gpui::Rgba,
    label: &'static str,
) -> gpui::Stateful<gpui::Div> {
    let swatch = div()
        .size(px(16.0))
        .flex_none()
        .relative()
        .rounded(px(3.0))
        .overflow_hidden()
        .border_1()
        .border_color(t.hairline_strong)
        .bg(light)
        .child(
            gpui::canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let mut p = gpui::PathBuilder::fill();
                    p.move_to(gpui::point(b.right(), b.top()));
                    p.line_to(gpui::point(b.right(), b.bottom()));
                    p.line_to(gpui::point(b.left(), b.bottom()));
                    p.close();
                    if let Ok(path) = p.build() {
                        window.paint_path(path, dark);
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(div().size(px(6.0)).rounded(px(3.0)).bg(accent)),
        );
    menu_row(t, id, on, Some(swatch.into_any_element()), label)
}
