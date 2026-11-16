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

pub(super) fn convert_attributes(cx: &mut Ctx, owner: &Element, t: usize, tree: &[AttrNode]) {
    for a in tree {
        let composite = !a.children.is_empty();
        let max_n = a.attr.card_max.trim().eq_ignore_ascii_case("n");
        let max_k: usize = a.attr.card_max.trim().parse().unwrap_or(1);
        let multi = a.attr.is_multivalued();
        if !composite && !multi {
            let f = cx.plain(&a.el.text, &a.attr.data_type, a.attr.identifier, Some(a.el));
            cx.add_field(t, f);
            continue;
        }
        let mut lv = Vec::new();
        leaves(a, &mut lv);
        let limited = max_n || max_k > 10;
        let kind = kind_label(composite, multi);
        let inline_label = if multi && !limited {
            tr!(
                "convert.attribute.option_create_fields",
                count = max_k,
                table = cx.tables[t].name
            )
        } else {
            tr!("convert.attribute.option_inline", table = cx.tables[t].name)
        };
        let options = vec![
            opt(tr!(
                "convert.attribute.option_table",
                table = cx.name(&a.el.text)
            )),
            DecisionOption {
                label: inline_label,
                enabled: !(multi && limited),
            },
        ];
        let rec = if multi { 0 } else { 1 };
        let key = DecisionKey::Attribute(a.el.id);
        let choice = cx.decide(
            key,
            tr!("convert.attribute.title", kind = kind, name = a.el.text),
            if multi && limited {
                tr!("convert.attribute.detail_limited").into()
            } else {
                tr!("convert.attribute.detail_owner", owner = owner.text)
            },
            options,
            rec,
            vec![a.el.id, owner.id],
        );
        if choice == 0 {
            let nt = cx.new_table(
                cx.name(&a.el.text),
                Point::new(a.el.bounds.x + 140.0, a.el.bounds.y),
                vec![a.el.id],
            );
            let l = cx.link(
                t,
                nt,
                Card::OneOne,
                if multi { Card::ZeroMany } else { Card::ZeroOne },
                true,
            );
            cx.import_keys(t, nt, true, Some(l));
            for leaf in &lv {
                let f = cx.plain(
                    &leaf.el.text,
                    &leaf.attr.data_type,
                    multi || leaf.attr.identifier,
                    Some(leaf.el),
                );
                cx.add_field(nt, f);
            }
            cx.step(
                tr!(
                    "convert.attribute.step_table",
                    kind = kind,
                    name = a.el.text,
                    table = cx.tables[nt].name,
                    owner = cx.tables[t].name
                ),
                vec![a.el.id],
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
                        a.attr.identifier,
                        Some(leaf.el),
                    );
                    cx.add_field(t, w_field);
                }
            }
            cx.step(
                tr!(
                    "convert.attribute.step_fields",
                    kind = kind,
                    name = a.el.text,
                    table = cx.tables[t].name
                ),
                vec![a.el.id],
                vec![t],
                Some(key),
            );
        }
    }
}

pub(super) fn hidden_attributes(cx: &mut Ctx, element: &Element, t: usize) {
    let Some(text) = element.extra.get(crate::extra::HIDDEN_ATTRIBUTES) else {
        return;
    };
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (name, ty) = match line.find('[') {
            Some(i) => (&line[..i], line[i + 1..].trim_end_matches(']')),
            None => (line, ""),
        };
        let w_field = cx.plain(name.trim(), ty.trim(), false, None);
        cx.add_field(t, w_field);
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
