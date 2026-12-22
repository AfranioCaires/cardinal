//! The tools of the editor: the rail on the left by default, with or without the tools' names as the rail mode
//! setting says, or a floating bar at the bottom centre of the canvas when the view setting asks for it.
//!
//! The tools offered come from [`crate::tools::Tool::for_kind`], so each diagram kind gets its own set.
use crate::theme::tokens::{inset, space};
use crate::ui::{self, TextRoleExt as _};
use crate::workspace::*;
use cardinal_i18n::tr;
use gpui_component::scroll::Scrollbar;

use cardinal_core::DiagramKind;
use gpui::{div, prelude::*, px, Context, IntoElement, ParentElement, SharedString, Styled};

use crate::panels::drawer::Drawer;
use crate::settings::RailMode;
use crate::theme::{Tokens, RAIL_W};
use crate::tools::Tool;

/// Width of the rail when it shows names.
const WIDE_W: f32 = 212.0;
/// Height of the fades at the ends of the tool rail that show it scrolls.
const RAIL_FADE: f32 = 24.0;

/// How a rail entry is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// A square icon button with a tooltip.
    Icon,
    /// Icon, name and shortcut on one line.
    Row,
}

impl Look {
    /// The icon step: a bare icon fills the rail column, an icon beside a name sits at the list row step.
    fn region(self) -> ui::Region {
        match self {
            Look::Icon => ui::Region::Rail,
            Look::Row => ui::Region::ListRow,
        }
    }
}

/// What a tool bar entry does when clicked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Tool(Tool),
    Organize,
    Drawer(Drawer),
    /// Asks for image files and places them.
    Picture,
    /// Opens the cards of the style presets.
    Appearance,
}

impl Entry {
    fn label(self) -> &'static str {
        match self {
            Entry::Tool(tool) => tool.label(),
            Entry::Organize => tr!("shell.organize"),
            Entry::Drawer(drawer) => drawer.label(),
            Entry::Picture => tr!("shell.add_picture"),
            Entry::Appearance => tr!("tools.appearance"),
        }
    }

    fn key(self) -> &'static str {
        match self {
            Entry::Tool(tool) => tool.key(),
            Entry::Organize => "Ctrl L",
            Entry::Drawer(_) | Entry::Picture | Entry::Appearance => "",
        }
    }

    fn id(self, i: usize) -> SharedString {
        match self {
            Entry::Tool(_) => SharedString::from(format!("tool-{i}")),
            Entry::Organize => SharedString::from("rail-organize"),
            Entry::Drawer(drawer) => SharedString::from(format!("rail-drawer-{drawer:?}")),
            Entry::Picture => SharedString::from("rail-picture"),
            Entry::Appearance => SharedString::from("appearance"),
        }
    }
}

/// A small heading over a group of entries in the open rail.
fn group_heading(tokens: &Tokens, text: &'static str, first: bool) -> gpui::Div {
    div()
        .px(px(inset::CONTROL))
        .when(!first, |d| d.pt(px(space::ROWS)))
        .pb(px(space::LABEL))
        .text_size(ui::text_size(ui::TextRole::Chip))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(tokens.text_faint)
        .child(text)
}

impl Workspace {
    /// The rail mode in use: the saved one, except that a narrow window, a document or a presentation always shows
    /// icons, since there are no tools to name.
    pub(crate) fn rail_mode(&self) -> RailMode {
        if self.narrow.get() || !self.rail_has_tools() {
            RailMode::Compact
        } else {
            self.settings.tool_rail
        }
    }

    /// Width of the rail itself in the current rail mode.
    fn rail_own_width(&self) -> f32 {
        match self.rail_mode() {
            RailMode::Wide => WIDE_W,
            RailMode::Compact => RAIL_W,
        }
    }

    /// Whether the editor has tools for the rail. A document or a presentation has none, and a rail holding only the
    /// project and settings buttons is not drawn: both stay in the palette, the app menu and their shortcuts.
    pub(crate) fn rail_has_tools(&self) -> bool {
        !self.paper_is_open() && !self.slides_open()
    }

    /// Width the tool rail takes in the layout: none while the tools float or the editor has no tools for it.
    pub(crate) fn rail_width(&self) -> f32 {
        if self.settings.floating_tools || !self.rail_has_tools() {
            0.0
        } else {
            self.rail_own_width()
        }
    }

    /// Switches the rail mode, saves it, and pans every open document by the change in width so diagrams stay put on
    /// screen.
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

    /// One clickable entry of the rail or the bar, drawn as `look`.
    fn rail_entry(
        &self,
        tokens: &Tokens,
        entry: Entry,
        i: usize,
        look: Look,
        cx: &mut Context<Self>,
    ) -> gpui_component::button::Button {
        let active = match entry {
            Entry::Tool(tool) => tool == self.tool,
            Entry::Organize | Entry::Picture => false,
            Entry::Appearance => self.appearance_open,
            Entry::Drawer(drawer) => self.shown_drawer() == Some(drawer),
        };
        let color = if active {
            tokens.text
        } else {
            tokens.text_muted
        };
        let region = look.region();
        let size = region.icon().px();
        let glyph = match entry {
            Entry::Tool(tool) => div()
                .relative()
                .size(px(size))
                .flex_none()
                .child(
                    gpui::canvas(
                        |_, _, _| {},
                        move |b, _, window, cx| {
                            crate::tools::paint_glyph(tool, b, color, window, cx)
                        },
                    )
                    .size_full(),
                )
                .when_some(tool.cue(), |d, cue| {
                    d.child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_role(ui::TextRole::Chip)
                            .text_color(color)
                            .child(cue),
                    )
                })
                .into_any_element(),
            Entry::Organize | Entry::Drawer(_) | Entry::Picture | Entry::Appearance => {
                let icon = match entry {
                    Entry::Drawer(drawer) => drawer.icon(),
                    Entry::Picture => gpui_kit_assets::IconName::ImagePlus,
                    Entry::Appearance => gpui_kit_assets::IconName::Palette,
                    _ => gpui_kit_assets::IconName::LayoutDashboard,
                };
                div()
                    .size(px(size))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .child(crate::ui::icon_sized(icon, color, region))
                    .into_any_element()
            }
        };
        let tip = match entry.key() {
            "" => entry.label().to_string(),
            key => format!("{}  {key}", entry.label()),
        };
        let base = ui::picked(ui::plain_button(entry.id(i)), tokens, active);
        let base = ui::tooltip_side(base, ui::Region::Rail)
            .flex()
            .flex_none()
            .items_center()
            .rounded(ui::radius(ui::Component::Control))
            .on_click(cx.listener(move |this, _, window, cx| {
                match entry {
                    Entry::Tool(tool) => this.set_tool(tool, cx),
                    Entry::Organize => this.organize(cx),
                    Entry::Drawer(drawer) => this.toggle_drawer(drawer, cx),
                    Entry::Picture => this.pick_pictures(cx),
                    // Its popover opens and closes itself, and keeps the focus while it shows.
                    Entry::Appearance => return,
                }
                this.canvas_focus.focus(window, cx);
            }));
        match look {
            Look::Icon => base
                .size(px(32.0))
                .justify_center()
                .child(glyph)
                .tooltip(tip),
            Look::Row => base
                .h(ui::height(ui::Control::ListRow))
                .px(px(inset::CONTROL))
                .gap(px(space::INSIDE))
                .child(glyph)
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(if active {
                            tokens.text
                        } else {
                            tokens.text_muted
                        })
                        .child(entry.label()),
                )
                .when(!entry.key().is_empty(), |d| {
                    d.child(
                        div()
                            .h(px(18.0))
                            .px(px(inset::ICON))
                            .flex()
                            .flex_none()
                            .items_center()
                            .rounded(ui::radius(ui::Component::Chip))
                            .border_1()
                            .border_color(tokens.hairline)
                            .text_size(ui::text_size(ui::TextRole::Chip))
                            .text_color(tokens.text_faint)
                            .child(entry.key()),
                    )
                }),
        }
    }

    /// The entries for the active diagram kind, in groups under their headings: navigate, elements, connect,
    /// organize, then the drawers and pictures. Empty groups are left out.
    fn tool_groups(&self) -> Vec<(&'static str, Vec<Entry>)> {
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
        let organize = kind.spec().layout != cardinal_core::kinds::Layout::ByHand;
        let diagram: Vec<Entry> = [
            organize.then_some(Entry::Organize),
            self.doc().is_some().then_some(Entry::Appearance),
        ]
        .into_iter()
        .flatten()
        .collect();
        let add: Vec<Entry> = Drawer::ALL
            .into_iter()
            .filter(|d| d.fits(kind))
            .map(Entry::Drawer)
            .chain([Entry::Picture])
            .collect();
        [
            (
                tr!("shell.tools_navigate"),
                entries(tools.get(..split).unwrap_or_default()),
            ),
            (
                tr!("shell.tools_elements"),
                entries(tools.get(split..link_at).unwrap_or_default()),
            ),
            (
                tr!("shell.tools_connect"),
                entries(tools.get(link_at..).unwrap_or_default()),
            ),
            (tr!("shell.tools_diagram"), diagram),
            (tr!("shell.tools_add"), add),
        ]
        .into_iter()
        .filter(|(_, group)| !group.is_empty())
        .collect()
    }

    /// The groups of entries as buttons drawn as `look`: icons with `rule` between groups, or rows under group
    /// headings.
    fn tool_buttons<E: IntoElement>(
        &self,
        tokens: &Tokens,
        look: Look,
        rule: impl Fn() -> E,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let mut out = Vec::new();
        let mut count = 0;
        for (i, (heading, group)) in self.tool_groups().iter().enumerate() {
            match look {
                Look::Row => out.push(group_heading(tokens, heading, i == 0).into_any_element()),
                Look::Icon if i > 0 => out.push(rule().into_any_element()),
                Look::Icon => {}
            }
            for entry in group {
                count += 1;
                let button = self.rail_entry(tokens, *entry, count, look, cx);
                out.push(match entry {
                    Entry::Appearance => self.appearance_picker(button, cx),
                    _ => button.into_any_element(),
                });
            }
        }
        out
    }

    /// The button that opens Settings, at the foot of the rail or beside the project button on the floating bar.
    fn settings_button(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> gpui_component::button::Button {
        ui::region_icon_button(
            tokens,
            ui::Region::Rail,
            "rail-settings",
            gpui_kit_assets::IconName::Settings,
            false,
        )
        .tooltip(tr!("shell.settings_tip"))
        .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx)))
    }

    /// The button that opens the project panel, pressed while the panel shows.
    fn project_button(
        &self,
        tokens: &Tokens,
        open: bool,
        look: Look,
        cx: &mut Context<Self>,
    ) -> gpui_component::button::Button {
        let icon = gpui_kit_assets::IconName::Folder;
        let button = match look {
            Look::Icon => {
                ui::region_icon_button(tokens, ui::Region::Rail, "rail-project", icon, open)
            }
            Look::Row => {
                let color = if open { tokens.text } else { tokens.text_muted };
                ui::picked(ui::plain_button("rail-project"), tokens, open)
                    .w_full()
                    .h(ui::height(ui::Control::ListRow))
                    .px(px(inset::CONTROL))
                    .gap(px(space::INSIDE))
                    .flex()
                    .flex_none()
                    .items_center()
                    .rounded(ui::radius(ui::Component::Control))
                    .child(ui::icon_sized(icon, color, look.region()))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .text_color(color)
                            .child(tr!("shell.project.title")),
                    )
            }
        };
        ui::tooltip_side(button, ui::Region::Rail)
            .tooltip(tr!("shell.project.tip"))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_project_panel(cx)))
    }

    /// Renders the tools of the active diagram kind as the rail on the left, with the settings and rail mode buttons
    /// at its foot.
    ///
    /// Compact shows icons; Wide adds names, shortcuts and group headings.
    pub(crate) fn render_rail(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rule = || {
            div()
                .w(px(space::SECTIONS))
                .h(px(1.0))
                .my(px(space::TIGHT))
                .flex_none()
                .bg(tokens.hairline)
        };
        let compact = self.rail_mode() == RailMode::Compact;
        let look = if compact { Look::Icon } else { Look::Row };
        let tools = div()
            .id("rail-tools")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.rail_scroll)
            .flex()
            .flex_col()
            .when(compact, |d| d.items_center())
            .when(!compact, |d| d.px(px(inset::CONTROL)))
            .gap(px(space::TIGHT))
            .when(self.rail_has_tools(), |body| {
                body.children(self.tool_buttons(tokens, look, rule, cx))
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
            .child(Scrollbar::new(&self.rail_scroll))
            .when(scrolled > 0.5, |d| d.child(fade(true)))
            .when(room - scrolled > 0.5, |d| d.child(fade(false)));
        let open = self.settings.project_panel != crate::settings::ProjectPanel::Closed;
        let project = div()
            .w_full()
            .flex()
            .flex_none()
            .flex_col()
            .when(compact, |d| d.items_center())
            .when(!compact, |d| d.px(px(inset::CONTROL)))
            .pb(px(space::RELATED))
            .mb(px(space::RELATED))
            .border_b_1()
            .border_color(tokens.hairline)
            .child(self.project_button(tokens, open, look, cx));
        let settings = self.settings_button(tokens, cx);
        let (icon, tip) = if compact {
            (
                gpui_kit_assets::IconName::PanelLeftOpen,
                tr!("shell.tools_expand"),
            )
        } else {
            (
                gpui_kit_assets::IconName::PanelLeftClose,
                tr!("shell.tools_collapse"),
            )
        };
        let names = ui::region_icon_button(tokens, ui::Region::Rail, "rail-names", icon, false)
            .tooltip(tip)
            .on_click(cx.listener(|this, _, _, cx| this.toggle_tool_names(cx)));
        let named = !self.narrow.get() && self.rail_has_tools();
        let footer = div()
            .pt(px(space::RELATED))
            .flex()
            .flex_none()
            .gap(px(space::TIGHT))
            .when(!compact, |d| {
                d.w_full().px(px(inset::CONTROL)).items_center()
            })
            .when(compact, |d| d.flex_col().items_center());
        // The names button keeps its place when the rail widens or narrows: last in the column, first in the row,
        // both at the rail's bottom left, so a second click undoes the first without chasing it.
        let names = named.then_some(names);
        let footer = if compact {
            footer.child(settings).children(names)
        } else {
            footer.children(names).child(div().flex_1()).child(settings)
        };
        div()
            .id("rail")
            .w(px(self.rail_own_width()))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(inset::CONTROL))
            .pb(px(inset::CONTROL))
            .bg(tokens.chrome)
            .border_r_1()
            .border_color(tokens.hairline)
            .when(self.doc().is_some(), |d| d.child(project))
            .child(body)
            .child(footer)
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
                .h(ui::height(ui::Control::Chip))
                .mx(px(space::TIGHT))
                .flex_none()
                .bg(tokens.hairline)
        };
        let bar = div()
            .id("toolbar")
            .flex()
            .items_center()
            .gap(px(space::TIGHT))
            .p(px(inset::POPOVER))
            .min_w(px(0.0))
            .rounded(ui::radius(ui::Component::Menu))
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline)
            .shadow(ui::shadow(tokens, ui::Elevation::Floating))
            .occlude()
            .overflow_x_scroll()
            .child(self.project_button(
                tokens,
                self.settings.project_panel != crate::settings::ProjectPanel::Closed,
                Look::Icon,
                cx,
            ))
            .child(self.settings_button(tokens, cx))
            .child(rule())
            .children(self.tool_buttons(tokens, Look::Icon, rule, cx));
        // The bar keeps clear of the minimap in the bottom right corner, and as far from the left edge, so it stays
        // centred on the canvas.
        let side = if self.minimap_shown() {
            inset::OVERLAY + crate::canvas::minimap::W + crate::canvas::minimap::MARGIN
        } else {
            inset::OVERLAY
        };
        div()
            .absolute()
            .left(px(side))
            .right(px(side))
            .bottom(px(inset::OVERLAY))
            .flex()
            .justify_center()
            .child(bar)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::Cmd;
    use crate::settings::RailMode;
    use crate::shell::modal::tests::{settle, window};
    use cardinal_core::DiagramKind;
    use gpui::TestAppContext;

    #[gpui::test]
    fn the_rail_mode_setting_shows_the_tool_names_and_keeps_the_diagram_put(
        cx: &mut TestAppContext,
    ) {
        let (cx, workspace) = window(cx);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.run_cmd(Cmd::New(DiagramKind::Flowchart), window, cx)
            })
        });
        settle(cx);
        let state = |cx: &mut gpui::VisualTestContext| {
            workspace.read_with(cx, |this, _| {
                (this.rail_width(), this.doc().map_or(0.0, |doc| doc.ox))
            })
        };
        let (narrow, ox) = state(cx);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.run_cmd(Cmd::Rail(RailMode::Wide), window, cx)
            })
        });
        let (wide, moved) = state(cx);
        assert!(wide > narrow);
        assert!((ox - moved - (wide - narrow)).abs() < 0.01);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.run_cmd(Cmd::ToolNames, window, cx))
        });
        assert_eq!(state(cx), (narrow, ox));
    }
}
