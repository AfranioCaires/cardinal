//! The card that stands in the editor for a diagram block whose diagram was removed from the project.

use crate::theme::tokens::space;
use crate::ui;
use crate::ui::Face as _;
use cardinal_core::paper::{linked, BlockId, BlockKind, Linked};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, MouseButton, SharedString};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::Icon;
use gpui_kit_assets::IconName;

use super::layout::BlockRect;
use crate::doc::RemovedModel;
use crate::theme::Tokens;
use crate::workspace::Workspace;

impl Workspace {
    /// The diagram blocks of the open paper that point at a model the project no longer has, with what is known of
    /// the model. A block that points at nothing yet is not one of them.
    pub(crate) fn orphan_blocks(&self) -> Vec<(BlockId, Option<RemovedModel>)> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let Some(paper) = doc.paper() else {
            return Vec::new();
        };
        paper
            .blocks
            .iter()
            .filter_map(|block| {
                let BlockKind::Diagram { model, .. } = &block.kind else {
                    return None;
                };
                if model.0.is_empty()
                    || !matches!(linked(doc.project_ref(), model), Linked::Missing)
                {
                    return None;
                }
                Some((block.id, doc.removed_models.get(model).cloned()))
            })
            .collect()
    }

    /// The card over block `block`'s area `rect`, drawn at `scale` device pixels per point.
    pub(crate) fn render_orphan_card(
        &self,
        block: BlockId,
        removed: Option<&RemovedModel>,
        rect: &BlockRect,
        scale: f32,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let models: Vec<_> = self
            .doc()
            .map(|doc| doc.models())
            .unwrap_or_default()
            .into_iter()
            .map(|(model, _, name)| (model, name))
            .collect();
        let workspace = cx.entity().downgrade();
        let title = match removed {
            Some(model) => tr!("paper.orphan.title", name = model.name),
            None => tr!("paper.orphan.title_unnamed").to_string(),
        };
        let choose = ui::control(
            ("paper-orphan-choose", block.0 as usize),
            ui::ButtonVariant::Primary,
            ui::ButtonSize::Default,
        )
        .caption(tr!("paper.orphan.choose"))
        .dropdown_menu(move |menu, _, _| {
            models.iter().fold(menu, |menu, (model, name)| {
                let (workspace, model) = (workspace.clone(), model.clone());
                menu.item(PopupMenuItem::new(name.clone()).on_click(move |_, _, cx| {
                    let model = model.clone();
                    if let Some(workspace) = workspace.upgrade() {
                        workspace.update(cx, |this, cx| this.set_block_model(block, model, cx));
                    }
                }))
            })
        });
        let remove = ui::control(
            ("paper-orphan-remove", block.0 as usize),
            ui::ButtonVariant::Secondary,
            ui::ButtonSize::Default,
        )
        .caption(tr!("paper.block.remove"))
        .on_click(cx.listener(move |this, _, _, cx| this.remove_paper_block(block, cx)));
        div()
            .id(("paper-orphan", block.0 as usize))
            .absolute()
            .left(px(rect.x * scale))
            .top(px(rect.y * scale))
            .w(px(rect.w * scale))
            .h(px(rect.h * scale))
            .rounded(ui::radius(ui::Component::Chip))
            .bg(tokens.panel)
            .border_1()
            .border_dashed()
            .border_color(tokens.danger)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(space::RELATED))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(Icon::new(IconName::Unlink).text_color(tokens.danger))
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(tokens.text)
                    .child(SharedString::from(title)),
            )
            .children(removed.map(|model| {
                div()
                    .text_size(ui::text_size(ui::TextRole::Label))
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(tr!("paper.orphan.when", at = model.at)))
            }))
            .child(
                div()
                    .mt(px(space::RELATED))
                    .flex()
                    .gap(px(space::RELATED))
                    .child(choose)
                    .child(remove),
            )
            .into_any_element()
    }
}
