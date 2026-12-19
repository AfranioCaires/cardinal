//! Inspector sections for links and the symbols that connect elements: cardinality labels, specializations,
//! unions, lines and the list of what an element is linked to.

use super::*;
use crate::theme::tokens::{inset, space};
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
        tokens: &Tokens,
        card_label: &cardinal_core::CardLabel,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let picked = Card::ALL
            .iter()
            .position(|x| *x == card_label.card)
            .unwrap_or(1);
        let ent = cx.entity().downgrade();
        vec![
            row(
                tokens,
                tr!("inspector.cardinality"),
                ui::segmented(
                    tokens,
                    "card",
                    &["(0,1)", "(1,1)", "(0,n)", "(1,n)"],
                    picked,
                    move |i, _, cx| {
                        if let Some(ent) = ent.upgrade() {
                            ent.update(cx, |this, cx| {
                                this.edit_one(tr!("inspector.cardinality"), cx, |diagram, id| {
                                    if let Some(ElementKind::Cardinality(cardinality)) =
                                        diagram.get_mut(id).map(|e| &mut e.kind)
                                    {
                                        cardinality.card = Card::ALL[i];
                                    }
                                })
                            });
                        }
                    },
                ),
            ),
            row(
                tokens,
                tr!("inspector.role"),
                self.input(Key::Role, tr!("inspector.role")),
            ),
            ui::field_toggle(
                tokens,
                "card-manual",
                tr!("inspector.fixed_position"),
                card_label.manual,
                true,
                cx.listener(|this, _, _, cx| {
                    this.edit_one(
                        tr!("inspector.edit.cardinality_position"),
                        cx,
                        |diagram, id| {
                            let current = diagram
                                .get(id)
                                .map(|e| cardinal_core::layout::card_rect(diagram, e));
                            if let (Some(rect), Some(element)) = (current, diagram.get_mut(id)) {
                                if let ElementKind::Cardinality(card_label) = &mut element.kind {
                                    card_label.manual = !card_label.manual;
                                    element.bounds = rect;
                                }
                            }
                        },
                    )
                }),
            ),
        ]
    }

    /// Properties of a specialization or union (`is_spec` tells which): total or partial coverage for specializations, exclusive or shared participation, and the direction the triangle points.
    pub(super) fn section_specialization(
        &self,
        tokens: &Tokens,
        diagram: &Diagram,
        id: ElementId,
        specialization: &cardinal_core::Specialization,
        is_spec: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let pick = |label: &'static str, apply: fn(&mut cardinal_core::Specialization, usize)| {
            let ent = cx.entity().downgrade();
            move |i: usize, _: &mut Window, cx: &mut gpui::App| {
                if let Some(ent) = ent.upgrade() {
                    ent.update(cx, |this, cx| {
                        this.edit_one(label, cx, |d, id| set_spec(d, id, |s| apply(s, i)))
                    });
                }
            }
        };
        let mut out = Vec::new();
        if is_spec {
            out.push(row(
                tokens,
                tr!("inspector.coverage"),
                ui::segmented(
                    tokens,
                    "sp-total",
                    &[tr!("inspector.partial"), tr!("inspector.total")],
                    specialization.total as usize,
                    pick(tr!("inspector.coverage"), |s, i| s.total = i == 1),
                ),
            ));
            out.push(row(
                tokens,
                tr!("inspector.participation"),
                ui::segmented(
                    tokens,
                    "sp-excl",
                    &[tr!("inspector.exclusive"), tr!("inspector.shared")],
                    (!specialization.exclusive) as usize,
                    pick(tr!("inspector.participation"), |s, i| s.exclusive = i == 0),
                ),
            ));
        }
        out.push(row(
            tokens,
            tr!("inspector.vertex_points_to"),
            ui::segmented(
                tokens,
                "sp-dir",
                &[
                    tr!("inspector.up"),
                    tr!("inspector.right"),
                    tr!("inspector.down"),
                    tr!("inspector.left"),
                ],
                specialization.direction.min(3) as usize,
                pick(tr!("inspector.edit.direction"), |s, i| {
                    s.direction = i as u8
                }),
            ),
        ));
        let general = diagram
            .triangle_general(id)
            .and_then(|g| diagram.get(g))
            .map(|g| g.text.clone());
        out.push(
            muted(
                tokens,
                match general {
                    Some(parent) if is_spec => tr!("inspector.specialization_from", name = parent),
                    Some(parent) => tr!("inspector.union_in", name = parent),
                    None => tr!("inspector.link_generic").to_string(),
                },
            )
            .pt(px(space::LABEL))
            .into_any_element(),
        );
        out
    }

    /// Properties of a link: in UML diagrams the relationship and the end labels first; then dashed,
    /// arrowheads at each end, buttons to reverse the line and remove bends and, when the line is a foreign
    /// key, its on-delete and on-update actions.
    pub(super) fn section_line(
        &self,
        tokens: &Tokens,
        diagram: &Diagram,
        id: ElementId,
        line: &cardinal_core::Line,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = self.section_relation(tokens, diagram, id, cx);
        let document = diagram.kind == cardinal_core::DiagramKind::Document;
        if document && fk_of_line(diagram, id).is_some() {
            let ent = cx.entity().downgrade();
            out.push(row(
                tokens,
                tr!("inspector.nested.relation"),
                ui::segmented(
                    tokens,
                    "ln-embed",
                    &[
                        tr!("inspector.nested.reference"),
                        tr!("inspector.nested.embed"),
                    ],
                    cardinal_core::edit::is_embedded(line) as usize,
                    move |i, _, cx| {
                        if let Some(ent) = ent.upgrade() {
                            ent.update(cx, |this, cx| {
                                this.edit_one(
                                    tr!("inspector.nested.relation"),
                                    cx,
                                    |diagram, id| {
                                        cardinal_core::edit::set_embedded(diagram, id, i == 1)
                                    },
                                )
                            });
                        }
                    },
                ),
            ));
        }
        let connector = self.section_connector(tokens, line, cx);
        let flip = |label: &'static str, toggle: fn(&mut cardinal_core::Line)| {
            cx.listener(move |this, _, _, cx| {
                this.edit_one(label, cx, |diagram, id| {
                    if let Some(line) = diagram.get_mut(id).and_then(|e| e.line_mut()) {
                        toggle(line);
                    }
                })
            })
        };
        let press = |label: &'static str, toggle: fn(&mut cardinal_core::Line)| {
            let run = flip(label, toggle);
            move |_: &gpui::ClickEvent, window: &mut gpui::Window, cx: &mut gpui::App| {
                run(&true, window, cx)
            }
        };
        out.extend([
            ui::field_toggle(
                tokens,
                "ln-dash",
                tr!("inspector.dashed"),
                line.dashed,
                true,
                flip(tr!("inspector.dashed"), |l| l.dashed = !l.dashed),
            ),
            ui::field_toggle(
                tokens,
                "ln-a",
                tr!("inspector.arrow_a"),
                line.a.arrow,
                true,
                flip(tr!("inspector.edit.arrow"), |l| l.a.arrow = !l.a.arrow),
            ),
            ui::field_toggle(
                tokens,
                "ln-b",
                tr!("inspector.arrow_b"),
                line.line_end.arrow,
                true,
                flip(tr!("inspector.edit.arrow"), |l| {
                    l.line_end.arrow = !l.line_end.arrow
                }),
            ),
        ]);
        out.extend(connector);
        out.extend([div()
            .pt(px(space::RELATED))
            .child(
                ui::button(
                    tokens,
                    "ln-reverse",
                    tr!("inspector.reverse_line"),
                    Kind::Quiet,
                )
                .on_click(press(tr!("inspector.reverse_line"), |l| l.reverse())),
            )
            .into_any_element()]);
        if line.points.len() > 2 {
            out.push(
                div()
                    .pt(px(space::RELATED))
                    .child(
                        ui::button(
                            tokens,
                            "ln-straight",
                            tr!("inspector.remove_bends"),
                            Kind::Quiet,
                        )
                        .on_click(press(
                            tr!("inspector.remove_bends"),
                            |line| {
                                if let (Some(&first), Some(&last)) =
                                    (line.points.first(), line.points.last())
                                {
                                    line.points = vec![first, last];
                                }
                                line.smart = true;
                            },
                        )),
                    )
                    .into_any_element(),
            );
        }
        if let Some((constraint, tid)) = fk_of_line(diagram, id).filter(|_| !document) {
            let name = |id: Option<ElementId>| {
                id.and_then(|i| diagram.get(i))
                    .map(|e| e.text.clone())
                    .unwrap_or_default()
            };
            out.push(ui::section_label(tokens, tr!("inspector.foreign_key")).into_any_element());
            out.push(
                muted(
                    tokens,
                    format!("{} → {}", name(Some(tid)), name(constraint.references)),
                )
                .pb(px(space::RELATED))
                .into_any_element(),
            );
            out.push(row(
                tokens,
                "ON DELETE",
                self.mono_input(Key::OnDelete, "ON DELETE"),
            ));
            out.push(row(
                tokens,
                "ON UPDATE",
                self.mono_input(Key::OnUpdate, "ON UPDATE"),
            ));
        }
        out
    }

    /// The UML relationship picker and the two end labels of line `id`; empty outside UML diagrams.
    ///
    /// The picker is left out when the diagram kind offers a single relationship, as state machines do.
    fn section_relation(
        &self,
        tokens: &Tokens,
        diagram: &Diagram,
        id: ElementId,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let choices = Relation::for_kind(diagram.kind);
        let Some(element) = diagram.get(id).filter(|_| !choices.is_empty()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if choices.len() > 1 {
            let current = Relation::of(element, choices);
            out.push(ui::section_label(tokens, tr!("inspector.uml_relation")).into_any_element());
            for (i, &relation) in choices.iter().enumerate() {
                let on = current == Some(relation);
                out.push(
                    ui::plain_button(SharedString::from(format!("rel-{i}")))
                        .h(ui::height(ui::Control::Button))
                        .px(px(inset::CONTROL))
                        .mx(px(-inset::CONTROL))
                        .rounded(ui::radius(ui::Component::Chip))
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .when(on, |s| s.text_color(tokens.text))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_one(relation.label(), cx, |diagram, id| {
                                if let Some(element) = diagram.get_mut(id) {
                                    relation.apply(element);
                                }
                            });
                        }))
                        .child(SharedString::from(relation.label()))
                        .when(on, |s| s.child("✓"))
                        .into_any_element(),
                );
            }
        }
        if diagram.kind == DiagramKind::Network {
            if let Some(element) = diagram.get(id) {
                out.extend(self.section_cable(tokens, element, cx));
            }
        }
        if diagram.kind == DiagramKind::Class {
            out.push(ui::section_label(tokens, tr!("inspector.multiplicity")).into_any_element());
            out.push(row(
                tokens,
                tr!("inspector.end_a"),
                self.mono_input(Key::EndA, tr!("inspector.end_a")),
            ));
            out.push(row(
                tokens,
                tr!("inspector.end_b"),
                self.mono_input(Key::EndB, tr!("inspector.end_b")),
            ));
        }
        out.push(div().pt(px(space::RELATED)).into_any_element());
        out
    }

    /// Lists the elements linked to `element`, each selectable. Attributes are left out for kinds that list them
    /// separately.
    pub(super) fn section_links(
        &self,
        tokens: &Tokens,
        diagram: &Diagram,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let links: Vec<(ElementId, String)> = diagram
            .neighbors(element.id)
            .into_iter()
            .filter_map(|n| diagram.get(n))
            .filter(|x| {
                !(element.kind.takes_attributes() && matches!(x.kind, ElementKind::Attribute(_)))
            })
            .map(|x| {
                let name = display_name(x);
                let name = name.lines().next().unwrap_or_default();
                (x.id, format!("{} · {}", x.kind.label(), name))
            })
            .collect();
        if links.is_empty() {
            return Vec::new();
        }
        let mut out =
            vec![ui::section_label(tokens, tr!("inspector.linked_to")).into_any_element()];
        for (i, (element_id, label)) in links.into_iter().enumerate() {
            out.push(
                ui::plain_button(SharedString::from(format!("link-{i}")))
                    .h(ui::height(ui::Control::Button))
                    .px(px(inset::CONTROL))
                    .mx(px(-inset::CONTROL))
                    .w_full()
                    .rounded(ui::radius(ui::Component::Chip))
                    .flex()
                    .items_center()
                    .justify_start()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(doc) = this.doc_mut() {
                            doc.select(vec![element_id]);
                        }
                        this.inspector.invalidate();
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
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
