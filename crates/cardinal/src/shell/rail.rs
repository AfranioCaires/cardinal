//! The floating tool bar at the bottom centre of the canvas.
//!
//! The tools offered come from [`crate::tools::Tool::for_kind`], so each diagram kind gets its own bar.
use crate::ui;
use crate::workspace::*;
use cardinal_i18n::tr;

use cardinal_core::DiagramKind;
use gpui::{div, prelude::*, px, Context, IntoElement, ParentElement, SharedString, Styled};

use crate::panels::drawer::Drawer;
use crate::theme::Tokens;
use crate::tools::Tool;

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
    /// Opens or closes the left bar and keeps the diagrams where they are on screen.
    pub(crate) fn toggle_left_bar(&mut self, cx: &mut Context<Self>) {
        let before = self.left_bar_width();
        self.settings.left_hidden = !self.settings.left_hidden;
        let shift = self.left_bar_width() - before;
        for doc in &mut self.docs {
            doc.ox -= shift;
        }
        self.settings.save();
        cx.notify();
    }

    /// One clickable entry of the bar: a square icon button with a tooltip.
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
        let size = 18.0;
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
                    .child(crate::ui::icon(icon, color, size * 0.85))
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

    /// Renders the tools of the active diagram kind as a floating bar, grouped by rules: navigate, elements,
    /// connect, organize, then the drawers and pictures.
    pub(crate) fn render_toolbar(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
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
        let nav: Vec<Entry> = tools[..split].iter().map(|t| Entry::Tool(*t)).collect();
        let diagram: &[Entry] = match kind.spec().layout {
            cardinal_core::kinds::Layout::ByHand => &[],
            _ => &[Entry::Organize],
        };
        let elements: Vec<Entry> = tools[split..link_at]
            .iter()
            .map(|t| Entry::Tool(*t))
            .collect();
        let connect: Vec<Entry> = tools[link_at..].iter().map(|t| Entry::Tool(*t)).collect();
        let add: Vec<Entry> = Drawer::ALL
            .into_iter()
            .filter(|d| d.fits(kind))
            .map(Entry::Drawer)
            .chain([Entry::Picture])
            .collect();
        let mut count = 0;
        let mut entries = |list: &[Entry], this: &Self, cx: &mut Context<Self>| {
            list.iter()
                .map(|e| {
                    count += 1;
                    this.rail_entry(tokens, *e, count, cx)
                })
                .collect::<Vec<_>>()
        };
        let rule = || {
            div()
                .w(px(1.0))
                .h(px(20.0))
                .mx(px(4.0))
                .flex_none()
                .bg(tokens.hairline)
        };
        let groups = [nav, elements, connect, diagram.to_vec(), add];
        let mut bar = div()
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
            .overflow_x_scroll();
        let mut first = true;
        for group in groups.iter().filter(|g| !g.is_empty()) {
            if !first {
                bar = bar.child(rule());
            }
            first = false;
            bar = bar.children(entries(group, self, cx));
        }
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
