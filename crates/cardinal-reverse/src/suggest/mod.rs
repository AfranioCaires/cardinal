//! Conceptual model suggestion from a logical one.
//!
//! [`suggest_conceptual`] reverses the Heuser logical mapping heuristically, in three passes
//! over the tables: every table that is not a pure association becomes an entity with its
//! non-foreign-key columns as attributes; a table whose primary key is exactly its two
//! foreign keys and that nothing references becomes an N:N relationship; every remaining
//! foreign key becomes a 1:N (or 1:1, when the key columns are unique) relationship with
//! cardinalities derived from nullability. The result is only a starting point, so each
//! decision leaves an explanatory entry in [`Suggestion::notes`].

mod helpers;

use std::collections::{BTreeSet, HashMap};

use cardinal_core::edit;
use cardinal_core::geom::Point;
use cardinal_core::model::*;
use cardinal_i18n::tr;
use helpers::{add_attributes, name_from_fk_column, name_relationship, set_card, Tab};

/// A proposed conceptual diagram with the reasoning behind it.
#[derive(Clone, Debug)]
pub struct Suggestion {
    pub diagram: Diagram,
    /// One translated explanation per decision, in the order taken.
    pub notes: Vec<String>,
}

/// Proposes a conceptual diagram for the logical diagram `logical`.
///
/// Only tables are read; other elements are ignored. Relationship names are recovered from
/// foreign key columns named by `cardinal_core::convert`, else from the constraint name, else
/// derived from the table names. The diagram is laid out before it is returned.
pub fn suggest_conceptual(logical: &Diagram) -> Suggestion {
    let name = logical
        .name
        .trim_end_matches(cardinal_i18n::tr!("convert.logical_name", name = "").as_str())
        .trim_end_matches(" (logical)")
        .to_string();
    let mut d = Diagram::new(
        DiagramKind::Conceptual,
        tr!("reverse.suggest.conceptual_name", name = name),
    );
    d.author = logical.author.clone();
    let mut notes = Vec::new();

    let tabs: Vec<Tab> = logical
        .elements
        .iter()
        .filter_map(|e| {
            let t = e.table()?;
            let mut pk: BTreeSet<usize> = t
                .constraints
                .iter()
                .filter(|c| c.kind == ConstraintKind::PrimaryKey)
                .flat_map(|c| c.fields.iter().copied())
                .collect();
            pk.extend(
                t.fields
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.primary_key)
                    .map(|(i, _)| i),
            );
            let fks = t
                .constraints
                .iter()
                .filter(|c| {
                    c.kind == ConstraintKind::ForeignKey
                        && c.references
                            .is_some_and(|r| logical.get(r).is_some_and(|x| x.table().is_some()))
                })
                .collect();
            Some(Tab { el: e, t, pk, fks })
        })
        .collect();
    let by_id: HashMap<ElementId, usize> =
        tabs.iter().enumerate().map(|(i, t)| (t.el.id, i)).collect();
    let referenced: BTreeSet<usize> = tabs
        .iter()
        .flat_map(|t| {
            t.fks
                .iter()
                .filter_map(|c| c.references.and_then(|r| by_id.get(&r).copied()))
        })
        .collect();

    let assoc: Vec<bool> = tabs
        .iter()
        .enumerate()
        .map(|(i, t)| {
            t.fks.len() == 2 && t.pk.len() >= 2 && t.pk == t.fk_cols() && !referenced.contains(&i)
        })
        .collect();

    let mut entity: HashMap<usize, ElementId> = HashMap::new();
    for (i, t) in tabs.iter().enumerate() {
        if assoc[i] {
            continue;
        }
        let e = edit::create(&mut d, ElementKind::Entity, Point::new(0.0, 0.0));
        if let Some(x) = d.get_mut(e) {
            x.text = t.el.text.clone();
            x.dictionary = t.el.dictionary.clone();
            x.notes = t.el.notes.clone();
        }
        entity.insert(i, e);
        let fk = t.fk_cols();
        let attrs: Vec<(String, String, bool)> =
            t.t.fields
                .iter()
                .enumerate()
                .filter(|(fi, f)| !f.separator && !fk.contains(fi))
                .map(|(fi, f)| (f.name.clone(), f.data_type.clone(), t.pk.contains(&fi)))
                .collect();
        let ids: Vec<&str> = attrs.iter().filter(|a| a.2).map(|a| a.0.as_str()).collect();
        let mut note = tr!(
            "reverse.suggest.entity",
            table = t.el.text,
            entity = t.el.text,
            count = attrs.len()
        );
        if ids.is_empty() {
            if t.pk.is_empty() {
                note.push_str(tr!("reverse.suggest.entity_no_pk"));
            } else {
                note.push_str(tr!("reverse.suggest.entity_weak"));
            }
        } else {
            note.push_str(&tr!(
                "reverse.suggest.entity_identifier",
                columns = ids.join(", ")
            ));
        }
        notes.push(note);
        add_attributes(&mut d, e, &attrs);
    }

    for t in tabs.iter().zip(&assoc).filter_map(|(t, &a)| a.then_some(t)) {
        let ends: Vec<usize> = t
            .fks
            .iter()
            .filter_map(|c| c.references.and_then(|r| by_id.get(&r).copied()))
            .collect();
        let (Some(&a), Some(&b)) = (
            ends.first().and_then(|x| entity.get(x)),
            ends.get(1).and_then(|x| entity.get(x)),
        ) else {
            continue;
        };
        let Ok(made) = edit::connect_conceptual(&mut d, a, b) else {
            continue;
        };
        let r = made[0];
        name_relationship(&mut d, r, &t.el.text);
        set_card(&mut d, made[2], Card::ZeroMany);
        set_card(&mut d, made[4], Card::ZeroMany);
        let fk = t.fk_cols();
        let attrs: Vec<(String, String, bool)> =
            t.t.fields
                .iter()
                .enumerate()
                .filter(|(fi, f)| !f.separator && !fk.contains(fi))
                .map(|(_, f)| (f.name.clone(), f.data_type.clone(), false))
                .collect();
        let (na, nb) = (&tabs[ends[0]].el.text, &tabs[ends[1]].el.text);
        if attrs.is_empty() {
            notes.push(tr!("reverse.suggest.nn", table = t.el.text, a = na, b = nb));
        } else {
            notes.push(tr!(
                "reverse.suggest.nn_attributes",
                table = t.el.text,
                a = na,
                b = nb,
                columns = attrs
                    .iter()
                    .map(|a| a.0.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
            add_attributes(&mut d, r, &attrs);
        }
        notes.push(tr!("reverse.suggest.nn_cardinality").to_string());
    }

    for (i, t) in tabs.iter().enumerate().filter(|(i, _)| !assoc[*i]) {
        for c in &t.fks {
            let Some(pi) = c.references.and_then(|r| by_id.get(&r).copied()) else {
                continue;
            };
            let (Some(&ec), Some(&ep)) = (entity.get(&i), entity.get(&pi)) else {
                continue;
            };
            let parent = &tabs[pi];
            let cols: Vec<&str> = c
                .fields
                .iter()
                .filter_map(|f| t.t.fields.get(*f))
                .map(|f| f.name.as_str())
                .collect();
            let optional = c.fields.iter().any(|&f| t.nullable(f));
            let one_one = t.is_key(&c.fields);
            let in_pk = c.fields.iter().all(|f| t.pk.contains(f));
            let parent_card = if optional {
                Card::ZeroOne
            } else {
                Card::OneOne
            };
            let child_card = if one_one {
                Card::ZeroOne
            } else {
                Card::ZeroMany
            };
            let self_rel = ec == ep;
            let Ok(made) = edit::connect_conceptual(&mut d, ec, ep) else {
                continue;
            };
            let r = made[0];
            let rname = (c.fields.len() == 1)
                .then(|| {
                    name_from_fk_column(
                        cols[0],
                        &parent.el.text,
                        c.referenced_fields
                            .first()
                            .and_then(|&f| parent.t.fields.get(f))
                            .map(|f| f.name.as_str())
                            .unwrap_or(""),
                    )
                })
                .flatten()
                .or_else(|| {
                    (!c.name.is_empty() && !c.name.to_uppercase().starts_with("FK_"))
                        .then(|| c.name.clone())
                })
                .unwrap_or_else(|| {
                    if self_rel {
                        tr!("reverse.suggest.self_relationship").to_string()
                    } else {
                        format!("{}_{}", parent.el.text, t.el.text)
                    }
                });
            name_relationship(&mut d, r, &rname);
            // made = [relationship, line child-rel, card, line parent-rel, card], as `edit::connect_conceptual` returns it
            set_card(
                &mut d,
                made[2],
                if self_rel { parent_card } else { child_card },
            );
            set_card(
                &mut d,
                made[4],
                if self_rel { child_card } else { parent_card },
            );
            let kind = if one_one { "1:1" } else { "1:N" };
            let mut note = tr!(
                "reverse.suggest.fk",
                columns = cols.join(", "),
                table = t.el.text,
                parent = parent.el.text,
                kind = kind,
                name = rname
            );
            note.push_str(&if optional {
                tr!("reverse.suggest.fk_optional", parent = parent.el.text)
            } else {
                tr!("reverse.suggest.fk_required", parent = parent.el.text)
            });
            if one_one {
                note.push_str(&tr!(
                    "reverse.suggest.fk_one_one",
                    table = t.el.text,
                    parent = parent.el.text
                ));
            }
            if in_pk {
                note.push_str(&tr!(
                    "reverse.suggest.fk_in_pk",
                    table = t.el.text,
                    parent = parent.el.text
                ));
            }
            notes.push(note);
        }
    }

    cardinal_layout::layout_conceptual(&mut d, &cardinal_layout::LayoutOptions::default());
    Suggestion { diagram: d, notes }
}

#[cfg(test)]
mod tests;
