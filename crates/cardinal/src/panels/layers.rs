use crate::theme::tokens::{SPACE_10, SPACE_12, SPACE_16, SPACE_2, SPACE_4, SPACE_6, SPACE_8};
use cardinal_core::{Diagram, LayerId};
use cardinal_i18n::{tr, tr_n};
use gpui::{
    div, prelude::*, px, App, ClickEvent, Context, Entity, IntoElement, ParentElement,
    SharedString, Styled, Subscription, WeakEntity, Window,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::list::{List, ListDelegate, ListItem, ListState};
use gpui_component::IndexPath;
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// A layer name being edited in the layers panel.
pub struct LayerRename {
    pub id: LayerId,
    pub input: Entity<InputState>,
    _sub: Subscription,
}

/// Tallest the layers list grows before it scrolls.
const LIST_MAX_H: f32 = 320.0;

/// One layer as the list draws it.
struct LayerRow {
    id: LayerId,
    name: String,
    hidden: bool,
    locked: bool,
    count: usize,
}

/// Feeds the kit's list with the layers from front to back. The workspace refreshes `rows` on every render.
pub struct LayersDelegate {
    workspace: WeakEntity<Workspace>,
    tokens: Tokens,
    rows: Vec<LayerRow>,
    renaming: Option<(LayerId, Entity<InputState>)>,
    selected: Option<IndexPath>,
}

impl LayersDelegate {
    pub fn new(workspace: WeakEntity<Workspace>, tokens: Tokens) -> Self {
        Self {
            workspace,
            tokens,
            rows: Vec::new(),
            renaming: None,
            selected: None,
        }
    }
}

impl ListDelegate for LayersDelegate {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.rows.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let row = self.rows.get(ix.row)?;
        let tokens = self.tokens;
        let id = row.id;
        let eye = [IconName::Eye, IconName::EyeOff][row.hidden as usize];
        let lock = [IconName::LockOpen, IconName::Lock][row.locked as usize];
        let workspace = self.workspace.clone();
        let name = match self.renaming.as_ref().filter(|(editing, _)| *editing == id) {
            Some((_, input)) => div()
                .flex_1()
                .child(ui::input(input).aria_label(tr!("side.edit.rename_layer")))
                .into_any_element(),
            None => div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_color([tokens.text, tokens.text_faint][row.hidden as usize])
                .child(SharedString::from(row.name.clone()))
                .into_any_element(),
        };
        let toggle = |workspace: &WeakEntity<Workspace>, label: String, hidden: bool| {
            let workspace = workspace.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                cx.stop_propagation();
                let Some(workspace) = workspace.upgrade() else {
                    return;
                };
                workspace.update(cx, |this, cx| {
                    this.edit_layers(&label, cx, |diagram| {
                        if let Some(layer) = diagram.layers.iter_mut().find(|l| l.id == id) {
                            if hidden {
                                layer.hidden = !layer.hidden;
                            } else {
                                layer.locked = !layer.locked;
                            }
                        }
                    })
                });
            }
        };
        let rename = self.workspace.clone();
        Some(
            ListItem::new(SharedString::from(format!("layer-{}", id.0)))
                .h(ui::height(ui::Control::ListRow))
                .px(px(SPACE_4))
                .rounded(ui::radius(ui::Component::ListRow))
                .text_size(ui::text_size(ui::TextRole::Control))
                .accessibility_label(SharedString::from(row.name.clone()))
                .on_click(move |event, window, cx| {
                    if event.click_count() < 2 {
                        return;
                    }
                    if let Some(workspace) = rename.upgrade() {
                        workspace.update(cx, |this, cx| this.rename_layer(id, window, cx));
                    }
                })
                .child(
                    div()
                        .w_full()
                        .h_full()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_2))
                        .child(
                            ui::icon_button(
                                &tokens,
                                SharedString::from(format!("layer-eye-{}", id.0)),
                                eye,
                                row.hidden,
                            )
                            .tooltip(tr!("side.layer_visible"))
                            .on_click(toggle(
                                &workspace,
                                tr!("side.edit.layer_visibility").to_string(),
                                true,
                            )),
                        )
                        .child(
                            ui::icon_button(
                                &tokens,
                                SharedString::from(format!("layer-lock-{}", id.0)),
                                lock,
                                row.locked,
                            )
                            .tooltip(tr!("side.layer_lock"))
                            .on_click(toggle(
                                &workspace,
                                tr!("side.edit.layer_lock").to_string(),
                                false,
                            )),
                        )
                        .child(div().w(px(6.0)))
                        .child(name)
                        .child(
                            div()
                                .pl(px(SPACE_6))
                                .text_size(ui::text_size(ui::TextRole::Label))
                                .text_color(tokens.text_faint)
                                .child(SharedString::from(row.count.to_string())),
                        ),
                ),
        )
    }

    fn set_selected_index(
        &mut self,
        ix: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
        self.selected = ix;
    }

    fn confirm(&mut self, _: bool, _: &mut Window, cx: &mut Context<ListState<Self>>) {
        let (Some(row), Some(workspace)) = (
            self.selected
                .and_then(|selected| self.rows.get(selected.row))
                .map(|r| r.id),
            self.workspace.upgrade(),
        ) else {
            return;
        };
        cx.defer(move |cx| {
            workspace.update(cx, |this, cx| {
                if let Some(doc) = this.doc_mut() {
                    doc.layer = Some(row);
                }
                cx.notify();
            })
        });
    }
}

/// The layer new elements go on: the document's choice when it still exists, else the first.
fn active(diagram: &Diagram, chosen: Option<LayerId>) -> Option<LayerId> {
    chosen
        .filter(|c| diagram.layers.iter().any(|l| l.id == *c))
        .or_else(|| diagram.layers.first().map(|l| l.id))
}

/// How many visible elements sit on the layer at `index`.
fn count(diagram: &Diagram, index: usize) -> usize {
    diagram
        .elements
        .iter()
        .filter(|e| e.kind.is_box())
        .filter(|e| diagram.layer_index(e) == index)
        .count()
}

/// How many visible elements sit on each layer, in one pass over the elements.
fn counts(diagram: &Diagram) -> Vec<usize> {
    let positions: std::collections::HashMap<LayerId, usize> = diagram
        .layers
        .iter()
        .enumerate()
        .map(|(index, layer)| (layer.id, index))
        .collect();
    let mut counts = vec![0; diagram.layers.len()];
    for element in diagram.elements.iter().filter(|e| e.kind.is_box()) {
        let index = element
            .layer
            .and_then(|layer| positions.get(&layer).copied())
            .unwrap_or(0);
        if let Some(count) = counts.get_mut(index) {
            *count += 1;
        }
    }
    counts
}

impl Workspace {
    /// Runs `change` on the diagram as one undo step named `label`, then drops from the selection what can no longer be picked.
    pub(crate) fn edit_layers(
        &mut self,
        label: &str,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Diagram),
    ) {
        let Some(doc) = self.doc_mut() else { return };
        doc.edit(label, change);
        let diagram = &doc.diagram;
        let kept: Vec<_> = doc
            .selection
            .iter()
            .copied()
            .filter(|id| diagram.get(*id).is_some_and(|e| diagram.pickable(e)))
            .collect();
        doc.select(kept);
        self.inspector.invalidate();
        cx.notify();
    }

    /// Deletes layer `id` with its elements, asking first when it holds any.
    pub(crate) fn delete_layer(
        &mut self,
        id: LayerId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc() else { return };
        let diagram = &doc.diagram;
        let Some(at) = diagram.layers.iter().position(|l| l.id == id) else {
            return;
        };
        let elements = count(diagram, at);
        let delete = move |this: &mut Self, cx: &mut Context<Self>| {
            this.edit_layers(tr!("side.edit.delete_layer"), cx, |diagram| {
                diagram.remove_layer(id)
            })
        };
        if elements == 0 {
            delete(self, cx);
            return;
        }
        let name = diagram.layers[at].name.clone();
        let confirm = crate::panels::confirm::Confirm::new(
            tr!("side.delete_layer_title", name = name),
            tr!("side.delete_layer_detail", count = elements),
            vec![
                (tr!("side.delete_layer_confirm"), Kind::Danger),
                (tr!("shell.cancel"), Kind::Quiet),
            ],
            1,
            move |this, choice, _, cx| {
                if choice == 0 {
                    delete(this, cx);
                }
            },
        );
        self.ask(confirm, window, cx);
    }

    /// Adds a layer in front of the others and makes it the one new elements go on.
    pub fn add_layer(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let number = doc.diagram.layers.len().max(1) + 1;
        let name = tr!("side.layer_n", n = number);
        let mut made = None;
        self.edit_layers(tr!("side.edit.add_layer"), cx, |diagram| {
            made = Some(diagram.add_layer(&name, tr!("side.layer_base")))
        });
        if let Some(doc) = self.doc_mut() {
            doc.layer = made;
        }
    }

    /// Starts editing the name of layer `id` in place.
    pub fn rename_layer(&mut self, id: LayerId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self
            .doc()
            .and_then(|d| d.diagram.layers.iter().find(|l| l.id == id))
            .map(|l| l.name.clone())
        else {
            return;
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Workspace, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.finish_layer_rename(cx);
                }
            },
        );
        input.update(cx, |s, cx| s.focus(window, cx));
        self.layer_rename = Some(LayerRename {
            id,
            input,
            _sub: sub,
        });
        cx.notify();
    }

    /// Applies the name being edited, unless it is blank or unchanged.
    fn finish_layer_rename(&mut self, cx: &mut Context<Self>) {
        let Some(layer_rename) = self.layer_rename.take() else {
            return;
        };
        let name = layer_rename.input.read(cx).value().trim().to_string();
        let same = self
            .doc()
            .and_then(|d| d.diagram.layers.iter().find(|l| l.id == layer_rename.id))
            .is_none_or(|l| l.name == name);
        if name.is_empty() || same {
            cx.notify();
            return;
        }
        self.edit_layers(tr!("side.edit.rename_layer"), cx, |diagram| {
            if let Some(layer) = diagram.layers.iter_mut().find(|l| l.id == layer_rename.id) {
                layer.name = name;
            }
        });
    }

    /// The layers panel: the layers from front to back with their switches, and the actions on the active one.
    pub fn render_layers(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(doc) = self.doc() else {
            return div().into_any_element();
        };
        let diagram = &doc.diagram;
        let on = active(diagram, doc.layer);
        let picked = doc.selection.len();
        let mut col = div()
            .flex()
            .flex_col()
            .px(px(SPACE_10))
            .pt(px(SPACE_10))
            .pb(px(SPACE_16));
        let counts = counts(diagram);
        let rows: Vec<LayerRow> = diagram
            .layers
            .iter()
            .enumerate()
            .rev()
            .map(|(i, layer)| LayerRow {
                id: layer.id,
                name: layer.name.clone(),
                hidden: layer.hidden,
                locked: layer.locked,
                count: counts.get(i).copied().unwrap_or(0),
            })
            .collect();
        let current = rows.iter().position(|row| Some(row.id) == on);
        let renaming = self.layer_rename.as_ref().map(|r| (r.id, r.input.clone()));
        let height = (rows.len() as f32 * 32.0).min(LIST_MAX_H);
        let list = self.panes.layers.clone();
        list.update(cx, |state, cx| {
            let delegate = state.delegate_mut();
            delegate.tokens = *tokens;
            delegate.rows = rows;
            delegate.renaming = renaming;
            state.set_selected_index(current.map(IndexPath::new), window, cx);
        });
        if !diagram.layers.is_empty() {
            col = col.child(
                div()
                    .id("layers-list")
                    .h(px(height))
                    .on_key_down(ui::list_keys(&list))
                    .child(List::new(&list).max_h(px(LIST_MAX_H))),
            );
        }
        let listed = !diagram.layers.is_empty();
        let mut actions = div()
            .when(listed, |d| d.pt(px(SPACE_12)))
            .flex()
            .flex_wrap()
            .gap(px(SPACE_6))
            .child(
                ui::button(tokens, "layer-add", tr!("side.add_layer"), Kind::Quiet)
                    .on_click(cx.listener(|this, _, _, cx| this.add_layer(cx))),
            );
        if let Some(id) = on.filter(|_| diagram.layers.len() > 1) {
            let at = diagram.layers.iter().position(|l| l.id == id).unwrap_or(0);
            let front = at + 1 == diagram.layers.len();
            actions = actions
                .child(
                    ui::icon_button_if(tokens, "layer-up", IconName::ArrowUp, false, !front)
                        .tooltip(tr!("side.layer_up"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_layers(tr!("side.edit.move_layer"), cx, |diagram| {
                                diagram.shift_layer(id, false)
                            })
                        })),
                )
                .child(
                    ui::icon_button_if(tokens, "layer-down", IconName::ArrowDown, false, at > 0)
                        .tooltip(tr!("side.layer_down"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_layers(tr!("side.edit.move_layer"), cx, |diagram| {
                                diagram.shift_layer(id, true)
                            })
                        })),
                )
                .child(
                    ui::icon_button(tokens, "layer-delete", IconName::Trash, false)
                        .tooltip(tr!("side.delete_layer"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.delete_layer(id, window, cx)
                        })),
                );
        }
        col = col.child(actions);
        if let Some(id) = on.filter(|_| picked > 0) {
            col = col.child(
                div().pt(px(SPACE_8)).child(
                    ui::button(
                        tokens,
                        "layer-move-sel",
                        tr_n!("side.move_here_n", picked),
                        Kind::Quiet,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let ids = this.doc().map(|d| d.selection.clone()).unwrap_or_default();
                        this.edit_layers(tr!("side.edit.move_to_layer"), cx, |diagram| {
                            diagram.move_to_layer(&ids, id)
                        });
                    })),
                ),
            );
        }
        col.into_any_element()
    }
}
