//! Specialization and union conversion.
//!
//! A specialization offers one table per entity, a single table for the hierarchy (with
//! a type field when it is exclusive), or tables only for the specialized entities.
//! Nested hierarchies are processed parent first: a triangle whose general entity is
//! still the child of another pending triangle waits for the next pass, up to 100 passes.
//! Unions have their own rules and decision.

use super::*;
use cardinal_i18n::tr;

pub(super) fn convert_specializations(cx: &mut Ctx) {
    let src = cx.src;
    let mut pending: Vec<&Element> = src
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Specialization(_)))
        .collect();
    let mut done_children: HashSet<ElementId> = HashSet::new();
    let mut guard = 0;
    while !pending.is_empty() && guard < 100 {
        guard += 1;
        let mut next = Vec::new();
        for sp_el in pending {
            let Some(general) = src.triangle_general(sp_el.id) else {
                cx.errors.push(tr!(
                    "convert.error.specialization_no_general",
                    id = sp_el.id.0
                ));
                continue;
            };
            let children: Vec<ElementId> = src
                .neighbors(sp_el.id)
                .into_iter()
                .filter(|n| *n != general && src.get(*n).is_some_and(|x| x.kind.is_entity()))
                .collect();
            let waits = src.elements.iter().any(|o| {
                matches!(o.kind, ElementKind::Specialization(_))
                    && o.id != sp_el.id
                    && !done_children.contains(&general)
                    && src.triangle_general(o.id) != Some(general)
                    && src.neighbors(o.id).contains(&general)
            });
            if waits {
                next.push(sp_el);
                continue;
            }
            convert_one_specialization(cx, sp_el, general, &children);
            done_children.extend(children);
        }
        pending = next;
    }
}

pub(super) fn convert_one_specialization(
    cx: &mut Ctx,
    sp_el: &Element,
    general: ElementId,
    children: &[ElementId],
) {
    let src = cx.src;
    let ElementKind::Specialization(sp) = &sp_el.kind else {
        return;
    };
    if children.is_empty() {
        cx.errors.push(tr!(
            "convert.error.specialization_no_children",
            id = sp_el.id.0
        ));
        return;
    }
    let Some(pt) = cx.table_of(general) else {
        return;
    };
    let gname = src.get(general).map(|e| e.text.clone()).unwrap_or_default();
    let siblings = src
        .neighbors(general)
        .into_iter()
        .filter(|n| {
            matches!(
                src.get(*n).map(|x| &x.kind),
                Some(ElementKind::Specialization(_))
            ) && src.triangle_general(*n) == Some(general)
        })
        .count();
    let exclusive = siblings == 1 && sp.exclusive;
    let multiple_inheritance = children.iter().any(|c| {
        src.neighbors(*c)
            .into_iter()
            .filter(|n| {
                matches!(
                    src.get(*n).map(|x| &x.kind),
                    Some(ElementKind::Specialization(_))
                )
            })
            .count()
            > 1
    });
    let key = DecisionKey::Specialization(sp_el.id);
    let mut options = vec![
        opt(tr!("convert.specialization.option_each")),
        DecisionOption {
            label: tr!("convert.specialization.option_single").into(),
            enabled: !multiple_inheritance,
        },
    ];
    if siblings == 1 {
        options.push(opt(if sp.total {
            tr!("convert.specialization.option_children_total")
        } else {
            tr!("convert.specialization.option_children_partial")
        }));
    }
    let rec = if !sp.total || multiple_inheritance {
        0
    } else {
        1
    };
    let choice = cx.decide(
        key,
        tr!(
            "convert.specialization.title",
            coverage = if sp.total {
                tr!("convert.specialization.total")
            } else {
                tr!("convert.specialization.partial")
            },
            exclusivity = if exclusive {
                tr!("convert.specialization.exclusive")
            } else {
                tr!("convert.specialization.non_exclusive")
            },
            general = gname
        ),
        tr!("convert.specialization.detail", count = children.len()),
        options,
        rec,
        std::iter::once(sp_el.id)
            .chain(std::iter::once(general))
            .chain(children.iter().copied())
            .collect(),
    );
    match choice {
        0 => {
            let mut res = vec![pt];
            for child in children {
                let Some(ct) = cx.table_of(*child) else {
                    continue;
                };
                let link = cx.link(pt, ct, Card::OneOne, Card::ZeroOne, true);
                cx.import_keys(pt, ct, true, Some(link));
                res.push(ct);
            }
            cx.step(
                tr!("convert.step.specialization_each", general = gname),
                vec![sp_el.id],
                res,
                Some(key),
            );
        }
        1 => {
            for child in children {
                if let Some(ct) = cx.table_of(*child) {
                    cx.merge(pt, ct);
                }
                cx.of_entity.insert(*child, vec![pt]);
            }
            if exclusive {
                let mut type_field = cx.plain(&format!("{gname}_TIPO"), "INT", false, None);
                type_field.notes = tr!("convert.specialization.type_field_note", general = gname);
                cx.add_field(pt, type_field);
            }
            cx.step(
                if exclusive {
                    tr!("convert.step.specialization_single_typed", general = gname)
                } else {
                    tr!("convert.step.specialization_single", general = gname)
                },
                vec![sp_el.id],
                vec![pt],
                Some(key),
            );
        }
        _ => {
            let general_fields = cx.tables[pt].fields.clone();
            let mut res = Vec::new();
            let child_tables: Vec<usize> =
                children.iter().filter_map(|c| cx.table_of(*c)).collect();
            for &ct in &child_tables {
                for field in general_fields.iter().rev() {
                    let mut w_field = field.clone();
                    w_field.fk = None;
                    cx.tables[ct].fields.insert(0, w_field);
                }
                res.push(ct);
            }
            cx.tables[pt].alive = false;
            cx.of_entity.insert(general, child_tables);
            cx.step(
                tr!("convert.step.specialization_children", general = gname),
                vec![sp_el.id],
                res,
                Some(key),
            );
        }
    }
}

pub(super) fn convert_unions(cx: &mut Ctx) {
    let src = cx.src;
    let unions: Vec<&Element> = src
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Union(_)))
        .collect();
    for triangle in unions {
        let Some(general) = src.triangle_general(triangle.id) else {
            cx.errors
                .push(tr!("convert.error.union", id = triangle.id.0));
            continue;
        };
        let members: Vec<ElementId> = src
            .neighbors(triangle.id)
            .into_iter()
            .filter(|n| *n != general && src.get(*n).is_some_and(|x| x.kind.is_entity()))
            .collect();
        let Some(gt) = cx.table_of(general) else {
            continue;
        };
        let gname = src.get(general).map(|e| e.text.clone()).unwrap_or_default();
        let key = DecisionKey::Union(triangle.id);
        let choice = cx.decide(
            key,
            tr!("convert.union.title", general = gname),
            tr!("convert.union.detail", count = members.len()),
            vec![
                opt(tr!("convert.specialization.option_each")),
                opt(tr!("convert.union.option_single")),
            ],
            0,
            std::iter::once(triangle.id)
                .chain(members.iter().copied())
                .collect(),
        );
        if choice == 0 {
            let mut res = vec![gt];
            for member in &members {
                let Some(mt) = cx.table_of(*member) else {
                    continue;
                };
                let link = cx.link(gt, mt, Card::ZeroMany, Card::OneOne, true);
                cx.import_keys(gt, mt, false, Some(link));
                res.push(mt);
            }
            cx.step(
                tr!("convert.step.union_each", general = gname),
                vec![triangle.id],
                res,
                Some(key),
            );
        } else {
            for member in &members {
                if let Some(mt) = cx.table_of(*member) {
                    cx.merge(gt, mt);
                }
                cx.of_entity.insert(*member, vec![gt]);
            }
            cx.step(
                tr!("convert.step.union_single", table = cx.tables[gt].name),
                vec![triangle.id],
                vec![gt],
                Some(key),
            );
        }
    }
}
