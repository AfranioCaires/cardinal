use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use cardinal_core::diff::Change;
use cardinal_core::{layout, Diagram, ElementKind};
use cardinal_i18n::tr;
use gpui::{
    canvas, div, prelude::*, px, Context, FontWeight, IntoElement, MouseMoveEvent, SharedString,
    Window,
};
use gpui_component::scroll::ScrollableElement as _;

use crate::render::paint::{self, View};
use crate::render::scene::{self, Paint, Prim, Stroke};
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

/// Opening a comparison, reading its sources and undoing chosen changes.
mod actions;
/// Recent commits of the document's file, read with the system `git`.
#[cfg(not(target_family = "wasm"))]
mod git;
/// The change list in the middle column.
mod list;
/// The SQL that takes a database from the older version to the current one.
mod migration;
/// The state of an open comparison and where its older version comes from.
mod model;

pub use model::Compare;

impl Workspace {
    /// Renders the comparison screen: the older version, the change list and the diagram as it is now.
    pub fn render_compare(
        &mut self,
        tokens: &Tokens,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let now = self
            .docs
            .iter()
            .find(|d| Some(d.id) == self.compare.as_ref().map(|c| c.doc_id))
            .map(|d| (d.diagram.clone(), d.rev, d.project()));
        let Some((now, rev, project)) = now else {
            self.compare = None;
            return div().into_any_element();
        };
        if let Some(compare) = self.compare.as_mut().filter(|c| c.rev != rev) {
            compare.refresh(&now, rev);
        }
        if let Some(compare) = self.compare.as_mut().filter(|c| c.migration) {
            compare.prepare_script(&now, rev);
        }
        let Some(compare) = &self.compare else {
            return div().into_any_element();
        };
        let hover: HashSet<_> = compare.hover.into_iter().collect();
        let paint = Paint {
            tokens,
            highlight: &hover,
            dim_others: !hover.is_empty(),
            keep_ink: true,
            ..Paint::plain(tokens)
        };
        let marks = |d: &Diagram, keep: fn(&Change) -> bool| -> Vec<Prim> {
            compare
                .changes
                .iter()
                .filter(|ch| keep(ch))
                .filter_map(|ch| {
                    let element = d
                        .get(ch.id())
                        .filter(|e| !matches!(e.kind, ElementKind::Cardinality(_)))?;
                    let (_, color) = list::tone(tokens, ch);
                    Some(Prim::Rect {
                        r: layout::drawn_bounds(element).inflate(5.0),
                        fill: None,
                        stroke: Some(Stroke {
                            color,
                            width: 2.0,
                            dash: None,
                        }),
                        radius: 4.0,
                    })
                })
                .collect()
        };
        let mut left = scene::build(&compare.before, &paint);
        left.extend(marks(&compare.before, |ch| !matches!(ch, Change::Added(_))));
        let mut right = scene::build(&now, &paint);
        right.extend(marks(&now, |ch| !matches!(ch, Change::Removed(_))));
        let source = compare.source.label(&project);
        let before_pane = Self::compare_pane(
            tokens,
            true,
            left,
            compare.before.clone(),
            compare.lview.clone(),
            tr!("compare.pane_before", source = source),
            cx,
        );
        let now_pane = Self::compare_pane(
            tokens,
            false,
            right,
            now.clone(),
            compare.rview.clone(),
            tr!("compare.pane_now").to_string(),
            cx,
        );
        let middle = if compare.migration {
            Self::compare_migration(tokens, compare, cx).into_any_element()
        } else {
            Self::compare_list(tokens, compare, &now, cx).into_any_element()
        };
        let migratable = migration::migratable(&compare.before, &now);
        let top = Self::compare_header(tokens, compare, source, &project, migratable, cx);
        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(top)
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .child(before_pane)
                    .child(
                        div()
                            .id("cmp-list")
                            .w(px(340.0))
                            .flex_none()
                            .h_full()
                            .overflow_y_scrollbar()
                            .bg(tokens.panel)
                            .border_l_1()
                            .border_r_1()
                            .border_color(tokens.hairline)
                            .child(middle),
                    )
                    .child(now_pane),
            )
            .into_any_element()
    }

    fn compare_header(
        tokens: &Tokens,
        compare: &Compare,
        source: String,
        project: &cardinal_core::project::Project,
        migratable: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let picked = compare.picked.len();
        let script_label = [tr!("compare.migration_show"), tr!("compare.migration_hide")]
            [compare.migration as usize];
        let mut menu = ui::popover(tokens)
            .id("cmp-sources")
            .absolute()
            .top(px(34.0))
            .left(px(0.0))
            .w(px(320.0))
            .max_h(px(320.0))
            .overflow_y_scroll()
            .py(px(4.0))
            .flex()
            .flex_col();
        for (i, source) in compare.sources.iter().enumerate() {
            let s2 = source.clone();
            menu = menu.child(
                div()
                    .id(SharedString::from(format!("cmp-src-{i}")))
                    .px(px(12.0))
                    .py(px(6.0))
                    .text_size(px(12.5))
                    .cursor_pointer()
                    .hover(|d| d.bg(tokens.hover))
                    .when(*source == compare.source, |d| {
                        d.font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(SharedString::from(source.label(project)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let sources = this
                            .compare
                            .as_ref()
                            .map(|c| c.sources.clone())
                            .unwrap_or_default();
                        this.compare_with(s2.clone(), sources, cx);
                    })),
            );
        }
        menu = menu.child(
            div()
                .id("cmp-src-file")
                .px(px(12.0))
                .py(px(6.0))
                .text_size(px(12.5))
                .cursor_pointer()
                .hover(|d| d.bg(tokens.hover))
                .child(tr!("compare.source_file"))
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(compare) = &mut this.compare {
                        compare.menu_open = false;
                    }
                    this.compare_file(cx);
                })),
        );
        let chooser = div()
            .relative()
            .child(
                ui::button(tokens, "cmp-source", format!("{source}  ▾"), Kind::Quiet).on_click(
                    cx.listener(|this, _, _, cx| {
                        if let Some(compare) = &mut this.compare {
                            compare.menu_open = !compare.menu_open;
                        }
                        cx.notify();
                    }),
                ),
            )
            .when(compare.menu_open, |d| d.child(menu));
        div()
            .h(px(44.0))
            .flex_none()
            .px(px(14.0))
            .flex()
            .items_center()
            .justify_between()
            .bg(tokens.panel)
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("compare.title")),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(tokens.text_muted)
                            .child(tr!("compare.with")),
                    )
                    .child(chooser),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .when(migratable, |d| {
                        d.child(
                            ui::button(tokens, "cmp-migration", script_label, Kind::Quiet)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let Some(compare) = &mut this.compare {
                                        compare.migration = !compare.migration;
                                    }
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        ui::button_if(
                            tokens,
                            "cmp-revert",
                            tr!("compare.revert_picked", count = picked),
                            Kind::Primary,
                            picked > 0,
                        )
                        .when(picked > 0, |b| {
                            b.on_click(cx.listener(|this, _, _, cx| this.revert_picked(cx)))
                        }),
                    )
                    .child(
                        ui::button(tokens, "cmp-close", tr!("compare.close"), Kind::Quiet)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.compare = None;
                                cx.notify();
                            })),
                    ),
            )
    }

    /// One read-only canvas fitted to its diagram; the pointer over an element highlights it on both sides.
    fn compare_pane(
        tokens: &Tokens,
        left: bool,
        prims: Vec<Prim>,
        diagram: Diagram,
        cell: Rc<Cell<Option<View>>>,
        label: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let cell2 = cell.clone();
        let d2 = diagram.clone();
        div()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(tokens.sheet)
            .child(
                div()
                    .h(px(30.0))
                    .flex_none()
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .bg(tokens.panel)
                    .border_b_1()
                    .border_color(tokens.hairline)
                    .text_size(px(12.0))
                    .text_color(tokens.text_muted)
                    .child(
                        div()
                            .min_w(px(0.0))
                            .truncate()
                            .child(SharedString::from(label)),
                    ),
            )
            .child(
                div()
                    .id(if left { "cmp-left" } else { "cmp-right" })
                    .flex_1()
                    .min_h(px(0.0))
                    .relative()
                    .overflow_hidden()
                    .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                        let Some(v) = cell2.get() else { return };
                        let hit = layout::hit(
                            &d2,
                            v.to_diagram(ev.position),
                            crate::canvas::HIT_PX / v.zoom,
                        )
                        .map(|h| h.id());
                        let Some(compare) = &mut this.compare else {
                            return;
                        };
                        if compare.hover != hit {
                            compare.hover = hit;
                            cx.notify();
                        }
                    }))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                let view = crate::panels::review::fit_view(&diagram, bounds);
                                cell.set(Some(view));
                                window.with_content_mask(
                                    Some(gpui::ContentMask { bounds }),
                                    |window| paint::paint(&prims, &view, window, cx),
                                );
                            },
                        )
                        .size_full(),
                    ),
            )
    }
}
