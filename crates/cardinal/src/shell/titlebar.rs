//! The custom title bar: brand mark, document tabs with close buttons and the new-tab menu, built on gpui-component's
//! `TitleBar`, except on Windows, where the caption buttons are the system's own (see [`frame`]).
//!
//! The brand mark is painted as a path (a crow's foot) rather than loaded as an image, so it follows the theme colors.
#[cfg(windows)]
use crate::theme::tokens::SPACE_12;
use crate::theme::tokens::{SPACE_10, SPACE_2, SPACE_4, SPACE_6, SPACE_8};
use crate::ui::Face as _;
use crate::workspace::*;
use cardinal_i18n::tr;

use gpui::{
    div, prelude::*, px, AnyElement, Context, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, Window,
};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
#[cfg(not(windows))]
use gpui_component::TitleBar;
use gpui_kit_assets::IconName;

use crate::paper::PaperFormat;
use crate::theme::Tokens;
use crate::ui::{self, Kind};

/// Paints the brand mark `h` pixels tall; the width follows from the 45-unit design height.
pub(crate) fn brand_mark_sized(tokens: &Tokens, h: f32) -> gpui::Canvas<()> {
    let (ink, acc) = (tokens.text, tokens.accent);
    let scale = h / 45.0;
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
            let at =
                |a: f32, c: f32| gpui::point(px(x + (a - 3.5) * scale), px(y + (c - 9.5) * scale));
            let w = 5.0 * scale;
            let line = |segs: &[((f32, f32), (f32, f32))],
                        color: gpui::Rgba,
                        window: &mut gpui::Window| {
                let mut pen = gpui::PathBuilder::stroke(px(w));
                for &((from_x, from_y), (to_x, to_y)) in segs {
                    pen.move_to(at(from_x, from_y));
                    pen.line_to(at(to_x, to_y));
                }
                if let Ok(path) = pen.build() {
                    window.paint_path(path, color);
                }
                let mut path_builder = gpui::PathBuilder::fill();
                for &(end_x, end_y) in segs.iter().flat_map(|(m, n)| [m, n]) {
                    let point = at(end_x, end_y);
                    path_builder.move_to(gpui::point(point.x + px(w / 2.0), point.y));
                    path_builder.arc_to(
                        gpui::point(px(w / 2.0), px(w / 2.0)),
                        px(0.0),
                        false,
                        true,
                        gpui::point(point.x - px(w / 2.0), point.y),
                    );
                    path_builder.arc_to(
                        gpui::point(px(w / 2.0), px(w / 2.0)),
                        px(0.0),
                        false,
                        true,
                        gpui::point(point.x + px(w / 2.0), point.y),
                    );
                    path_builder.close();
                }
                if let Ok(path) = path_builder.build() {
                    window.paint_path(path, color);
                }
            };
            line(
                &[
                    ((6.0, 32.0), (34.0, 32.0)),
                    ((34.0, 32.0), (58.0, 12.0)),
                    ((34.0, 32.0), (58.0, 32.0)),
                    ((34.0, 32.0), (58.0, 52.0)),
                ],
                ink,
                window,
            );
            line(&[((20.0, 22.0), (20.0, 42.0))], acc, window);
        },
    )
    .w(px(h * 57.0 / 45.0))
    .h(px(h))
}

/// The brand mark at title-bar size.
pub(crate) fn brand_mark(tokens: &Tokens) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .child(brand_mark_sized(tokens, 13.0))
}

/// Widest the name of the workspace gets before it is cut.
const SPACE_NAME_W: f32 = 130.0;
/// Narrowest a tab gets when many are open, enough to read a title; past that the strip scrolls.
const MIN_TAB: f32 = 128.0;
/// Width of the fade that shows the tab strip has more tabs past an edge.
const TAB_FADE: f32 = 16.0;
/// Frames the strip waits for a new active tab to scroll into view before it stops trying to align.
const TAB_SNAP_FRAMES: u8 = 6;

impl Workspace {
    /// Renders the title bar: the brand mark, the workspace, one tab per open project and the actions.
    ///
    /// Tabs shrink to share the width, as in browsers, down to [`MIN_TAB`]; past that the strip scrolls sideways.
    /// A tab can be dragged to reorder it or out of the window to move the project. While a window is dragged over
    /// this one the strip lights up as the place it would join. During the first-run setup only the brand mark and
    /// the window buttons are shown, so nothing leads out of the setup.
    pub(crate) fn render_titlebar(
        &mut self,
        tokens: &Tokens,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.onboarding.is_some() {
            return frame(
                tokens,
                window,
                vec![div()
                    .h_full()
                    .px(px(SPACE_4))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_8))
                    .child(brand_mark(tokens))
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .text_color(tokens.text_muted)
                            .child(tr!("onboarding.window")),
                    )
                    .into_any_element()],
            );
        }
        let tabs = self.render_tabs(tokens, cx);
        let editing = self.editor_shown();
        let primary = self.primary_label().filter(|_| editing);
        let title = div()
            .flex()
            .items_center()
            .gap(px(SPACE_10))
            .h_full()
            .flex_1()
            .w(px(0.0))
            .min_w(px(0.0))
            .overflow_hidden()
            .child(
                ui::plain_button("brand")
                    .h(ui::height(ui::Control::Button))
                    .px(px(SPACE_4))
                    .flex()
                    .items_center()
                    .rounded(ui::radius(ui::Component::ListRow))
                    .occlude()
                    .when(self.app_menu.is_none(), |d| {
                        d.tooltip(tr!("shell.menu_tip"))
                    })
                    .when(self.app_menu.is_some(), |d| d.bg(tokens.hover))
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_app_menu(window, cx)))
                    .child(brand_mark(tokens)),
            )
            .child(self.render_space_button(tokens, self.docs.is_empty(), cx))
            .child(tabs);
        let actions = div()
            .id("titlebar-actions")
            .occlude()
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(SPACE_6))
            .pr(px(SPACE_8))
            .child(
                ui::plain_button("palette-btn")
                    .h(ui::height(ui::Control::Button))
                    .px(px(SPACE_8))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_8))
                    .rounded(ui::radius(ui::Component::ListRow))
                    .border_1()
                    .border_color(tokens.hairline)
                    .bg(tokens.panel)
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx)))
                    .child(ui::icon_sized(
                        IconName::Search,
                        tokens.text_muted,
                        ui::Region::TitleBar,
                    ))
                    .child(tr!("shell.commands"))
                    .child(ui::kbd(tokens, "Ctrl K")),
            )
            .when(self.docs.is_empty(), |d| {
                d.child(
                    ui::region_icon_button(
                        tokens,
                        ui::Region::TitleBar,
                        "theme",
                        if self.theme.tokens.dark {
                            IconName::Sun
                        } else {
                            IconName::Moon
                        },
                        false,
                    )
                    .tooltip(tr!("shell.toggle_theme_tip"))
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_theme(window, cx))),
                )
            })
            .when(editing && self.paper_is_open(), |d| {
                let workspace = cx.entity().downgrade();
                d.child(
                    ui::button(
                        tokens,
                        "paper-export",
                        tr!("paper.export.label"),
                        Kind::Quiet,
                    )
                    .dropdown_menu(move |menu, _, _| {
                        let formats = [
                            (tr!("paper.export.pdf"), None),
                            (tr!("paper.export.word"), Some(PaperFormat::Word)),
                            (tr!("paper.export.html"), Some(PaperFormat::Html)),
                            (tr!("paper.export.markdown"), Some(PaperFormat::Markdown)),
                        ];
                        formats.into_iter().fold(menu, |menu, (label, format)| {
                            let workspace = workspace.clone();
                            menu.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
                                let Some(workspace) = workspace.upgrade() else {
                                    return;
                                };
                                workspace.update(cx, |this, cx| match format {
                                    Some(format) => this.export_paper(format, cx),
                                    None => this.export_paper_pdf(window, cx),
                                });
                            }))
                        })
                    }),
                )
                .child(
                    ui::button(
                        tokens,
                        "paper-pdf",
                        tr!("paper.export.generate_pdf"),
                        Kind::Primary,
                    )
                    .loading(self.paper_pdf_running())
                    .on_click(cx.listener(|this, _, window, cx| this.export_paper_pdf(window, cx))),
                )
            })
            .when(editing && self.slides_open(), |d| {
                let workspace = cx.entity().downgrade();
                d.child(
                    ui::button(
                        tokens,
                        "slides-export",
                        tr!("paper.export.label"),
                        Kind::Quiet,
                    )
                    .loading(self.slides_exporting())
                    .dropdown_menu(move |menu, _, _| {
                        [
                            (tr!("paper.export.pdf"), crate::slides::SlidesFormat::Pdf),
                            (
                                tr!("slides.export.powerpoint"),
                                crate::slides::SlidesFormat::PowerPoint,
                            ),
                        ]
                        .into_iter()
                        .fold(menu, |menu, (label, format)| {
                            let workspace = workspace.clone();
                            menu.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                                if let Some(workspace) = workspace.upgrade() {
                                    workspace.update(cx, |this, cx| this.export_slides(format, cx));
                                }
                            }))
                        })
                    }),
                )
                .child(
                    ui::button_with(tokens, "slides-present", Kind::Primary, |button| {
                        button.icon_caption(IconName::Play, tr!("slides.present.label"))
                    })
                    .on_click(cx.listener(
                        |this, event: &gpui::ClickEvent, window, cx| {
                            let at = gpui::point(event.position().x - px(160.0), px(38.0));
                            this.toggle_menu_at(
                                crate::shell::appmenu::Which::Present,
                                at,
                                window,
                                cx,
                            )
                        },
                    )),
                )
            })
            .when_some(primary, |d, label| {
                d.child(
                    ui::button(tokens, "primary", label, Kind::Primary)
                        .child(ui::kbd(
                            &Tokens {
                                text_muted: tokens.on_primary,
                                ..*tokens
                            },
                            "Ctrl ↵",
                        ))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.primary_action(window, cx)),
                        ),
                )
            });
        frame(
            tokens,
            window,
            vec![title.into_any_element(), actions.into_any_element()],
        )
    }

    /// The strip of tabs, one per open project, the start screen's tab while it shows, and the new-tab button.
    fn render_tabs(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = self.merge_hint;
        let mut strip = div()
            .id("tab-strip")
            .flex()
            .items_center()
            .h(px(30.0))
            .px(px(SPACE_2))
            .gap(px(SPACE_2))
            .min_w(px(0.0))
            .flex_shrink(1.0)
            .rounded(ui::radius(ui::Component::ListRow))
            .border_1()
            .border_color(gpui::transparent_black())
            .when(hint, |d| {
                d.bg(tokens.accent_wash).border_color(tokens.accent)
            })
            .track_scroll(&self.tab_scroll.0)
            .overflow_x_scroll();
        if self.tab_scroll.1 != self.active {
            self.tab_scroll.1 = self.active;
            if let Some(i) = self.active {
                self.tab_scroll.0.scroll_to_item(i);
                self.tab_snap = TAB_SNAP_FRAMES;
                self.tab_pad = 0.0;
                Self::draw_again(cx);
            }
        } else if self.tab_snap > 0 {
            self.snap_tab_strip(cx);
        }
        let ws = cx.entity().downgrade();
        let me = cx.entity_id();
        for (i, document) in self.docs.iter().enumerate() {
            let active = self.active == Some(i) && !self.home_tab;
            let hov = tokens.hover;
            let tag = (crate::kinds::ui(document.diagram.kind).chip)();
            let (ws, title, tokens, accent) =
                (ws.clone(), document.title(), *tokens, tokens.accent);
            let x_cell = self.project_x.clone();
            strip = strip.child(
                div()
                    .id(SharedString::from(format!("tab-{}", document.id)))
                    .group("tab")
                    .relative()
                    .h(ui::height(ui::Control::Tab))
                    .pl(px(SPACE_10))
                    .pr(px(SPACE_4))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_6))
                    .rounded(ui::radius(ui::Component::ListRow))
                    .max_w(px(220.0))
                    .min_w(px(MIN_TAB))
                    .flex_shrink(1.0)
                    .overflow_hidden()
                    .cursor_pointer()
                    .occlude()
                    .when(active, |s| {
                        s.bg(tokens.panel).border_1().border_color(tokens.hairline)
                    })
                    .when(!active, |s| s.hover(move |s| s.bg(hov)))
                    .tooltip({
                        let title = document.title();
                        move |w, cx| {
                            gpui_component::tooltip::Tooltip::new(title.clone()).build(w, cx)
                        }
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.activate(Some(i), cx);
                    }))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                            this.activate(Some(i), cx);
                            this.open_tab_actions_menu(event.position, window, cx);
                        }),
                    )
                    .on_mouse_up(
                        gpui::MouseButton::Middle,
                        cx.listener(move |this, _, window, cx| this.close_tab(i, window, cx)),
                    )
                    .on_drag(
                        crate::workspace::tabs::TabDrag {
                            from: me,
                            doc: document.id,
                        },
                        move |drag, _, _, cx| {
                            let doc = drag.doc;
                            if let Some(ws) = ws.upgrade() {
                                ws.update(cx, |w, _| w.tab_drag = Some(doc));
                            }
                            crate::workspace::tabs::ghost(tag, title.clone(), tokens, cx)
                        },
                    )
                    .drag_over::<crate::workspace::tabs::TabDrag>(move |s, _, _, _| {
                        s.border_l_2().border_color(accent)
                    })
                    .on_drop(cx.listener(
                        move |this, drag: &crate::workspace::tabs::TabDrag, _, cx| {
                            this.tab_drop_on(drag, i, cx)
                        },
                    ))
                    .when(active, |d| {
                        d.child(
                            gpui::canvas(
                                |_, _, _| {},
                                move |bounds, _, _, _| x_cell.set(f32::from(bounds.origin.x)),
                            )
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full(),
                        )
                    })
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Chip))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if active {
                                tokens.accent_text
                            } else {
                                tokens.text_muted
                            })
                            .flex_none()
                            .child(tag),
                    )
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .text_color(if active {
                                tokens.text
                            } else {
                                tokens.text_muted
                            })
                            .flex_1()
                            .min_w(px(0.0))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(SharedString::from(document.title())),
                    )
                    .child(
                        ui::plain_button(SharedString::from(format!("close-{}", document.id)))
                            .size(ui::height(ui::Control::Target))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(ui::radius(ui::Component::Chip))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.close_tab(i, window, cx);
                            }))
                            .child(if document.dirty {
                                div()
                                    .size(px(7.0))
                                    .rounded(ui::radius(ui::Component::Chip))
                                    .bg(tokens.text_muted)
                                    .into_any_element()
                            } else {
                                ui::icon_sized(
                                    IconName::X,
                                    tokens.text_muted,
                                    ui::Region::Indicator,
                                )
                                .into_any_element()
                            }),
                    ),
            );
        }
        if self.home_tab && !self.docs.is_empty() {
            strip = strip.child(
                div()
                    .id("tab-home")
                    .h(ui::height(ui::Control::Tab))
                    .pl(px(SPACE_10))
                    .pr(px(SPACE_4))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_6))
                    .rounded(ui::radius(ui::Component::ListRow))
                    .min_w(px(MIN_TAB))
                    .flex_none()
                    .occlude()
                    .bg(tokens.panel)
                    .border_1()
                    .border_color(tokens.hairline)
                    .child(ui::icon_sized(
                        IconName::House,
                        tokens.accent_text,
                        ui::Region::TitleBar,
                    ))
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .text_color(tokens.text)
                            .whitespace_nowrap()
                            .child(tr!("shell.home_tab")),
                    )
                    .child(
                        ui::plain_button("close-home")
                            .size(ui::height(ui::Control::Target))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(ui::radius(ui::Component::Chip))
                            .on_click(cx.listener(|this, _, _, cx| {
                                cx.stop_propagation();
                                this.home_tab = false;
                                cx.notify();
                            }))
                            .child(ui::icon_sized(
                                IconName::X,
                                tokens.text_muted,
                                ui::Region::Indicator,
                            )),
                    ),
            );
        }
        let strip = strip.when(self.tab_pad > 0.5, |d| {
            d.child(div().w(px(self.tab_pad)).h_full().flex_none())
        });
        let strip = strip.when(hint, |d| {
            d.child(
                div()
                    .w(px(2.0))
                    .h(ui::height(ui::Control::Chip))
                    .flex_none()
                    .rounded(ui::radius(ui::Component::Chip))
                    .bg(tokens.accent),
            )
        });
        let scrolled = -f32::from(self.tab_scroll.0.offset().x);
        let room = f32::from(self.tab_scroll.0.max_offset().x);
        let fade = |left: bool| {
            let clear = gpui::Rgba {
                a: 0.0,
                ..tokens.chrome
            };
            let (from, to) = if left {
                (tokens.chrome, clear)
            } else {
                (clear, tokens.chrome)
            };
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(TAB_FADE))
                .when(left, |d| d.left_0())
                .when(!left, |d| d.right_0())
                .bg(gpui::linear_gradient(
                    90.0,
                    gpui::linear_color_stop(from, 0.0),
                    gpui::linear_color_stop(to, 1.0),
                ))
        };
        let strip = div()
            .relative()
            .flex()
            .min_w(px(0.0))
            .flex_shrink(1.0)
            .child(strip)
            .when(scrolled > 0.5, |d| d.child(fade(true)))
            .when(room - scrolled > 0.5, |d| d.child(fade(false)));
        div()
            .flex()
            .items_center()
            .gap(px(SPACE_2))
            .min_w(px(0.0))
            .child(strip)
            .child(
                ui::icon_button(tokens, "new-tab", IconName::Plus, false)
                    .flex_none()
                    .occlude()
                    .when(self.app_menu.is_none(), |b| {
                        b.tooltip(tr!("shell.new_tab_tip"))
                    })
                    // Like a browser's new tab: the start screen, where every kind and template is.
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.app_menu = None;
                        this.gallery_open = false;
                        this.home_tab = true;
                        cx.notify();
                    })),
            )
    }

    /// Asks for another frame from outside the one being drawn, which a `notify` made while rendering does not do.
    fn draw_again(cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            if let Some(this) = this.upgrade() {
                this.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
    }

    /// Once the active tab is in view (a handle's item bounds are laid out without the scroll offset), moves the strip so that no tab at the left edge stays cut: it scrolls the cut tab
    /// out of view, or back into it when the active tab would leave.
    fn snap_tab_strip(&mut self, cx: &mut Context<Self>) {
        let handle = &self.tab_scroll.0;
        let view = handle.bounds();
        let Some(active) = self
            .active
            .and_then(|i| handle.bounds_for_item(i))
            .filter(|_| f32::from(view.size.width) > 0.0)
        else {
            self.tab_snap -= 1;
            Self::draw_again(cx);
            return;
        };
        let scrolled = f32::from(handle.offset().x);
        let (left, right) = (f32::from(view.left()), f32::from(view.right()));
        let (active_left, active_right) = (
            f32::from(active.left()) + scrolled,
            f32::from(active.right()) + scrolled,
        );
        if active_left < left - 0.5 || active_right > right + 0.5 {
            self.tab_snap -= 1;
            Self::draw_again(cx);
            return;
        }
        self.tab_snap -= 1;
        let cut = (0..self.docs.len())
            .filter_map(|i| handle.bounds_for_item(i))
            .map(|b| {
                (
                    f32::from(b.left()) + scrolled,
                    f32::from(b.right()) + scrolled,
                )
            })
            .find(|&(tab_left, tab_right)| tab_left < left - 0.5 && tab_right > left + 0.5);
        let Some((tab_left, tab_right)) = cut else {
            self.tab_snap = 0;
            return;
        };
        let hide = tab_right + SPACE_2 - (left + SPACE_4);
        let show = tab_left - (left + SPACE_4);
        let offset = handle.offset();
        let max = f32::from(handle.max_offset().x);
        let room = max + f32::from(offset.x);
        let shift = if hide <= room + 0.5 && active_left - hide >= left {
            hide
        } else if active_right - show <= right {
            show
        } else {
            if active_left - hide >= left {
                self.tab_pad += hide - room;
                Self::draw_again(cx);
            }
            return;
        };
        let x = (f32::from(offset.x) - shift).clamp(-max, 0.0);
        handle.set_offset(gpui::point(px(x), offset.y));
        self.tab_snap = 0;
        Self::draw_again(cx);
    }

    /// The workspace name with a chevron; it opens the menu that switches workspaces, and a right click opens the
    /// actions on the current one. Next to a project name it is the muted first part of the path.
    fn render_space_button(
        &self,
        tokens: &Tokens,
        alone: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let open = self.app_menu.as_ref().is_some_and(|menu| {
            matches!(
                menu.which,
                crate::shell::appmenu::Which::Space | crate::shell::appmenu::Which::SpaceActions
            )
        });
        ui::plain_button("space-button")
            .h(ui::height(ui::Control::Button))
            .pl(px(SPACE_8))
            .pr(px(SPACE_4))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(SPACE_4))
            .rounded(ui::radius(ui::Component::ListRow))
            .occlude()
            .when(self.app_menu.is_none(), |d| {
                d.tooltip(tr!("shell.space_tip"))
            })
            .when(open, |d| d.bg(tokens.hover))
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                    this.open_space_actions_menu(event.position, window, cx);
                }),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.toggle_menu(crate::shell::appmenu::Which::Space, 44.0, window, cx)
            }))
            .child(
                div()
                    .max_w(px(SPACE_NAME_W))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .when(alone, |d| d.font_weight(FontWeight::MEDIUM))
                    .when(!alone, |d| d.text_color(tokens.text_muted))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(SharedString::from(self.settings.space_name.clone())),
            )
            .child(ui::icon_sized(
                IconName::ChevronDown,
                tokens.text_muted,
                ui::Region::Indicator,
            ))
    }
}

/// The title bar around `content`, which the system drags like its own caption.
#[cfg(not(windows))]
fn frame(tokens: &Tokens, _window: &Window, content: Vec<AnyElement>) -> AnyElement {
    TitleBar::new()
        .bg(tokens.chrome)
        .border_color(tokens.hairline)
        .children(content)
        .into_any_element()
}

/// The title bar around `content` on Windows: a caption the system drags, double-clicks and snaps like its own, and
/// the minimize, maximize and close buttons with the system's width, glyph font and colors, which the system
/// hit-tests as its own buttons (snap layouts included).
#[cfg(windows)]
fn frame(tokens: &Tokens, window: &Window, content: Vec<AnyElement>) -> AnyElement {
    use gpui::{MouseButton, WindowControlArea};
    /// The glyphs of the Windows caption buttons in Segoe Fluent Icons and Segoe MDL2 Assets.
    const MINIMIZE: &str = "\u{e921}";
    const MAXIMIZE: &str = "\u{e922}";
    const RESTORE: &str = "\u{e923}";
    const CLOSE: &str = "\u{e8bb}";
    let font = gpui::Font {
        fallbacks: Some(gpui::FontFallbacks::from_fonts(vec![
            "Segoe MDL2 Assets".into()
        ])),
        ..gpui::font("Segoe Fluent Icons")
    };
    let glyph = if window.is_window_active() {
        tokens.text
    } else {
        tokens.text_faint
    };
    let button = |id: &'static str, area: WindowControlArea, text: &'static str| {
        div()
            .id(id)
            .w(px(46.0))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .font(font.clone())
            .text_size(ui::text_size(ui::TextRole::Chip))
            .text_color(glyph)
            .window_control_area(area)
            .child(text)
    };
    let maximize = if window.is_maximized() {
        RESTORE
    } else {
        MAXIMIZE
    };
    // The close button turns the system's caption red (Windows 11 TitleBar, CloseButtonBackgroundPointerOver).
    let close_red: gpui::Hsla = gpui::rgb(0xc42b1c).into();
    div()
        .flex_none()
        .h(px(34.0))
        .flex()
        .items_center()
        .bg(tokens.chrome)
        .border_b_1()
        .border_color(tokens.hairline)
        .child(
            div()
                .id("title-caption")
                .h_full()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .items_center()
                .justify_between()
                .pl(px(SPACE_12))
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(MouseButton::Left, |event, window, cx| {
                    if event.click_count == 2 && !window.default_prevented() {
                        crate::workspace::window_move::toggle_maximized(window);
                        cx.stop_propagation();
                    }
                })
                .children(content),
        )
        .child(
            button("caption-minimize", WindowControlArea::Min, MINIMIZE)
                .hover(|style| style.bg(tokens.hover))
                .active(|style| style.bg(tokens.pressed)),
        )
        .child(
            button("caption-maximize", WindowControlArea::Max, maximize)
                .hover(|style| style.bg(tokens.hover))
                .active(|style| style.bg(tokens.pressed)),
        )
        .child(
            button("caption-close", WindowControlArea::Close, CLOSE)
                .hover(|style| style.bg(close_red).text_color(gpui::white()))
                .active(|style| style.bg(close_red.opacity(0.9)).text_color(gpui::white())),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use crate::shell::modal::tests::{settle, window};
    use crate::templates::Template;
    use gpui::TestAppContext;

    #[gpui::test]
    fn a_scrolled_tab_strip_rests_on_a_tab_boundary(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        cx.simulate_resize(gpui::size(gpui::px(1360.0), gpui::px(840.0)));
        cx.update(|_, cx| {
            workspace.update(cx, |this, cx| {
                for template in Template::ALL.into_iter().take(8) {
                    this.open_template(template, cx);
                }
            })
        });
        for _ in 0..12 {
            settle(cx);
        }
        let (view_left, edges) = cx.update(|_, cx| {
            let this = workspace.read(cx);
            let handle = &this.tab_scroll.0;
            let shift = f32::from(handle.offset().x);
            let edges: Vec<(f32, f32)> = (0..this.docs.len())
                .filter_map(|i| handle.bounds_for_item(i))
                .map(|b| (f32::from(b.left()) + shift, f32::from(b.right()) + shift))
                .collect();
            (f32::from(handle.bounds().left()), edges)
        });
        let overflow = cx.update(|_, cx| f32::from(workspace.read(cx).tab_scroll.0.max_offset().x));
        assert!(
            overflow > 0.0,
            "the tabs fit, so there is nothing to scroll: {edges:?} in {:?}",
            cx.update(|_, cx| workspace.read(cx).tab_scroll.0.bounds())
        );
        let cut = edges
            .iter()
            .any(|&(left, right)| left < view_left - 0.5 && right > view_left + 6.0);
        assert!(!cut, "a tab is cut at the left edge {view_left}: {edges:?}");
    }
}
