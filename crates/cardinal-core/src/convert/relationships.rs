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
        for (e, card, _) in &legs {
            let Some(et) = cx.table_of(*e) else { continue };
            let l = cx.link(et, at, *card, Card::ZeroMany, false);
            cx.import_keys(et, at, true, Some(l));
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

pub(super) fn rel_attributes(cx: &mut Ctx, r: &Element, t: usize) {
    let mut seen = HashSet::new();
    let tree = attr_tree(cx.src, r.id, &mut seen);
    convert_attributes(cx, r, t, &tree);
}

pub(super) fn convert_relationship(cx: &mut Ctx, r: &Element) {
    let src = cx.src;
    let legs = legs(src, r.id);
    if legs.len() < 2 {
        cx.errors.push(tr!(
            "convert.error.relationship_legs",
            relationship = r.text
        ));
        return;
    }
    if legs.len() == 2 && legs[0].0 == legs[1].0 {
        return convert_self(cx, r, legs[0].0, legs[0].1, legs[1].1);
    }
    let rname = cx.name(&r.text);

    if legs.iter().all(|l| l.1 == Card::OneOne) {
        let tabs: Vec<usize> = legs.iter().filter_map(|l| cx.table_of(l.0)).collect();
        let first = tabs[0];
        let mut name = cx.tables[first].name.clone();
        for &t in &tabs[1..] {
            if t != first {
                name = format!("{name}_{}", cx.tables[t].name);
                cx.merge(first, t);
            }
        }
        cx.tables[first].name = name;
        rel_attributes(cx, r, first);
        cx.step(
            tr!(
                "convert.step.relationship_merge_all",
                relationship = r.text,
                table = cx.tables[first].name
            ),
            vec![r.id],
            vec![first],
            None,
        );
        return;
    }

    if legs.len() > 2 {
        let nt = cx.new_table(rname, Point::new(r.bounds.x, r.bounds.y), vec![r.id]);
        let mut res = vec![nt];
        for (e, card, _) in &legs {
            for et in cx.of_entity.get(e).cloned().unwrap_or_default() {
                let l = cx.link(et, nt, *card, Card::ZeroMany, false);
                cx.import_keys(et, nt, true, Some(l));
                res.push(et);
            }
        }
        rel_attributes(cx, r, nt);
        cx.step(
            tr!(
                "convert.step.relationship_nary",
                arity = legs.len(),
                relationship = r.text,
                table = cx.tables[nt].name
            ),
            vec![r.id],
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
    let key = DecisionKey::Relationship(r.id);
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
            relationship = r.text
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
                relationship = r.text,
                first = c1.label(),
                second = c2.label()
            ),
            tr!("convert.relationship.detail", first = n1, second = n2),
            options,
            rec,
            vec![r.id, e1, e2],
        )
    };
    let t1s = cx.of_entity.get(&e1).cloned().unwrap_or_default();
    let t2s = cx.of_entity.get(&e2).cloned().unwrap_or_default();
    match choice {
        0 => {
            let mut res = Vec::new();
            for &t1 in &t1s {
                for &t2 in &t2s {
                    let l = cx.link(t1, t2, c1, c2, true);
                    cx.import_keys(t1, t2, false, Some(l));
                    res.extend([t1, t2]);
                }
            }
            if let Some(&t2) = t2s.first() {
                rel_attributes(cx, r, t2);
            }
            cx.step(
                tr!(
                    "convert.step.relationship_fk",
                    relationship = r.text,
                    first = n1,
                    second = n2
                ),
                vec![r.id],
                res,
                if many_many { None } else { Some(key) },
            );
        }
        1 => {
            if let (Some(&t1), Some(&t2)) = (t1s.first(), t2s.first()) {
                cx.merge(t1, t2);
                rel_attributes(cx, r, t1);
                cx.step(
                    tr!(
                        "convert.step.relationship_merge",
                        relationship = r.text,
                        second = n2,
                        first = n1
                    ),
                    vec![r.id],
                    vec![t1],
                    Some(key),
                );
            }
        }
        _ => {
            let name = if r.text.trim().is_empty() {
                cx.name(&format!("{n1}_{n2}"))
            } else {
                rname
            };
            let nt = cx.new_table(name, Point::new(r.bounds.x, r.bounds.y), vec![r.id]);
            let mut res = vec![nt];
            for (es, c) in [(&t1s, c1), (&t2s, c2)] {
                for &et in es {
                    let l = cx.link(et, nt, c, Card::ZeroMany, false);
                    let as_pk = many_many
                        || c.is_many()
                        || (c1 == Card::ZeroOne && c2 == Card::ZeroOne && et == t1s[0]);
                    cx.import_keys(et, nt, as_pk, Some(l));
                    res.push(et);
                }
            }
            if cx.keys(nt).is_empty() {
                for f in &mut cx.tables[nt].fields {
                    f.pk = true;
                }
            }
            rel_attributes(cx, r, nt);
            cx.step(
                tr!(
                    "convert.step.relationship_table",
                    relationship = r.text,
                    card1 = c1.label(),
                    card2 = c2.label(),
                    table = cx.tables[nt].name,
                    first = n1,
                    second = n2
                ),
                vec![r.id],
                res,
                if many_many { None } else { Some(key) },
            );
        }
    }
}

pub(super) fn convert_self(cx: &mut Ctx, r: &Element, e: ElementId, ca: Card, cb: Card) {
    let (c1, c2) = if card_ordinal(ca) <= card_ordinal(cb) {
        (ca, cb)
    } else {
        (cb, ca)
    };
    let Some(t) = cx.table_of(e) else { return };
    let ename = cx.tables[t].name.clone();
    let key = DecisionKey::SelfRelationship(r.id);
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
                relationship = r.text,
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
                    relationship = r.text
                )),
            ],
            if c1 == Card::OneOne && matches!(c2, Card::OneOne | Card::OneMany) {
                1
            } else {
                0
            },
            vec![r.id, e],
        )
    });
    if choice == 0 {
        let l = cx.link(t, t, c1, c2, true);
        let added = cx.import_keys(t, t, false, Some(l));
        for i in added {
            let f = &mut cx.tables[t].fields[i];
            f.base = format!(
                "{}_{}",
                cx.src.get(r.id).map(|x| x.text.as_str()).unwrap_or("rel"),
                f.base
            );
        }
        rel_attributes(cx, r, t);
        cx.step(
            tr!(
                "convert.step.self_fk",
                relationship = r.text,
                entity = ename
            ),
            vec![r.id],
            vec![t],
            Some(key),
        );
    } else {
        let nt = cx.new_table(
            cx.name(&r.text),
            Point::new(r.bounds.x, r.bounds.y),
            vec![r.id],
        );
        let la = cx.link(t, nt, c1, Card::ZeroMany, false);
        let lb = cx.link(t, nt, c2, Card::ZeroMany, false);
        for (l, suffix) in [(la, "A"), (lb, "B")] {
            let added = cx.import_keys(t, nt, true, Some(l));
            for i in added {
                let f = &mut cx.tables[nt].fields[i];
                f.base = format!("{}_{suffix}", f.base);
            }
        }
        rel_attributes(cx, r, nt);
        cx.step(
            tr!(
                "convert.step.self_table",
                relationship = r.text,
                table = cx.tables[nt].name,
                entity = ename
            ),
            vec![r.id],
            vec![nt, t],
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
            let f = cx.tables[ti].fields[fi].clone();
            let new = match &f.fk {
                Some(r) => {
                    let ot = &cx.tables[r.table];
                    let of = ot
                        .fields
                        .get(r.field)
                        .map(|x| x.base.clone())
                        .unwrap_or_default();
                    let pf = if is_upper(&ot.name) { "FK_" } else { "fk_" };
                    let base = if f.base != of { f.base.clone() } else { of };
                    cx.name(&format!("{pf}{}_{base}", ot.name))
                }
                None => f.name.clone(),
            };
            let name =
                crate::names::unique_suffixed(&new, "_", |c| used.contains(&c.to_lowercase()));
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
