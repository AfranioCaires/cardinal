//! The right-hand side panel, which holds properties and analysis only: icon rail on the outer edge, resizing and the per-panel state in [`Panes`].
//!
//! [`Side`] names the panels. [`Workspace::shown_side`] downgrades the requested one to the inspector when it does not apply to the active diagram kind, so a stale choice never shows an empty panel.
//! The width is stored in the user settings under `side_panel`. A wide window resizes the area with the kit's panel group; a narrow one floats it over the canvas with a standalone kit resize handle.
use crate::theme::tokens::{inset, optical, space};
use cardinal_core::DiagramKind;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, Axis, Context, DragMoveEvent, Empty, IntoElement, MouseButton,
    SharedString, Styled, Window,
};
use gpui_base::Toolbar;
use gpui_component::input::{EditorState, InputEvent, TextareaState};
use gpui_component::resizable::{
    h_resizable, resizable_panel, resize_handle, HandleEdge, ResizablePanelGroup,
};
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

const RAIL_W: f32 = 40.0;
const BODY_W: f32 = 320.0;
const MIN_W: f32 = 260.0 + RAIL_W;
/// Narrowest the canvas gets beside the side area.
const CANVAS_MIN_W: f32 = 420.0;
/// Canvas left visible beside the side area when it floats over a narrow window.
const FLOAT_MARGIN: f32 = 48.0;

/// A panel that can be shown in the side area.
pub use cardinal_core::kinds::SidePanel as Side;

fn label(side: Side) -> &'static str {
    match side {
        Side::Inspector => tr!("side.properties"),
        Side::Check => tr!("side.check"),
        Side::Sql => tr!("side.sql"),
        Side::Text => tr!("side.text"),
        Side::Comments => tr!("side.comments"),
        Side::Layers => tr!("side.layers"),
    }
}

fn icon(side: Side) -> IconName {
    match side {
        Side::Inspector => IconName::SlidersHorizontal,
        Side::Layers => IconName::Layers,
        Side::Comments => IconName::MessageSquare,
        Side::Sql => IconName::Database,
        Side::Check => IconName::ShieldCheck,
        Side::Text => IconName::FileCode,
    }
}

pub(crate) const WIDTH_KEY: &str = "side_panel";
const DEFAULT_W: f32 = BODY_W + RAIL_W;

impl Workspace {
    /// Shows `side`, or hides the side area when `side` is already the visible panel.
    pub fn toggle_side(&mut self, side: Side, cx: &mut Context<Self>) {
        self.settings.side_hidden = self.shown_side() == side && !self.settings.side_hidden;
        self.side = side;
        cx.notify();
    }

    /// Hides or shows the whole side area.
    pub fn toggle_side_panel(&mut self, cx: &mut Context<Self>) {
        self.settings.side_hidden = !self.settings.side_hidden;
        cx.notify();
    }

    fn side_width(&self) -> f32 {
        self.settings
            .side_widths
            .get(WIDTH_KEY)
            .copied()
            .unwrap_or(DEFAULT_W)
    }

    /// The panels the rail offers for what the editor shows: a paper's, or those of the active diagram's kind.
    pub(crate) fn side_panels(&self) -> Vec<Side> {
        if self.slides_open() {
            return vec![Side::Inspector];
        }
        if self.paper_is_open() {
            return Side::PAPER.to_vec();
        }
        self.doc()
            .map_or(DiagramKind::Conceptual, |d| d.diagram.kind)
            .side_panels()
            .collect()
    }

    /// The panel actually shown: the selected [`Side`] if it fits what the editor shows, else the inspector.
    pub fn shown_side(&self) -> Side {
        if self.side_panels().contains(&self.side) {
            self.side
        } else {
            Side::Inspector
        }
    }

    /// Lays out `canvas` beside the side area: the area resizes with the kit's panel group and keeps its width in the settings.
    /// A narrow window floats the area over the canvas, and a hidden one leaves only a reopen button.
    pub fn render_side(
        &mut self,
        canvas: AnyElement,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if self.settings.side_hidden {
            let reopen = div()
                .absolute()
                .top_0()
                .right_0()
                .h(px(36.0))
                .w(px(crate::theme::RAIL_W))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    ui::region_icon_button(
                        tokens,
                        ui::Region::Rail,
                        "side-show",
                        IconName::PanelRightOpen,
                        false,
                    )
                    .tooltip(tr!("side.show_panel"))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_side_panel(cx))),
                )
                .into_any_element();
            return vec![canvas, reopen];
        }
        let inner = self.render_side_inner(tokens, window, cx);
        let width = self.side_width();
        let viewport = f32::from(window.viewport_size().width);
        if self.narrow.get() {
            let width = width.min(viewport - self.rail_width() - FLOAT_MARGIN);
            let handle =
                resize_handle::<NarrowResize, NarrowResize>("side-resize", Axis::Horizontal)
                    .inside(HandleEdge::Leading)
                    .on_drag(NarrowResize, |drag, _, _, cx| cx.new(|_| drag.clone()))
                    .on_drag_move(cx.listener(
                        move |this, event: &DragMoveEvent<NarrowResize>, window, cx| {
                            let width = f32::from(window.viewport_size().width)
                                - f32::from(event.event.position.x);
                            let max =
                                (f32::from(window.viewport_size().width) - FLOAT_MARGIN).max(MIN_W);
                            this.settings
                                .side_widths
                                .insert(WIDTH_KEY.into(), width.clamp(MIN_W, max));
                            cx.notify();
                        },
                    ))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.settings.save()),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.settings.save()),
                    );
            let floating = div()
                .absolute()
                .top_0()
                .right_0()
                .bottom_0()
                .w(px(width))
                .flex()
                .border_l_1()
                .border_color(tokens.hairline)
                .shadow(ui::shadow(tokens, ui::Elevation::Floating))
                .child(inner)
                .child(handle)
                .into_any_element();
            return vec![canvas, floating];
        }
        let max = docked_max(viewport, self.rail_width());
        let width = width.min(max);
        let workspace = cx.entity().downgrade();
        let split: ResizablePanelGroup = h_resizable("side-split")
            .on_resize(move |state, _, cx| {
                let Some(width) = state.read(cx).sizes().get(1).copied() else {
                    return;
                };
                if let Some(workspace) = workspace.upgrade() {
                    workspace.update(cx, |this, cx| {
                        this.settings
                            .side_widths
                            .insert(WIDTH_KEY.into(), f32::from(width));
                        this.settings.save();
                        cx.notify();
                    });
                }
            })
            .child(
                resizable_panel()
                    .size_range(px(CANVAS_MIN_W)..gpui::Pixels::MAX)
                    .child(canvas),
            )
            .child(
                resizable_panel()
                    .size(px(width))
                    .size_range(px(MIN_W)..px(max))
                    .fixed()
                    .child(inner),
            );
        vec![div()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .child(split)
            .into_any_element()]
    }

    /// The side area's content: the active panel with its header, and the icon rail on the outer edge.
    fn render_side_inner(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let panels = self.side_panels();
        let slides = self.slides_open();
        let paper = self.paper_is_open() || slides;
        let shown = self.shown_side();
        let own_header = (paper && shown != Side::Inspector) || slides;
        let header = div()
            .h(px(if paper { 40.0 } else { 36.0 }))
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .pl(px(inset::PANEL))
            .pr(px(inset::PANEL - optical::GLYPH_INSET))
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .text_size(ui::text_size(if paper {
                        ui::TextRole::Control
                    } else {
                        ui::TextRole::Body
                    }))
                    .font_weight(if paper {
                        gpui::FontWeight::SEMIBOLD
                    } else {
                        gpui::FontWeight::MEDIUM
                    })
                    .text_color(tokens.text)
                    .child(label(shown)),
            )
            .when(!paper, |header| {
                header.child(
                    ui::region_icon_button(
                        tokens,
                        ui::Region::PanelHeader,
                        "side-hide",
                        IconName::PanelRightClose,
                        false,
                    )
                    .tooltip(tr!("side.hide_panel"))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_side_panel(cx))),
                )
            });
        let rail = Toolbar::new("side-rail")
            .axis(Axis::Vertical)
            .w(px(RAIL_W))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(space::TIGHT))
            .py(px(inset::POPOVER))
            .border_l_1()
            .border_color(tokens.hairline)
            .children(panels.into_iter().map(|side| {
                ui::picked(
                    ui::region_icon_button(
                        tokens,
                        ui::Region::PanelHeader,
                        SharedString::from(format!("side-{side:?}")),
                        icon(side),
                        side == shown,
                    ),
                    tokens,
                    side == shown,
                )
                .when(side == shown, |button| button.text_color(tokens.text))
                .toggled(side == shown)
                .tooltip(label(side))
                .accessibility_label(label(side))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_side(side, cx)))
            }))
            .when(paper, |rail| {
                rail.child(div().flex_1()).child(
                    ui::region_icon_button(
                        tokens,
                        ui::Region::PanelHeader,
                        "side-hide",
                        IconName::PanelRightClose,
                        false,
                    )
                    .tooltip(tr!("side.hide_panel"))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_side_panel(cx))),
                )
            });
        let body = match shown {
            Side::Inspector if slides => self.render_slides_inspector(tokens, window, cx),
            Side::Inspector if paper => self.render_paper_props(tokens, window, cx),
            Side::Comments if paper => self.render_paper_comments(tokens, window, cx),
            Side::Inspector => self.render_inspector(tokens, window, cx).into_any_element(),
            Side::Check => self.render_check(tokens, cx).into_any_element(),
            Side::Sql => self.render_sql(tokens, cx).into_any_element(),
            Side::Text => self.render_text(tokens, window, cx).into_any_element(),
            Side::Comments => self.render_comments(tokens, window, cx).into_any_element(),
            Side::Layers => self.render_layers(tokens, window, cx).into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .bg(tokens.panel)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .flex()
                    .flex_col()
                    .when(!own_header, |column| column.child(header))
                    .child(div().flex_1().min_h(px(0.0)).flex().flex_col().child(body)),
            )
            .child(rail)
            .into_any_element()
    }
}

/// Payload of the drag that resizes a floating side area.
#[derive(Clone)]
struct NarrowResize;

impl gpui::Render for NarrowResize {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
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
    /// Whether the Text panel shows Eraser's diagram-as-code.
    pub dsl_eraser: bool,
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
    /// Search box of the shortcuts page in the settings dialog.
    pub shortcut_search: gpui::Entity<gpui_component::input::InputState>,
    /// Scroll position of the language list, so the arrow keys can bring the chosen language into view.
    pub lang_scroll: gpui::ScrollHandle,
    /// Scroll position of the SQL panel's code.
    pub sql_scroll: gpui::UniformListScrollHandle,
    /// The rows of the Check panel's list and where it is scrolled to.
    pub check_list: gpui::ListState,
    pub check_rows: super::check::CheckRows,
    /// The Comments panel's list of threads.
    pub comment_list: gpui::ListState,
    /// The library drawer's items.
    pub library_list: gpui::ListState,
    /// The generator problems above the SQL code.
    pub sql_problems: gpui::ListState,
    /// The change list of the comparison screen and the decision and step lists of the review screen.
    pub compare_list: gpui::ListState,
    pub review_list: gpui::ListState,
    pub layers: gpui::Entity<gpui_component::list::ListState<super::layers::LayersDelegate>>,
    /// The project panel's tree and the item being renamed in it.
    pub project: crate::shell::project_panel::ProjectTree,
    pub recent: gpui::Entity<gpui_component::list::ListState<crate::shell::start::RecentDelegate>>,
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
    /// The set the icons panel shows: 0 for all, then the sets of `panels::icons::SETS`.
    pub icon_set: usize,
    /// The grid of icons, in rows.
    pub icon_list: gpui::Entity<gpui_component::list::ListState<super::icons::IconsDelegate>>,
    /// Where the next icon of the panel goes, when the insert menu asked for it; else the middle of the canvas.
    pub icon_at: Option<cardinal_core::Point>,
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
        let shortcut_search = cx.new(|cx| {
            gpui_component::input::InputState::new(window, cx)
                .placeholder(tr!("settings.keys.search"))
        });
        let shortcut_sub = cx.subscribe(&shortcut_search, |_, _, ev: &InputEvent, cx| {
            if let InputEvent::Change = ev {
                cx.notify();
            }
        });
        let author_sub = cx.subscribe(
            &author_input,
            |ws: &mut Workspace, input, ev: &InputEvent, cx| {
                if let InputEvent::Change = ev {
                    let name = input.read(cx).value().trim().to_string();
                    if ws.settings.author != name {
                        ws.settings.author = name;
                        ws.settings.save();
                    }
                }
            },
        );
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
        let workspace = cx.weak_entity();
        let layers = {
            let workspace = workspace.clone();
            cx.new(|cx| {
                gpui_component::list::ListState::new(
                    super::layers::LayersDelegate::new(workspace, Tokens::light()),
                    window,
                    cx,
                )
            })
        };
        let icon_list = cx.new(|cx| {
            gpui_component::list::ListState::new(
                super::icons::IconsDelegate::new(workspace.clone()),
                window,
                cx,
            )
        });
        let recent = cx.new(|cx| {
            gpui_component::list::ListState::new(
                crate::shell::start::RecentDelegate::new(workspace, Tokens::light()),
                window,
                cx,
            )
        });
        let subs = vec![
            pin_sub,
            lang_sub,
            shortcut_sub,
            author_sub,
            dsl_sub,
            cursor_sub,
            icon_sub,
            text_sub,
        ];
        Self {
            dsl_input,
            dsl_highlight: None,
            fd_input,
            dsl_source: None,
            dsl_errors: Vec::new(),
            dsl_mermaid: false,
            dsl_eraser: false,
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
            shortcut_search,
            lang_scroll: gpui::ScrollHandle::new(),
            sql_scroll: gpui::UniformListScrollHandle::new(),
            check_list: gpui::ListState::new(0, gpui::ListAlignment::Top, px(300.0)),
            check_rows: super::check::CheckRows::new(),
            comment_list: gpui::ListState::new(0, gpui::ListAlignment::Top, px(300.0)),
            library_list: gpui::ListState::new(0, gpui::ListAlignment::Top, px(300.0)),
            sql_problems: gpui::ListState::new(0, gpui::ListAlignment::Top, px(300.0)),
            compare_list: gpui::ListState::new(0, gpui::ListAlignment::Top, px(300.0)),
            review_list: gpui::ListState::new(0, gpui::ListAlignment::Top, px(300.0)),
            layers,
            project: crate::shell::project_panel::ProjectTree::new(cx),
            recent,
            reply_to: None,
            show_resolved: false,
            pin_input,
            icon_search,
            text_input,
            text_draft: None,
            icon_set: 0,
            icon_list,
            icon_at: None,
            icon_target: None,
            _subs: subs,
        }
    }
}

/// The widest the docked side area can be in a window `viewport` wide beside a tool rail `rail` wide, so the canvas
/// keeps its least width and nothing is pushed out of the window.
fn docked_max(viewport: f32, rail: f32) -> f32 {
    (viewport - rail - CANVAS_MIN_W).max(MIN_W)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::modal::tests::{settle, window};
    use gpui::TestAppContext;

    #[gpui::test]
    fn the_side_area_starts_hidden_and_its_active_panel_button_hides_it(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        let hidden = |cx: &mut gpui::VisualTestContext| {
            workspace.read_with(cx, |this, _| this.settings.side_hidden)
        };
        assert!(hidden(cx));
        workspace.update(cx, |this, cx| this.toggle_side(Side::Inspector, cx));
        settle(cx);
        assert!(!hidden(cx));
        workspace.update(cx, |this, cx| this.toggle_side(Side::Inspector, cx));
        settle(cx);
        assert!(hidden(cx));
    }

    #[test]
    fn the_docked_side_area_leaves_room_for_the_tool_rail_and_the_canvas() {
        let max = super::docked_max(1100.0, 180.0);
        assert_eq!(max + 180.0 + super::CANVAS_MIN_W, 1100.0);
        assert_eq!(super::docked_max(700.0, 180.0), super::MIN_W);
    }
}
