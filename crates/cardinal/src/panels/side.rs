//! The right-hand side panel, which holds properties and analysis only: tab strip, resizing and the per-panel state in [`Panes`].
//!
//! [`Side`] names the panels. [`Workspace::shown_side`] downgrades the requested one to the inspector when it does not apply to the active diagram kind, so a stale choice never shows an empty panel.
//! The width is stored in the user settings under `side_panel` and clamped while dragging. While a drag is in progress `render_side_drag` covers the window to keep receiving mouse events.
use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Context, CursorStyle, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, SharedString, Styled, Window,
};
use gpui_component::input::{EditorState, InputEvent, TextareaState};
use gpui_kit_assets::IconName;

use crate::theme::{Tokens, INSPECTOR_W};
use crate::ui;
use crate::workspace::Workspace;

const MIN_W: f32 = 260.0;
/// Canvas left visible beside the side area when it floats over a narrow window.
const FLOAT_MARGIN: f32 = 48.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// A panel that can be shown in the side area.
pub enum Side {
    #[default]
    Inspector,
    /// Model validation and normalization; conceptual and logical diagrams only.
    Check,
    /// Generated SQL or Prisma schema; conceptual and logical diagrams only.
    Sql,
    /// Text-format and Mermaid editor; conceptual and logical diagrams only.
    Text,
    Comments,
    Layers,
}

impl Side {
    const ALL: [Side; 6] = [
        Side::Inspector,
        Side::Check,
        Side::Sql,
        Side::Text,
        Side::Comments,
        Side::Layers,
    ];

    fn label(self) -> &'static str {
        match self {
            Side::Inspector => tr!("side.properties"),
            Side::Check => tr!("side.check"),
            Side::Sql => tr!("side.sql"),
            Side::Text => tr!("side.text"),
            Side::Comments => tr!("side.comments"),
            Side::Layers => tr!("side.layers"),
        }
    }

    fn fits(self, kind: DiagramKind) -> bool {
        match self {
            Side::Inspector | Side::Comments | Side::Layers | Side::Text => true,
            Side::Check | Side::Sql => kind.is_relational(),
        }
    }
}

pub(crate) const WIDTH_KEY: &str = "side_panel";
const DEFAULT_W: f32 = INSPECTOR_W + 140.0;

impl Workspace {
    /// Shows `side`, or returns to the inspector when it is already the visible panel; always unhides the area.
    pub fn toggle_side(&mut self, side: Side, cx: &mut Context<Self>) {
        self.side = if self.side == side && !self.settings.side_hidden {
            Side::Inspector
        } else {
            side
        };
        self.settings.side_hidden = false;
        cx.notify();
    }

    /// Hides or shows the whole side area and saves the choice.
    pub fn toggle_side_panel(&mut self, cx: &mut Context<Self>) {
        self.settings.side_hidden = !self.settings.side_hidden;
        self.settings.save();
        cx.notify();
    }

    fn side_width(&self) -> f32 {
        self.settings
            .side_widths
            .get(WIDTH_KEY)
            .copied()
            .unwrap_or(DEFAULT_W)
    }

    /// Full-window overlay that tracks a width drag, clamping the panel between 260 px and the window width minus 420 px.
    /// The width is saved when the button is released.
    pub fn render_side_drag(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let max = (f32::from(window.viewport_size().width) - 420.0).max(MIN_W);
        div()
            .id("side-drag")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .cursor(CursorStyle::ResizeLeftRight)
            .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                let Some((x0, w0)) = this.side_drag else {
                    return;
                };
                let w = (w0 + x0 - f32::from(ev.position.x)).clamp(MIN_W, max);
                this.settings.side_widths.insert(WIDTH_KEY.into(), w);
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.side_drag = None;
                    this.settings.save();
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    /// The panel actually shown: the selected [`Side`] if it fits the active diagram kind, else the inspector.
    pub fn shown_side(&self) -> Side {
        let kind = self
            .doc()
            .map_or(DiagramKind::Conceptual, |d| d.diagram.kind);
        if self.side.fits(kind) {
            self.side
        } else {
            Side::Inspector
        }
    }

    /// Renders the side area with its tabs and the active panel, or only a reopen button when it is hidden.
    pub fn render_side(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.settings.side_hidden {
            return div()
                .absolute()
                .top_0()
                .right_0()
                .h(px(36.0))
                .pr(px(4.0))
                .flex()
                .items_center()
                .child(
                    ui::icon_button(tokens, "side-show", IconName::PanelRight, false)
                        .tooltip(|w, cx| {
                            gpui_component::tooltip::Tooltip::new(tr!("side.show_panel"))
                                .build(w, cx)
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_side_panel(cx))),
                )
                .into_any_element();
        }
        let kind = self
            .doc()
            .map_or(DiagramKind::Conceptual, |d| d.diagram.kind);
        let shown = self.shown_side();
        let mut tabs = div()
            .id("side-tabs")
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .flex()
            .items_end()
            .gap(px(2.0))
            .overflow_x_scroll();
        let text_tabs = Side::ALL
            .into_iter()
            .filter(|s| s.fits(kind) && !matches!(s, Side::Comments | Side::Layers));
        for side in text_tabs {
            let active = side == shown;
            let hov = tokens.hover;
            tabs = tabs.child(
                div()
                    .id(SharedString::from(format!("side-{side:?}")))
                    .h(px(30.0))
                    .flex_none()
                    .px(px(7.0))
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .cursor_pointer()
                    .rounded_t(px(4.0))
                    .border_b_2()
                    .border_color(if active {
                        tokens.accent
                    } else {
                        gpui::transparent_black().into()
                    })
                    .text_color(if active {
                        tokens.text
                    } else {
                        tokens.text_muted
                    })
                    .when(!active, |d| d.hover(move |s| s.bg(hov)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.side = side;
                        cx.notify();
                    }))
                    .child(side.label()),
            );
        }
        let tabs = div()
            .h(px(36.0))
            .flex_none()
            .flex()
            .gap(px(4.0))
            .pl(px(8.0))
            .pr(px(4.0))
            .border_b_1()
            .border_color(tokens.hairline)
            .child(tabs)
            .child(
                div()
                    .flex_none()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .child(
                        ui::icon_button(
                            tokens,
                            "side-layers",
                            IconName::Layers,
                            shown == Side::Layers,
                        )
                        .tooltip(|w, cx| {
                            gpui_component::tooltip::Tooltip::new(tr!("side.layers")).build(w, cx)
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_side(Side::Layers, cx))),
                    )
                    .child(
                        ui::icon_button(
                            tokens,
                            "side-comments",
                            IconName::MessageSquare,
                            shown == Side::Comments,
                        )
                        .tooltip(|w, cx| {
                            gpui_component::tooltip::Tooltip::new(tr!("side.comments")).build(w, cx)
                        })
                        .on_click(
                            cx.listener(|this, _, _, cx| this.toggle_side(Side::Comments, cx)),
                        ),
                    )
                    .child(
                        ui::icon_button(tokens, "side-hide", IconName::PanelRightClose, false)
                            .tooltip(|w, cx| {
                                gpui_component::tooltip::Tooltip::new(tr!("side.hide_panel"))
                                    .build(w, cx)
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_side_panel(cx))),
                    ),
            );
        let width = self.side_width();
        let hairline = tokens.hairline_strong;
        let handle = div()
            .id("side-resize")
            .absolute()
            .left(px(-3.0))
            .top_0()
            .bottom_0()
            .w(px(6.0))
            .cursor(CursorStyle::ResizeLeftRight)
            .hover(move |s| s.bg(hairline))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.side_drag = Some((f32::from(ev.position.x), width));
                    cx.stop_propagation();
                    cx.notify();
                }),
            );
        let body = match shown {
            Side::Inspector => self.render_inspector(tokens, window, cx).into_any_element(),
            Side::Check => self.render_check(tokens, cx).into_any_element(),
            Side::Sql => self.render_sql(tokens, cx).into_any_element(),
            Side::Text => self.render_text(tokens, window, cx).into_any_element(),
            Side::Comments => self.render_comments(tokens, window, cx).into_any_element(),
            Side::Layers => self.render_layers(tokens, cx).into_any_element(),
        };
        let narrow = self.narrow.get();
        let width = if narrow {
            width.min(f32::from(window.viewport_size().width) - self.rail_width() - FLOAT_MARGIN)
        } else {
            width
        };
        div()
            .when(!narrow, |d| d.relative())
            .when(narrow, |d| {
                d.absolute()
                    .top_0()
                    .right_0()
                    .bottom_0()
                    .shadow(vec![gpui::BoxShadow {
                        color: tokens.shadow,
                        offset: gpui::point(px(-6.0), px(0.0)),
                        blur_radius: px(24.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
            })
            .w(px(width))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(tokens.panel)
            .border_l_1()
            .border_color(tokens.hairline)
            .child(tabs)
            .child(div().flex_1().min_h(px(0.0)).flex().flex_col().child(body))
            .child(handle)
            .into_any_element()
    }
}

/// Editor and form state of every side panel, kept on the workspace so it survives tab switches.
pub struct Panes {
    pub dsl_input: gpui::Entity<EditorState>,
    /// Highlight flags last applied to the text editor, as `(dark, mermaid)`, so the highlighter is rebuilt only when either changes.
    pub dsl_highlight: Option<(bool, bool)>,
    pub fd_input: gpui::Entity<TextareaState>,
    /// `(document id, revision)` the editor text was generated from; `None` forces regeneration.
    pub dsl_source: Option<(u64, u64)>,
    /// Parse errors from the last failed apply, shown under the editor.
    pub dsl_errors: Vec<String>,
    /// `true` when the editor shows Mermaid instead of the text format.
    pub dsl_mermaid: bool,
    /// The text last written to the editor or applied from it, which a change event matching it does not re-apply.
    pub dsl_text: String,
    /// Counts edits, so only the last one applies once typing settles.
    pub dsl_gen: u64,
    /// Canvas selection last shown in the editor.
    pub dsl_sel: Vec<cardinal_core::ElementId>,
    /// Editor line of the cursor last followed on the canvas.
    pub dsl_line: Option<usize>,
    /// Last analysis of the dependency box, or the error message it produced.
    pub fd_report: Option<Result<super::check::FdReport, String>>,
    /// Table that Apply will decompose, set by loading dependencies from the selection.
    pub fd_table: Option<cardinal_core::ElementId>,
    pub rules_open: bool,
    pub comment_input: gpui::Entity<TextareaState>,
    pub author_input: gpui::Entity<gpui_component::input::InputState>,
    /// Search box of the language list in the settings dialog and the first-run setup.
    pub lang_search: gpui::Entity<gpui_component::input::InputState>,
    /// Scroll position of the language list, so the arrow keys can bring the chosen language into view.
    pub lang_scroll: gpui::ScrollHandle,
    /// Id of the comment being answered, or `None` for a new thread.
    pub reply_to: Option<u32>,
    pub show_resolved: bool,
    /// Inline editor of the comment pin being written on the canvas.
    pub pin_input: gpui::Entity<TextareaState>,
    /// Editor of the text being written on the canvas.
    pub text_input: gpui::Entity<TextareaState>,
    /// The text being written on the canvas, while its editor is open.
    pub text_draft: Option<crate::canvas::text_edit::TextDraft>,
    /// Search box of the icons panel.
    pub icon_search: gpui::Entity<gpui_component::input::InputState>,
    /// The set the icons panel shows: 0 for all, then AWS, Azure, Google Cloud and brands.
    pub icon_set: usize,
    /// The shape the icons panel picks a service for, instead of inserting a new one.
    pub icon_target: Option<cardinal_core::ElementId>,
    _subs: Vec<gpui::Subscription>,
}

impl Panes {
    /// Creates the editors and subscribes the pin editor so Enter submits and Shift+Enter inserts a newline.
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let area = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Workspace>| {
            cx.new(|cx| TextareaState::new(window, cx).placeholder(placeholder))
        };
        let dsl_input = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("brmodelo")
                .line_number(true)
                .placeholder("entity Customer { *id; name; }")
        });
        let fd_input = area(tr!("side.fd_example"), window, cx);
        let comment_input = area(tr!("side.comment_placeholder"), window, cx);
        let author_input = cx.new(|cx| {
            gpui_component::input::InputState::new(window, cx)
                .placeholder(tr!("side.author_placeholder"))
        });
        let pin_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(tr!("side.comment_placeholder"))
                .auto_grow(1, 6)
                .submit_on_enter(true)
        });
        let pin_sub = cx.subscribe_in(
            &pin_input,
            window,
            |ws: &mut Workspace, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = ev {
                    ws.pin_submit(window, cx);
                }
            },
        );
        let lang_search = cx.new(|cx| {
            gpui_component::input::InputState::new(window, cx)
                .placeholder(tr!("settings.language_search"))
        });
        let lang_sub = cx.subscribe(&lang_search, |_, _, ev: &InputEvent, cx| {
            if let InputEvent::Change = ev {
                cx.notify();
            }
        });
        let dsl_sub = cx.subscribe(&dsl_input, |ws: &mut Workspace, _, ev: &InputEvent, cx| {
            if let InputEvent::Change = ev {
                ws.on_dsl_change(cx);
            }
        });
        let cursor_sub = cx.observe_in(&dsl_input, window, |ws: &mut Workspace, _, window, cx| {
            ws.follow_text_cursor(window, cx);
        });
        let icon_search = cx.new(|cx| {
            gpui_component::input::InputState::new(window, cx).placeholder(tr!("side.icons_search"))
        });
        let icon_sub = cx.subscribe(&icon_search, |_, _, ev: &InputEvent, cx| {
            if let InputEvent::Change = ev {
                cx.notify();
            }
        });
        let text_input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 40));
        let text_sub = cx.subscribe(&text_input, |ws: &mut Workspace, _, ev: &InputEvent, cx| {
            if let InputEvent::Blur = ev {
                ws.commit_text(cx);
            }
        });
        let subs = vec![pin_sub, lang_sub, dsl_sub, cursor_sub, icon_sub, text_sub];
        Self {
            dsl_input,
            dsl_highlight: None,
            fd_input,
            dsl_source: None,
            dsl_errors: Vec::new(),
            dsl_mermaid: false,
            dsl_text: String::new(),
            dsl_gen: 0,
            dsl_sel: Vec::new(),
            dsl_line: None,
            fd_report: None,
            fd_table: None,
            rules_open: false,
            comment_input,
            author_input,
            lang_search,
            lang_scroll: gpui::ScrollHandle::new(),
            reply_to: None,
            show_resolved: false,
            pin_input,
            icon_search,
            text_input,
            text_draft: None,
            icon_set: 0,
            icon_target: None,
            _subs: subs,
        }
    }
}
