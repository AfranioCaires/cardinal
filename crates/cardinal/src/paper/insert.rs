//! The Insert menu of the toolbar and the list of the project's diagrams it opens, drawn over the pages.

use crate::theme::tokens::{inset, space};
use std::time::Instant;

use cardinal_core::paper::{edit, BlockId, BlockKind};
use cardinal_core::project::ModelId;
use cardinal_i18n::tr;
use gpui::{
    anchored, deferred, div, point, prelude::*, px, Anchor, Animation, AnimationExt as _,
    AnyElement, Context, Div, ElementId, FontWeight, MouseButton, Pixels, Point, SharedString,
    Stateful, Styled, Task, Window,
};
use gpui_component::button::Button;
use gpui_kit_assets::IconName;

use super::editor::SlashItem;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui;
use crate::workspace::Workspace;

/// Clicks on the Insert button this soon after its menu closed only close it.
const REOPEN_GUARD_MS: u128 = 200;

/// The open Insert menu, or only the project's diagrams when they were asked for from the "/" menu.
pub(crate) struct InsertMenu {
    /// Window position of the menu's top left corner.
    pub at: Point<Pixels>,
    /// Whether the Insert items show; the "/" menu opens the diagrams alone.
    pub items: bool,
    /// Whether the project's diagrams show.
    pub picker: bool,
    /// The diagram under the pointer, previewed under the list.
    pub hovered: Option<ModelId>,
    /// An empty paragraph the picked diagram takes the place of.
    pub replace: Option<BlockId>,
    /// The row the pending preview is for, with its timer; only that row leaving the pointer cancels it.
    preview_task: Option<(ModelId, Task<()>)>,
    /// Whether the menu fades in: the pointer opened it. A menu the keyboard opened shows at once.
    fade: bool,
}

/// A row of a menu: an icon, a name and what `trailing` adds at its end, washed when `on`.
pub(crate) fn menu_row(
    tokens: &Tokens,
    id: impl Into<ElementId>,
    icon: IconName,
    label: impl Into<SharedString>,
    on: bool,
    trailing: Option<AnyElement>,
) -> Button {
    let label: SharedString = label.into();
    ui::plain_button(id)
        .w_full()
        .h(ui::height(ui::Control::Button))
        .px(px(inset::CONTROL))
        .rounded(ui::radius(ui::Component::MenuItem))
        .accessibility_label(label.clone())
        .when(on, |row| row.bg(tokens.selected))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(space::INSIDE))
                .whitespace_nowrap()
                .text_size(ui::text_size(ui::TextRole::Control))
                .font_weight(FontWeight::NORMAL)
                .text_color(tokens.text)
                .child(ui::icon_sized(icon, tokens.text_muted, ui::Region::Menu))
                .child(div().flex_1().min_w(px(0.0)).truncate().child(label))
                .children(trailing),
        )
}

/// The surface of a menu `width` pixels wide.
pub(crate) fn menu_panel(tokens: &Tokens, id: &'static str, width: f32) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(width))
        .p(px(inset::POPOVER))
        .rounded(ui::radius(ui::Component::Menu))
        .bg(tokens.raised)
        .border_1()
        .border_color(tokens.hairline)
        .shadow(ui::shadow(tokens, ui::Elevation::Floating))
        .text_color(tokens.text)
        .occlude()
        .flex()
        .flex_col()
}

/// A short tag in mono type, such as a diagram kind's "C4".
pub(crate) fn chip(tokens: &Tokens, text: impl Into<SharedString>) -> Div {
    div()
        .h(px(18.0))
        .px(px(inset::ICON))
        .flex()
        .flex_none()
        .items_center()
        .rounded(ui::radius(ui::Component::Chip))
        .bg(tokens.recessed)
        .font_family(MONO_FONT)
        .text_size(ui::text_size(ui::TextRole::Chip))
        .text_color(tokens.text_muted)
        .child(text.into())
}

impl Workspace {
    /// Opens the Insert menu under the toolbar button, or closes it when it shows.
    pub(crate) fn toggle_insert_menu(
        &mut self,
        at: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let just_closed = self
            .paper
            .insert_closed
            .take()
            .is_some_and(|when| when.elapsed().as_millis() < REOPEN_GUARD_MS);
        if self.paper.insert.take().is_some() || just_closed {
            cx.notify();
            return;
        }
        self.paper.insert = Some(InsertMenu {
            at,
            items: true,
            picker: false,
            hovered: None,
            replace: None,
            preview_task: None,
            fade: !window.last_input_was_keyboard(),
        });
        cx.notify();
    }

    /// Shows the project's diagrams: beside the Insert menu when it is open, else beside the "/" menu, which they
    /// replace.
    pub(crate) fn open_diagram_picker(&mut self, cx: &mut Context<Self>) {
        if let Some(menu) = self.paper.insert.as_mut() {
            menu.picker = true;
            cx.notify();
            return;
        }
        let slash = self.paper.slash.take().is_some();
        let writing = self.paper_writing();
        let at = writing
            .and_then(|block| {
                let rect = self.current_layout()?.block_rect(block)?;
                let page = self.paper.page_bounds.borrow().get(rect.page).copied()?;
                let scale = self.paper_scale();
                Some(point(
                    page.origin.x + px(rect.x * scale),
                    page.origin.y + px(rect.y * scale + 28.0),
                ))
            })
            .unwrap_or_else(|| point(px(200.0), px(120.0)));
        let replace = writing.filter(|_| slash);
        if let Some(block) = replace {
            if let Some(doc) = self.doc_mut() {
                doc.paper_live(|paper| edit::set_text(paper, block, ""));
            }
            self.paper_commit(cx);
        }
        self.paper.insert = Some(InsertMenu {
            at,
            items: false,
            picker: true,
            hovered: None,
            replace,
            preview_task: None,
            fade: false,
        });
        cx.notify();
    }

    /// Switches the picker's diagram preview only after the pointer rests on a row for the standard delay.
    pub(super) fn hover_picker_diagram(
        &mut self,
        id: &ModelId,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.paper.insert.as_mut() else {
            return;
        };
        if !hovered {
            if menu.preview_task.as_ref().is_some_and(|(row, _)| row == id) {
                menu.preview_task = None;
            }
            return;
        }
        if menu.hovered.as_ref() == Some(id) {
            menu.preview_task = None;
            return;
        }
        let target = id.clone();
        let row = id.clone();
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(crate::theme::tokens::PREVIEW_DELAY)
                .await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                if let Some(menu) = this.paper.insert.as_mut() {
                    menu.hovered = Some(target);
                    cx.notify();
                }
            });
        });
        menu.preview_task = Some((row, task));
    }

    /// Closes the Insert menu and the list of diagrams.
    fn close_insert_menu(&mut self, cx: &mut Context<Self>) {
        if self.paper.insert.take().is_some() {
            self.paper.insert_closed = Some(Instant::now());
            cx.notify();
        }
    }

    /// Puts diagram `model` in the paper, in place of the empty paragraph the "/" menu left when there is one.
    fn pick_diagram(&mut self, model: ModelId, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let replace = self.paper.insert.take().and_then(|menu| menu.replace);
        let empty = replace.filter(|block| {
            self.doc()
                .and_then(|d| d.paper())
                .and_then(|p| p.block(*block))
                .is_some_and(
                    |b| matches!(&b.kind, BlockKind::Paragraph { text } if text.text.is_empty()),
                )
        });
        let Some(block) = empty else {
            self.paper_insert(SlashItem::Diagram(model), window, cx);
            return;
        };
        let kind = BlockKind::Diagram {
            model,
            width: 1.0,
            crop: Default::default(),
        };
        let next = self.paper_step(tr!("paper.edit.insert"), |paper| {
            edit::set_kind(paper, block, kind);
            edit::insert_block(paper, Some(block), BlockKind::paragraph(""))
        });
        match next {
            Some(next) => self.paper_edit_block(next, Some(0), window, cx),
            None => cx.notify(),
        }
    }

    /// The Insert menu and the project's diagrams, over everything, while open.
    pub(super) fn render_insert_menu(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.paper.insert.as_ref()?;
        let mut row = div().flex().items_start().gap(px(space::TIGHT));
        if menu.items {
            row = row.child(self.render_insert_items(tokens, menu.picker, cx));
        }
        if menu.picker {
            row = row.child(div().child(self.render_diagram_picker(
                tokens,
                menu.hovered.as_ref(),
                cx,
            )));
        }
        let layer = div()
            .id("paper-insert-layer")
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_insert_menu(cx)))
            .child(row);
        let motion = ui::motion::tokens(cx);
        let layer = match Some(motion.menu).filter(|d| menu.fade && !d.is_zero()) {
            Some(duration) => layer
                .with_animation(
                    "paper-insert-fade",
                    Animation::new(duration)
                        .with_easing(move |t| ui::motion::ease(motion.easing_enter, t)),
                    |layer, delta| layer.opacity(delta),
                )
                .into_any_element(),
            None => layer.into_any_element(),
        };
        Some(
            deferred(
                anchored()
                    .position(menu.at)
                    .anchor(Anchor::TopLeft)
                    .snap_to_window_with_margin(px(8.0))
                    .child(layer),
            )
            .with_priority(gpui_base::POPUP_PRIORITY)
            .into_any_element(),
        )
    }

    fn render_insert_items(
        &self,
        tokens: &Tokens,
        picker: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let groups = [
            tr!("paper.insert.group_project"),
            tr!("paper.insert.group_text"),
            tr!("paper.insert.group_page"),
        ];
        let mut panel = menu_panel(tokens, "paper-insert-menu", 224.0);
        for (index, (title, items)) in groups.into_iter().zip(SlashItem::GROUPS).enumerate() {
            if index > 0 {
                panel = panel.child(
                    div()
                        .h(px(1.0))
                        .mx(px(-inset::POPOVER))
                        .my(px(space::TIGHT))
                        .bg(tokens.hairline),
                );
            }
            panel = panel.child(
                div()
                    .px(px(inset::CONTROL))
                    .pt(px(space::RELATED))
                    .pb(px(space::LABEL))
                    .text_size(ui::text_size(ui::TextRole::Chip))
                    .text_color(tokens.text_muted)
                    .child(title),
            );
            for item in items.iter().cloned() {
                let opens = item == SlashItem::ProjectDiagram;
                let id = SharedString::from(format!("paper-insert-{}", item.label()));
                let chevron = opens.then(|| {
                    ui::icon_sized(
                        IconName::ChevronRight,
                        tokens.text_muted,
                        ui::Region::Indicator,
                    )
                    .into_any_element()
                });
                let row = menu_row(
                    tokens,
                    id,
                    item.icon(),
                    item.label(),
                    opens && picker,
                    chevron,
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    if opens {
                        this.open_diagram_picker(cx);
                        return;
                    }
                    this.paper.insert = None;
                    this.paper_insert(item.clone(), window, cx);
                }));
                panel = panel.child(row);
            }
        }
        panel
    }

    fn render_diagram_picker(
        &self,
        tokens: &Tokens,
        hovered: Option<&ModelId>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let query = self
            .paper
            .picker_search
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let Some(doc) = self.doc() else {
            return menu_panel(tokens, "paper-diagram-picker", 340.0);
        };
        let project = doc.project_ref();
        let paper = doc.paper();
        let numbers = |model: &ModelId| -> Option<usize> {
            let paper = paper?;
            paper.blocks.iter().find_map(|b| match &b.kind {
                BlockKind::Diagram { model: linked, .. } if linked == model => {
                    paper.diagram_number(project, b.id)
                }
                _ => None,
            })
        };
        let models: Vec<_> = doc
            .models()
            .into_iter()
            .filter(|(_, _, name)| query.is_empty() || name.to_lowercase().contains(&query))
            .collect();
        let shown = hovered
            .cloned()
            .or_else(|| models.first().map(|(id, _, _)| id.clone()));
        let mut panel = menu_panel(tokens, "paper-diagram-picker", 340.0).child(
            div().mb(px(space::TIGHT)).child(
                ui::input(&self.paper.picker_search)
                    .prefix(crate::ui::icon_sized(
                        IconName::Search,
                        tokens.text_muted,
                        crate::ui::Region::Field,
                    ))
                    .aria_label(tr!("paper.insert.search_project")),
            ),
        );
        for (index, (id, kind, name)) in models.iter().enumerate() {
            let used = numbers(id).map(|n| tr!("paper.props.diagram_n", n = n));
            let on = shown.as_ref() == Some(id);
            let (hover_id, pick_id) = (id.clone(), id.clone());
            panel = panel.child(
                ui::plain_button(("paper-picker-row", index))
                    .w_full()
                    .h(ui::height(ui::Control::Button))
                    .px(px(inset::CONTROL))
                    .rounded(ui::radius(ui::Component::MenuItem))
                    .accessibility_label(SharedString::from(name.clone()))
                    .when(on, |row| row.bg(tokens.selected))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        this.hover_picker_diagram(&hover_id, *hovered, cx);
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.pick_diagram(pick_id.clone(), window, cx)
                    }))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(space::RELATED))
                            .text_size(ui::text_size(ui::TextRole::Control))
                            .font_weight(FontWeight::NORMAL)
                            .child(
                                chip(tokens, (crate::kinds::ui(*kind).chip)())
                                    .w(px(32.0))
                                    .justify_center(),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .truncate()
                                    .child(SharedString::from(name.clone())),
                            )
                            .children(used.map(|used| {
                                div()
                                    .flex_none()
                                    .text_size(ui::text_size(ui::TextRole::Label))
                                    .text_color(tokens.text_muted)
                                    .child(SharedString::from(used))
                            })),
                    ),
            );
        }
        let preview = shown.and_then(|id| project.model(&id).map(|m| m.diagram.clone()));
        if let Some(diagram) = preview {
            let lines = diagram.elements.iter().filter(|e| e.kind.is_line()).count();
            let shapes = diagram.elements.len() - lines;
            panel = panel
                .child(
                    div()
                        .h(px(1.0))
                        .mx(px(-inset::POPOVER))
                        .my(px(space::TIGHT))
                        .bg(tokens.hairline),
                )
                .child(
                    div()
                        .px(px(inset::CONTROL))
                        .pt(px(space::RELATED))
                        .pb(px(space::LABEL))
                        .child(
                            div()
                                .h(px(96.0))
                                .p(px(inset::CONTROL))
                                .rounded(ui::radius(ui::Component::ListRow))
                                .bg(tokens.sheet)
                                .border_1()
                                .border_color(tokens.hairline)
                                .overflow_hidden()
                                .child(crate::shell::start::starters::picture(&diagram, tokens)),
                        )
                        .child(
                            div()
                                .mt(px(space::LABEL))
                                .text_size(ui::text_size(ui::TextRole::Control))
                                .text_color(tokens.text_muted)
                                .child(SharedString::from(tr!(
                                    "start.peek.counts",
                                    shapes = shapes,
                                    links = lines
                                ))),
                        ),
                );
        }
        panel
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .font_weight(FontWeight::NORMAL)
    }
}
