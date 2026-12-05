//! The fixed toolbar over the pages: the style of the block, its alignment, lists and the Insert menu.

use cardinal_core::model::RichText;
use cardinal_core::paper::{edit, Align, BlockKind};
use cardinal_core::project::ModelId;
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, SharedString, Styled, Window};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::{Disableable, Icon, Sizable};
use gpui_kit_assets::IconName;

use super::editor::SlashItem;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// The styles a text block can take, in the order the style menu lists them.
fn styles() -> Vec<(String, BlockKind)> {
    let empty = || RichText::new("");
    let mut out = vec![(
        tr!("paper.style.paragraph").to_string(),
        BlockKind::Paragraph { text: empty() },
    )];
    for item in [
        SlashItem::Heading(1),
        SlashItem::Heading(2),
        SlashItem::Heading(3),
        SlashItem::Bullets,
        SlashItem::Numbers,
        SlashItem::Quote,
        SlashItem::Code,
    ] {
        if let Some(kind) = item.kind() {
            out.push((item.label(), kind));
        }
    }
    out
}

/// Whether `a` and `b` are the same style, whatever their text.
fn same_style(a: &BlockKind, b: &BlockKind) -> bool {
    match (a, b) {
        (BlockKind::Heading { level: x, .. }, BlockKind::Heading { level: y, .. }) => x == y,
        (BlockKind::ListItem { ordered: x, .. }, BlockKind::ListItem { ordered: y, .. }) => x == y,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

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

impl Workspace {
    /// Gives the selected text block the style of `kind`, keeping its text, and goes on writing it.
    pub(crate) fn paper_set_style(
        &mut self,
        kind: BlockKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(block) = self.paper.selected else {
            return;
        };
        if !self.selected_block().is_some_and(|b| b.kind.is_text()) {
            return;
        }
        let caret = self.paper.input.read(cx).cursor();
        self.paper_step(tr!("paper.edit.style"), |paper| {
            edit::set_kind(paper, block, kind)
        });
        self.paper_edit_block(block, Some(caret), window, cx);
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
        let writing = self.paper.editing.is_some();
        self.paper_step(tr!("paper.edit.align"), |paper| {
            edit::set_align(paper, block, align)
        });
        if writing {
            self.paper_edit_block(block, None, window, cx);
        }
        cx.notify();
    }

    pub(crate) fn render_paper_toolbar(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self.selected_block().cloned();
        let writable = selected.as_ref().is_some_and(|b| b.kind.is_text());
        let workspace = cx.entity().downgrade();
        let current = selected.as_ref().map(|b| b.kind.clone());
        let style_name = current
            .as_ref()
            .and_then(|kind| styles().into_iter().find(|(_, s)| same_style(s, kind)))
            .map_or_else(
                || tr!("paper.style.paragraph").to_string(),
                |(name, _)| name,
            );
        let style = {
            let workspace = workspace.clone();
            let current = current.clone();
            Button::new("paper-style")
                .ghost()
                .small()
                .h(px(28.0))
                .disabled(!writable)
                .accessibility_label(tr!("paper.style.label"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .min_w(px(96.0))
                        .justify_between()
                        .child(SharedString::from(style_name))
                        .child(ui::icon(IconName::ChevronDown, tokens.text_muted, 13.0)),
                )
                .dropdown_menu(move |menu, _, _| {
                    styles().into_iter().fold(menu, |menu, (name, kind)| {
                        let workspace = workspace.clone();
                        let checked = current.as_ref().is_some_and(|c| same_style(c, &kind));
                        menu.item(PopupMenuItem::new(name).checked(checked).on_click(
                            move |_, window, cx| {
                                if let Some(workspace) = workspace.upgrade() {
                                    let kind = kind.clone();
                                    workspace.update(cx, |this, cx| {
                                        this.paper_set_style(kind, window, cx)
                                    });
                                }
                            },
                        ))
                    })
                })
        };
        let align = selected.as_ref().map(|b| b.align);
        let aligns = ALIGNS.into_iter().map(|(choice, icon)| {
            ui::icon_button_if(
                tokens,
                SharedString::from(format!("paper-align-{choice:?}")),
                icon,
                align == Some(choice),
                selected.is_some(),
            )
            .tooltip(align_label(choice))
            .on_click(
                cx.listener(move |this, _, window, cx| this.paper_set_align(choice, window, cx)),
            )
        });
        let lists = [SlashItem::Bullets, SlashItem::Numbers].map(|item| {
            let on = current
                .as_ref()
                .zip(item.kind())
                .is_some_and(|(c, k)| same_style(c, &k));
            let label = item.label();
            ui::icon_button_if(
                tokens,
                SharedString::from(format!("paper-list-{}", item.label())),
                item.icon(),
                on,
                writable,
            )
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
        let models: Vec<(ModelId, String)> = self
            .doc()
            .map(|d| {
                d.models()
                    .into_iter()
                    .map(|(id, _, name)| (id, name))
                    .collect()
            })
            .unwrap_or_default();
        let insert = Button::new("paper-insert")
            .ghost()
            .small()
            .h(px(28.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(tr!("paper.insert.label"))
                    .child(ui::icon(IconName::ChevronDown, tokens.text_muted, 13.0)),
            )
            .dropdown_menu(move |menu, window, cx| {
                let target = workspace.clone();
                let entry = move |item: SlashItem| {
                    let workspace = target.clone();
                    PopupMenuItem::new(item.label())
                        .icon(Icon::new(item.icon()))
                        .on_click(move |_, window, cx| {
                            if let Some(workspace) = workspace.upgrade() {
                                let item = item.clone();
                                workspace
                                    .update(cx, |this, cx| this.paper_insert(item, window, cx));
                            }
                        })
                };
                let mut menu = menu.item(entry(SlashItem::Image));
                if models.is_empty() {
                    menu = menu.item(entry(SlashItem::Diagram(ModelId::default(), String::new())));
                } else {
                    let models = models.clone();
                    let entry_of = entry.clone();
                    menu = menu.submenu(
                        tr!("paper.insert.diagram"),
                        window,
                        cx,
                        move |menu, _, _| {
                            models.iter().fold(menu, |menu, (id, name)| {
                                let item = SlashItem::Diagram(id.clone(), name.clone());
                                menu.item(entry_of(item))
                            })
                        },
                    );
                }
                [
                    None,
                    Some(SlashItem::Table),
                    Some(SlashItem::Code),
                    Some(SlashItem::Quote),
                    None,
                    Some(SlashItem::Divider),
                    Some(SlashItem::PageBreak),
                    Some(SlashItem::Toc),
                ]
                .into_iter()
                .fold(menu, |menu, item| match item {
                    Some(item) => menu.item(entry(item)),
                    None => menu.separator(),
                })
            });
        div()
            .id("paper-toolbar")
            .h(px(40.0))
            .flex_none()
            .px(px(8.0))
            .flex()
            .items_center()
            .gap(px(2.0))
            .bg(tokens.chrome)
            .border_b_1()
            .border_color(tokens.hairline)
            .child(style)
            .child(divider(tokens))
            .children(aligns)
            .child(divider(tokens))
            .children(lists)
            .child(div().flex_1())
            .child(insert)
            .into_any_element()
    }
}

/// A thin vertical rule between groups of the toolbar.
fn divider(tokens: &Tokens) -> impl IntoElement {
    div().w(px(1.0)).h(px(18.0)).mx(px(6.0)).bg(tokens.hairline)
}
