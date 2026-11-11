use cardinal_core::diff::{Aspect, Change};
use cardinal_core::{Diagram, Element, ElementKind};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, Context, Div, FontWeight, Rgba, SharedString};

use super::model::Compare;
use crate::theme::{Tokens, MONO_FONT};
use crate::workspace::Workspace;

/// Mark and color of a change in the list and around its element in the panes.
pub(super) fn tone(t: &Tokens, c: &Change) -> (&'static str, Rgba) {
    match c {
        Change::Added(_) => ("+", t.success),
        Change::Removed(_) => ("−", t.danger),
        Change::Changed(..) => ("~", t.warning),
    }
}

fn aspect(a: Aspect) -> &'static str {
    match a {
        Aspect::Text => tr!("compare.aspect_text"),
        Aspect::Moved => tr!("compare.aspect_moved"),
        Aspect::Resized => tr!("compare.aspect_resized"),
        Aspect::Style => tr!("compare.aspect_style"),
        Aspect::Content => tr!("compare.aspect_content"),
        Aspect::Details => tr!("compare.aspect_details"),
    }
}

/// How an element is named in the list: its first line of text, else its kind.
fn name(e: &Element) -> String {
    let first = e.text.lines().next().unwrap_or_default().trim();
    if !first.is_empty() {
        return first.chars().take(40).collect();
    }
    match &e.kind {
        ElementKind::Line(_) => tr!("compare.a_line").to_string(),
        k => k.label().to_string(),
    }
}

/// The text of a list row: what happened to which element.
fn message(c: &Change, before: &Diagram, now: &Diagram) -> String {
    let named = |d: &Diagram| d.get(c.id()).map(name).unwrap_or_default();
    match c {
        Change::Added(_) => tr!("compare.added", name = named(now)).to_string(),
        Change::Removed(_) => tr!("compare.removed", name = named(before)).to_string(),
        Change::Changed(_, aspects) => {
            let what: Vec<&str> = aspects.iter().map(|a| aspect(*a)).collect();
            tr!("compare.changed", name = named(now), what = what.join(", ")).to_string()
        }
    }
}

impl Workspace {
    /// The middle column: one row per change, with a box to choose it for undoing; hovering a row highlights its element.
    pub(super) fn compare_list(
        t: &Tokens,
        c: &Compare,
        now: &Diagram,
        cx: &mut Context<Self>,
    ) -> Div {
        let heading = if c.changes.is_empty() {
            tr!("compare.no_changes").to_string()
        } else {
            tr!("compare.changes_heading", count = c.changes.len()).to_string()
        };
        let mut list = div().flex().flex_col().child(
            div()
                .px(px(14.0))
                .pt(px(14.0))
                .pb(px(8.0))
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(heading)),
        );
        for (i, ch) in c.changes.iter().enumerate() {
            let (mark, color) = tone(t, ch);
            let picked = c.picked.contains(&i);
            let id = ch.id();
            let hovered = c.hover == Some(id);
            let check = div()
                .size(px(14.0))
                .flex_none()
                .rounded(px(3.0))
                .border_1()
                .border_color(t.text_muted)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(10.0))
                .when(picked, |d| {
                    d.bg(t.accent)
                        .border_color(t.accent)
                        .text_color(t.accent_text)
                        .child("✓")
                });
            list = list.child(
                div()
                    .id(SharedString::from(format!("cmp-{i}")))
                    .px(px(14.0))
                    .py(px(5.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .cursor_pointer()
                    .when(hovered, |d| d.bg(t.hover))
                    .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                        let Some(c) = &mut this.compare else { return };
                        let next = [None, Some(id)][*on as usize];
                        if c.hover != next && (*on || c.hover == Some(id)) {
                            c.hover = next;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let Some(c) = &mut this.compare else { return };
                        if !c.picked.remove(&i) {
                            c.picked.insert(i);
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
                            .child(SharedString::from(message(ch, &c.before, now))),
                    ),
            );
        }
        list
    }
}
