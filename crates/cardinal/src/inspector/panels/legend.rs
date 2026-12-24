use super::*;
use crate::theme::tokens::{inset, space};
use crate::ui;
use cardinal_i18n::tr;

use cardinal_core::edit::{
    add_legend_item, arrange_legend, move_legend_item, refresh_legend, remove_legend_item,
    update_legend_item, LegendSwatch,
};
use cardinal_core::extra::{
    legend_anchor, legend_row, set_legend_anchor, set_legend_row, LegendAnchor,
};
use cardinal_core::{Color, Element, ElementId, ElementKind, LegendItem, LegendShape};
use gpui::{AnyElement, Context, IntoElement, Render, SharedString};
use gpui_kit_assets::IconName;

use super::super::colors::{rgba, swatch, Slot};
use crate::theme::{Tokens, MONO_FONT};
use crate::workspace::Workspace;

/// Dragging an entry of a legend by its handle to another place in the list.
#[derive(Clone)]
struct EntryDrag {
    legend: ElementId,
    from: usize,
    text: SharedString,
    tokens: Tokens,
}

impl Render for EntryDrag {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        let tokens = self.tokens;
        div()
            .px(px(inset::CONTROL))
            .py(px(inset::ICON))
            .rounded(ui::radius(ui::Component::Chip))
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline_strong)
            .text_size(ui::text_size(ui::TextRole::Control))
            .text_color(tokens.text)
            .child(self.text.clone())
    }
}

/// The glyphs that stand for a connection of this look in a row of the list.
fn sample_glyphs(item: &LegendItem) -> String {
    let Some(sample) = item.sample else {
        return String::new();
    };
    format!(
        "{}{}{}",
        if sample.start_arrow { "◂" } else { "" },
        if sample.dashed { "┄┄" } else { "──" },
        if sample.end_arrow { "▸" } else { "" },
    )
}

/// The glyph of an entry's shape.
fn shape_glyph(shape: LegendShape) -> &'static str {
    match shape {
        LegendShape::Rectangle => "□",
        LegendShape::Ellipse => "○",
        LegendShape::Diamond => "◇",
    }
}

impl Workspace {
    /// Updates legend `id` with `change`, then lays it out again, as one undo step.
    fn change_legend(
        &mut self,
        id: ElementId,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Element),
    ) {
        self.edit_doc(tr!("inspector.edit_legend"), cx, |diagram| {
            if let Some(element) = diagram.get_mut(id) {
                change(element);
            }
            arrange_legend(diagram, id);
        });
    }

    /// Refreshing a legend from the diagram, keeping it in a corner and choosing how its entries are arranged;
    /// empty for anything that is not a legend.
    pub(super) fn section_legend(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !matches!(element.kind, ElementKind::Legend { .. }) {
            return Vec::new();
        }
        let id = element.id;
        let anchored = legend_anchor(&element.extra);
        let rows = legend_row(&element.extra);
        let me = cx.entity().downgrade();
        let refresh = ui::button(
            tokens,
            "legend-refresh",
            tr!("inspector.legend_refresh"),
            ui::Kind::Quiet,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.edit_doc(tr!("inspector.edit_legend"), cx, |diagram| {
                refresh_legend(diagram, id)
            });
        }))
        .into_any_element();
        let layout = {
            let me = me.clone();
            ui::segmented(
                tokens,
                "legend-layout",
                &[tr!("inspector.legend_column"), tr!("inspector.legend_row")],
                rows as usize,
                move |i, _, cx| {
                    if let Some(this) = me.upgrade() {
                        this.update(cx, |this, cx| {
                            this.change_legend(id, cx, |e| set_legend_row(&mut e.extra, i == 1));
                        });
                    }
                },
            )
        };
        let anchor = {
            let me = me.clone();
            ui::field_toggle(
                tokens,
                "legend-anchor",
                tr!("inspector.legend_anchor"),
                anchored.is_some(),
                true,
                move |on, _, cx| {
                    let corner = on.then_some(LegendAnchor::BottomLeft);
                    if let Some(this) = me.upgrade() {
                        this.update(cx, |this, cx| {
                            this.change_legend(id, cx, |e| set_legend_anchor(&mut e.extra, corner));
                        });
                    }
                },
            )
        };
        let corners = anchored.map(|current| {
            let me = me.clone();
            ui::segmented_icons(
                "legend-corner",
                &LegendAnchor::ALL.map(|anchor| (anchor_icon(anchor), anchor_name(anchor))),
                LegendAnchor::ALL.iter().position(|a| *a == current),
                move |i, _, cx| {
                    let corner = LegendAnchor::ALL.get(i).copied();
                    if let Some(this) = me.upgrade() {
                        this.update(cx, |this, cx| {
                            this.change_legend(id, cx, |e| set_legend_anchor(&mut e.extra, corner));
                        });
                    }
                },
            )
        });
        let mut out = vec![
            div()
                .pb(px(space::RELATED))
                .child(refresh)
                .into_any_element(),
            self.legend_entries(tokens, element, cx),
            row(tokens, tr!("inspector.legend_layout"), layout),
            anchor,
        ];
        out.extend(corners.map(|corners| {
            div()
                .pb(px(space::RELATED))
                .child(corners)
                .into_any_element()
        }));
        out
    }

    /// The entries of legend `element` as a list one can pick from, with the picked one's editor and the buttons
    /// that add a connection, a shape or a colour.
    fn legend_entries(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ElementKind::Legend { items } = &element.kind else {
            return div().into_any_element();
        };
        let id = element.id;
        let selected = self
            .doc()
            .and_then(|d| d.field)
            .filter(|(legend, _)| *legend == id)
            .map(|(_, i)| i)
            .filter(|i| *i < items.len());
        let hover = tokens.hover;
        let mut list = div()
            .flex()
            .flex_col()
            .rounded(ui::radius(ui::Component::ListRow))
            .border_1()
            .border_color(tokens.hairline)
            .bg(tokens.raised)
            .overflow_hidden();
        for (i, item) in items.iter().enumerate() {
            let on = selected == Some(i);
            let sample = item.sample.map(|_| sample_glyphs(item));
            let text = SharedString::from(item.text.clone());
            let drag = EntryDrag {
                legend: id,
                from: i,
                text: text.clone(),
                tokens: *tokens,
            };
            let swatch_face = match (item.shape, item.color) {
                (Some(shape), color) => div()
                    .font_family(MONO_FONT)
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .text_color(color.map_or(tokens.text, rgba))
                    .child(shape_glyph(shape)),
                (None, Some(color)) if item.sample.is_none() => div()
                    .size(px(12.0))
                    .rounded(ui::radius(ui::Component::Chip))
                    .bg(rgba(color))
                    .border_1()
                    .border_color(tokens.hairline_strong),
                _ => div()
                    .font_family(MONO_FONT)
                    .text_size(ui::text_size(ui::TextRole::Chip))
                    .text_color(tokens.text)
                    .child(SharedString::from(sample.unwrap_or_default())),
            };
            list = list.child(
                ui::pick_fill(div().id(("legend-entry", i)), tokens, on)
                    .flex()
                    .items_center()
                    .gap(px(space::INSIDE))
                    .h(ui::height(ui::Control::Button))
                    .px(px(inset::CONTROL))
                    .when(i > 0, |d| d.border_t_1().border_color(tokens.hairline))
                    .drag_over::<EntryDrag>(move |style, _, _, _| style.bg(hover))
                    .on_drop(cx.listener(move |this, drag: &EntryDrag, _, cx| {
                        if drag.legend == id {
                            this.move_legend_entry(id, drag.from, i, cx);
                        }
                    }))
                    .child(
                        div()
                            .id(("legend-entry-handle", i))
                            .cursor_grab()
                            .on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
                            .font_family(MONO_FONT)
                            .text_color(tokens.text_faint)
                            .child("⋮⋮"),
                    )
                    .child(
                        div()
                            .w(px(44.0))
                            .flex_none()
                            .flex()
                            .justify_center()
                            .child(swatch_face),
                    )
                    .child(
                        ui::control(
                            ("legend-entry-pick", i),
                            ui::ButtonVariant::Ghost,
                            ui::ButtonSize::Default,
                        )
                        .w_full()
                        .flex_1()
                        .justify_start()
                        .caption(text)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(doc) = this.doc_mut() {
                                doc.field = if doc.field == Some((id, i)) {
                                    None
                                } else {
                                    Some((id, i))
                                };
                            }
                            this.inspector.invalidate();
                            cx.notify();
                        })),
                    ),
            );
        }
        let adds = [
            (
                "legend-add-connection",
                tr!("inspector.legend_add_connection"),
                LegendSwatch::Connection,
            ),
            (
                "legend-add-shape",
                tr!("inspector.legend_add_shape"),
                LegendSwatch::Shape,
            ),
            (
                "legend-add-color",
                tr!("inspector.legend_add_color"),
                LegendSwatch::Color,
            ),
        ];
        let mut add_row = div()
            .flex()
            .flex_wrap()
            .gap(px(space::TIGHT))
            .py(px(inset::CONTROL));
        for (button, label, swatch) in adds {
            let button = ui::button(tokens, button, label, ui::Kind::Quiet);
            add_row = add_row.child(button.on_click(cx.listener(move |this, _, window, cx| {
                this.add_legend_entry(id, swatch, window, cx)
            })));
        }
        let mut column = div()
            .flex()
            .flex_col()
            .pb(px(space::RELATED))
            .child(ui::section_label(
                tokens,
                &tr!("inspector.legend_entries", n = items.len()),
            ))
            .child(list)
            .child(add_row);
        if let Some(i) = selected {
            if let Some(item) = items.get(i) {
                column =
                    column.child(self.legend_entry_editor(tokens, id, i, item, items.len(), cx));
            }
        }
        column.into_any_element()
    }

    /// The editor of entry `index` of legend `id`: its name, what it shows, its place and a delete button.
    fn legend_entry_editor(
        &self,
        tokens: &Tokens,
        id: ElementId,
        index: usize,
        item: &LegendItem,
        count: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let me = cx.entity().downgrade();
        let mut editor = div()
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(self.input(Key::FieldName, tr!("inspector.name")));
        if let Some(sample) = item.sample {
            let toggles = [
                (
                    "legend-dashed",
                    tr!("inspector.legend_dashed"),
                    sample.dashed,
                    0,
                ),
                (
                    "legend-start",
                    tr!("inspector.legend_start_arrow"),
                    sample.start_arrow,
                    1,
                ),
                (
                    "legend-end",
                    tr!("inspector.legend_end_arrow"),
                    sample.end_arrow,
                    2,
                ),
            ];
            for (button, label, on, which) in toggles {
                let me = me.clone();
                editor = editor.child(ui::field_toggle(
                    tokens,
                    button,
                    label,
                    on,
                    true,
                    move |on, _, cx| {
                        if let Some(this) = me.upgrade() {
                            this.update(cx, |this, cx| {
                                this.change_legend_entry(id, index, cx, |item| {
                                    let Some(sample) = item.sample.as_mut() else {
                                        return;
                                    };
                                    match which {
                                        0 => sample.dashed = !*on,
                                        1 => sample.start_arrow = !*on,
                                        _ => sample.end_arrow = !*on,
                                    }
                                });
                            });
                        }
                    },
                ));
            }
        }
        if let Some(shape) = item.shape {
            let shapes = [
                LegendShape::Rectangle,
                LegendShape::Ellipse,
                LegendShape::Diamond,
            ];
            editor = editor.child(ui::segmented(
                tokens,
                "legend-shape",
                &shapes.map(shape_glyph),
                shapes.iter().position(|s| *s == shape).unwrap_or_default(),
                move |picked, _, cx| {
                    let Some(shape) = shapes.get(picked).copied() else {
                        return;
                    };
                    if let Some(this) = me.upgrade() {
                        this.update(cx, |this, cx| {
                            this.change_legend_entry(id, index, cx, |item| {
                                item.shape = Some(shape)
                            });
                        });
                    }
                },
            ));
        }
        if item.sample.is_none() {
            let mut palette = div().flex().flex_wrap().gap(px(space::TIGHT));
            let none: Option<Color> = None;
            for (n, choice) in std::iter::once(none)
                .chain(Slot::Fill.palette().iter().copied().map(Some))
                .enumerate()
            {
                if choice.is_none() && item.shape.is_none() {
                    continue;
                }
                palette = palette.child(
                    swatch(
                        tokens,
                        ("legend-color", n),
                        choice,
                        None,
                        item.color == choice,
                        18.0,
                        false,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.change_legend_entry(id, index, cx, |item| item.color = choice);
                    })),
                );
            }
            editor = editor.child(palette);
        }
        editor
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(space::RELATED))
                    .pt(px(space::LABEL))
                    .child(
                        ui::button_if(
                            tokens,
                            "legend-up",
                            tr!("inspector.move_up"),
                            ui::Kind::Quiet,
                            index > 0,
                        )
                        .when(index > 0, |d| {
                            d.on_click(cx.listener(move |this, _, _, cx| {
                                this.move_legend_entry(id, index, index - 1, cx)
                            }))
                        }),
                    )
                    .child(
                        ui::button_if(
                            tokens,
                            "legend-down",
                            tr!("inspector.move_down"),
                            ui::Kind::Quiet,
                            index + 1 < count,
                        )
                        .when(index + 1 < count, |d| {
                            d.on_click(cx.listener(move |this, _, _, cx| {
                                this.move_legend_entry(id, index, index + 1, cx)
                            }))
                        }),
                    )
                    .child(div().flex_1())
                    .child(
                        ui::button(
                            tokens,
                            "legend-delete",
                            tr!("inspector.legend_delete_entry"),
                            ui::Kind::Danger,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.remove_legend_entry(id, index, cx)
                        })),
                    ),
            )
            .into_any_element()
    }

    /// Changes entry `index` of legend `id` with `change` as one undo step.
    pub(crate) fn change_legend_entry(
        &mut self,
        id: ElementId,
        index: usize,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut LegendItem),
    ) {
        self.edit_doc(tr!("inspector.edit_legend"), cx, |diagram| {
            update_legend_item(diagram, id, index, change);
        });
    }

    /// Moves entry `from` of legend `id` to `to` and keeps it picked.
    pub(crate) fn move_legend_entry(
        &mut self,
        id: ElementId,
        from: usize,
        to: usize,
        cx: &mut Context<Self>,
    ) {
        let mut landed = None;
        self.edit_doc(tr!("inspector.edit_legend"), cx, |diagram| {
            landed = move_legend_item(diagram, id, from, to);
        });
        if let Some(doc) = self.doc_mut() {
            doc.field = landed.map(|index| (id, index));
        }
        self.inspector.invalidate();
        cx.notify();
    }

    /// Removes entry `index` of legend `id`.
    pub(crate) fn remove_legend_entry(
        &mut self,
        id: ElementId,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        self.edit_doc(tr!("inspector.edit_legend"), cx, |diagram| {
            remove_legend_item(diagram, id, index);
        });
        if let Some(doc) = self.doc_mut() {
            doc.field = None;
        }
        self.inspector.invalidate();
        cx.notify();
    }

    /// Adds an entry showing `swatch` to legend `id`, picks it and focuses its name box.
    pub(crate) fn add_legend_entry(
        &mut self,
        id: ElementId,
        swatch: LegendSwatch,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let mut added = None;
        self.edit_doc(tr!("inspector.edit_legend"), cx, |diagram| {
            added = add_legend_item(diagram, id, swatch);
        });
        if let Some(doc) = self.doc_mut() {
            doc.field = added.map(|index| (id, index));
        }
        self.inspector.invalidate();
        self.inspector.focus_name_next(window, cx);
        cx.notify();
    }
}

/// The arrow that points to where `anchor` puts the legend.
fn anchor_icon(anchor: LegendAnchor) -> IconName {
    match anchor {
        LegendAnchor::TopLeft => IconName::ArrowUpLeft,
        LegendAnchor::Top => IconName::ArrowUp,
        LegendAnchor::TopRight => IconName::ArrowUpRight,
        LegendAnchor::Left => IconName::ArrowLeft,
        LegendAnchor::Right => IconName::ArrowRight,
        LegendAnchor::BottomLeft => IconName::ArrowDownLeft,
        LegendAnchor::Bottom => IconName::ArrowDown,
        LegendAnchor::BottomRight => IconName::ArrowDownRight,
    }
}

fn anchor_name(anchor: LegendAnchor) -> &'static str {
    match anchor {
        LegendAnchor::TopLeft => tr!("inspector.legend_anchor_top_left"),
        LegendAnchor::Top => tr!("inspector.legend_anchor_top"),
        LegendAnchor::TopRight => tr!("inspector.legend_anchor_top_right"),
        LegendAnchor::Left => tr!("inspector.legend_anchor_left"),
        LegendAnchor::Right => tr!("inspector.legend_anchor_right"),
        LegendAnchor::BottomLeft => tr!("inspector.legend_anchor_bottom_left"),
        LegendAnchor::Bottom => tr!("inspector.legend_anchor_bottom"),
        LegendAnchor::BottomRight => tr!("inspector.legend_anchor_bottom_right"),
    }
}
