//! The custom title bar: brand mark, document tabs with close buttons and the new-tab menu, built on gpui-component's
//! `TitleBar`, except on Windows, where the caption buttons are the system's own (see [`frame`]).
//!
//! The brand mark is painted as a path (a crow's foot) rather than loaded as an image, so it follows the theme colors.
use crate::theme::tokens::{inset, optical, space};
use crate::ui::Face as _;
use crate::workspace::tabs::Tab;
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
use crate::ui::{self, Kind, TextRoleExt as _};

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
/// Width of the commands field: room for its hint and the key chips, like a search field of a toolbar.
const COMMANDS_W: f32 = 176.0;
/// Narrowest a tab gets when many are open, enough to read a title; past that the strip scrolls.
const MIN_TAB: f32 = 128.0;
/// Width of the fade that shows the tab strip has more tabs past an edge.
const TAB_FADE: f32 = 16.0;

/// The close button at the end of a tab, the size of a chip so the cross sits close to the title. It has no padding,
/// since the button's own would leave the cross a sliver of its width.
fn tab_close(id: impl Into<gpui::ElementId>) -> gpui_component::button::Button {
    ui::plain_button(id)
        .size(ui::height(ui::Control::Chip))
        .p_0()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(ui::radius(ui::Component::Chip))
}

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
                    .px(px(inset::ICON))
                    .flex()
                    .items_center()
                    .gap(px(space::RELATED))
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
            .gap(px(space::ROWS))
            .h_full()
            .flex_1()
            .w(px(0.0))
            .min_w(px(0.0))
            .overflow_hidden()
            .child(
                ui::plain_button("brand")
                    .h(ui::height(ui::Control::Bar))
                    .px(px(inset::ICON))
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
            // The search field and the document's own actions are two groups.
            .gap(px(space::GROUPS))
            .pr(px(inset::BUTTON))
            .child(
                // Drawn as the book's search field (`.fi`), since it opens a search: the field's border, fill and
                // type, and the shortcut as the field's trailing mono hint (`.fi .u`) rather than key chips.
                ui::control(
                    "palette-btn",
                    ui::ButtonVariant::Secondary,
                    ui::ButtonSize::Bar,
                )
                .w(px(COMMANDS_W))
                .pr(px(inset::CONTROL))
                .flex()
                .items_center()
                .gap(px(space::INSIDE))
                .rounded(ui::radius(ui::Component::Control))
                .border_color(tokens.hairline_strong)
                .bg(tokens.panel)
                .font_weight(FontWeight::NORMAL)
                .text_color(tokens.text_muted)
                .on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx)))
                .child(ui::icon_sized(
                    IconName::Search,
                    tokens.text_muted,
                    ui::Region::Field,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .child(tr!("shell.commands")),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(optical::KEY_GAP))
                        .text_role(ui::TextRole::Chip)
                        .text_color(tokens.text_muted)
                        .children(
                            crate::workspace::actions::hint(&crate::commands::Cmd::Palette)
                                .split_whitespace()
                                .map(|key| SharedString::from(key.to_string())),
                        ),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::RELATED))
                    .when(editing && self.paper_is_open(), |d| {
                        let workspace = cx.entity().downgrade();
                        d.child(
                            ui::bar_button("paper-export", tr!("paper.export.label"), Kind::Quiet)
                                .dropdown_menu(move |menu, _, _| {
                                    let formats = [
                                        (tr!("paper.export.pdf"), None),
                                        (tr!("paper.export.word"), Some(PaperFormat::Word)),
                                        (tr!("paper.export.html"), Some(PaperFormat::Html)),
                                        (tr!("paper.export.markdown"), Some(PaperFormat::Markdown)),
                                    ];
                                    formats.into_iter().fold(menu, |menu, (label, format)| {
                                        let workspace = workspace.clone();
                                        menu.item(PopupMenuItem::new(label).on_click(
                                            move |_, window, cx| {
                                                let Some(workspace) = workspace.upgrade() else {
                                                    return;
                                                };
                                                workspace.update(cx, |this, cx| match format {
                                                    Some(format) => this.export_paper(format, cx),
                                                    None => this.export_paper_pdf(window, cx),
                                                });
                                            },
                                        ))
                                    })
                                }),
                        )
                        .child(
                            ui::bar_button(
                                "paper-pdf",
                                tr!("paper.export.generate_pdf"),
                                Kind::Primary,
                            )
                            .loading(self.paper_pdf_running())
                            .on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.export_paper_pdf(window, cx)
                                }),
                            ),
                        )
                    })
                    .when(editing && self.slides_open(), |d| {
                        let workspace = cx.entity().downgrade();
                        d.child(
                            ui::bar_button("slides-export", tr!("paper.export.label"), Kind::Quiet)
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
                                    .fold(
                                        menu,
                                        |menu, (label, format)| {
                                            let workspace = workspace.clone();
                                            menu.item(PopupMenuItem::new(label).on_click(
                                                move |_, _, cx| {
                                                    if let Some(workspace) = workspace.upgrade() {
                                                        workspace.update(cx, |this, cx| {
                                                            this.export_slides(format, cx)
                                                        });
                                                    }
                                                },
                                            ))
                                        },
                                    )
                                }),
                        )
                        .child(
                            ui::bar_button_with("slides-present", Kind::Primary, |button| {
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
                            ui::bar_button("primary", label, Kind::Primary)
                                .tooltip(crate::workspace::actions::hint(
                                    &crate::commands::Cmd::Primary,
                                ))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.primary_action(window, cx)
                                })),
                        )
                    }),
            );
        frame(
            tokens,
            window,
            vec![title.into_any_element(), actions.into_any_element()],
        )
    }

    /// Start screen tab `home` at place `at` of the strip: drawn as the active tab while it shows, and dragged like
    /// the others.
    fn home_tab_element(
        &self,
        tokens: &Tokens,
        home: u64,
        at: usize,
        draggable: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let shown = self.home == Some(home);
        let hov = tokens.hover;
        let color = if shown {
            tokens.text
        } else {
            tokens.text_muted
        };
        let (ws, me, tokens, edges) = (
            cx.entity().downgrade(),
            cx.entity_id(),
            *tokens,
            self.tab_edges.clone(),
        );
        div()
            .id(SharedString::from(format!("tab-home-{home}")))
            .debug_selector(move || format!("tab-at-{at}"))
            .relative()
            .h(ui::height(ui::Control::Tab))
            .pl(px(inset::CONTROL))
            .pr(px(inset::ICON))
            .flex()
            .items_center()
            .gap(px(space::INSIDE))
            .rounded(ui::radius(ui::Component::ListRow))
            .flex_none()
            .cursor_pointer()
            .occlude()
            .when(shown, |s| s.bg(tokens.selected))
            .when(!shown, |s| {
                s.hover_transition(ui::hover_fade())
                    .hover(move |s| s.bg(hov))
            })
            .on_click(cx.listener(move |this, _, _, cx| this.open_home(home, cx)))
            .on_mouse_up(
                gpui::MouseButton::Middle,
                cx.listener(move |this, _, _, cx| this.close_home(home, cx)),
            )
            .when(draggable, |d| {
                d.on_drag(
                    crate::workspace::tabs::TabDrag {
                        from: me,
                        tab: Tab::Home(home),
                    },
                    move |_, _, _, cx| {
                        if let Some(ws) = ws.upgrade() {
                            ws.update(cx, |w, cx| {
                                w.tab_drag = Some(Tab::Home(home));
                                cx.notify();
                            });
                        }
                        crate::workspace::tabs::ghost(
                            None,
                            tr!("shell.home_tab").to_string(),
                            tokens,
                            cx,
                        )
                    },
                )
            })
            .on_drop(cx.listener(
                move |this, drag: &crate::workspace::tabs::TabDrag, window, cx| {
                    this.tab_drop_at(drag, f32::from(window.mouse_position().x), cx)
                },
            ))
            .child(
                gpui::canvas(
                    |_, _, _| {},
                    move |bounds, _, _, _| {
                        if let Some(edge) = edges.borrow_mut().get_mut(at) {
                            *edge = (
                                f32::from(bounds.origin.x),
                                f32::from(bounds.origin.x + bounds.size.width),
                            );
                        }
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(ui::icon_sized(IconName::House, color, ui::Region::TitleBar))
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(color)
                    .whitespace_nowrap()
                    .child(tr!("shell.home_tab")),
            )
            .child(
                tab_close(SharedString::from(format!("close-home-{home}")))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.close_home(home, cx);
                    }))
                    .child(ui::icon_sized(
                        IconName::X,
                        tokens.text_muted,
                        ui::Region::Close,
                    )),
            )
    }

    /// The strip of tabs, one per open project, the start screen's tab while it is open, and the new-tab button.
    fn render_tabs(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = self.merge_hint;
        let mut strip = div()
            .id("tab-strip")
            .flex()
            .items_center()
            .h(ui::height(ui::Control::Tab) + px(2.0 * crate::theme::tokens::BORDER))
            .px(px(inset::ICON))
            .gap(px(space::TIGHT))
            .min_w(px(0.0))
            .flex_shrink(1.0)
            .rounded(ui::radius(ui::Component::ListRow))
            .border_1()
            .border_color(gpui::transparent_black())
            .when(hint, |d| {
                d.bg(tokens.hover).border_color(tokens.border_hover)
            })
            .track_scroll(&self.tab_scroll.0)
            .overflow_x_scroll();
        if self.tab_scroll.1 != self.active {
            self.tab_scroll.1 = self.active;
            if let Some(i) = self.active {
                self.tab_scroll.0.scroll_to_item(i);
            }
        }
        let ws = cx.entity().downgrade();
        let me = cx.entity_id();
        let tabs = self.strip();
        // A lone tab has nowhere to go: there is no order to change and nothing left behind to tear it from.
        let draggable = tabs.len() > 1;
        self.tab_edges.borrow_mut().resize(tabs.len(), (0.0, 0.0));
        for (at, tab) in tabs.iter().enumerate() {
            let id = match *tab {
                Tab::Home(home) => {
                    strip = strip.child(self.home_tab_element(tokens, home, at, draggable, cx));
                    continue;
                }
                Tab::Doc(id) => id,
            };
            let Some(i) = self.docs.iter().position(|d| d.id == id) else {
                continue;
            };
            let Some(document) = self.docs.get(i) else {
                continue;
            };
            let active = self.active == Some(i) && !self.home_tab();
            let hov = tokens.hover;
            let tag = crate::kinds::open_chip(document);
            let (ws, title, tokens) = (ws.clone(), document.title(), *tokens);
            let x_cell = self.project_x.clone();
            let edges = self.tab_edges.clone();
            strip = strip.child(
                div()
                    .id(SharedString::from(format!("tab-{}", document.id)))
                    .debug_selector(move || format!("tab-at-{at}"))
                    .group("tab")
                    .relative()
                    .h(ui::height(ui::Control::Tab))
                    .pl(px(inset::CONTROL))
                    .pr(px(inset::ICON))
                    .flex()
                    .items_center()
                    .gap(px(space::INSIDE))
                    .rounded(ui::radius(ui::Component::ListRow))
                    .max_w(px(220.0))
                    .min_w(px(MIN_TAB))
                    .flex_shrink(1.0)
                    .overflow_hidden()
                    .cursor_pointer()
                    .occlude()
                    .when(active, |s| s.bg(tokens.selected))
                    .when(!active, |s| {
                        s.hover_transition(ui::hover_fade())
                            .hover(move |s| s.bg(hov))
                    })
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
                    .when(draggable, |d| {
                        d.on_drag(
                            crate::workspace::tabs::TabDrag {
                                from: me,
                                tab: Tab::Doc(document.id),
                            },
                            move |drag, _, _, cx| {
                                let tab = drag.tab;
                                if let Some(ws) = ws.upgrade() {
                                    ws.update(cx, |w, cx| {
                                        w.tab_drag = Some(tab);
                                        cx.notify();
                                    });
                                }
                                crate::workspace::tabs::ghost(Some(tag), title.clone(), tokens, cx)
                            },
                        )
                    })
                    .on_drop(cx.listener(
                        move |this, drag: &crate::workspace::tabs::TabDrag, window, cx| {
                            this.tab_drop_at(drag, f32::from(window.mouse_position().x), cx)
                        },
                    ))
                    .child(
                        gpui::canvas(
                            |_, _, _| {},
                            move |bounds, _, _, _| {
                                if let Some(edge) = edges.borrow_mut().get_mut(at) {
                                    *edge = (
                                        f32::from(bounds.origin.x),
                                        f32::from(bounds.origin.x + bounds.size.width),
                                    );
                                }
                            },
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    )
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
                    .child(ui::chip(&tokens, tag, false))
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
                        tab_close(SharedString::from(format!("close-{}", document.id)))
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
                                ui::icon_sized(IconName::X, tokens.text_muted, ui::Region::Close)
                                    .into_any_element()
                            }),
                    ),
            );
        }
        let strip = strip.when(hint, |d| {
            d.child(
                div()
                    .w(px(2.0))
                    .h(ui::height(ui::Control::Chip))
                    .flex_none()
                    .rounded(ui::radius(ui::Component::Chip))
                    .bg(tokens.text),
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
        // The slot a dragged tab would drop into, marked by a bar in the gap there.
        let marker = self.tab_drag.and_then(|tab| {
            let from = tabs.iter().position(|t| *t == tab)?;
            let (edges, ink) = (self.tab_edges.clone(), tokens.text);
            Some(
                gpui::canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let pointer = window.mouse_position();
                        if !bounds.contains(&pointer) {
                            return;
                        }
                        let edges = edges.borrow();
                        let slot = crate::workspace::tabs::drop_slot(&edges, f32::from(pointer.x));
                        if crate::workspace::tabs::drop_index(from, slot) == from {
                            return;
                        }
                        let half = space::TIGHT / 2.0;
                        let x = match slot.checked_sub(1).and_then(|i| edges.get(i)) {
                            Some((_, right)) => right + half,
                            None => edges.first().map_or(0.0, |(left, _)| left - half),
                        };
                        let h = ui::height(ui::Control::Chip);
                        window.paint_quad(gpui::fill(
                            gpui::Bounds {
                                origin: gpui::point(
                                    px(x - 1.0),
                                    bounds.origin.y + (bounds.size.height - h) / 2.0,
                                ),
                                size: gpui::size(px(2.0), h),
                            },
                            ink,
                        ));
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
        });
        let strip = div()
            .id("tab-strip-drop")
            .relative()
            .flex()
            .min_w(px(0.0))
            .flex_shrink(1.0)
            .on_drop(cx.listener(
                move |this, drag: &crate::workspace::tabs::TabDrag, window, cx| {
                    this.tab_drop_at(drag, f32::from(window.mouse_position().x), cx)
                },
            ))
            .child(strip)
            .children(marker)
            .when(scrolled > 0.5, |d| d.child(fade(true)))
            .when(room - scrolled > 0.5, |d| d.child(fade(false)));
        // The start screen alone in the window, with no tab of its own, is already what the button would open.
        let home = self.docs.is_empty() && self.homes.is_empty();
        div()
            .flex()
            .items_center()
            .gap(px(space::TIGHT))
            .min_w(px(0.0))
            .child(strip)
            .when(!home, |d| {
                d.child(
                    ui::bar_icon_button("new-tab", IconName::Plus)
                        .flex_none()
                        .occlude()
                        .when(self.app_menu.is_none(), |b| {
                            b.tooltip(tr!("shell.new_tab_tip"))
                        })
                        // Like a browser's new tab: a start screen, where every kind and template is.
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.app_menu = None;
                            this.new_home(cx);
                        })),
                )
            })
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
            .h(ui::height(ui::Control::Bar))
            .pl(px(inset::CONTROL))
            .pr(px(inset::ICON))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(space::INSIDE))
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
    // TitleBar's own row never shrinks below its content, so a zero-width row that grows into it keeps the tab
    // strip inside the window, where it scrolls.
    TitleBar::new()
        .bg(tokens.chrome)
        .border_color(tokens.hairline)
        .child(
            div()
                .h_full()
                .w(px(0.0))
                .min_w(px(0.0))
                .flex_1()
                .flex()
                .items_center()
                .justify_between()
                .children(content),
        )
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
        .h(px(crate::theme::TITLE_H))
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
                .pl(px(inset::PANEL))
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
                .hover_transition(ui::hover_fade())
                .hover(|style| style.bg(tokens.hover))
                .active(|style| style.bg(tokens.pressed)),
        )
        .child(
            button("caption-maximize", WindowControlArea::Max, maximize)
                .hover_transition(ui::hover_fade())
                .hover(|style| style.bg(tokens.hover))
                .active(|style| style.bg(tokens.pressed)),
        )
        .child(
            button("caption-close", WindowControlArea::Close, CLOSE)
                .hover_transition(ui::hover_fade())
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
    fn the_last_tab_sits_flush_at_the_end_of_the_scrolled_strip(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        // Narrow enough that eight tabs overflow even where the bar has no caption buttons, as on Linux.
        cx.simulate_resize(gpui::size(gpui::px(1000.0), gpui::px(840.0)));
        cx.update(|_, cx| {
            workspace.update(cx, |this, cx| {
                for template in Template::ALL.into_iter().take(8) {
                    this.open_template(template, cx);
                }
            })
        });
        for _ in 0..4 {
            settle(cx);
        }
        let (view_right, last_right, room) = cx.update(|_, cx| {
            let this = workspace.read(cx);
            let handle = &this.tab_scroll.0;
            let last = handle
                .bounds_for_item(this.docs.len().saturating_sub(1))
                .map_or(0.0, |b| f32::from(b.right()) + f32::from(handle.offset().x));
            (
                f32::from(handle.bounds().right()),
                last,
                f32::from(handle.max_offset().x),
            )
        });
        assert!(room > 0.0, "the tabs fit, so there is nothing to scroll");
        assert!(
            (view_right - last_right).abs() < 6.0,
            "the last tab ends at {last_right}, the strip at {view_right}"
        );
    }
}
