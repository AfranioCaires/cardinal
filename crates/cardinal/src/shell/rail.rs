//! The tools of the editor: the narrow rail on the left by default, or a floating bar at the bottom centre of the
//! canvas when the view setting asks for it.
//!
//! The tools offered come from [`crate::tools::Tool::for_kind`], so each diagram kind gets its own set.
use crate::ui;
use crate::workspace::*;
use cardinal_i18n::tr;

use cardinal_core::DiagramKind;
use gpui::{div, prelude::*, px, Context, IntoElement, ParentElement, SharedString, Styled};

use crate::panels::drawer::Drawer;
use crate::theme::{Tokens, RAIL_W};
use crate::tools::Tool;

/// Height of the fades at the ends of the tool rail that show it scrolls.
const RAIL_FADE: f32 = 24.0;

/// What a tool bar entry does when clicked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Tool(Tool),
    Organize,
    Drawer(Drawer),
    /// Asks for image files and places them.
    Picture,
}

impl Entry {
    fn label(self) -> &'static str {
        match self {
            Entry::Tool(tool) => tool.label(),
            Entry::Organize => tr!("shell.organize"),
            Entry::Drawer(drawer) => drawer.label(),
            Entry::Picture => tr!("shell.add_picture"),
        }
    }

    fn key(self) -> &'static str {
        match self {
            Entry::Tool(tool) => tool.key(),
            Entry::Organize => "Ctrl L",
            Entry::Drawer(_) | Entry::Picture => "",
        }
    }

    fn id(self, i: usize) -> SharedString {
        match self {
            Entry::Tool(_) => SharedString::from(format!("tool-{i}")),
            Entry::Organize => SharedString::from("rail-organize"),
            Entry::Drawer(drawer) => SharedString::from(format!("rail-drawer-{drawer:?}")),
            Entry::Picture => SharedString::from("rail-picture"),
        }
    }
}

impl Workspace {
    /// Width the tool rail takes in the layout: none while the tools float.
    pub(crate) fn rail_width(&self) -> f32 {
        if self.settings.floating_tools {
            0.0
        } else {
            RAIL_W
        }
    }

    /// Moves the tools between the rail and the floating bar, and pans every open document by the change in width
    /// so diagrams stay put on screen.
    pub(crate) fn toggle_floating_tools(&mut self, cx: &mut Context<Self>) {
        let before = self.rail_width();
        self.settings.floating_tools = !self.settings.floating_tools;
        let shift = self.rail_width() - before;
        for doc in &mut self.docs {
            doc.ox -= shift;
        }
        self.settings.save();
        cx.notify();
    }

    /// One clickable entry of the rail or the bar: a square icon button with a tooltip.
    fn rail_entry(
        &self,
        tokens: &Tokens,
        entry: Entry,
        i: usize,
        cx: &mut Context<Self>,
    ) -> gpui_component::button::Button {
        let active = match entry {
            Entry::Tool(tool) => tool == self.tool,
            Entry::Organize | Entry::Picture => false,
            Entry::Drawer(drawer) => self.shown_drawer() == Some(drawer),
        };
        let color = if active {
            tokens.text
        } else {
            tokens.text_muted
        };
        let size = ui::ICON_BAR;
        let glyph = match entry {
            Entry::Tool(tool) => gpui::canvas(
                |_, _, _| {},
                move |b, _, window, cx| crate::tools::paint_glyph(tool, b, color, window, cx),
            )
            .size(px(size))
            .flex_none()
            .into_any_element(),
            Entry::Organize | Entry::Drawer(_) | Entry::Picture => {
                let icon = match entry {
                    Entry::Drawer(drawer) => drawer.icon(),
                    Entry::Picture => gpui_kit_assets::IconName::ImagePlus,
                    _ => gpui_kit_assets::IconName::LayoutDashboard,
                };
                div()
                    .size(px(size))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .child(crate::ui::icon(icon, color, size))
                    .into_any_element()
            }
        };
        let tip = match entry.key() {
            "" => entry.label().to_string(),
            key => format!("{}  {key}", entry.label()),
        };
        ui::plain_button(entry.id(i))
            .size(px(32.0))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(px(8.0))
            .when(active, |d| d.bg(tokens.selected))
            .on_click(cx.listener(move |this, _, window, cx| {
                match entry {
                    Entry::Tool(tool) => this.set_tool(tool, cx),
                    Entry::Organize => this.organize(cx),
                    Entry::Drawer(drawer) => this.toggle_drawer(drawer, cx),
                    Entry::Picture => this.pick_pictures(cx),
                }
                this.canvas_focus.focus(window, cx);
            }))
            .child(glyph)
            .tooltip(tip)
    }

    /// The entries for the active diagram kind, in groups: navigate, elements, connect, organize, then the drawers
    /// and pictures. Empty groups are left out.
    fn tool_groups(&self) -> Vec<Vec<Entry>> {
        let kind = self
            .doc()
            .map(|d| d.diagram.kind)
            .unwrap_or(DiagramKind::Conceptual);
        let tools = Tool::for_kind(kind);
        let link_at = tools
            .iter()
            .position(|t| *t == Tool::Link)
            .unwrap_or(tools.len());
        let split = link_at.min(2);
        let entries = |list: &[Tool]| list.iter().map(|t| Entry::Tool(*t)).collect::<Vec<_>>();
        let diagram = match kind.spec().layout {
            cardinal_core::kinds::Layout::ByHand => Vec::new(),
            _ => vec![Entry::Organize],
        };
        let add: Vec<Entry> = Drawer::ALL
            .into_iter()
            .filter(|d| d.fits(kind))
            .map(Entry::Drawer)
            .chain([Entry::Picture])
            .collect();
        [
            entries(tools.get(..split).unwrap_or_default()),
            entries(tools.get(split..link_at).unwrap_or_default()),
            entries(tools.get(link_at..).unwrap_or_default()),
            diagram,
            add,
        ]
        .into_iter()
        .filter(|group| !group.is_empty())
        .collect()
    }

    /// The groups of entries as buttons, with `rule` between groups.
    fn tool_buttons<E: IntoElement>(
        &self,
        tokens: &Tokens,
        rule: impl Fn() -> E,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let mut out = Vec::new();
        let mut count = 0;
        for (i, group) in self.tool_groups().iter().enumerate() {
            if i > 0 {
                out.push(rule().into_any_element());
            }
            for entry in group {
                count += 1;
                out.push(
                    self.rail_entry(tokens, *entry, count, cx)
                        .into_any_element(),
                );
            }
        }
        if self.doc().is_some() {
            out.push(rule().into_any_element());
            out.push(self.appearance_picker(tokens, cx));
        }
        out
    }

    /// The button that opens the project panel, pressed while the panel shows.
    fn project_button(
        &self,
        tokens: &Tokens,
        open: bool,
        cx: &mut Context<Self>,
    ) -> gpui_component::button::Button {
        ui::bar_icon_button(
            tokens,
            "rail-project",
            gpui_kit_assets::IconName::Folder,
            open,
        )
        .tooltip(tr!("shell.project.tip"))
        .on_click(cx.listener(|this, _, _, cx| this.toggle_project_panel(cx)))
    }

    /// Renders the tools of the active diagram kind as the narrow rail on the left, with the settings button at
    /// its foot.
    pub(crate) fn render_rail(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rule = || {
            div()
                .w(px(20.0))
                .h(px(1.0))
                .my(px(4.0))
                .flex_none()
                .bg(tokens.hairline)
        };
        let tools = div()
            .id("rail-tools")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.rail_scroll)
            .flex()
            .flex_col()
            .items_center()
            .gap(px(2.0))
            .when(!self.paper_is_open() && !self.slides_open(), |body| {
                body.children(self.tool_buttons(tokens, rule, cx))
            });
        let scrolled = -f32::from(self.rail_scroll.offset().y);
        let room = f32::from(self.rail_scroll.max_offset().y);
        let fade = |top: bool| {
            let clear = gpui::Rgba {
                a: 0.0,
                ..tokens.chrome
            };
            let (from, to) = if top {
                (tokens.chrome, clear)
            } else {
                (clear, tokens.chrome)
            };
            div()
                .absolute()
                .left_0()
                .right_0()
                .h(px(RAIL_FADE))
                .when(top, |d| d.top_0())
                .when(!top, |d| d.bottom_0())
                .bg(gpui::linear_gradient(
                    180.0,
                    gpui::linear_color_stop(from, 0.0),
                    gpui::linear_color_stop(to, 1.0),
                ))
        };
        let body = div()
            .relative()
            .w_full()
            .flex_1()
            .min_h(px(0.0))
            .child(tools)
            .when(scrolled > 0.5, |d| d.child(fade(true)))
            .when(room - scrolled > 0.5, |d| d.child(fade(false)));
        let open = self.settings.project_panel != crate::io::ProjectPanel::Closed;
        let project = div()
            .w_full()
            .flex()
            .flex_none()
            .flex_col()
            .items_center()
            .pb(px(6.0))
            .mb(px(6.0))
            .border_b_1()
            .border_color(tokens.hairline)
            .child(self.project_button(tokens, open, cx));
        let settings = ui::bar_icon_button(
            tokens,
            "rail-settings",
            gpui_kit_assets::IconName::Settings,
            false,
        )
        .tooltip(tr!("shell.settings_tip"))
        .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx)));
        div()
            .id("rail")
            .w(px(RAIL_W))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(8.0))
            .pb(px(10.0))
            .bg(tokens.chrome)
            .border_r_1()
            .border_color(tokens.hairline)
            .when(self.doc().is_some(), |d| d.child(project))
            .child(body)
            .child(settings)
    }

    /// Renders the tools of the active diagram kind as a floating bar at the bottom of the canvas.
    pub(crate) fn render_toolbar(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rule = || {
            div()
                .w(px(1.0))
                .h(px(20.0))
                .mx(px(4.0))
                .flex_none()
                .bg(tokens.hairline)
        };
        let bar = div()
            .id("toolbar")
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(4.0))
            .min_w(px(0.0))
            .rounded(px(12.0))
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline)
            .shadow_sm()
            .occlude()
            .overflow_x_scroll()
            .child(self.project_button(
                tokens,
                self.settings.project_panel != crate::io::ProjectPanel::Closed,
                cx,
            ))
            .child(rule())
            .children(self.tool_buttons(tokens, rule, cx));
        div()
            .absolute()
            .left(px(16.0))
            .right(px(16.0))
            .bottom(px(16.0))
            .flex()
            .justify_center()
            .child(bar)
    }
}
