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
    let mut diagram = Diagram::new(
        DiagramKind::Logical,
        tr!("convert.logical_name", name = src.name),
    );
    diagram.author = src.author.clone();
    let mut ids: HashMap<usize, ElementId> = HashMap::new();
    let mut next = 1u32;

    let mut rects: Vec<(usize, Rect)> = Vec::new();
    for (i, table) in cx.tables.iter().enumerate().filter(|(_, t)| t.alive) {
        let fields: Vec<Field> = table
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
        let (w, h) = estimate_table_size(&table.name, &fields);
        let mut rect = Rect::new(table.pos.x, table.pos.y, w, h);
        let mut guard = 0;
        while let Some(hit) = rects
            .iter()
            .find(|(_, o)| o.inflate(24.0).intersects(&rect))
        {
            rect.y = hit.1.bottom() + 40.0;
            guard += 1;
            if guard > 200 {
                break;
            }
        }
        rects.push((i, rect));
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
            rect,
            table.name.clone(),
        );
        el.extra.insert(
            crate::extra::ORIGIN.into(),
            table
                .sources
                .iter()
                .map(|s| s.0.to_string())
                .collect::<Vec<_>>()
                .join(","),
        );
        diagram.elements.push(el);
    }

    let mut link_line: HashMap<usize, ElementId> = HashMap::new();
    for (li, w_link) in cx.links.iter().enumerate() {
        let (Some(&source), Some(&target)) = (ids.get(&w_link.a), ids.get(&w_link.b)) else {
            continue;
        };
        if source == target {
            continue;
        }
        let [line_id, ..] =
            crate::edit::add_link(&mut diagram, source, target, w_link.card_a, w_link.card_b);
        link_line.insert(li, line_id);
    }
    next = diagram.next_id().0;

    for (ti, w_table) in cx.tables.iter().enumerate().filter(|(_, t)| t.alive) {
        let mut cons = Vec::new();
        let pk: Vec<usize> = w_table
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
            w_table
                .fields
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
        for (fi, w_field) in w_table.fields.iter().enumerate() {
            if let Some(fk_ref) = &w_field.fk {
                let k = (fk_ref.table, fk_ref.link);
                match groups.iter_mut().find(|g| g.0 == k) {
                    Some(group) => group.1.push((fi, fk_ref.field)),
                    None => groups.push((k, vec![(fi, fk_ref.field)])),
                }
            }
        }
        for ((rt, link), cols) in groups {
            let Some(&ref_id) = ids.get(&rt) else {
                continue;
            };
            let action = match link.map(|l| &cx.links[l]) {
                Some(w_link) if w_link.rule_table => {
                    let (pk_end, fk_end) = if w_link.a == rt {
                        (w_link.card_a, w_link.card_b)
                    } else {
                        (w_link.card_b, w_link.card_a)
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
        if let Some(ElementKind::Table(tb)) = diagram.get_mut(id).map(|e| &mut e.kind) {
            tb.constraints = cons;
        }
    }

    for accessory in accessories {
        let mut element = (*accessory).clone();
        element.id = ElementId(next);
        next += 1;
        diagram.elements.push(element);
    }
    (diagram, ids)
}
