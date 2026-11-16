//! Attribute conversion: plain, composite and multivalued attributes become fields or tables.
//!
//! Plain attributes become fields. Composite attributes contribute their leaves,
//! and multivalued ones raise a [`DecisionKey::Attribute`] choice between a separate
//! table keyed by the owner and inline fields (only when the maximum is a small bound).

use super::*;
use cardinal_i18n::tr;

pub(super) fn is_specialized_child(diagram: &Diagram, element_id: ElementId) -> bool {
    diagram.neighbors(element_id).into_iter().any(|n| {
        matches!(
            diagram.get(n).map(|x| &x.kind),
            Some(ElementKind::Specialization(_)) | Some(ElementKind::Union(_))
        ) && diagram.triangle_general(n) != Some(element_id)
    })
}

pub(super) fn convert_attributes(cx: &mut Ctx, owner: &Element, table: usize, tree: &[AttrNode]) {
    for node in tree {
        let composite = !node.children.is_empty();
        let max_n = node.attr.card_max.trim().eq_ignore_ascii_case("n");
        let max_k: usize = node.attr.card_max.trim().parse().unwrap_or(1);
        let multi = node.attr.is_multivalued();
        if !composite && !multi {
            let field = cx.plain(
                &node.el.text,
                &node.attr.data_type,
                node.attr.identifier,
                Some(node.el),
            );
            cx.add_field(table, field);
            continue;
        }
        let mut lv = Vec::new();
        leaves(node, &mut lv);
        let limited = max_n || max_k > 10;
        let kind = kind_label(composite, multi);
        let inline_label = if multi && !limited {
            tr!(
                "convert.attribute.option_create_fields",
                count = max_k,
                table = cx.tables[table].name
            )
        } else {
            tr!(
                "convert.attribute.option_inline",
                table = cx.tables[table].name
            )
        };
        let options = vec![
            opt(tr!(
                "convert.attribute.option_table",
                table = cx.name(&node.el.text)
            )),
            DecisionOption {
                label: inline_label,
                enabled: !(multi && limited),
            },
        ];
        let rec = if multi { 0 } else { 1 };
        let key = DecisionKey::Attribute(node.el.id);
        let choice = cx.decide(
            key,
            tr!("convert.attribute.title", kind = kind, name = node.el.text),
            if multi && limited {
                tr!("convert.attribute.detail_limited").into()
            } else {
                tr!("convert.attribute.detail_owner", owner = owner.text)
            },
            options,
            rec,
            vec![node.el.id, owner.id],
        );
        if choice == 0 {
            let nt = cx.new_table(
                cx.name(&node.el.text),
                Point::new(node.el.bounds.x + 140.0, node.el.bounds.y),
                vec![node.el.id],
            );
            let link = cx.link(
                table,
                nt,
                Card::OneOne,
                if multi { Card::ZeroMany } else { Card::ZeroOne },
                true,
            );
            cx.import_keys(table, nt, true, Some(link));
            for leaf in &lv {
                let field = cx.plain(
                    &leaf.el.text,
                    &leaf.attr.data_type,
                    multi || leaf.attr.identifier,
                    Some(leaf.el),
                );
                cx.add_field(nt, field);
            }
            cx.step(
                tr!(
                    "convert.attribute.step_table",
                    kind = kind,
                    name = node.el.text,
                    table = cx.tables[nt].name,
                    owner = cx.tables[table].name
                ),
                vec![node.el.id],
                vec![nt],
                Some(key),
            );
        } else {
            let copies = if multi { max_k.max(1) } else { 1 };
            for i in 0..copies {
                for leaf in &lv {
                    let name = if copies > 1 {
                        format!("{}_{}", leaf.el.text, i + 1)
                    } else {
                        leaf.el.text.clone()
                    };
                    let w_field = cx.plain(
                        &name,
                        &leaf.attr.data_type,
                        node.attr.identifier,
                        Some(leaf.el),
                    );
                    cx.add_field(table, w_field);
                }
            }
            cx.step(
                tr!(
                    "convert.attribute.step_fields",
                    kind = kind,
                    name = node.el.text,
                    table = cx.tables[table].name
                ),
                vec![node.el.id],
                vec![table],
                Some(key),
            );
        }
    }
}

pub(super) fn hidden_attributes(cx: &mut Ctx, element: &Element, table: usize) {
    let Some(text) = element.extra.get(crate::extra::HIDDEN_ATTRIBUTES) else {
        return;
    };
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (name, ty) = match line.find('[') {
            Some(i) => (&line[..i], line[i + 1..].trim_end_matches(']')),
            None => (line, ""),
        };
        let w_field = cx.plain(name.trim(), ty.trim(), false, None);
        cx.add_field(table, w_field);
    }
}

/// Localized description of what makes an attribute need a decision: composite, multivalued or both.
fn kind_label(composite: bool, multi: bool) -> String {
    if !composite {
        return tr!("convert.attribute.kind_multi").to_string();
    }
    if multi {
        return tr!("convert.attribute.kind_composite_multi").to_string();
    }
    tr!("convert.attribute.kind_composite").to_string()
}
