//! Inspector sections for conceptual attributes and for the attribute list of their owner.

use super::*;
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
            ui::toggle(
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
            ui::toggle(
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
            ui::toggle(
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
                    .gap(px(8.0))
                    .pt(px(6.0))
                    .child(div().flex_1().child(row(
                        tokens,
                        tr!("inspector.minimum"),
                        self.mono_input(Key::CardMin),
                    )))
                    .child(div().flex_1().child(row(
                        tokens,
                        tr!("inspector.maximum"),
                        self.mono_input(Key::CardMax),
                    )))
                    .into_any_element(),
            );
        }
        out.push(
            div()
                .pt(px(6.0))
                .child(row(
                    tokens,
                    tr!("inspector.domain_type"),
                    self.mono_input(Key::DataType),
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
            ui::toggle(
                tokens,
                "sql-nn",
                tr!("inspector.not_null"),
                attribute.sql.not_null,
                plain && !attribute.optional,
                flip(tr!("inspector.edit.required"), |h| h.not_null = !h.not_null),
            ),
            ui::toggle(
                tokens,
                "sql-uq",
                tr!("inspector.unique_uq"),
                attribute.sql.unique,
                plain,
                flip(tr!("inspector.unique"), |h| h.unique = !h.unique),
            ),
            ui::toggle(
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
                .pt(px(6.0))
                .child(row(
                    tokens,
                    tr!("inspector.default_value"),
                    self.mono_input(Key::SqlDefault),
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
        let (hov, accent, muted_c) = (tokens.hover, tokens.accent, tokens.text_muted);
        for (i, (aid, name, ident)) in attrs.into_iter().enumerate() {
            let dot = div()
                .id(SharedString::from(format!("attr-dot-{i}")))
                .size(px(18.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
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
            let label = div()
                .id(SharedString::from(format!("attr-name-{i}")))
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .cursor_pointer()
                .when(ident, |s| s.font_weight(FontWeight::SEMIBOLD))
                .child(SharedString::from(name))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(doc) = this.doc_mut() {
                        doc.select(vec![aid]);
                    }
                    this.inspector.invalidate();
                    cx.notify();
                }));
            let remove = div()
                .id(SharedString::from(format!("attr-del-{i}")))
                .size(px(18.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(3.0))
                .text_color(muted_c)
                .cursor_pointer()
                .hover(move |s| s.bg(hov))
                .child("×")
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_doc(tr!("inspector.edit.remove_attribute"), cx, |diagram| {
                        cardinal_core::edit::delete(diagram, &[aid])
                    })
                }));
            out.push(
                div()
                    .id(SharedString::from(format!("attr-row-{i}")))
                    .h(px(24.0))
                    .px(px(4.0))
                    .mx(px(-4.0))
                    .rounded(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(12.5))
                    .hover(move |s| s.bg(hov))
                    .child(dot)
                    .child(label)
                    .child(remove)
                    .into_any_element(),
            );
        }
        out.push(
            div()
                .pt(px(6.0))
                .child(self.input(Key::NewAttr))
                .into_any_element(),
        );
        out.push(
            muted(tokens, tr!("inspector.attr_input_hint"))
                .pt(px(4.0))
                .pb(px(4.0))
                .text_size(px(11.0))
                .into_any_element(),
        );
        out
    }
}
