//! One read-only canvas of the review, painted from precomputed primitives and fitted to its bounds on first layout.
use super::*;

impl Workspace {
    pub(super) fn review_pane(
        t: &Tokens,
        side_left: bool,
        prims: Vec<scene::Prim>,
        d: Diagram,
        cell: Rc<Cell<Option<View>>>,
        label: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sheet = t.sheet;
        let cell2 = cell.clone();
        let d2 = d.clone();
        div()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .flex()
            .flex_col()
            .bg(t.sheet)
            .child(
                div()
                    .h(px(30.0))
                    .flex_none()
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .bg(t.panel)
                    .border_b_1()
                    .border_color(t.hairline)
                    .text_size(px(12.0))
                    .text_color(t.text_muted)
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
                        let p = v.to_diagram(ev.position);
                        let hit = layout::hit(&d2, p, 5.0 / v.zoom)
                            .map(|h| h.id())
                            .filter(|id| {
                                d2.get(*id).is_some_and(|e| {
                                    !matches!(
                                        e.kind,
                                        ElementKind::Line(_) | ElementKind::Cardinality(_)
                                    )
                                })
                            });
                        let f = hit.map(|id| {
                            if side_left {
                                Focus::Concept(id)
                            } else {
                                Focus::Logic(id)
                            }
                        });
                        let keep = matches!(
                            this.review.as_ref().and_then(|r| r.focus),
                            Some(Focus::Decision(_) | Focus::Step(_))
                        ) && f.is_none();
                        if !keep {
                            this.set_focus(f, cx);
                        }
                    }))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |b, _, window, cx| {
                                let v = fit_view(&d, b);
                                cell.set(Some(v));
                                window.with_content_mask(
                                    Some(gpui::ContentMask { bounds: b }),
                                    |window| paint::paint(&prims, &v, window, cx),
                                );
                            },
                        )
                        .size_full(),
                    ),
            )
    }
}
