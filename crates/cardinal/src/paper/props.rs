//! The side panel of a paper: its properties (or those of the selected diagram block) and its markup.

use cardinal_core::paper::{BlockKind, Cover, Linked, Paper};
use cardinal_core::project::ModelId;
use cardinal_i18n::{tr, tr_n};
use cardinal_paper::Aesthetic;
use gpui::{div, prelude::*, px, AnyElement, Context, SharedString, Styled, Window};
use gpui_component::button::Button;
use gpui_component::input::{Input, Textarea};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::Sizable;
use gpui_kit_assets::IconName;

use crate::inspector::panels::row;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui;
use crate::workspace::{Tone, Workspace};

/// A dropdown button showing `label`, whose menu `menu` fills.
fn picker(
    tokens: &Tokens,
    id: &'static str,
    label: String,
    menu: impl Fn(gpui_component::menu::PopupMenu) -> gpui_component::menu::PopupMenu + 'static,
) -> AnyElement {
    Button::new(id)
        .outline()
        .small()
        .w_full()
        .h(px(26.0))
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .min_w(px(0.0))
                .child(div().truncate().child(SharedString::from(label)))
                .child(ui::icon(IconName::ChevronDown, tokens.text_muted, 13.0)),
        )
        .dropdown_menu(move |popup, _, _| menu(popup))
        .into_any_element()
}

impl Workspace {
    /// Changes the open paper's properties as one undo step.
    fn set_paper_props(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Paper)) {
        self.paper_step(tr!("paper.edit.props"), change);
        cx.notify();
    }

    /// Gives the open paper the name in the name box.
    pub(crate) fn rename_paper(&mut self, cx: &mut Context<Self>) {
        let name = self.paper.name_input.read(cx).value().trim().to_string();
        let unchanged = self
            .doc()
            .and_then(|d| d.paper())
            .is_none_or(|p| p.name == name);
        if name.is_empty() || unchanged {
            return;
        }
        if let Some(doc) = self.doc_mut() {
            doc.edit_paper(tr!("paper.edit.rename"), |paper| paper.name = name);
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
                this.set_paper_props(cx, |paper| paper.props.logo = Some(picture));
            });
        })
        .detach();
    }

    /// The Properties panel of the open paper.
    pub(crate) fn render_paper_props(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let Some(paper) = doc.paper().cloned() else {
            return div().into_any_element();
        };
        let key = (doc.id, paper.id.clone());
        if self.paper.name_of.as_ref() != Some(&key) {
            self.paper.name_of = Some(key);
            let name = paper.name.clone();
            self.paper
                .name_input
                .update(cx, |state, cx| state.set_value(name, window, cx));
        }
        let selected = self.selected_block().cloned();
        let body = match selected.as_ref().map(|b| &b.kind) {
            Some(BlockKind::Diagram { model, .. }) => {
                let block = selected.as_ref().map(|b| b.id);
                self.diagram_block_props(&paper, model.clone(), block, tokens, cx)
            }
            _ => self.document_props(&paper, tokens, cx),
        };
        div()
            .id("paper-props")
            .size_full()
            .overflow_y_scrollbar()
            .child(div().px(px(12.0)).py(px(4.0)).flex().flex_col().child(body))
            .into_any_element()
    }

    fn document_props(&self, paper: &Paper, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let template = Some(super::template_title(&paper.props.template))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| tr!("paper.props.no_template").to_string());
        let current = paper.props.aesthetic.clone();
        let aesthetic_name = super::aesthetic_of(paper)
            .map(|a| a.name)
            .unwrap_or_default();
        let workspace = cx.entity().downgrade();
        let aesthetics = {
            let workspace = workspace.clone();
            picker(tokens, "paper-aesthetic", aesthetic_name, move |menu| {
                Aesthetic::builtin_slugs().fold(menu, |menu, slug| {
                    let name = Aesthetic::builtin(slug)
                        .and_then(Result::ok)
                        .map_or_else(|| slug.to_string(), |a| a.name);
                    let workspace = workspace.clone();
                    let checked =
                        current == slug || (current.is_empty() && slug == super::DEFAULT_AESTHETIC);
                    menu.item(PopupMenuItem::new(name).checked(checked).on_click(
                        move |_, _, cx| {
                            if let Some(workspace) = workspace.upgrade() {
                                workspace.update(cx, |this, cx| {
                                    this.set_paper_props(cx, |paper| {
                                        paper.props.aesthetic = slug.to_string()
                                    })
                                });
                            }
                        },
                    ))
                })
            })
        };
        let cover = {
            let workspace = workspace.clone();
            ui::segmented(
                tokens,
                "paper-cover",
                &[
                    tr!("paper.props.cover_light"),
                    tr!("paper.props.cover_dark"),
                ],
                usize::from(paper.props.cover == Cover::Dark),
                move |index, _, cx| {
                    if let Some(workspace) = workspace.upgrade() {
                        let cover = if index == 1 {
                            Cover::Dark
                        } else {
                            Cover::Light
                        };
                        workspace.update(cx, |this, cx| {
                            this.set_paper_props(cx, |paper| paper.props.cover = cover)
                        });
                    }
                },
            )
        };
        let has_logo = paper.props.logo.is_some();
        let logo = div()
            .flex()
            .gap(px(6.0))
            .child(
                ui::button(
                    tokens,
                    "paper-logo-pick",
                    if has_logo {
                        tr!("paper.props.logo_change")
                    } else {
                        tr!("paper.props.logo_pick")
                    },
                    ui::Kind::Quiet,
                )
                .on_click(cx.listener(|this, _, _, cx| this.pick_logo(cx))),
            )
            .when(has_logo, |row| {
                row.child(
                    ui::button(
                        tokens,
                        "paper-logo-remove",
                        tr!("paper.props.logo_remove"),
                        ui::Kind::Quiet,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_paper_props(cx, |paper| paper.props.logo = None)
                    })),
                )
            });
        let numbering = {
            ui::toggle(
                tokens,
                "paper-numbering",
                tr!("paper.props.numbering"),
                paper.props.numbering,
                true,
                move |on, _, cx| {
                    let on = *on;
                    if let Some(workspace) = workspace.upgrade() {
                        workspace.update(cx, |this, cx| {
                            this.set_paper_props(cx, |paper| paper.props.numbering = on)
                        });
                    }
                },
            )
        };
        let pages = self.current_layout().map_or(0, |l| l.pages.len());
        div()
            .flex()
            .flex_col()
            .child(ui::section_label(tokens, tr!("paper.props.document")))
            .child(row(
                tokens,
                tr!("paper.props.name"),
                Input::new(&self.paper.name_input)
                    .small()
                    .aria_label(tr!("paper.props.name")),
            ))
            .child(row(
                tokens,
                tr!("paper.props.template"),
                div()
                    .text_size(px(12.5))
                    .child(SharedString::from(template)),
            ))
            .child(row(tokens, tr!("paper.props.aesthetic"), aesthetics))
            .child(row(tokens, tr!("paper.props.cover"), cover))
            .child(row(tokens, tr!("paper.props.logo"), logo))
            .child(numbering)
            .child(ui::section_label(tokens, tr!("paper.props.pages")))
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(tokens.text_muted)
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(SharedString::from(tr_n!("paper.pages", pages)))
                    .child(SharedString::from(tr_n!("paper.words", paper.word_count()))),
            )
            .into_any_element()
    }

    fn diagram_block_props(
        &self,
        paper: &Paper,
        model: ModelId,
        block: Option<cardinal_core::paper::BlockId>,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let project = doc.project_ref();
        let number = block.and_then(|b| paper.diagram_number(project, b));
        let title = match number {
            Some(n) => tr!("paper.props.diagram_n", n = n),
            None => tr!("paper.diagram").to_string(),
        };
        let found = !model.0.is_empty()
            && matches!(
                cardinal_core::paper::linked(project, &model),
                Linked::Found(_)
            );
        let source = doc
            .models()
            .into_iter()
            .find(|(id, _, _)| *id == model)
            .map(|(_, kind, name)| ((crate::kinds::ui(kind).chip)(), name));
        let models: Vec<(ModelId, String)> = doc
            .models()
            .into_iter()
            .map(|(id, _, name)| (id, name))
            .collect();
        let workspace = cx.entity().downgrade();
        let label = source
            .as_ref()
            .map(|(chip, name)| format!("{chip}  {name}"))
            .unwrap_or_else(|| {
                if model.0.is_empty() {
                    tr!("paper.props.no_link").to_string()
                } else {
                    tr!("paper.missing_diagram").to_string()
                }
            });
        let relink = picker(tokens, "paper-diagram-source", label, move |menu| {
            models.iter().fold(menu, |menu, (id, name)| {
                let workspace = workspace.clone();
                let id = id.clone();
                menu.item(PopupMenuItem::new(name.clone()).on_click(move |_, _, cx| {
                    if let (Some(workspace), Some(block)) = (workspace.upgrade(), block) {
                        let id = id.clone();
                        workspace.update(cx, |this, cx| {
                            this.paper_step(tr!("paper.edit.link"), |paper| {
                                if let Some(BlockKind::Diagram { model, .. }) =
                                    paper.block_mut(block).map(|b| &mut b.kind)
                                {
                                    *model = id;
                                }
                            });
                            cx.notify();
                        });
                    }
                }))
            })
        });
        div()
            .flex()
            .flex_col()
            .child(ui::section_label(tokens, &title))
            .child(row(tokens, tr!("paper.props.source"), relink))
            .when(found, |column| {
                column.child(
                    Button::new("paper-open-diagram")
                        .outline()
                        .small()
                        .h(px(26.0))
                        .label(tr!("paper.props.open_diagram"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.paper_commit(cx);
                            this.switch_model(&model, cx)
                        })),
                )
            })
            .into_any_element()
    }

    /// The Text panel of the open paper: the Typst markup it is laid out from, read-only.
    pub(crate) fn render_paper_markup(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let key = (doc.id, doc.rev);
        if self.paper.markup_of != Some(key) {
            let project = doc.project();
            let source = doc
                .paper()
                .and_then(|paper| super::markup(paper, &project))
                .map(|m| m.source)
                .unwrap_or_default();
            self.paper.markup_of = Some(key);
            self.paper
                .markup_view
                .update(cx, |state, cx| state.set_value(source, window, cx));
        }
        div()
            .size_full()
            .p(px(8.0))
            .font_family(MONO_FONT)
            .text_size(px(11.5))
            .child(
                Textarea::new(&self.paper.markup_view)
                    .readonly(true)
                    .h_full()
                    .aria_label(tr!("side.text")),
            )
            .text_color(tokens.text)
            .into_any_element()
    }
}
