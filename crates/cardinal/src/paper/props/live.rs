//! The properties of the selected live block, and what a diagram block adds: the part of the diagram it shows and
//! the model it reads.

use crate::theme::tokens::{inset, space};
use cardinal_core::model::DiagramKind;
use cardinal_core::paper::{edit, BlockId, BlockKind, Linked};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::ModelId;
use cardinal_core::Rect;
use cardinal_i18n::tr;
use cardinal_sql::Dialect;
use gpui::{div, prelude::*, px, AnyElement, Context, Div, SharedString};
use gpui_component::input::InputState;
use gpui_component::menu::PopupMenuItem;
use gpui_kit_assets::IconName;

use super::{action, field, row, section, select, title};
use crate::paper::editor::LiveBlock;
use crate::paper::insert::chip;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui;
use crate::workspace::{Tone, Workspace};

/// Fewest diagram units a side of the cropped area can have.
const SMALLEST_AREA: f32 = 8.0;
/// The share of the diagram's size an area starts at when the crop is turned to Area.
const STARTING_AREA: f32 = 0.6;

/// The live block `kind` is and the model it reads.
fn live_of(kind: &BlockKind) -> Option<(LiveBlock, ModelId)> {
    match kind {
        BlockKind::Dictionary { model } => Some((LiveBlock::Dictionary, model.clone())),
        BlockKind::Ddl { model, .. } => Some((LiveBlock::Ddl, model.clone())),
        BlockKind::Check { model } => Some((LiveBlock::Check, model.clone())),
        BlockKind::Entities { model } => Some((LiveBlock::Entities, model.clone())),
        BlockKind::Adr => Some((LiveBlock::Decisions, ModelId::default())),
        _ => None,
    }
}

fn live_title(live: LiveBlock) -> String {
    match live {
        LiveBlock::Dictionary => tr!("paper.insert.dictionary"),
        LiveBlock::Ddl => tr!("paper.insert.ddl"),
        LiveBlock::Check => tr!("paper.insert.check"),
        LiveBlock::Entities => tr!("paper.insert.entities"),
        LiveBlock::Decisions => tr!("paper.insert.decisions"),
    }
    .to_string()
}

impl Workspace {
    /// The kind of model `model` is and its name, when the project has it.
    fn model_card(&self, model: &ModelId) -> Option<(DiagramKind, String)> {
        self.doc()?
            .models()
            .into_iter()
            .find(|(id, _, _)| id == model)
            .map(|(_, kind, name)| (kind, name))
    }

    /// The read-only field naming the model a block reads, with its kind's chip.
    pub(super) fn origin_field(&self, model: &ModelId, tokens: &Tokens) -> Div {
        match self.model_card(model) {
            Some((kind, name)) => field(tokens)
                .child(chip(tokens, (crate::kinds::ui(kind).chip)()))
                .child(
                    div()
                        .min_w(px(0.0))
                        .truncate()
                        .child(SharedString::from(name)),
                ),
            None => field(tokens)
                .text_color(tokens.text_muted)
                .child(if model.0.is_empty() {
                    tr!("paper.props.no_link")
                } else {
                    tr!("paper.missing_diagram")
                }),
        }
    }

    /// A menu of the project's models of `kinds` (all of them when empty) that points block `block` at the one
    /// picked, showing `label`.
    pub(super) fn model_menu(
        &self,
        tokens: &Tokens,
        id: &'static str,
        label: impl Into<SharedString>,
        kinds: &'static [DiagramKind],
        block: BlockId,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let models: Vec<_> = self
            .doc()
            .map(|d| d.models())
            .unwrap_or_default()
            .into_iter()
            .filter(|(_, kind, _)| kinds.is_empty() || kinds.contains(kind))
            .collect();
        let workspace = cx.entity().downgrade();
        select(tokens, id, label, move |menu| {
            models.iter().fold(menu, |menu, (model, _, name)| {
                let (workspace, model) = (workspace.clone(), model.clone());
                menu.item(PopupMenuItem::new(name.clone()).on_click(move |_, _, cx| {
                    let model = model.clone();
                    if let Some(workspace) = workspace.upgrade() {
                        workspace.update(cx, |this, cx| this.set_block_model(block, model, cx));
                    }
                }))
            })
        })
    }

    /// Points block `block` at `model`, as one undo step.
    pub(crate) fn set_block_model(
        &mut self,
        block: BlockId,
        model: ModelId,
        cx: &mut Context<Self>,
    ) {
        self.paper_step(tr!("paper.block.edit_origin"), |paper| {
            edit::set_model(paper, block, model)
        });
        cx.notify();
    }

    /// Removes block `block` from the paper, as one undo step.
    pub(crate) fn remove_paper_block(&mut self, block: BlockId, cx: &mut Context<Self>) {
        self.paper_step(tr!("paper.edit.remove"), |paper| {
            edit::remove_block(paper, block)
        });
        self.paper.selected = None;
        cx.notify();
    }

    /// The Properties of live block `block` of kind `kind`.
    pub(super) fn live_block_props(
        &self,
        kind: &BlockKind,
        block: BlockId,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (live, model) = live_of(kind)?;
        let doc = self.doc()?;
        let reads = live.reads();
        let found = match cardinal_core::paper::linked(doc.project_ref(), &model) {
            Linked::Found(found) => reads.contains(&found.diagram.kind),
            Linked::Missing => false,
        };
        let state = if !reads.is_empty() && !found {
            (IconName::Unlink, tr!("paper.block.origin_removed"))
        } else {
            (IconName::Link, tr!("paper.props.linked"))
        };
        let open = model.clone();
        let mut body = div()
            .flex()
            .flex_col()
            .child(title(tokens, live_title(live)));
        if !reads.is_empty() {
            let label = self
                .model_card(&model)
                .map_or_else(|| tr!("paper.block.choose_model").to_string(), |(_, n)| n);
            body = body.child(row(
                tokens,
                tr!("paper.props.source"),
                self.model_menu(tokens, "paper-live-origin", label, reads, block, cx),
            ));
        }
        if let BlockKind::Ddl { dialect, .. } = kind {
            body = body.child(row(
                tokens,
                tr!("paper.block.dialect"),
                self.dialect_menu(tokens, dialect, block, cx),
            ));
        }
        let status = div()
            .flex()
            .items_center()
            .gap(px(space::INSIDE))
            .text_size(ui::text_size(ui::TextRole::Control))
            .child(ui::icon_sized(
                state.0,
                tokens.text_muted,
                ui::Region::ListRow,
            ))
            .child(state.1);
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap(px(space::RELATED))
            .px(px(inset::PANEL))
            .py(px(inset::CONTROL))
            .when(found, |buttons| {
                buttons.child(
                    action(
                        "paper-open-model",
                        IconName::ExternalLink,
                        tr!("paper.block.open_model"),
                        true,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.paper_commit(cx);
                        this.switch_model(&open, cx)
                    })),
                )
            })
            .when(found && live == LiveBlock::Ddl, |buttons| {
                buttons.child(
                    action(
                        "paper-copy-ddl",
                        IconName::Copy,
                        tr!("paper.block.copy_ddl"),
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.copy_block_ddl(block, cx))),
                )
            })
            .child(
                action(
                    "paper-remove-block",
                    IconName::Trash,
                    tr!("paper.block.remove"),
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.remove_paper_block(block, cx))),
            );
        let body = body
            .child(section(tokens, tr!("paper.props.link")))
            .child(row(tokens, tr!("paper.block.state"), status))
            .child(buttons);
        Some(body.into_any_element())
    }

    /// The menu of SQL dialects of DDL block `block`: the project's own first.
    fn dialect_menu(
        &self,
        tokens: &Tokens,
        dialect: &str,
        block: BlockId,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = Dialect::from_name(dialect);
        let label = current.map_or_else(|| tr!("paper.block.project_dialect"), Dialect::label);
        let workspace = cx.entity().downgrade();
        select(tokens, "paper-ddl-dialect", label, move |menu| {
            let choices = std::iter::once((None, tr!("paper.block.project_dialect")))
                .chain(Dialect::ALL.into_iter().map(|d| (Some(d), d.label())));
            choices.fold(menu, |menu, (choice, name)| {
                let workspace = workspace.clone();
                menu.item(
                    PopupMenuItem::new(name)
                        .checked(choice == current)
                        .on_click(move |_, _, cx| {
                            let name = choice.map(Dialect::name).unwrap_or_default();
                            if let Some(workspace) = workspace.upgrade() {
                                workspace.update(cx, |this, cx| {
                                    this.paper_step(tr!("paper.block.edit_dialect"), |paper| {
                                        edit::set_dialect(paper, block, name)
                                    });
                                    cx.notify();
                                });
                            }
                        }),
                )
            })
        })
    }

    /// Copies the DDL that DDL block `block` shows to the clipboard.
    fn copy_block_ddl(&mut self, block: BlockId, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let project = doc.project();
        let Some(BlockKind::Ddl { model, dialect }) =
            doc.paper().and_then(|p| p.block(block)).map(|b| &b.kind)
        else {
            return;
        };
        let Some(found) = project.model(model) else {
            return;
        };
        let own = project
            .settings
            .get(cardinal_paper::SQL_TARGET_SETTING)
            .and_then(|value| value.as_str())
            .and_then(Dialect::from_name);
        let dialect = Dialect::from_name(dialect)
            .or(own)
            .unwrap_or(Dialect::PostgreSql);
        let script = cardinal_sql::generate(&found.diagram, dialect, &Default::default());
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(script.text));
        self.say(
            crate::workspace::said!(tr!("paper.block.ddl_copied")),
            Tone::Ok,
        );
        cx.notify();
    }

    /// The Whole or Area choice of a diagram block and, for an area, the boxes of its rectangle.
    pub(super) fn crop_props(
        &self,
        crop: DiagramCrop,
        block: BlockId,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let workspace = cx.entity().downgrade();
        let choice = ui::segmented(
            tokens,
            "paper-diagram-crop",
            &[tr!("paper.block.crop_whole"), tr!("paper.block.crop_area")],
            usize::from(crop != DiagramCrop::Whole),
            move |index, _, cx| {
                if let Some(workspace) = workspace.upgrade() {
                    workspace.update(cx, |this, cx| this.pick_crop(block, index == 1, cx));
                }
            },
        );
        let mono = |input: &gpui::Entity<InputState>, name: &'static str| {
            div()
                .flex_1()
                .min_w(px(0.0))
                .font_family(MONO_FONT)
                .child(ui::input(input).aria_label(name))
        };
        let [x, y, w, h] = &self.paper.crop_inputs;
        let mut body = div()
            .flex()
            .flex_col()
            .child(row(tokens, tr!("paper.block.crop"), choice));
        if crop == DiagramCrop::Whole {
            return body.into_any_element();
        }
        body = body
            .child(row(
                tokens,
                tr!("paper.block.area"),
                div()
                    .flex()
                    .gap(px(space::RELATED))
                    .child(mono(x, "X"))
                    .child(mono(y, "Y")),
            ))
            .child(row(
                tokens,
                "",
                div()
                    .flex()
                    .gap(px(space::RELATED))
                    .child(mono(w, tr!("paper.block.width_short")))
                    .child(mono(h, tr!("paper.block.height_short"))),
            ))
            .child(
                div().px(px(inset::PANEL)).py(px(inset::CONTROL)).child(
                    action(
                        "paper-crop-reset",
                        IconName::RotateCcw,
                        tr!("paper.block.crop_reset"),
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_crop(block, false, cx))),
                ),
            );
        body.into_any_element()
    }

    /// Shows all of diagram block `block`, or a starting area of it in the middle.
    pub(crate) fn pick_crop(&mut self, block: BlockId, area: bool, cx: &mut Context<Self>) {
        let crop = if area {
            self.starting_area(block)
        } else {
            DiagramCrop::Whole
        };
        self.set_crop(block, crop, cx);
    }

    fn starting_area(&self, block: BlockId) -> DiagramCrop {
        let extent = self
            .doc()
            .and_then(|doc| {
                let BlockKind::Diagram { model, .. } = &doc.paper()?.block(block)?.kind else {
                    return None;
                };
                doc.project_ref().model(model)?.diagram.extent()
            })
            .unwrap_or(Rect::new(0.0, 0.0, 400.0, 300.0));
        let (w, h) = (extent.w * STARTING_AREA, extent.h * STARTING_AREA);
        DiagramCrop::Area(Rect::new(
            extent.x + (extent.w - w) / 2.0,
            extent.y + (extent.h - h) / 2.0,
            w,
            h,
        ))
    }

    /// Sets what diagram block `block` shows, as one undo step.
    pub(crate) fn set_crop(&mut self, block: BlockId, crop: DiagramCrop, cx: &mut Context<Self>) {
        self.paper_step(tr!("paper.block.edit_crop"), |paper| {
            edit::set_crop(paper, block, crop)
        });
        cx.notify();
    }

    /// Takes the rectangle typed into the boxes of the crop.
    pub(crate) fn paper_crop_done(&mut self, cx: &mut Context<Self>) {
        let Some(block) = self.paper.selected else {
            return;
        };
        let [x, y, w, h] = self.paper.crop_inputs.each_ref().map(|input| {
            input
                .read(cx)
                .value()
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|n| n.is_finite())
        });
        let (Some(x), Some(y), Some(w), Some(h)) = (x, y, w, h) else {
            return;
        };
        let area = Rect::new(x, y, w.max(SMALLEST_AREA), h.max(SMALLEST_AREA));
        let unchanged = self
            .selected_block()
            .is_some_and(|b| matches!(&b.kind, BlockKind::Diagram { crop, .. } if *crop == DiagramCrop::Area(area)));
        if unchanged {
            return;
        }
        self.set_crop(block, DiagramCrop::Area(area), cx);
    }

    /// Fills the boxes of the crop from the selected diagram block when it changed, leaving alone the one being
    /// typed in.
    pub(super) fn sync_crop_fields(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let Some(block) = self.paper.selected else {
            return;
        };
        let key = (doc.id, block, doc.rev);
        if self.paper.crop_of == Some(key) {
            return;
        }
        let area = match doc.paper().and_then(|p| p.block(block)).map(|b| &b.kind) {
            Some(BlockKind::Diagram {
                crop: DiagramCrop::Area(area),
                ..
            }) => Some(*area),
            _ => None,
        };
        self.paper.crop_of = Some(key);
        let Some(area) = area else { return };
        let values = [area.x, area.y, area.w, area.h].map(|n| format!("{}", n.round()));
        for (input, value) in self.paper.crop_inputs.clone().into_iter().zip(values) {
            if gpui::Focusable::focus_handle(input.read(cx), cx).is_focused(window) {
                continue;
            }
            input.update(cx, |state, cx| state.set_value(value, window, cx));
        }
    }
}
