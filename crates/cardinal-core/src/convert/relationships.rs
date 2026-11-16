//! Relationship, associative-entity and self-relationship conversion.
//!
//! By cardinality of the two ends: `(1,1)` on every side merges the tables; `n:m` and
//! n-ary relationships become a table keyed by the participants; otherwise the user
//! chooses between a foreign key, merging, or a dedicated table (a
//! [`DecisionKey::Relationship`]). Self-relationships get their own
//! [`DecisionKey::SelfRelationship`]. `rename_fks` runs once at the end and gives
//! foreign-key fields their `fk_<table>_<field>` names.

use super::*;
use cardinal_i18n::tr;

pub(super) fn convert_associative(cx: &mut Ctx) {
    let src = cx.src;
    for ae in src
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::AssociativeEntity))
    {
        let Some(at) = cx.table_of(ae.id) else {
            continue;
        };
        let legs = legs(src, ae.id);
        if legs.len() < 2 {
            cx.errors
                .push(tr!("convert.error.associative_legs", entity = ae.text));
            continue;
        }
        let mut res = vec![at];
        for (element_id, card, _) in &legs {
            let Some(et) = cx.table_of(*element_id) else {
                continue;
            };
            let link = cx.link(et, at, *card, Card::ZeroMany, false);
            cx.import_keys(et, at, true, Some(link));
            res.push(et);
        }
        cx.step(
            tr!("convert.step.associative", entity = ae.text),
            vec![ae.id],
            res,
            None,
        );
    }
}

pub(super) fn rel_attributes(cx: &mut Ctx, element: &Element, table: usize) {
    let mut seen = HashSet::new();
    let tree = attr_tree(cx.src, element.id, &mut seen);
    convert_attributes(cx, element, table, &tree);
}

pub(super) fn convert_relationship(cx: &mut Ctx, element: &Element) {
    let src = cx.src;
    let legs = legs(src, element.id);
    if legs.len() < 2 {
        cx.errors.push(tr!(
            "convert.error.relationship_legs",
            relationship = element.text
        ));
        return;
    }
    if legs.len() == 2 && legs[0].0 == legs[1].0 {
        return convert_self(cx, element, legs[0].0, legs[0].1, legs[1].1);
    }
    let rname = cx.name(&element.text);

    if legs.iter().all(|l| l.1 == Card::OneOne) {
        let tabs: Vec<usize> = legs.iter().filter_map(|l| cx.table_of(l.0)).collect();
        let first = tabs[0];
        let mut name = cx.tables[first].name.clone();
        for &other in &tabs[1..] {
            if other != first {
                name = format!("{name}_{}", cx.tables[other].name);
                cx.merge(first, other);
            }
        }
        cx.tables[first].name = name;
        rel_attributes(cx, element, first);
        cx.step(
            tr!(
                "convert.step.relationship_merge_all",
                relationship = element.text,
                table = cx.tables[first].name
            ),
            vec![element.id],
            vec![first],
            None,
        );
        return;
    }

    if legs.len() > 2 {
        let nt = cx.new_table(
            rname,
            Point::new(element.bounds.x, element.bounds.y),
            vec![element.id],
        );
        let mut res = vec![nt];
        for (element_id, card, _) in &legs {
            for et in cx.of_entity.get(element_id).cloned().unwrap_or_default() {
                let link = cx.link(et, nt, *card, Card::ZeroMany, false);
                cx.import_keys(et, nt, true, Some(link));
                res.push(et);
            }
        }
        rel_attributes(cx, element, nt);
        cx.step(
            tr!(
                "convert.step.relationship_nary",
                arity = legs.len(),
                relationship = element.text,
                table = cx.tables[nt].name
            ),
            vec![element.id],
            res,
            None,
        );
        return;
    }

    let (mut l1, mut l2) = (legs[0], legs[1]);
    if card_ordinal(l1.1) > card_ordinal(l2.1) {
        std::mem::swap(&mut l1, &mut l2);
    }
    let (e1, c1, _) = l1;
    let (e2, c2, _) = l2;
    let n1 = src.get(e1).map(|e| e.text.clone()).unwrap_or_default();
    let n2 = src.get(e2).map(|e| e.text.clone()).unwrap_or_default();
    let key = DecisionKey::Relationship(element.id);
    let many_many = c1.is_many();
    let one_one = !c2.is_many();
    let choice = if many_many {
        2
    } else {
        let mut options = vec![opt(tr!(
            "convert.relationship.option_add_key",
            from = n1,
            to = n2
        ))];
        options.push(DecisionOption {
            label: tr!("convert.relationship.option_merge", second = n2, first = n1),
            enabled: one_one,
        });
        options.push(opt(tr!(
            "convert.relationship.option_table",
            relationship = element.text
        )));
        let rec = if c1 == Card::ZeroOne && c2 == Card::ZeroOne {
            2
        } else {
            0
        };
        cx.decide(
            key,
            tr!(
                "convert.relationship.title",
                relationship = element.text,
                first = c1.label(),
                second = c2.label()
            ),
            tr!("convert.relationship.detail", first = n1, second = n2),
            options,
            rec,
            vec![element.id, e1, e2],
        )
    };
    let t1s = cx.of_entity.get(&e1).cloned().unwrap_or_default();
    let t2s = cx.of_entity.get(&e2).cloned().unwrap_or_default();
    match choice {
        0 => {
            let mut res = Vec::new();
            for &t1 in &t1s {
                for &t2 in &t2s {
                    let link = cx.link(t1, t2, c1, c2, true);
                    cx.import_keys(t1, t2, false, Some(link));
                    res.extend([t1, t2]);
                }
            }
            if let Some(&t2) = t2s.first() {
                rel_attributes(cx, element, t2);
            }
            cx.step(
                tr!(
                    "convert.step.relationship_fk",
                    relationship = element.text,
                    first = n1,
                    second = n2
                ),
                vec![element.id],
                res,
                if many_many { None } else { Some(key) },
            );
        }
        1 => {
            if let (Some(&t1), Some(&t2)) = (t1s.first(), t2s.first()) {
                cx.merge(t1, t2);
                rel_attributes(cx, element, t1);
                cx.step(
                    tr!(
                        "convert.step.relationship_merge",
                        relationship = element.text,
                        second = n2,
                        first = n1
                    ),
                    vec![element.id],
                    vec![t1],
                    Some(key),
                );
            }
        }
        _ => {
            let name = if element.text.trim().is_empty() {
                cx.name(&format!("{n1}_{n2}"))
            } else {
                rname
            };
            let nt = cx.new_table(
                name,
                Point::new(element.bounds.x, element.bounds.y),
                vec![element.id],
            );
            let mut res = vec![nt];
            for (es, card) in [(&t1s, c1), (&t2s, c2)] {
                for &et in es {
                    let link = cx.link(et, nt, card, Card::ZeroMany, false);
                    let as_pk = many_many
                        || card.is_many()
                        || (c1 == Card::ZeroOne && c2 == Card::ZeroOne && et == t1s[0]);
                    cx.import_keys(et, nt, as_pk, Some(link));
                    res.push(et);
                }
            }
            if cx.keys(nt).is_empty() {
                for field in &mut cx.tables[nt].fields {
                    field.pk = true;
                }
            }
            rel_attributes(cx, element, nt);
            cx.step(
                tr!(
                    "convert.step.relationship_table",
                    relationship = element.text,
                    card1 = c1.label(),
                    card2 = c2.label(),
                    table = cx.tables[nt].name,
                    first = n1,
                    second = n2
                ),
                vec![element.id],
                res,
                if many_many { None } else { Some(key) },
            );
        }
    }
}

pub(super) fn convert_self(
    cx: &mut Ctx,
    element: &Element,
    element_id: ElementId,
    ca: Card,
    cb: Card,
) {
    let (c1, c2) = if card_ordinal(ca) <= card_ordinal(cb) {
        (ca, cb)
    } else {
        (cb, ca)
    };
    let Some(table) = cx.table_of(element_id) else {
        return;
    };
    let ename = cx.tables[table].name.clone();
    let key = DecisionKey::SelfRelationship(element.id);
    let forced = [
        (!c1.is_many() && !c2.is_many(), 0),
        (c1.is_many() && c2.is_many(), 1),
    ]
    .into_iter()
    .find_map(|(hit, choice)| hit.then_some(choice));
    let choice = forced.unwrap_or_else(|| {
        cx.decide(
            key,
            tr!(
                "convert.self.title",
                relationship = element.text,
                first = c1.label(),
                second = c2.label()
            ),
            tr!("convert.self.detail", entity = ename),
            vec![
                DecisionOption {
                    label: tr!("convert.self.option_fk", entity = ename),
                    enabled: !(c1 == Card::OneOne && matches!(c2, Card::OneOne | Card::OneMany)),
                },
                opt(tr!(
                    "convert.relationship.option_table",
                    relationship = element.text
                )),
            ],
            if c1 == Card::OneOne && matches!(c2, Card::OneOne | Card::OneMany) {
                1
            } else {
                0
            },
            vec![element.id, element_id],
        )
    });
    if choice == 0 {
        let link = cx.link(table, table, c1, c2, true);
        let added = cx.import_keys(table, table, false, Some(link));
        for i in added {
            let field = &mut cx.tables[table].fields[i];
            field.base = format!(
                "{}_{}",
                cx.src
                    .get(element.id)
                    .map(|x| x.text.as_str())
                    .unwrap_or("rel"),
                field.base
            );
        }
        rel_attributes(cx, element, table);
        cx.step(
            tr!(
                "convert.step.self_fk",
                relationship = element.text,
                entity = ename
            ),
            vec![element.id],
            vec![table],
            Some(key),
        );
    } else {
        let nt = cx.new_table(
            cx.name(&element.text),
            Point::new(element.bounds.x, element.bounds.y),
            vec![element.id],
        );
        let la = cx.link(table, nt, c1, Card::ZeroMany, false);
        let lb = cx.link(table, nt, c2, Card::ZeroMany, false);
        for (link, suffix) in [(la, "A"), (lb, "B")] {
            let added = cx.import_keys(table, nt, true, Some(link));
            for i in added {
                let w_field = &mut cx.tables[nt].fields[i];
                w_field.base = format!("{}_{suffix}", w_field.base);
            }
        }
        rel_attributes(cx, element, nt);
        cx.step(
            tr!(
                "convert.step.self_table",
                relationship = element.text,
                table = cx.tables[nt].name,
                entity = ename
            ),
            vec![element.id],
            vec![nt, table],
            Some(key),
        );
    }
}

pub(super) fn rename_fks(cx: &mut Ctx) {
    for ti in 0..cx.tables.len() {
        if !cx.tables[ti].alive {
            continue;
        }
        let mut used: HashSet<String> = HashSet::new();
        for fi in 0..cx.tables[ti].fields.len() {
            let w_field = cx.tables[ti].fields[fi].clone();
            let new = match &w_field.fk {
                Some(reference) => {
                    let ot = &cx.tables[reference.table];
                    let of = ot
                        .fields
                        .get(reference.field)
                        .map(|x| x.base.clone())
                        .unwrap_or_default();
                    let pf = if is_upper(&ot.name) { "FK_" } else { "fk_" };
                    let base = if w_field.base != of {
                        w_field.base.clone()
                    } else {
                        of
                    };
                    cx.name(&format!("{pf}{}_{base}", ot.name))
                }
                None => w_field.name.clone(),
            };
            let name = crate::codec::unique_name(&new, "_", |c| used.contains(&c.to_lowercase()));
            used.insert(name.to_lowercase());
            cx.tables[ti].fields[fi].name = name;
        }
    }
}

pub(super) fn on_delete(pk_end: Card, fk_end_optional: bool) -> &'static str {
    match (pk_end, fk_end_optional) {
        (Card::ZeroOne, true) => "SET NULL",
        (Card::ZeroOne, false) => "CASCADE",
        (Card::OneOne, true) => "CASCADE",
        (Card::OneOne, false) => "RESTRICT",
        _ => "NO ACTION",
    }
}
