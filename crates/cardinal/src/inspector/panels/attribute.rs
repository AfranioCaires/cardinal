//! Inspector sections for conceptual attributes and for the attribute list of their owner.

use super::*;
use crate::theme::tokens::{inset, space};
use cardinal_i18n::tr;

use cardinal_core::{Diagram, Element, ElementId, ElementKind};
use gpui::{
    div, px, AnyElement, Context, FontWeight, IntoElement, ParentElement, SharedString, Styled,
};

use crate::theme::Tokens;
use crate::ui::{self};
use crate::workspace::Workspace;

impl Workspace {
    /// Properties of a selected attribute: identifier, optional, multivalued (with its minimum and maximum), domain type and which side the name is drawn on.
    ///
    /// The optional switch is disabled for multivalued attributes.
    pub(super) fn section_attribute(
        &self,
        tokens: &Tokens,
        attribute: &cardinal_core::Attribute,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut out = vec![
            ui::section_label(tokens, tr!("inspector.schema")).into_any_element(),
            ui::field_toggle(
                tokens,
                "attr-id",
                tr!("inspector.identifier"),
                attribute.identifier,
                true,
                cx.listener(|this, _, _, cx| {
                    this.edit_one(tr!("inspector.identifier"), cx, |diagram, id| {
                        set_attr(diagram, id, |x| x.identifier = !x.identifier)
                    })
                }),
            ),
            ui::field_toggle(
                tokens,
                "attr-opt",
                tr!("inspector.optional"),
                attribute.optional,
                !attribute.multivalued,
                cx.listener(|this, _, _, cx| {
                    this.edit_one(tr!("inspector.optional"), cx, |diagram, id| {
                        set_attr(diagram, id, |x| x.optional = !x.optional)
                    })
                }),
            ),
            ui::field_toggle(
                tokens,
                "attr-mv",
                tr!("inspector.multivalued"),
                attribute.multivalued,
                true,
                cx.listener(|this, _, _, cx| {
                    this.edit_one(tr!("inspector.multivalued"), cx, |diagram, id| {
                        set_attr(diagram, id, |x| {
                            x.multivalued = !x.multivalued;
                            x.optional &= !x.multivalued;
                        })
                    })
                }),
            ),
        ];
        if attribute.multivalued {
            out.push(
                div()
                    .flex()
                    .gap(px(space::RELATED))
                    .pt(px(space::RELATED))
                    .child(div().flex_1().child(row(
                        tokens,
                        tr!("inspector.minimum"),
                        self.mono_input(Key::CardMin, tr!("inspector.minimum")),
                    )))
                    .child(div().flex_1().child(row(
                        tokens,
                        tr!("inspector.maximum"),
                        self.mono_input(Key::CardMax, tr!("inspector.maximum")),
                    )))
                    .into_any_element(),
            );
        }
        out.push(
            div()
                .pt(px(space::LABEL))
                .child(row(
                    tokens,
                    tr!("inspector.domain_type"),
                    self.mono_input(Key::DataType, tr!("inspector.domain_type")),
                ))
                .into_any_element(),
        );
        out.extend(self.section_sql_hints(tokens, attribute, cx));
        let ent = cx.entity().downgrade();
        out.push(row(
            tokens,
            tr!("inspector.name_side"),
            ui::segmented(
                tokens,
                "attr-dir",
                &[tr!("inspector.right"), tr!("inspector.left")],
                (attribute.direction != 0) as usize,
                move |i, _, cx| {
                    if let Some(ent) = ent.upgrade() {
                        ent.update(cx, |this, cx| {
                            this.edit_one(
                                tr!("inspector.edit.attribute_side"),
                                cx,
                                |diagram, id| set_attr(diagram, id, |x| x.direction = i as u8),
                            )
                        });
                    }
                },
            ),
        ));
        out
    }

    /// Per-attribute hints for the generated SQL: required, unique, auto-increment and default value. The required and unique switches apply only to plain attributes, not to identifiers or multivalued ones.
    pub(super) fn section_sql_hints(
        &self,
        tokens: &Tokens,
        attribute: &cardinal_core::Attribute,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let flip = |label: &'static str, toggle: fn(&mut cardinal_core::SqlHints)| {
            cx.listener(move |this, _, _, cx| {
                this.edit_one(label, cx, |d, id| set_attr(d, id, |x| toggle(&mut x.sql)))
            })
        };
        let plain = !attribute.identifier && !attribute.multivalued;
        vec![
            ui::section_label(tokens, tr!("inspector.sql_optional")).into_any_element(),
            ui::field_toggle(
                tokens,
                "sql-nn",
                tr!("inspector.not_null"),
                attribute.sql.not_null,
                plain && !attribute.optional,
                flip(tr!("inspector.edit.required"), |h| h.not_null = !h.not_null),
            ),
            ui::field_toggle(
                tokens,
                "sql-uq",
                tr!("inspector.unique_uq"),
                attribute.sql.unique,
                plain,
                flip(tr!("inspector.unique"), |h| h.unique = !h.unique),
            ),
            ui::field_toggle(
                tokens,
                "sql-ai",
                tr!("inspector.auto_increment"),
                attribute.sql.auto_increment,
                !attribute.multivalued,
                flip(tr!("inspector.auto_increment"), |h| {
                    h.auto_increment = !h.auto_increment
                }),
            ),
            div()
                .pt(px(space::RELATED))
                .child(row(
                    tokens,
                    tr!("inspector.default_value"),
                    self.mono_input(Key::SqlDefault, tr!("inspector.default_value")),
                ))
                .into_any_element(),
        ]
    }

    /// The list of attributes attached to `owner`, each selectable and removable, with the quick-entry box to add more.
    pub(super) fn section_attributes(
        &self,
        tokens: &Tokens,
        diagram: &Diagram,
        owner: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let parent = diagram.neighbors(owner.id).into_iter().find(|n| {
            matches!(owner.kind, ElementKind::Attribute(_))
                && diagram.get(*n).is_some_and(|x| {
                    !matches!(x.kind, ElementKind::Attribute(_)) || diagram.neighbors(*n).len() > 1
                })
        });
        let attrs: Vec<(ElementId, String, bool)> = diagram
            .neighbors(owner.id)
            .into_iter()
            .filter(|n| Some(*n) != parent)
            .filter_map(|n| {
                let element = diagram.get(n)?;
                let ElementKind::Attribute(attribute) = &element.kind else {
                    return None;
                };
                Some((n, display_name(element), attribute.identifier))
            })
            .collect();
        let mut out =
            vec![
                ui::section_label(tokens, &tr!("inspector.attributes_n", n = attrs.len()))
                    .into_any_element(),
            ];
        let (accent, muted_c) = (tokens.accent, tokens.text_muted);
        for (i, (aid, name, ident)) in attrs.into_iter().enumerate() {
            let dot = ui::plain_button(SharedString::from(format!("attr-dot-{i}")))
                .size(ui::height(ui::Control::Target))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .size(px(9.0))
                        .rounded_full()
                        .border_1()
                        .border_color(if ident { accent } else { muted_c })
                        .when(ident, |s| s.bg(accent)),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_doc(tr!("inspector.identifier"), cx, |diagram| {
                        set_attr(diagram, aid, |x| x.identifier = !x.identifier)
                    })
                }));
            let label = ui::plain_button(SharedString::from(format!("attr-name-{i}")))
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .when(ident, |s| s.font_weight(FontWeight::SEMIBOLD))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .child(SharedString::from(name)),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(doc) = this.doc_mut() {
                        doc.select(vec![aid]);
                    }
                    this.inspector.invalidate();
                    cx.notify();
                }));
            let remove = ui::plain_button(SharedString::from(format!("attr-del-{i}")))
                .size(ui::height(ui::Control::Target))
                .flex()
                .items_center()
                .justify_center()
                .rounded(ui::radius(ui::Component::Chip))
                .text_color(muted_c)
                .child("×")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_doc(tr!("inspector.edit.remove_attribute"), cx, |diagram| {
                        cardinal_core::edit::delete(diagram, &[aid])
                    })
                }));
            out.push(
                ui::pick_fill(
                    div().id(SharedString::from(format!("attr-row-{i}"))),
                    tokens,
                    false,
                )
                .h(px(24.0))
                .px(px(inset::ICON))
                .mx(px(-inset::ICON))
                .rounded(ui::radius(ui::Component::Chip))
                .flex()
                .items_center()
                .gap(px(space::INSIDE))
                .text_size(ui::text_size(ui::TextRole::Control))
                .child(dot)
                .child(label)
                .child(remove)
                .into_any_element(),
            );
        }
        out.push(
            div()
                .pt(px(space::RELATED))
                .child(self.input(Key::NewAttr, tr!("inspector.ph.new_attr")))
                .into_any_element(),
        );
        out
    }
}
