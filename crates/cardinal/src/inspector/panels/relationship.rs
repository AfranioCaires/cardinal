//! Inspector sections for links and the symbols that connect elements: cardinality labels, specializations,
//! unions, lines and the list of what an element is linked to.

use super::*;
use cardinal_i18n::tr;

use cardinal_core::uml::Relation;
use cardinal_core::{Card, Diagram, DiagramKind, Element, ElementId, ElementKind};
use gpui::{
    div, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled, Window,
};

use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

impl Workspace {
    /// Properties of a cardinality label: the cardinality itself, the role name and whether its position along the line is fixed.
    pub(super) fn section_cardinality(
        &self,
        t: &Tokens,
        c: &cardinal_core::CardLabel,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let picked = Card::ALL.iter().position(|x| *x == c.card).unwrap_or(1);
        let ent = cx.entity().downgrade();
        vec![
            row(
                t,
                tr!("inspector.cardinality"),
                ui::segmented(
                    t,
                    "card",
                    &["(0,1)", "(1,1)", "(0,n)", "(1,n)"],
                    picked,
                    move |i, _, cx| {
                        let _ = ent.update(cx, |this, cx| {
                            this.edit_one(tr!("inspector.cardinality"), cx, |d, id| {
                                if let Some(ElementKind::Cardinality(c)) =
                                    d.get_mut(id).map(|e| &mut e.kind)
                                {
                                    c.card = Card::ALL[i];
                                }
                            })
                        });
                    },
                ),
            ),
            row(t, tr!("inspector.role"), self.input(Key::Role)),
            ui::toggle(
                t,
                "card-manual",
                tr!("inspector.fixed_position"),
                c.manual,
                true,
                cx.listener(|this, _, _, cx| {
                    this.edit_one(tr!("inspector.edit.cardinality_position"), cx, |d, id| {
                        let r = d.get(id).map(|e| cardinal_core::layout::card_rect(d, e));
                        if let (Some(r), Some(e)) = (r, d.get_mut(id)) {
                            if let ElementKind::Cardinality(c) = &mut e.kind {
                                c.manual = !c.manual;
                                e.bounds = r;
                            }
                        }
                    })
                }),
            ),
        ]
    }

    /// Properties of a specialization or union (`is_spec` tells which): total or partial coverage for specializations, exclusive or shared participation, and the direction the triangle points.
    pub(super) fn section_specialization(
        &self,
        t: &Tokens,
        d: &Diagram,
        id: ElementId,
        s: &cardinal_core::Specialization,
        is_spec: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let pick = |label: &'static str, f: fn(&mut cardinal_core::Specialization, usize)| {
            let ent = cx.entity().downgrade();
            move |i: usize, _: &mut Window, cx: &mut gpui::App| {
                let _ = ent.update(cx, |this, cx| {
                    this.edit_one(label, cx, |d, id| set_spec(d, id, |s| f(s, i)))
                });
            }
        };
        let mut out = Vec::new();
        if is_spec {
            out.push(row(
                t,
                tr!("inspector.coverage"),
                ui::segmented(
                    t,
                    "sp-total",
                    &[tr!("inspector.partial"), tr!("inspector.total")],
                    s.total as usize,
                    pick(tr!("inspector.coverage"), |s, i| s.total = i == 1),
                ),
            ));
            out.push(row(
                t,
                tr!("inspector.participation"),
                ui::segmented(
                    t,
                    "sp-excl",
                    &[tr!("inspector.exclusive"), tr!("inspector.shared")],
                    (!s.exclusive) as usize,
                    pick(tr!("inspector.participation"), |s, i| s.exclusive = i == 0),
                ),
            ));
        }
        out.push(row(
            t,
            tr!("inspector.vertex_points_to"),
            ui::segmented(
                t,
                "sp-dir",
                &[
                    tr!("inspector.up"),
                    tr!("inspector.right"),
                    tr!("inspector.down"),
                    tr!("inspector.left"),
                ],
                s.direction.min(3) as usize,
                pick(tr!("inspector.edit.direction"), |s, i| {
                    s.direction = i as u8
                }),
            ),
        ));
        let general = d
            .triangle_general(id)
            .and_then(|g| d.get(g))
            .map(|g| g.text.clone());
        out.push(
            muted(
                t,
                match general {
                    Some(g) if is_spec => tr!("inspector.specialization_from", name = g),
                    Some(g) => tr!("inspector.union_in", name = g),
                    None => tr!("inspector.link_generic").to_string(),
                },
            )
            .pt(px(2.0))
            .into_any_element(),
        );
        out
    }

    /// Properties of a link: in UML diagrams the relationship and the end labels first; then dashed,
    /// arrowheads at each end, buttons to reverse the line and remove bends and, when the line is a foreign
    /// key, its on-delete and on-update actions.
    pub(super) fn section_line(
        &self,
        t: &Tokens,
        d: &Diagram,
        id: ElementId,
        l: &cardinal_core::Line,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = self.section_relation(t, d, id, cx);
        let document = d.kind == cardinal_core::DiagramKind::Document;
        if document && fk_of_line(d, id).is_some() {
            let ent = cx.entity().downgrade();
            out.push(row(
                t,
                tr!("inspector.nested.relation"),
                ui::segmented(
                    t,
                    "ln-embed",
                    &[
                        tr!("inspector.nested.reference"),
                        tr!("inspector.nested.embed"),
                    ],
                    cardinal_core::edit::is_embedded(l) as usize,
                    move |i, _, cx| {
                        let _ = ent.update(cx, |this, cx| {
                            this.edit_one(tr!("inspector.nested.relation"), cx, |d, id| {
                                cardinal_core::edit::set_embedded(d, id, i == 1)
                            })
                        });
                    },
                ),
            ));
            out.push(
                muted(t, tr!("inspector.nested.relation_hint"))
                    .pb(px(6.0))
                    .into_any_element(),
            );
        }
        let connector = self.section_connector(t, l, cx);
        let flip = |label: &'static str, f: fn(&mut cardinal_core::Line)| {
            cx.listener(move |this, _, _, cx| {
                this.edit_one(label, cx, |d, id| {
                    if let Some(l) = d.get_mut(id).and_then(|e| e.line_mut()) {
                        f(l);
                    }
                })
            })
        };
        out.extend([
            ui::toggle(
                t,
                "ln-dash",
                tr!("inspector.dashed"),
                l.dashed,
                true,
                flip(tr!("inspector.dashed"), |l| l.dashed = !l.dashed),
            ),
            ui::toggle(
                t,
                "ln-a",
                tr!("inspector.arrow_a"),
                l.a.arrow,
                true,
                flip(tr!("inspector.edit.arrow"), |l| l.a.arrow = !l.a.arrow),
            ),
            ui::toggle(
                t,
                "ln-b",
                tr!("inspector.arrow_b"),
                l.b.arrow,
                true,
                flip(tr!("inspector.edit.arrow"), |l| l.b.arrow = !l.b.arrow),
            ),
        ]);
        out.extend(connector);
        out.extend([div()
            .pt(px(6.0))
            .child(
                ui::button(t, "ln-reverse", tr!("inspector.reverse_line"), Kind::Quiet)
                    .on_click(flip(tr!("inspector.reverse_line"), |l| l.reverse())),
            )
            .into_any_element()]);
        if l.points.len() > 2 {
            out.push(
                div()
                    .pt(px(6.0))
                    .child(
                        ui::button(t, "ln-straight", tr!("inspector.remove_bends"), Kind::Quiet)
                            .on_click(flip(tr!("inspector.remove_bends"), |l| {
                                let (a, b) = (l.points[0], *l.points.last().unwrap());
                                l.points = vec![a, b];
                                l.smart = true;
                            })),
                    )
                    .into_any_element(),
            );
        }
        if let Some((c, tid)) = fk_of_line(d, id).filter(|_| !document) {
            let name = |id: Option<ElementId>| {
                id.and_then(|i| d.get(i))
                    .map(|e| e.text.clone())
                    .unwrap_or_default()
            };
            out.push(ui::section_label(t, tr!("inspector.foreign_key")).into_any_element());
            out.push(
                muted(t, format!("{} → {}", name(Some(tid)), name(c.references)))
                    .pb(px(8.0))
                    .into_any_element(),
            );
            out.push(row(t, "ON DELETE", self.mono_input(Key::OnDelete)));
            out.push(row(t, "ON UPDATE", self.mono_input(Key::OnUpdate)));
        }
        out
    }

    /// The UML relationship picker and the two end labels of line `id`; empty outside UML diagrams.
    ///
    /// The picker is left out when the diagram kind offers a single relationship, as state machines do.
    fn section_relation(
        &self,
        t: &Tokens,
        d: &Diagram,
        id: ElementId,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let choices = Relation::for_kind(d.kind);
        let Some(e) = d.get(id).filter(|_| !choices.is_empty()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if choices.len() > 1 {
            let current = Relation::of(e, choices);
            let hov = t.hover;
            out.push(ui::section_label(t, tr!("inspector.uml_relation")).into_any_element());
            for (i, &r) in choices.iter().enumerate() {
                let on = current == Some(r);
                out.push(
                    div()
                        .id(SharedString::from(format!("rel-{i}")))
                        .h(px(26.0))
                        .px(px(6.0))
                        .mx(px(-6.0))
                        .rounded(px(4.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(12.5))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hov))
                        .when(on, |s| s.text_color(t.accent))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_one(r.label(), cx, |d, id| {
                                if let Some(e) = d.get_mut(id) {
                                    r.apply(e);
                                }
                            });
                        }))
                        .child(SharedString::from(r.label()))
                        .when(on, |s| s.child("✓"))
                        .into_any_element(),
                );
            }
        }
        if d.kind == DiagramKind::Network {
            if let Some(e) = d.get(id) {
                out.extend(self.section_cable(t, e, cx));
            }
        }
        if d.kind == DiagramKind::Class {
            out.push(ui::section_label(t, tr!("inspector.multiplicity")).into_any_element());
            out.push(row(t, tr!("inspector.end_a"), self.mono_input(Key::EndA)));
            out.push(row(t, tr!("inspector.end_b"), self.mono_input(Key::EndB)));
        }
        out.push(div().pt(px(8.0)).into_any_element());
        out
    }

    /// Lists the elements linked to `e`, each selectable. Attributes are left out for kinds that list them separately.
    pub(super) fn section_links(
        &self,
        t: &Tokens,
        d: &Diagram,
        e: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let links: Vec<(ElementId, String)> = d
            .neighbors(e.id)
            .into_iter()
            .filter_map(|n| d.get(n))
            .filter(|x| !(e.kind.takes_attributes() && matches!(x.kind, ElementKind::Attribute(_))))
            .map(|x| {
                let name = display_name(x).replace('\n', " ");
                (x.id, format!("{} · {}", x.kind.label(), name))
            })
            .collect();
        if links.is_empty() {
            return Vec::new();
        }
        let hov = t.hover;
        let mut out = vec![ui::section_label(t, tr!("inspector.linked_to")).into_any_element()];
        for (i, (n, label)) in links.into_iter().enumerate() {
            out.push(
                div()
                    .id(SharedString::from(format!("link-{i}")))
                    .h(px(26.0))
                    .px(px(6.0))
                    .mx(px(-6.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .text_size(px(12.5))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hov))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(doc) = this.doc_mut() {
                            doc.select(vec![n]);
                        }
                        this.inspector.invalidate();
                        cx.notify();
                    }))
                    .child(
                        div()
                            .min_w(px(0.0))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(SharedString::from(label)),
                    )
                    .into_any_element(),
            );
        }
        out
    }
}
