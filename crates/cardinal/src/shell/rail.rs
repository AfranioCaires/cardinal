//! The vertical tool rail, with the settings and rail mode buttons at its bottom.
//!
//! The tools offered come from [`crate::tools::Tool::for_kind`], so each diagram kind gets its own rail.
use crate::workspace::*;
use cardinal_i18n::tr;

use cardinal_core::DiagramKind;
use gpui::{div, prelude::*, px, Context, IntoElement, ParentElement, SharedString, Styled};

use crate::io::RailMode;
use crate::panels::drawer::Drawer;
use crate::theme::{Tokens, RAIL_W};
use crate::tools::Tool;

/// Width of the rail when it shows names.
const WIDE_W: f32 = 212.0;
/// How a rail entry is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// A square icon button with a tooltip.
    Icon,
    /// Icon, name and shortcut on one line.
    Row,
}

/// What a rail entry does when clicked.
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

/// A small heading over a group of entries in the open rail.
fn group_heading(tokens: &Tokens, text: &'static str, first: bool) -> gpui::Div {
    div()
        .px(px(8.0))
        .pt(px(if first { 2.0 } else { 10.0 }))
        .pb(px(4.0))
        .text_size(px(10.5))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(tokens.text_faint)
        .child(text)
}

impl Workspace {
    /// The rail mode in use: the saved one, except that a narrow window always shows icons.
    pub(crate) fn rail_mode(&self) -> RailMode {
        if self.narrow.get() {
            RailMode::Compact
        } else {
            self.settings.tool_rail
        }
    }

    /// Width the rail takes in the layout.
    pub(crate) fn rail_width(&self) -> f32 {
        match self.rail_mode() {
            RailMode::Wide => WIDE_W,
            RailMode::Compact => RAIL_W,
        }
    }

    /// Switches the rail mode, saves it, and pans every open document by the change in width so diagrams stay put on screen.
    pub(crate) fn set_rail_mode(&mut self, mode: RailMode, cx: &mut Context<Self>) {
        let before = self.rail_width();
        self.settings.tool_rail = mode;
        let shift = self.rail_width() - before;
        for doc in &mut self.docs {
            doc.ox -= shift;
        }
        self.settings.save();
        cx.notify();
    }

    /// Opens a closed rail with names, or closes an open one to icons.
    pub(crate) fn toggle_tool_names(&mut self, cx: &mut Context<Self>) {
        let next = match self.settings.tool_rail {
            RailMode::Compact => RailMode::Wide,
            RailMode::Wide => RailMode::Compact,
        };
        self.set_rail_mode(next, cx);
    }

    /// One clickable entry of the rail, drawn as `look`.
    fn rail_entry(
        &self,
        tokens: &Tokens,
        entry: Entry,
        i: usize,
        look: Look,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let active = match entry {
            Entry::Tool(tool) => tool == self.tool,
            Entry::Organize | Entry::Picture => false,
            Entry::Drawer(drawer) => self.shown_drawer() == Some(drawer),
        };
        let color = if active {
            tokens.accent_text
        } else {
            tokens.text_muted
        };
        let hov = tokens.hover;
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
        let base = div()
            .id(entry.id(i))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(6.0))
            .cursor_pointer()
            .when(active, |d| d.bg(tokens.accent_wash))
            .when(!active, |d| d.hover(move |s| s.bg(hov)))
            .on_click(cx.listener(move |this, _, window, cx| {
                match entry {
                    Entry::Tool(tool) => this.set_tool(tool, cx),
                    Entry::Organize => this.organize(cx),
                    Entry::Drawer(drawer) => this.toggle_drawer(drawer, cx),
                    Entry::Picture => this.pick_pictures(cx),
                }
                this.canvas_focus.focus(window, cx);
            }));
        match look {
            Look::Icon => {
                base.size(px(32.0))
                    .justify_center()
                    .child(glyph)
                    .tooltip(move |w, cx| {
                        gpui_component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                    })
            }
            Look::Row => base
                .h(px(30.0))
                .px(px(7.0))
                .gap(px(10.0))
                .child(glyph)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(px(12.5))
                        .text_color(if active {
                            tokens.accent_text
                        } else {
                            tokens.text
                        })
                        .child(entry.label()),
                )
                .when(!entry.key().is_empty(), |d| {
                    d.child(
                        div()
                            .h(px(18.0))
                            .px(px(5.0))
                            .flex()
                            .flex_none()
                            .items_center()
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(tokens.hairline)
                            .text_size(px(10.5))
                            .text_color(tokens.text_faint)
                            .child(entry.key()),
                    )
                }),
        }
    }

    /// Renders the tools of the active diagram kind in the current rail mode, with the settings and mode buttons at
    /// the bottom.
    ///
    /// Compact shows icons; Wide adds names, shortcuts and group headings.
    pub(crate) fn render_rail(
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
        let mode = self.rail_mode();
        let mut count = 0;
        let mut entries = |list: &[Entry], look: Look, this: &Self, cx: &mut Context<Self>| {
            list.iter()
                .map(|e| {
                    count += 1;
                    this.rail_entry(tokens, *e, count, look, cx)
                })
                .collect::<Vec<_>>()
        };
        let rule = || {
            div()
                .w(px(20.0))
                .h(px(1.0))
                .my(px(4.0))
                .flex_none()
                .bg(tokens.hairline)
        };
        let body = div()
            .id("rail-tools")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(2.0));
        let body = match mode {
            RailMode::Compact => body
                .items_center()
                .children(entries(&nav, Look::Icon, self, cx))
                .child(rule())
                .children(entries(&elements, Look::Icon, self, cx))
                .child(rule())
                .children(entries(&connect, Look::Icon, self, cx))
                .when(!diagram.is_empty(), |d| d.child(rule()))
                .children(entries(diagram, Look::Icon, self, cx))
                .child(rule())
                .children(entries(&add, Look::Icon, self, cx)),
            RailMode::Wide => body
                .w_full()
                .px(px(8.0))
                .child(group_heading(tokens, tr!("shell.tools_navigate"), true))
                .children(entries(&nav, Look::Row, self, cx))
                .child(group_heading(tokens, tr!("shell.tools_elements"), false))
                .children(entries(&elements, Look::Row, self, cx))
                .child(group_heading(tokens, tr!("shell.tools_connect"), false))
                .children(entries(&connect, Look::Row, self, cx))
                .when(!diagram.is_empty(), |d| {
                    d.child(group_heading(tokens, tr!("shell.tools_diagram"), false))
                })
                .children(entries(diagram, Look::Row, self, cx))
                .child(group_heading(tokens, tr!("shell.tools_add"), false))
                .children(entries(&add, Look::Row, self, cx)),
        };
        let (icon, tip) = match mode {
            RailMode::Compact => (
                gpui_kit_assets::IconName::PanelLeftOpen,
                tr!("shell.tools_expand"),
            ),
            RailMode::Wide => (
                gpui_kit_assets::IconName::PanelLeftClose,
                tr!("shell.tools_collapse"),
            ),
        };
        let names = crate::ui::icon_button(tokens, "rail-names", icon, false)
            .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(tip).build(w, cx))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_tool_names(cx)));
        let settings = crate::ui::icon_button(
            tokens,
            "rail-settings",
            gpui_kit_assets::IconName::Settings,
            false,
        )
        .tooltip(|w, cx| {
            gpui_component::tooltip::Tooltip::new(tr!("shell.settings_tip")).build(w, cx)
        })
        .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx)));
        let compact = mode == RailMode::Compact;
        let footer = div()
            .pb(px(10.0))
            .pt(px(6.0))
            .flex()
            .flex_none()
            .gap(px(2.0))
            .when(!compact, |d| d.w_full().px(px(8.0)).items_center())
            .when(compact, |d| d.flex_col())
            .child(settings)
            .when(!compact, |d| d.child(div().flex_1()))
            .when(!self.narrow.get(), |d| d.child(names));
        div()
            .id("rail")
            .w(px(self.rail_width()))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .when(compact, |d| d.items_center())
            .pt(px(8.0))
            .bg(tokens.chrome)
            .border_r_1()
            .border_color(tokens.hairline)
            .child(body)
            .child(footer)
    }
}
