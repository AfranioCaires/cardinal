//! The side panel of a paper: its properties (or those of the selected diagram block), its comments and its text.

use crate::theme::tokens::{SPACE_10, SPACE_12, SPACE_2, SPACE_4, SPACE_6, SPACE_8};
use cardinal_core::paper::{edit, Align, BlockId, BlockKind, Cover, Linked, Paper, Status};
use cardinal_core::presentation::DiagramCrop;
use cardinal_i18n::tr;
use cardinal_paper::Aesthetic;
use gpui::{
    div, prelude::*, px, AnyElement, App, Context, Div, ElementId, Focusable, FontWeight,
    SharedString, Styled, Window,
};
use gpui::{img, ObjectFit};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tab::{Tab, TabBar};
use gpui_component::{Icon, Sizable};
use gpui_kit_assets::IconName;

mod live;

use crate::theme::{Tokens, MONO_FONT};
use crate::ui;
use crate::workspace::{Tone, Workspace};

/// A text box of the document's properties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Name,
    Code,
    Version,
    Date,
    Highlight,
}

/// The width the diagram block's Width choices set, in their order.
const WIDTHS: [f32; 3] = [0.5, 0.75, 1.0];

/// The heading of the panel's first group.
fn title(tokens: &Tokens, text: impl Into<SharedString>) -> Div {
    div()
        .pt(px(SPACE_10))
        .pb(px(SPACE_6))
        .px(px(SPACE_12))
        .text_size(ui::text_size(ui::TextRole::Control))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tokens.text)
        .child(text.into())
}

/// The heading of a later group, under a rule.
fn section(tokens: &Tokens, text: impl Into<SharedString>) -> Div {
    div()
        .h(ui::height(ui::Control::ListRow))
        .mt(px(SPACE_8))
        .px(px(SPACE_12))
        .flex()
        .items_center()
        .border_t_1()
        .border_color(tokens.hairline)
        .text_size(ui::text_size(ui::TextRole::Control))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tokens.text)
        .child(text.into())
}

/// A labelled row: the name on the left, the value filling the rest.
fn row(tokens: &Tokens, label: &str, value: impl IntoElement) -> Div {
    div()
        .min_h(px(32.0))
        .px(px(SPACE_12))
        .flex()
        .items_center()
        .gap(px(SPACE_8))
        .child(
            div()
                .w(px(104.0))
                .flex_none()
                .truncate()
                .text_size(ui::text_size(ui::TextRole::Control))
                .text_color(tokens.text_muted)
                .child(SharedString::from(label.to_string())),
        )
        .child(div().flex_1().min_w(px(0.0)).child(value))
}

/// A count of the Content group: the name, then the number in mono type.
fn count(tokens: &Tokens, label: &str, value: usize) -> Div {
    div()
        .h(px(24.0))
        .px(px(SPACE_12))
        .flex()
        .items_center()
        .justify_between()
        .text_size(ui::text_size(ui::TextRole::Control))
        .child(SharedString::from(label.to_string()))
        .child(
            div()
                .font_family(MONO_FONT)
                .text_size(ui::text_size(ui::TextRole::Chip))
                .text_color(tokens.text_muted)
                .child(SharedString::from(value.to_string())),
        )
}

/// The look of a field that is read, not typed into.
fn field(tokens: &Tokens) -> Div {
    div()
        .h(ui::height(ui::Control::Button))
        .px(px(SPACE_8))
        .flex()
        .items_center()
        .gap(px(SPACE_6))
        .rounded(ui::radius(ui::Component::Control))
        .bg(tokens.chrome)
        .border_1()
        .border_color(tokens.hairline_strong)
        .text_size(ui::text_size(ui::TextRole::Control))
        .overflow_hidden()
}

/// A menu field showing `label`, whose menu `menu` fills.
pub(super) fn select(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    menu: impl Fn(PopupMenu) -> PopupMenu + 'static,
) -> AnyElement {
    Button::new(id)
        .outline()
        .small()
        .w_full()
        .h(ui::height(ui::Control::Button))
        .pl(px(SPACE_8))
        .pr(px(SPACE_6))
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(SPACE_6))
                .min_w(px(0.0))
                .font_weight(FontWeight::NORMAL)
                .child(div().truncate().child(label.into()))
                .child(ui::icon_sized(
                    IconName::ChevronDown,
                    tokens.text_muted,
                    ui::IconSize::Small,
                )),
        )
        .dropdown_menu(move |popup, _, _| menu(popup))
        .into_any_element()
}

/// Segmented choices drawn as icons, with `selected` raised.
fn icon_choices(
    id: &'static str,
    icons: &[(IconName, &'static str)],
    selected: Option<usize>,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    TabBar::new(id)
        .segmented()
        .small()
        .w_full()
        .when_some(selected, |bar, index| bar.selected_index(index))
        .on_click(move |index, window, cx| on_pick(*index, window, cx))
        .children(
            icons
                .iter()
                .map(|(icon, name)| Tab::new().icon(Icon::new(*icon)).aria_label(*name)),
        )
        .into_any_element()
}

/// A small action button of the panel.
fn action(id: &'static str, icon: IconName, label: &'static str, outline: bool) -> Button {
    let button = Button::new(id)
        .small()
        .h(ui::height(ui::Control::Button))
        .px(px(SPACE_8))
        .text_size(ui::text_size(ui::TextRole::Control))
        .icon(Icon::new(icon))
        .label(label);
    if outline {
        button.outline()
    } else {
        button.ghost()
    }
}

impl Workspace {
    /// Changes the open paper's properties as one undo step.
    fn set_paper_props(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Paper)) {
        self.paper_step(tr!("paper.edit.props"), change);
        cx.notify();
    }

    /// Takes what was typed into a box of the properties.
    pub(crate) fn paper_field_done(&mut self, which: Field, cx: &mut Context<Self>) {
        let input = match which {
            Field::Name => &self.paper.name_input,
            Field::Code => &self.paper.code_input,
            Field::Version => &self.paper.version_input,
            Field::Date => &self.paper.date_input,
            Field::Highlight => &self.paper.highlight_input,
        };
        let value = input.read(cx).value().trim().to_string();
        let Some(paper) = self.doc().and_then(|d| d.paper()) else {
            return;
        };
        let props = &paper.props;
        let unchanged = match which {
            Field::Name => value.is_empty() || paper.name == value,
            Field::Code => props.code == value,
            Field::Version => props.version == value,
            Field::Date => props.date == value,
            Field::Highlight => props.highlight == value,
        };
        if unchanged {
            return;
        }
        let label = if which == Field::Name {
            tr!("paper.edit.rename")
        } else {
            tr!("paper.edit.props")
        };
        if let Some(doc) = self.doc_mut() {
            doc.edit_paper(label, |paper| match which {
                Field::Name => paper.name = value,
                Field::Code => paper.props.code = value,
                Field::Version => paper.props.version = value,
                Field::Date => paper.props.date = value,
                Field::Highlight => paper.props.highlight = value,
            });
        }
        cx.notify();
    }

    /// Asks for an image and makes it the cover's logo.
    fn pick_logo(&mut self, cx: &mut Context<Self>) {
        let dialog = rfd::AsyncFileDialog::new()
            .set_title(tr!("workspace.picture_title"))
            .add_filter(
                tr!("workspace.filter_picture"),
                &crate::workspace::editing::picture_extensions(),
            );
        cx.spawn(async move |this, cx| {
            let Some(file) = dialog.pick_file().await else {
                return;
            };
            let (name, bytes) = (file.file_name(), file.read().await);
            let Some(this) = this.upgrade() else { return };
            this.update(cx, |this, cx| {
                let mime = cardinal_core::model::picture::sniff(&bytes)
                    .or_else(|| cardinal_core::model::picture::mime_of_path(&name));
                let Some(mime) = mime else {
                    this.say(tr!("workspace.picture_unreadable"), Tone::Error);
                    cx.notify();
                    return;
                };
                let picture = cardinal_core::Picture::from_bytes(mime, &bytes);
                this.set_paper_props(cx, |paper| {
                    paper.props.logo = Some(picture);
                    paper.props.logo_name = name;
                });
            });
        })
        .detach();
    }

    /// Fills the boxes of the properties from the open paper when it changed, leaving alone the one being typed in.
    fn sync_paper_fields(&mut self, paper: &Paper, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let key = (doc.id, paper.id.clone(), doc.rev);
        if self.paper.props_of.as_ref() == Some(&key) {
            return;
        }
        self.paper.props_of = Some(key);
        let values = [
            (self.paper.name_input.clone(), paper.name.clone()),
            (self.paper.code_input.clone(), paper.props.code.clone()),
            (
                self.paper.version_input.clone(),
                paper.props.version.clone(),
            ),
            (self.paper.date_input.clone(), paper.props.date.clone()),
            (
                self.paper.highlight_input.clone(),
                paper.props.highlight.clone(),
            ),
        ];
        for (input, value) in values {
            if input.read(cx).focus_handle(cx).is_focused(window) {
                continue;
            }
            input.update(cx, |state, cx| state.set_value(value, window, cx));
        }
        let today = super::today_label();
        self.paper
            .date_input
            .update(cx, |state, cx| state.set_placeholder(today, window, cx));
    }

    /// The Properties panel of the open paper.
    pub(crate) fn render_paper_props(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(paper) = self.doc().and_then(|d| d.paper()).cloned() else {
            return div().into_any_element();
        };
        self.sync_paper_fields(&paper, window, cx);
        self.sync_crop_fields(window, cx);
        self.paper_aesthetic_covers(cx);
        let selected = self.selected_block().cloned();
        let body = match selected.as_ref().map(|b| (&b.kind, b.id, b.align)) {
            Some((BlockKind::Diagram { model, width, crop }, block, align)) => self
                .diagram_block_props(
                    &paper,
                    model.clone(),
                    *width,
                    *crop,
                    align,
                    block,
                    tokens,
                    cx,
                ),
            Some((kind, block, _)) => self
                .live_block_props(kind, block, tokens, cx)
                .unwrap_or_else(|| self.document_props(&paper, tokens, cx)),
            None => self.document_props(&paper, tokens, cx),
        };
        div()
            .id("paper-props")
            .size_full()
            .overflow_y_scrollbar()
            .child(div().pb(px(SPACE_12)).flex().flex_col().child(body))
            .into_any_element()
    }

    fn document_props(&self, paper: &Paper, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let set = {
            let workspace = cx.entity().downgrade();
            move |change: Box<dyn FnOnce(&mut Paper)>, cx: &mut App| {
                if let Some(workspace) = workspace.upgrade() {
                    workspace.update(cx, |this, cx| this.set_paper_props(cx, change));
                }
            }
        };
        let templates = cardinal_paper::builtin_template_titles(cardinal_i18n::language());
        let template_name = templates
            .iter()
            .find(|(slug, _)| *slug == paper.props.template)
            .map(|(_, title)| title.clone())
            .unwrap_or_default();
        let current_template = paper.props.template.clone();
        let model = {
            let set = set.clone();
            select(tokens, "paper-template", template_name, move |menu| {
                templates.iter().fold(menu, |menu, (slug, title)| {
                    let set = set.clone();
                    let slug = slug.clone();
                    let checked = slug == current_template;
                    menu.item(PopupMenuItem::new(title.clone()).checked(checked).on_click(
                        move |_, _, cx| {
                            let slug = slug.clone();
                            set(Box::new(move |paper| paper.props.template = slug), cx)
                        },
                    ))
                })
            })
        };
        let aesthetics = self.aesthetic_cards(paper, tokens, cx);
        let cover = {
            let set = set.clone();
            ui::segmented(
                tokens,
                "paper-cover",
                &[
                    tr!("paper.props.cover_light"),
                    tr!("paper.props.cover_dark"),
                ],
                usize::from(paper.props.cover == Cover::Dark),
                move |index, _, cx| {
                    let cover = if index == 1 {
                        Cover::Dark
                    } else {
                        Cover::Light
                    };
                    set(Box::new(move |paper| paper.props.cover = cover), cx)
                },
            )
        };
        let logo = match &paper.props.logo {
            Some(_) => {
                let name = Some(paper.props.logo_name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| tr!("paper.props.logo").to_string());
                field(tokens)
                    .pr(px(SPACE_2))
                    .child(ui::icon_sized(
                        IconName::Image,
                        tokens.text_muted,
                        ui::IconSize::Inline,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .child(SharedString::from(name)),
                    )
                    .child(
                        Button::new("paper-logo-remove")
                            .ghost()
                            .xsmall()
                            .size(px(22.0))
                            .icon(Icon::new(IconName::X))
                            .tooltip(tr!("paper.props.logo_remove"))
                            .accessibility_label(tr!("paper.props.logo_remove"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_paper_props(cx, |paper| {
                                    paper.props.logo = None;
                                    paper.props.logo_name.clear();
                                })
                            })),
                    )
                    .into_any_element()
            }
            None => div()
                .flex()
                .child(
                    Button::new("paper-logo-pick")
                        .outline()
                        .small()
                        .h(ui::height(ui::Control::Button))
                        .px(px(SPACE_8))
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .label(tr!("paper.props.logo_pick"))
                        .on_click(cx.listener(|this, _, _, cx| this.pick_logo(cx))),
                )
                .into_any_element(),
        };
        let status = paper.props.status;
        let statuses = {
            let set = set.clone();
            select(
                tokens,
                "paper-status",
                super::status_label(status),
                move |menu| {
                    Status::ALL.into_iter().fold(menu, |menu, choice| {
                        let set = set.clone();
                        menu.item(
                            PopupMenuItem::new(super::status_label(choice))
                                .checked(choice == status)
                                .on_click(move |_, _, cx| {
                                    set(Box::new(move |paper| paper.props.status = choice), cx)
                                }),
                        )
                    })
                },
            )
        };
        let mono = |input: &gpui::Entity<gpui_component::input::InputState>, name: &'static str| {
            div()
                .font_family(MONO_FONT)
                .child(ui::input(input).aria_label(name))
        };
        let counts = self
            .doc()
            .map(|d| paper.counts(d.project_ref()))
            .unwrap_or_default();
        let pages = self.current_layout().map_or(0, |l| l.pages.len());
        div()
            .flex()
            .flex_col()
            .child(title(tokens, tr!("paper.props.document")))
            .child(row(
                tokens,
                tr!("paper.props.name"),
                ui::input(&self.paper.name_input).aria_label(tr!("paper.props.name")),
            ))
            .child(row(tokens, tr!("paper.props.template"), model))
            .child(row(tokens, tr!("paper.props.cover"), cover))
            .child(row(tokens, tr!("paper.props.logo"), logo))
            .child(section(tokens, tr!("paper.props.aesthetic")))
            .child(aesthetics)
            .child(section(tokens, tr!("paper.props.labels")))
            .child(row(
                tokens,
                tr!("paper.props.code"),
                mono(&self.paper.code_input, tr!("paper.props.code")),
            ))
            .child(row(
                tokens,
                tr!("paper.props.version"),
                mono(&self.paper.version_input, tr!("paper.props.version")),
            ))
            .child(row(
                tokens,
                tr!("paper.props.date"),
                mono(&self.paper.date_input, tr!("paper.props.date")),
            ))
            .child(row(
                tokens,
                tr!("paper.props.highlight"),
                mono(&self.paper.highlight_input, tr!("paper.props.highlight")),
            ))
            .child(row(tokens, tr!("paper.props.status"), statuses))
            .child(section(tokens, tr!("paper.props.contents")))
            .child(count(tokens, tr!("paper.props.diagrams"), counts.diagrams))
            .child(count(tokens, tr!("paper.props.tables"), counts.tables))
            .child(count(tokens, tr!("paper.props.images"), counts.images))
            .child(count(tokens, tr!("paper.props.pages"), pages))
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)] // One call site; the pieces are the selected block's.
    fn diagram_block_props(
        &self,
        paper: &Paper,
        model: cardinal_core::project::ModelId,
        width: f32,
        crop: DiagramCrop,
        align: Align,
        block: BlockId,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let project = doc.project_ref();
        let caption = paper.diagram_caption(project, block);
        let heading = match caption {
            Some((n, _)) => tr!("paper.props.diagram_n", n = n),
            None => tr!("paper.diagram").to_string(),
        };
        let found = !model.0.is_empty()
            && matches!(
                cardinal_core::paper::linked(project, &model),
                Linked::Found(_)
            );
        let origin = self.origin_field(&model, tokens);
        let link = div()
            .flex()
            .items_center()
            .gap(px(SPACE_6))
            .text_size(ui::text_size(ui::TextRole::Control))
            .child(ui::icon_sized(
                if found {
                    IconName::Link
                } else {
                    IconName::Unlink
                },
                tokens.text_muted,
                ui::IconSize::Inline,
            ))
            .child(if found {
                tr!("paper.props.linked")
            } else {
                tr!("paper.props.unlinked")
            });
        let open_model = model;
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap(px(SPACE_6))
            .px(px(SPACE_12))
            .py(px(SPACE_6))
            .when(found, |row| {
                row.child(
                    action(
                        "paper-open-diagram",
                        IconName::ExternalLink,
                        tr!("paper.props.open_diagram"),
                        true,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.paper_commit(cx);
                        this.switch_model(&open_model, cx)
                    })),
                )
                .child(
                    action(
                        "paper-unlink",
                        IconName::Unlink,
                        tr!("paper.props.unlink"),
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.unlink_diagram(block, cx))),
                )
            })
            .when(!found, |row| {
                row.child(div().w_full().child(self.model_menu(
                    tokens,
                    "paper-diagram-origin",
                    tr!("paper.block.choose_diagram"),
                    &[],
                    block,
                    cx,
                )))
                .child(
                    action(
                        "paper-remove-block",
                        IconName::Trash,
                        tr!("paper.block.remove"),
                        false,
                    )
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.remove_paper_block(block, cx)),
                    ),
                )
            });
        let width_index = WIDTHS
            .iter()
            .position(|w| (w - width).abs() < 0.01)
            .unwrap_or(2);
        let widths = {
            let workspace = cx.entity().downgrade();
            ui::segmented(
                tokens,
                "paper-diagram-width",
                &["50%", "75%", "100%"],
                width_index,
                move |index, _, cx| {
                    let Some(width) = WIDTHS.get(index).copied() else {
                        return;
                    };
                    if let Some(workspace) = workspace.upgrade() {
                        workspace.update(cx, |this, cx| {
                            this.paper_step(tr!("paper.edit.width"), |paper| {
                                edit::set_width(paper, block, width)
                            });
                            cx.notify();
                        });
                    }
                },
            )
        };
        let aligns = {
            let workspace = cx.entity().downgrade();
            let choices = [Align::Start, Align::Center, Align::End];
            icon_choices(
                "paper-diagram-align",
                &[
                    (IconName::TextAlignStart, tr!("paper.align.start")),
                    (IconName::TextAlignCenter, tr!("paper.align.center")),
                    (IconName::TextAlignEnd, tr!("paper.align.end")),
                ],
                choices.iter().position(|a| *a == align),
                move |index, window, cx| {
                    let Some(choice) = choices.get(index).copied() else {
                        return;
                    };
                    if let Some(workspace) = workspace.upgrade() {
                        workspace.update(cx, |this, cx| this.paper_set_align(choice, window, cx));
                    }
                },
            )
        };
        let legend = caption
            .map(|(n, name)| format!("{} {n} — {name}", tr!("paper.diagram")))
            .unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .child(title(tokens, heading))
            .child(row(tokens, tr!("paper.props.source"), origin))
            .child(self.crop_props(crop, block, tokens, cx))
            .child(row(tokens, tr!("paper.props.link"), link))
            .child(buttons)
            .child(section(tokens, tr!("paper.props.size")))
            .child(row(tokens, tr!("paper.props.width"), widths))
            .child(row(tokens, tr!("paper.props.align"), aligns))
            .child(section(tokens, tr!("paper.props.caption")))
            .child(
                div()
                    .px(px(SPACE_12))
                    .pt(px(SPACE_2))
                    .pb(px(SPACE_8))
                    .child(
                        field(tokens)
                            .bg(tokens.recessed)
                            .border_color(gpui::transparent_black())
                            .text_color(tokens.text_muted)
                            .child(div().truncate().child(SharedString::from(legend))),
                    ),
            )
            .into_any_element()
    }

    /// Replaces diagram block `block` with a still picture of the diagram as it is now, which no longer follows it.
    fn unlink_diagram(&mut self, block: BlockId, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let project = doc.project();
        let Some(paper) = doc.paper() else { return };
        let Some(BlockKind::Diagram { model, crop, .. }) = paper.block(block).map(|b| &b.kind)
        else {
            return;
        };
        let Some(svg) = super::diagram_svg(&project, model, crop) else {
            return;
        };
        let caption = paper
            .diagram_caption(&project, block)
            .map(|(_, name)| name.to_string())
            .unwrap_or_default();
        let picture = cardinal_core::Picture::from_bytes("image/svg+xml", &svg);
        self.paper_step(tr!("paper.edit.unlink"), |paper| {
            edit::unlink_diagram(paper, block, picture, &caption)
        });
        cx.notify();
    }

    /// The Text panel of the open paper: its Markdown, read-only, with the lines of the selected block marked.
    pub(crate) fn render_paper_markup(
        &mut self,
        tokens: &Tokens,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let key = (doc.id, doc.rev);
        if self.paper.markdown.as_ref().map(|(k, _)| *k) != Some(key) {
            let project = doc.project();
            let text = doc
                .paper()
                .map(|paper| {
                    cardinal_paper::to_markdown(paper, &project, &crate::paper::labels(paper))
                })
                .unwrap_or_default();
            self.paper.markdown = Some((key, text));
        }
        let Some((_, text)) = self.paper.markdown.as_ref() else {
            return div().into_any_element();
        };
        let marked = self.paper.selected.and_then(|b| text.lines_of(b));
        if self.paper.text_scrolled != self.paper.selected {
            self.paper.text_scrolled = self.paper.selected;
            if let Some(lines) = &marked {
                self.paper
                    .text_scroll
                    .scroll_to_item(lines.start.saturating_sub(2));
            }
        }
        let copy = text.lines.join("\n");
        let lines = text.lines.iter().enumerate().map(|(index, line)| {
            let on = marked.as_ref().is_some_and(|m| m.contains(&index));
            div()
                .h(ui::height(ui::Control::Chip))
                .flex()
                .items_center()
                .whitespace_nowrap()
                .overflow_hidden()
                .when(on, |row| row.bg(tokens.accent_wash))
                .child(
                    div()
                        .w(px(30.0))
                        .mr(px(SPACE_10))
                        .flex_none()
                        .text_right()
                        .text_color(tokens.text_faint)
                        .child(SharedString::from((index + 1).to_string())),
                )
                .child(SharedString::from(line.clone()))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(40.0))
                    .flex_none()
                    .pl(px(SPACE_12))
                    .pr(px(SPACE_6))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_6))
                    .border_b_1()
                    .border_color(tokens.hairline)
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .font_weight(FontWeight::MEDIUM)
                            .child(tr!("paper.text.markdown")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(SPACE_4))
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .text_color(tokens.text_muted)
                            .child(ui::icon_sized(
                                IconName::Lock,
                                tokens.text_muted,
                                ui::IconSize::Inline,
                            ))
                            .child(tr!("paper.text.read_only")),
                    )
                    .child(div().flex_1())
                    .child(
                        ui::icon_button(tokens, "paper-text-copy", IconName::Copy, false)
                            .tooltip(tr!("paper.text.copy"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    copy.clone(),
                                ));
                                this.say(tr!("paper.text.copied"), Tone::Info);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .id("paper-text")
                    .flex_1()
                    .min_h(px(0.0))
                    .py(px(SPACE_6))
                    .track_scroll(&self.paper.text_scroll)
                    .overflow_y_scrollbar()
                    .font_family(MONO_FONT)
                    .text_size(ui::text_size(ui::TextRole::Label))
                    .text_color(tokens.text)
                    .children(lines),
            )
            .into_any_element()
    }
}

impl Workspace {
    /// Makes `slug` the look of the open paper, as one undo step.
    pub(crate) fn set_paper_aesthetic(&mut self, slug: &str, cx: &mut Context<Self>) {
        let slug = slug.to_string();
        self.set_paper_props(cx, |paper| paper.props.aesthetic = slug);
    }

    /// The bundled aesthetics as cards showing their cover, two to a row, with the paper's own marked.
    fn aesthetic_cards(
        &self,
        paper: &Paper,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = Some(paper.props.aesthetic.as_str())
            .filter(|slug| !slug.is_empty())
            .unwrap_or(super::DEFAULT_AESTHETIC)
            .to_string();
        let mut grid = div()
            .px(px(SPACE_12))
            .pb(px(SPACE_4))
            .flex()
            .flex_wrap()
            .gap(px(SPACE_8));
        for slug in Aesthetic::builtin_slugs() {
            let Some(aesthetic) = Aesthetic::builtin(slug).and_then(Result::ok) else {
                continue;
            };
            let chosen = current == slug;
            let cover = self.paper.covers.aesthetics.get(slug).cloned();
            let card = ui::plain_button(SharedString::from(format!("paper-aesthetic-{slug}")))
                .w_full()
                .h(px(158.0))
                .rounded(ui::radius(ui::Component::ListRow))
                .accessibility_label(SharedString::from(aesthetic.name.clone()))
                .bg(tokens.sheet)
                .shadow(vec![super::ring(
                    if chosen {
                        tokens.accent
                    } else {
                        tokens.hairline
                    },
                    if chosen { 2.0 } else { 1.0 },
                )])
                .overflow_hidden()
                .children(cover.map(|image| {
                    img(gpui::ImageSource::Render(image))
                        .size_full()
                        .object_fit(ObjectFit::Fill)
                }))
                .on_click(cx.listener(move |this, _, _, cx| this.set_paper_aesthetic(slug, cx)));
            let label = div()
                .flex()
                .items_center()
                .gap(px(SPACE_4))
                .text_size(ui::text_size(ui::TextRole::Control))
                .child(SharedString::from(aesthetic.name))
                .when(chosen, |label| {
                    label.child(ui::icon_sized(
                        IconName::Check,
                        tokens.text_muted,
                        ui::IconSize::Small,
                    ))
                });
            grid = grid.child(
                div()
                    .w(px(112.0))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_4))
                    .child(card)
                    .child(label),
            );
        }
        grid.into_any_element()
    }
}
