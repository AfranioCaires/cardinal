//! Final assembly of the logical [`Diagram`] from the conversion context.
//!
//! Places each live table near its source entity, nudging down any that would overlap,
//! then adds a line with two cardinality labels per link, the primary key, unique and
//! foreign-key constraints and the optional accessories. Foreign keys that come from a
//! relationship table get their `ON DELETE` action from `on_delete`.

use super::*;
use cardinal_i18n::tr;

pub(super) fn build(
    cx: &Ctx,
    src: &Diagram,
    accessories: &[&Element],
) -> (Diagram, HashMap<usize, ElementId>) {
    let mut d = Diagram::new(
        DiagramKind::Logical,
        tr!("convert.logical_name", name = src.name),
    );
    d.author = src.author.clone();
    let mut ids: HashMap<usize, ElementId> = HashMap::new();
    let mut next = 1u32;

    let mut rects: Vec<(usize, Rect)> = Vec::new();
    for (i, t) in cx.tables.iter().enumerate().filter(|(_, t)| t.alive) {
        let fields: Vec<Field> = t
            .fields
            .iter()
            .map(|f| Field {
                name: f.name.clone(),
                data_type: f.ty.clone(),
                complement: f.complement.clone(),
                primary_key: f.pk,
                foreign_key: f.fk.is_some(),
                unique: f.unique,
                separator: false,
                notes: f.notes.clone(),
                dictionary: f.dict.clone(),
                depth: 0,
                collapsed: false,
            })
            .collect();
        let (w, h) = estimate_table_size(&t.name, &fields);
        let mut r = Rect::new(t.pos.x, t.pos.y, w, h);
        let mut guard = 0;
        while let Some(hit) = rects.iter().find(|(_, o)| o.inflate(24.0).intersects(&r)) {
            r.y = hit.1.bottom() + 40.0;
            guard += 1;
            if guard > 200 {
                break;
            }
        }
        rects.push((i, r));
        let id = ElementId(next);
        next += 1;
        ids.insert(i, id);
        let mut el = Element::new(
            id,
            ElementKind::Table(Table {
                fields,
                constraints: Vec::new(),
                show_constraints: true,
            }),
            r,
            t.name.clone(),
        );
        el.extra.insert(
            crate::extra::ORIGIN.into(),
            t.sources
                .iter()
                .map(|s| s.0.to_string())
                .collect::<Vec<_>>()
                .join(","),
        );
        d.elements.push(el);
    }

    let mut link_line: HashMap<usize, ElementId> = HashMap::new();
    for (li, l) in cx.links.iter().enumerate() {
        let (Some(&a), Some(&b)) = (ids.get(&l.a), ids.get(&l.b)) else {
            continue;
        };
        if a == b {
            continue;
        }
        let ra = d.get(a).unwrap().bounds;
        let rb = d.get(b).unwrap().bounds;
        let line_id = ElementId(next);
        next += 1;
        let line = Line {
            a: LineEnd {
                element: Some(a),
                arrow: false,
                ..Default::default()
            },
            b: LineEnd {
                element: Some(b),
                arrow: true,
                ..Default::default()
            },
            points: vec![ra.center(), rb.center()],
            ..Line::default()
        };
        d.elements.push(Element::new(
            line_id,
            ElementKind::Line(line),
            Rect::default(),
            "",
        ));
        for (card, at_b, anchor) in [
            (l.card_a, false, ra.center()),
            (l.card_b, true, rb.center()),
        ] {
            let cid = ElementId(next);
            next += 1;
            d.elements.push(Element::new(
                cid,
                ElementKind::Cardinality(CardLabel {
                    card,
                    role: String::new(),
                    line: Some(line_id),
                    manual: false,
                    at_b,
                }),
                Rect::new(anchor.x, anchor.y, 35.0, 15.0),
                "",
            ));
        }
        link_line.insert(li, line_id);
    }

    for (ti, t) in cx.tables.iter().enumerate().filter(|(_, t)| t.alive) {
        let mut cons = Vec::new();
        let pk: Vec<usize> = t
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| f.pk)
            .map(|(i, _)| i)
            .collect();
        if !pk.is_empty() {
            cons.push(Constraint {
                kind: ConstraintKind::PrimaryKey,
                fields: pk,
                ..Default::default()
            });
        }
        cons.extend(
            t.fields
                .iter()
                .enumerate()
                .filter(|(_, f)| f.unique && !f.pk)
                .map(|(i, _)| Constraint {
                    kind: ConstraintKind::Unique,
                    fields: vec![i],
                    ..Default::default()
                }),
        );
        let mut groups: Vec<((usize, Option<usize>), Vec<(usize, usize)>)> = Vec::new();
        for (fi, f) in t.fields.iter().enumerate() {
            if let Some(r) = &f.fk {
                let k = (r.table, r.link);
                match groups.iter_mut().find(|g| g.0 == k) {
                    Some(g) => g.1.push((fi, r.field)),
                    None => groups.push((k, vec![(fi, r.field)])),
                }
            }
        }
        for ((rt, link), cols) in groups {
            let Some(&ref_id) = ids.get(&rt) else {
                continue;
            };
            let action = match link.map(|l| &cx.links[l]) {
                Some(l) if l.rule_table => {
                    let (pk_end, fk_end) = if l.a == rt {
                        (l.card_a, l.card_b)
                    } else {
                        (l.card_b, l.card_a)
                    };
                    on_delete(pk_end, fk_end.min() == 0).to_string()
                }
                Some(_) => "CASCADE".to_string(),
                None => String::new(),
            };
            cons.push(Constraint {
                kind: ConstraintKind::ForeignKey,
                fields: cols.iter().map(|c| c.0).collect(),
                references: Some(ref_id),
                referenced_fields: cols.iter().map(|c| c.1).collect(),
                line: link.and_then(|l| link_line.get(&l).copied()),
                on_delete: action,
                ..Default::default()
            });
        }
        let id = ids[&ti];
        if let Some(ElementKind::Table(tb)) = d.get_mut(id).map(|e| &mut e.kind) {
            tb.constraints = cons;
        }
    }

    for a in accessories {
        let mut e = (*a).clone();
        e.id = ElementId(next);
        next += 1;
        d.elements.push(e);
    }
    (d, ids)
}
