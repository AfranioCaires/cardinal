//! One read-only canvas of the review, painted from precomputed primitives and fitted to its bounds on first layout.
use super::*;
use crate::theme::tokens::inset;
use crate::ui;

impl Workspace {
    pub(super) fn review_pane(
        tokens: &Tokens,
        side_left: bool,
        prims: Vec<scene::Prim>,
        diagram: Diagram,
        cell: Rc<Cell<Option<View>>>,
        label: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sheet = tokens.sheet;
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
                    .px(px(inset::PANEL))
                    .flex()
                    .items_center()
                    .bg(tokens.panel)
                    .border_b_1()
                    .border_color(tokens.hairline)
                    .text_size(ui::text_size(ui::TextRole::Control))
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
                    .id(if side_left { "rv-left" } else { "rv-right" })
                    .flex_1()
                    .min_h(px(0.0))
                    .relative()
                    .overflow_hidden()
                    .bg(sheet)
                    .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                        let Some(v) = cell2.get() else { return };
                        let point = v.to_diagram(ev.position);
                        let hit = layout::hit(&d2, point, crate::canvas::HIT_PX / v.zoom)
                            .map(|h| h.id())
                            .filter(|id| d2.get(*id).is_some_and(|e| !e.kind.is_connector()));
                        let focus = hit.map(|id| {
                            if side_left {
                                Focus::Concept(id)
                            } else {
                                Focus::Logic(id)
                            }
                        });
                        let keep = matches!(
                            this.review.as_ref().and_then(|r| r.focus),
                            Some(Focus::Decision(_) | Focus::Step(_))
                        ) && focus.is_none();
                        if !keep {
                            this.set_focus(focus, cx);
                        }
                    }))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                let view = fit_view(&diagram, bounds);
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
