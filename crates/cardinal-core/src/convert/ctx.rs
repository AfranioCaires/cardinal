//! Mutable state shared by the conversion rules.
//!
//! `Ctx` holds the work-in-progress tables (`WTable`), the links that will become
//! lines, and the decisions, steps and errors collected so far. Tables are addressed
//! by index and merged by marking the absorbed one dead, so indices stay stable during a
//! run.

use super::*;
use cardinal_i18n::tr;

#[derive(Clone, Debug)]
pub(super) struct FkRef {
    pub(super) table: usize,
    pub(super) field: usize,
    pub(super) link: Option<usize>,
}

#[derive(Clone, Debug)]
pub(super) struct WField {
    pub(super) name: String,
    pub(super) ty: String,
    pub(super) complement: String,
    pub(super) unique: bool,
    pub(super) pk: bool,
    pub(super) fk: Option<FkRef>,
    pub(super) notes: String,
    pub(super) dict: String,
    pub(super) base: String,
}

#[derive(Clone, Debug)]
pub(super) struct WTable {
    pub(super) name: String,
    pub(super) pos: Point,
    pub(super) fields: Vec<WField>,
    pub(super) alive: bool,
    pub(super) sources: Vec<ElementId>,
}

#[derive(Clone, Debug)]
pub(super) struct WLink {
    pub(super) a: usize,
    pub(super) b: usize,
    pub(super) card_a: Card,
    pub(super) card_b: Card,
    pub(super) rule_table: bool,
}

pub(super) struct Ctx<'a> {
    pub(super) src: &'a Diagram,
    pub(super) opts: &'a Options,
    pub(super) rename: bool,
    pub(super) tables: Vec<WTable>,
    pub(super) links: Vec<WLink>,
    pub(super) of_entity: HashMap<ElementId, Vec<usize>>,
    pub(super) decisions: Vec<Decision>,
    pub(super) steps: Vec<(String, Vec<ElementId>, Vec<usize>, Option<DecisionKey>)>,
    pub(super) errors: Vec<String>,
}

impl<'a> Ctx<'a> {
    pub(super) fn name(&self, text: &str) -> String {
        if self.rename {
            sanitize(text)
        } else {
            text.trim().to_string()
        }
    }

    pub(super) fn decide(
        &mut self,
        key: DecisionKey,
        title: String,
        detail: String,
        options: Vec<DecisionOption>,
        recommended: usize,
        sources: Vec<ElementId>,
    ) -> usize {
        let mut chosen = self.opts.choices.get(&key).copied().unwrap_or(recommended);
        if chosen >= options.len() || !options[chosen].enabled {
            chosen = recommended;
        }
        self.decisions.push(Decision {
            key,
            title,
            detail,
            options,
            recommended,
            chosen,
            sources,
        });
        chosen
    }

    pub(super) fn step(
        &mut self,
        rule: impl Into<String>,
        sources: Vec<ElementId>,
        tables: Vec<usize>,
        decision: Option<DecisionKey>,
    ) {
        self.steps.push((rule.into(), sources, tables, decision));
    }

    pub(super) fn new_table(&mut self, name: String, pos: Point, sources: Vec<ElementId>) -> usize {
        self.tables.push(WTable {
            name,
            pos,
            fields: Vec::new(),
            alive: true,
            sources,
        });
        self.tables.len() - 1
    }

    pub(super) fn add_field(&mut self, table: usize, mut w_field: WField) -> usize {
        w_field.name = crate::codec::unique_name(&w_field.name, "_", |c| {
            self.tables[table]
                .fields
                .iter()
                .any(|x| x.name.eq_ignore_ascii_case(c))
        });
        self.tables[table].fields.push(w_field);
        self.tables[table].fields.len() - 1
    }

    pub(super) fn plain(
        &self,
        name: &str,
        ty: &str,
        pk: bool,
        element: Option<&Element>,
    ) -> WField {
        let text = self.name(name);
        let hints = element.and_then(|element| match &element.kind {
            ElementKind::Attribute(attribute) => Some(&attribute.sql),
            _ => None,
        });
        WField {
            name: text.clone(),
            ty: ty.to_string(),
            complement: hints.map(|h| h.complement()).unwrap_or_default(),
            unique: hints.is_some_and(|h| h.unique),
            pk,
            fk: None,
            notes: element.map(|e| e.notes.clone()).unwrap_or_default(),
            dict: element.map(|e| e.dictionary.clone()).unwrap_or_default(),
            base: text,
        }
    }

    pub(super) fn keys(&self, table: usize) -> Vec<usize> {
        self.tables[table]
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| f.pk)
            .map(|(i, _)| i)
            .collect()
    }

    pub(super) fn import_keys(
        &mut self,
        from: usize,
        to: usize,
        as_pk: bool,
        link: Option<usize>,
    ) -> Vec<usize> {
        let keys = self.keys(from);
        if keys.is_empty() {
            self.errors.push(tr!(
                "convert.error.no_pk",
                table = self.tables[from].name,
                target = self.tables[to].name
            ));
        }
        let mut out = Vec::new();
        for k in keys {
            let src = self.tables[from].fields[k].clone();
            let w_field = WField {
                name: src.name.clone(),
                ty: crate::model::referencing_type(&src.ty),
                complement: String::new(),
                unique: false,
                pk: as_pk,
                fk: Some(FkRef {
                    table: from,
                    field: k,
                    link,
                }),
                notes: String::new(),
                dict: String::new(),
                base: src.name.clone(),
            };
            out.push(self.add_field(to, w_field));
        }
        out
    }

    pub(super) fn link(
        &mut self,
        from: usize,
        to: usize,
        card_a: Card,
        card_b: Card,
        rule_table: bool,
    ) -> usize {
        self.links.push(WLink {
            a: from,
            b: to,
            card_a,
            card_b,
            rule_table,
        });
        self.links.len() - 1
    }

    pub(super) fn merge(&mut self, into: usize, from: usize) {
        if into == from {
            return;
        }
        let fields = std::mem::take(&mut self.tables[from].fields);
        let mut remap = HashMap::new();
        for (i, w_field) in fields.into_iter().enumerate() {
            if let Some(j) = self.tables[into].fields.iter().position(|x| {
                x.name == w_field.name
                    && x.ty == w_field.ty
                    && x.fk.is_none() == w_field.fk.is_none()
            }) {
                remap.insert(i, j);
                continue;
            }
            let j = self.add_field(into, w_field);
            remap.insert(i, j);
        }
        let srcs = std::mem::take(&mut self.tables[from].sources);
        self.tables[into].sources.extend(srcs);
        self.tables[from].alive = false;
        for table in &mut self.tables {
            for field in &mut table.fields {
                if let Some(fk_ref) = &mut field.fk {
                    if fk_ref.table == from {
                        fk_ref.table = into;
                        fk_ref.field = remap.get(&fk_ref.field).copied().unwrap_or(fk_ref.field);
                    }
                }
            }
        }
        for link in &mut self.links {
            if link.a == from {
                link.a = into;
            }
            if link.b == from {
                link.b = into;
            }
        }
        for v in self.of_entity.values_mut() {
            for table in v.iter_mut() {
                if *table == from {
                    *table = into;
                }
            }
            v.dedup();
        }
    }

    pub(super) fn table_of(&self, element_id: ElementId) -> Option<usize> {
        self.of_entity
            .get(&element_id)
            .and_then(|v| v.first().copied())
    }
}

pub(super) struct AttrNode<'a> {
    pub(super) el: &'a Element,
    pub(super) attr: &'a Attribute,
    pub(super) children: Vec<AttrNode<'a>>,
}

pub(super) fn attr_tree<'a>(
    diagram: &'a Diagram,
    owner: ElementId,
    seen: &mut HashSet<ElementId>,
) -> Vec<AttrNode<'a>> {
    seen.insert(owner);
    let mut out = Vec::new();
    for neighbor in diagram.neighbors(owner) {
        if seen.contains(&neighbor) {
            continue;
        }
        let Some(el) = diagram.get(neighbor) else {
            continue;
        };
        if let ElementKind::Attribute(attribute) = &el.kind {
            seen.insert(neighbor);
            let children = attr_tree(diagram, neighbor, seen);
            out.push(AttrNode {
                el,
                attr: attribute,
                children,
            });
        }
    }
    out.sort_by(|a, b| {
        (a.el.bounds.y, a.el.bounds.x)
            .partial_cmp(&(b.el.bounds.y, b.el.bounds.x))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

pub(super) fn leaves<'a, 'b>(attr_node: &'b AttrNode<'a>, out: &mut Vec<&'b AttrNode<'a>>) {
    if attr_node.children.is_empty() {
        out.push(attr_node);
    } else {
        attr_node.children.iter().for_each(|c| leaves(c, out));
    }
}

pub(super) fn legs(diagram: &Diagram, rel: ElementId) -> Vec<(ElementId, Card, ElementId)> {
    diagram
        .legs(rel)
        .into_iter()
        .map(|l| (l.entity, l.card.unwrap_or(Card::ZeroMany), l.line))
        .collect()
}

pub(super) fn opt(label: impl Into<String>) -> DecisionOption {
    DecisionOption {
        label: label.into(),
        enabled: true,
    }
}
