use crate::theme::tokens::{inset, space};
use crate::ui;
use cardinal_core::diff::{Aspect, Change};
use cardinal_core::{Diagram, Element, ElementKind};
use cardinal_i18n::{tr, tr_n};
use gpui::{div, list, prelude::*, px, AnyElement, Context, FontWeight, Rgba, SharedString};
use gpui_component::scroll::Scrollbar;

use super::model::Compare;
use crate::theme::{Tokens, MONO_FONT};
use crate::workspace::Workspace;

/// Mark and color of a change in the list and around its element in the panes.
pub(super) fn tone(tokens: &Tokens, change: &Change) -> (&'static str, Rgba) {
    match change {
        Change::Added(_) => ("+", tokens.success),
        Change::Removed(_) => ("−", tokens.danger),
        Change::Changed(..) => ("~", tokens.warning),
    }
}

fn aspect(aspect: Aspect) -> &'static str {
    match aspect {
        Aspect::Text => tr!("compare.aspect_text"),
        Aspect::Moved => tr!("compare.aspect_moved"),
        Aspect::Resized => tr!("compare.aspect_resized"),
        Aspect::Style => tr!("compare.aspect_style"),
        Aspect::Content => tr!("compare.aspect_content"),
        Aspect::Details => tr!("compare.aspect_details"),
    }
}

/// How an element is named in the list: its first line of text, else its kind.
fn name(element: &Element) -> String {
    let first = element.text.lines().next().unwrap_or_default().trim();
    if !first.is_empty() {
        return first.chars().take(40).collect();
    }
    match &element.kind {
        ElementKind::Line(_) => tr!("compare.a_line").to_string(),
        k => k.label().to_string(),
    }
}

/// The text of a list row: what happened to which element.
fn message(change: &Change, before: &Diagram, now: &Diagram) -> String {
    let named = |d: &Diagram| d.get(change.id()).map(name).unwrap_or_default();
    match change {
        Change::Added(_) => tr!("compare.added", name = named(now)),
        Change::Removed(_) => tr!("compare.removed", name = named(before)),
        Change::Changed(_, aspects) => {
            let what: Vec<&str> = aspects.iter().map(|a| aspect(*a)).collect();
            tr!("compare.changed", name = named(now), what = what.join(", "))
        }
    }
}

/// How tall an unmeasured row is assumed to be, so the scrollbar is sized before every row has been seen.
const ROW_HINT_H: f32 = 30.0;

impl Workspace {
    /// The middle column: one row per change, with a box to choose it for undoing; hovering a row highlights its
    /// element. Only the rows in view are built.
    pub(super) fn compare_list(&self, compare: &Compare, cx: &mut Context<Self>) -> AnyElement {
        let state = self.panes.compare_list.clone();
        let rows = compare.changes.len() + 1;
        let old = state.item_count();
        if old == 0 {
            state.reset_with_uniform_height(rows, px(ROW_HINT_H));
        } else if old != rows {
            state.splice(0..old, rows);
        }
        let workspace = cx.entity();
        let tokens = self.tokens();
        div()
            .size_full()
            .relative()
            .child(
                list(state.clone(), move |ix, _, cx| {
                    ui::list_row(workspace.update(cx, |this, cx| this.compare_row(ix, &tokens, cx)))
                })
                .size_full(),
            )
            .child(Scrollbar::new(&state))
            .into_any_element()
    }

    /// Row `ix` of the list: its heading, then one per change.
    fn compare_row(&mut self, ix: usize, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let Some(compare) = &self.compare else {
            return div().into_any_element();
        };
        let Some(now) = self
            .docs
            .iter()
            .find(|d| d.id == compare.doc_id)
            .map(|d| &d.diagram)
        else {
            return div().into_any_element();
        };
        let Some(i) = ix.checked_sub(1) else {
            let heading = if compare.changes.is_empty() {
                tr!("compare.no_changes").to_string()
            } else {
                tr_n!("compare.changes_heading", compare.changes.len())
            };
            return div()
                .px(px(inset::PANEL))
                .pt(px(space::ROWS))
                .pb(px(space::RELATED))
                .text_size(ui::text_size(ui::TextRole::Control))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(heading))
                .into_any_element();
        };
        let Some(ch) = compare.changes.get(i) else {
            return div().into_any_element();
        };
        let (mark, color) = tone(tokens, ch);
        let picked = compare.picked.contains(&i);
        let id = ch.id();
        let hovered = compare.hover == Some(id);
        let check = div()
            .size(px(14.0))
            .flex_none()
            .rounded(ui::radius(ui::Component::Chip))
            .border_1()
            .border_color(tokens.text_muted)
            .flex()
            .items_center()
            .justify_center()
            .text_size(ui::text_size(ui::TextRole::Chip))
            .when(picked, |d| {
                d.bg(tokens.accent)
                    .border_color(tokens.accent)
                    .text_color(tokens.on_accent)
                    .child("✓")
            });
        ui::plain_button(SharedString::from(format!("cmp-{i}")))
            .px(px(inset::BUTTON))
            .py(px(inset::ICON))
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .text_size(ui::text_size(ui::TextRole::Control))
            .when(hovered, |d| d.bg(tokens.hover))
            .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                let Some(compare) = &mut this.compare else {
                    return;
                };
                let next = [None, Some(id)][*on as usize];
                if compare.hover != next && (*on || compare.hover == Some(id)) {
                    compare.hover = next;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                let Some(compare) = &mut this.compare else {
                    return;
                };
                if !compare.picked.remove(&i) {
                    compare.picked.insert(i);
                }
                cx.notify();
            }))
            .child(check)
            .child(
                div()
                    .w(px(12.0))
                    .flex_none()
                    .font_family(MONO_FONT)
                    .text_color(color)
                    .child(mark),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(SharedString::from(message(ch, &compare.before, now))),
            )
            .into_any_element()
    }
}
