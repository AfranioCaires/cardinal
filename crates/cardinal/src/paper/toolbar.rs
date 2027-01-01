//! The fixed toolbar over the pages: the style of the block, bold, italic and underline, text colour and highlight,
//! alignment, lists and the Insert menu. A narrow window folds the alignment into a menu.

use crate::theme::tokens::{inset, space};
use cardinal_core::model::{Flag, Mark};
use cardinal_core::paper::{edit, Align, BlockKind};
use cardinal_core::Color;
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, Rgba, SharedString, Styled, Window};
use gpui_component::button::Button;
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::{Disableable, Icon};
use gpui_kit_assets::IconName;

use crate::render::rgba;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;
use cardinal_editor::writing::{
    highlights, same_style, style_name, styles, text_colors, SlashItem,
};

/// The height of the document toolbar.
pub(crate) const TOOLBAR_H: f32 = 40.0;

/// Below this window width the four alignments fold into one menu.
const NARROW_W: f32 = 1100.0;

const ALIGNS: [(Align, IconName); 4] = [
    (Align::Start, IconName::TextAlignStart),
    (Align::Center, IconName::TextAlignCenter),
    (Align::End, IconName::TextAlignEnd),
    (Align::Justify, IconName::TextAlignJustify),
];

fn align_label(align: Align) -> &'static str {
    match align {
        Align::Start => tr!("paper.align.start"),
        Align::Center => tr!("paper.align.center"),
        Align::End => tr!("paper.align.end"),
        Align::Justify => tr!("paper.align.justify"),
    }
}

/// A square button of the toolbar showing `icon`; `on` washes it, with no border.
pub(crate) fn tool(
    tokens: &Tokens,
    id: impl Into<gpui::ElementId>,
    icon: IconName,
    on: bool,
) -> Button {
    ui::picked(ui::icon_button(tokens, id, icon, false), tokens, on)
        .text_color(if on { tokens.text } else { tokens.text_muted })
        .toggled(on)
}

/// A menu button of the toolbar: `face` and a small chevron.
pub(crate) fn dropdown(
    tokens: &Tokens,
    id: &'static str,
    name: &'static str,
    face: AnyElement,
) -> Button {
    ui::control(id, ui::ButtonVariant::Ghost, ui::ButtonSize::Default)
        .pl(px(inset::CONTROL))
        .pr(px(inset::ICON))
        .flex_none()
        .accessibility_label(name)
        .tooltip(name)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(space::INSIDE))
                .child(face)
                .child(ui::icon_sized(
                    IconName::ChevronDown,
                    tokens.text_muted,
                    ui::Region::Indicator,
                )),
        )
}

/// An icon with a bar of `color` under it, as the colour menus show the current colour.
fn swatched(tokens: &Tokens, icon: IconName, color: Option<Rgba>) -> AnyElement {
    div()
        .relative()
        .size(px(16.0))
        .child(ui::icon_sized(icon, tokens.text_muted, ui::Region::Toolbar))
        .child(
            div()
                .absolute()
                .left(px(3.0))
                .right(px(3.0))
                .bottom(px(-2.0))
                .h(px(2.5))
                .rounded(ui::radius(ui::Component::Chip))
                .when_some(color, |bar, color| bar.bg(color)),
        )
        .into_any_element()
}

/// A thin vertical rule between groups of the toolbar.
pub(crate) fn divider(tokens: &Tokens) -> impl IntoElement {
    div()
        .w(px(1.0))
        .h(px(16.0))
        .mx(px(space::RELATED))
        .flex_none()
        .bg(tokens.hairline)
}

impl Workspace {
    /// Gives the text blocks of the selection, or the selected text block, the style of `kind`, keeping their
    /// text, and goes on writing.
    pub(crate) fn paper_set_style(
        &mut self,
        kind: BlockKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.paper_caret().is_some() {
            self.paper_set_kind(kind, cx);
            self.paper.focus.focus(window, cx);
            return;
        }
        let Some(block) = self.paper.selected else {
            return;
        };
        if !self.selected_block().is_some_and(|b| b.kind.is_text()) {
            return;
        }
        self.paper_step(tr!("paper.edit.style"), |paper| {
            edit::set_kind(paper, block, kind)
        });
        self.paper_edit_block(block, None, window, cx);
    }

    /// Aligns the selected block.
    pub(crate) fn paper_set_align(
        &mut self,
        align: Align,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(block) = self.paper.selected else {
            return;
        };
        self.paper_step(tr!("paper.edit.align"), |paper| {
            edit::set_align(paper, block, align)
        });
        if self.paper_caret().is_some() {
            self.paper.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// Applies `mark` to the selected text as one undo step, or at a caret to the text typed next, and goes on
    /// writing.
    fn paper_mark(&mut self, mark: Mark, window: &mut Window, cx: &mut Context<Self>) {
        let Some(selection) = self.paper_caret() else {
            return;
        };
        self.paper.focus.focus(window, cx);
        if selection.is_collapsed() {
            self.paper.text.marks.set(mark);
            cx.notify();
            return;
        }
        if let Some(doc) = self.doc_mut() {
            doc.edit_paper_text(
                tr!("paper.edit.style"),
                cardinal_core::paper::undo::EditKind::Other,
                |paper, at| cardinal_core::paper::typing::apply_mark(paper, at, mark),
            );
        }
        cx.notify();
    }

    pub(crate) fn render_paper_toolbar(
        &self,
        tokens: &Tokens,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let narrow = f32::from(window.viewport_size().width) < NARROW_W;
        let selected = self.selected_block().cloned();
        let writable = selected.as_ref().is_some_and(|b| b.kind.is_text());
        let marking = self.paper_caret().is_some();
        let workspace = cx.entity().downgrade();
        let current = selected.as_ref().map(|b| b.kind.clone());
        let style_name = style_name(current.as_ref());
        let style = {
            let workspace = workspace.clone();
            let current = current.clone();
            ui::control(
                "paper-style",
                ui::ButtonVariant::Ghost,
                ui::ButtonSize::Default,
            )
            .pl(px(inset::CONTROL))
            .pr(px(inset::ICON))
            .flex_none()
            .disabled(!writable)
            .accessibility_label(tr!("paper.style.label"))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_color(tokens.text)
                    .child(
                        // Every name takes a zero-height slot, so the button is as wide as the longest one in
                        // the current language and the current name is drawn over them.
                        div()
                            .relative()
                            .flex()
                            .flex_col()
                            .whitespace_nowrap()
                            .children(styles().into_iter().map(|(name, _)| {
                                div()
                                    .h_0()
                                    .overflow_hidden()
                                    .child(SharedString::from(name))
                            }))
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left_0()
                                    .flex()
                                    .items_center()
                                    .child(SharedString::from(style_name)),
                            ),
                    )
                    .gap(px(space::INSIDE))
                    .child(ui::icon_sized(
                        IconName::ChevronDown,
                        tokens.text_muted,
                        ui::Region::Indicator,
                    )),
            )
            .dropdown_menu(move |menu, _, _| {
                styles().into_iter().fold(menu, |menu, (name, kind)| {
                    let workspace = workspace.clone();
                    let checked = current.as_ref().is_some_and(|c| same_style(c, &kind));
                    menu.item(PopupMenuItem::new(name).checked(checked).on_click(
                        move |_, window, cx| {
                            if let Some(workspace) = workspace.upgrade() {
                                let kind = kind.clone();
                                workspace
                                    .update(cx, |this, cx| this.paper_set_style(kind, window, cx));
                            }
                        },
                    ))
                })
            })
        };
        let flags = [
            (Flag::Bold, IconName::Bold, tr!("paper.mark.bold")),
            (Flag::Italic, IconName::Italic, tr!("paper.mark.italic")),
            (
                Flag::Underline,
                IconName::Underline,
                tr!("paper.mark.underline"),
            ),
        ]
        .map(|(flag, icon, name)| {
            let on = self.paper_flag(flag);
            tool(
                tokens,
                SharedString::from(format!("paper-{name}")),
                icon,
                on,
            )
            .disabled(!marking)
            .tooltip(name)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.paper_mark(Mark::Set(flag, !on), window, cx)
            }))
        });
        let color_menu = |id: &'static str,
                          name: &'static str,
                          icon: IconName,
                          shown: Option<Rgba>,
                          choices: [(&'static str, Option<Color>); 6],
                          highlight: bool| {
            let workspace = workspace.clone();
            let swatch_tokens = *tokens;
            dropdown(tokens, id, name, swatched(tokens, icon, shown))
                .disabled(!marking)
                .dropdown_menu(move |menu, _, _| {
                    choices.into_iter().fold(menu, |menu, (label, color)| {
                        let workspace = workspace.clone();
                        let tokens = swatch_tokens;
                        menu.item(
                            PopupMenuItem::element(move |_, _| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(space::RELATED))
                                    .child(
                                        div()
                                            .size(px(14.0))
                                            .rounded(ui::radius(ui::Component::Chip))
                                            .border_1()
                                            .border_color(tokens.hairline_strong)
                                            .when_some(color, |swatch, color| {
                                                swatch.bg(rgba(color))
                                            }),
                                    )
                                    .child(label)
                            })
                            .on_click(move |_, window, cx| {
                                if let Some(workspace) = workspace.upgrade() {
                                    let mark = if highlight {
                                        Mark::Highlight(color)
                                    } else {
                                        Mark::Color(color)
                                    };
                                    workspace
                                        .update(cx, |this, cx| this.paper_mark(mark, window, cx));
                                }
                            }),
                        )
                    })
                })
        };
        let rich = selected.as_ref().and_then(|b| b.kind.rich());
        let range = self
            .paper_block_range()
            .map(|(_, range)| range)
            .filter(|range| !range.is_empty());
        let shown_color = rich
            .zip(range)
            .and_then(|(rich, range)| rich.color(range))
            .map(rgba)
            .unwrap_or(tokens.text);
        let text_color = color_menu(
            "paper-text-color",
            tr!("paper.mark.color"),
            IconName::Baseline,
            Some(shown_color),
            text_colors(),
            false,
        );
        let highlight = color_menu(
            "paper-highlight",
            tr!("paper.mark.highlight"),
            IconName::Highlighter,
            None,
            highlights(),
            true,
        );
        let align = selected.as_ref().map(|b| b.align);
        let aligns: Vec<AnyElement> = if narrow {
            let shown = ALIGNS
                .iter()
                .find(|(a, _)| Some(*a) == align)
                .map_or(IconName::TextAlignStart, |(_, icon)| *icon);
            let workspace = workspace.clone();
            vec![dropdown(
                tokens,
                "paper-align",
                tr!("paper.align.label"),
                ui::icon_sized(shown, tokens.text_muted, ui::Region::Toolbar).into_any_element(),
            )
            .disabled(selected.is_none())
            .dropdown_menu(move |menu, _, _| {
                ALIGNS.into_iter().fold(menu, |menu, (choice, icon)| {
                    let workspace = workspace.clone();
                    menu.item(
                        PopupMenuItem::new(align_label(choice))
                            .icon(Icon::new(icon))
                            .checked(align == Some(choice))
                            .on_click(move |_, window, cx| {
                                if let Some(workspace) = workspace.upgrade() {
                                    workspace.update(cx, |this, cx| {
                                        this.paper_set_align(choice, window, cx)
                                    });
                                }
                            }),
                    )
                })
            })
            .into_any_element()]
        } else {
            ALIGNS
                .into_iter()
                .map(|(choice, icon)| {
                    tool(
                        tokens,
                        SharedString::from(format!("paper-align-{choice:?}")),
                        icon,
                        align == Some(choice),
                    )
                    .disabled(selected.is_none())
                    .tooltip(align_label(choice))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.paper_set_align(choice, window, cx)
                    }))
                    .into_any_element()
                })
                .collect()
        };
        let lists = [SlashItem::Bullets, SlashItem::Numbers].map(|item| {
            let on = current
                .as_ref()
                .zip(item.kind())
                .is_some_and(|(c, k)| same_style(c, &k));
            let label = if item == SlashItem::Bullets {
                tr!("paper.style.bullets")
            } else {
                tr!("paper.style.numbers")
            };
            tool(
                tokens,
                SharedString::from(format!("paper-list-{label}")),
                super::editor::slash_icon(&item),
                on,
            )
            .disabled(!writable)
            .tooltip(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                let kind = if on {
                    BlockKind::paragraph("")
                } else {
                    item.kind().unwrap_or_else(|| BlockKind::paragraph(""))
                };
                this.paper_set_style(kind, window, cx)
            }))
        });
        let open = self.paper.insert.as_ref().is_some_and(|m| m.items);
        let anchor = self.paper.insert_button.clone();
        let insert = div()
            .relative()
            .flex_none()
            .child(
                ui::picked(
                    ui::control(
                        "paper-insert",
                        ui::ButtonVariant::Ghost,
                        ui::ButtonSize::Default,
                    ),
                    tokens,
                    open,
                )
                .pl(px(inset::CONTROL))
                .pr(px(inset::ICON))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::TIGHT))
                        .text_color(tokens.text)
                        .child(tr!("paper.insert.label"))
                        .child(ui::icon_sized(
                            IconName::ChevronDown,
                            tokens.text_muted,
                            ui::Region::Indicator,
                        )),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    let bounds = this.paper.insert_button.get();
                    let at = gpui::point(
                        bounds.origin.x - px(2.0),
                        bounds.origin.y + bounds.size.height + px(2.0),
                    );
                    this.toggle_insert_menu(at, window, cx)
                })),
            )
            .child(
                gpui::canvas(move |bounds, _, _| anchor.set(bounds), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            );
        div()
            .id("paper-toolbar")
            .h(px(TOOLBAR_H))
            .flex_none()
            .px(px(inset::CONTROL))
            .flex()
            .items_center()
            .gap(px(space::TIGHT))
            .bg(tokens.chrome)
            .border_b_1()
            .border_color(tokens.hairline)
            .overflow_hidden()
            .child(style)
            .child(divider(tokens))
            .children(flags)
            .child(divider(tokens))
            .child(text_color)
            .child(highlight)
            .child(divider(tokens))
            .children(aligns)
            .child(divider(tokens))
            .children(lists)
            .child(divider(tokens))
            .child(insert)
            .into_any_element()
    }
}
