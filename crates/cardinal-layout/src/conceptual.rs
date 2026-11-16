//! Layout for conceptual (entity-relationship) diagrams.
//!
//! A diagram is first cut into blocks (see `blocks`): an entity or relationship with its attribute tree arranged on its left and right, and relationships that connect one entity to itself placed beside that entity as satellites. Blocks are then the vertices of a [`crate::sugiyama`] graph whose edges follow the relationship legs, ordered by cardinality so the "one" side ends up above the "many" side, and the general entity of a specialization sits above it.
//!
//! Attributes can end up under lines that were routed between other blocks. `crossings` detects those cases, and [`layout_conceptual`] retries up to four times with the offending owners' attributes forced to the other side, keeping the result with fewer hits.

use std::collections::{HashMap, HashSet};

use cardinal_core::geom::Point;
use cardinal_core::model::*;

use crate::{
    is_node, keep_table_size, layered, line_edges, node_size, place, reset_lines, snap, sugiyama,
    LayoutOptions, GRID, MARGIN,
};

/// Arranges a conceptual diagram, replacing `diagram` with the best of up to five passes.
///
/// A pass places every block with the Sugiyama engine; later passes move the attributes of entities whose text is crossed by a line to the opposite side. A pass is kept only if it strictly reduces the number of attribute boxes crossed.
pub(crate) fn layout_conceptual(diagram: &mut Diagram, opts: &LayoutOptions) {
    let source = diagram.clone();
    let mut sides: HashMap<ElementId, bool> = HashMap::new();
    let mut best = source.clone();
    layout_pass(&mut best, opts, &sides);
    let mut best_hits = text_hits(&best, opts.horizontal);
    for _ in 0..4 {
        if best_hits.is_empty() {
            break;
        }
        let mut changed = false;
        for (owner, left) in &best_hits {
            if sides.get(owner) != Some(left) {
                sides.insert(*owner, *left);
                changed = true;
            }
        }
        if !changed {
            break;
        }
        let mut cand = source.clone();
        layout_pass(&mut cand, opts, &sides);
        let hits = text_hits(&cand, opts.horizontal);
        if hits.len() >= best_hits.len() {
            break;
        }
        best = cand;
        best_hits = hits;
    }
    *diagram = best;
}

fn layout_pass(diagram: &mut Diagram, opts: &LayoutOptions, sides: &HashMap<ElementId, bool>) {
    let mut claimed: HashSet<ElementId> = HashSet::new();
    let mut blocks: Vec<Block> = Vec::new();
    let mut sats: HashMap<ElementId, Vec<(ElementId, (f32, f32))>> = HashMap::new();
    for relationship in diagram
        .elements
        .iter()
        .filter(|e| is_node(e) && matches!(e.kind, ElementKind::Relationship))
    {
        let ns = diagram.neighbors(relationship.id);
        let has_attr = ns.iter().any(|n| {
            matches!(
                diagram.get(*n).map(|x| &x.kind),
                Some(ElementKind::Attribute(_))
            )
        });
        let ents: Vec<ElementId> = ns
            .iter()
            .copied()
            .filter(|n| {
                diagram
                    .get(*n)
                    .is_some_and(|x| x.kind.is_entity() && x.parent.is_none())
            })
            .collect();
        if !has_attr && ents.len() >= 2 && ents.iter().all(|e| *e == ents[0]) {
            sats.entry(ents[0])
                .or_default()
                .push((relationship.id, node_size(relationship)));
            claimed.insert(relationship.id);
        }
    }
    let owners: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| {
            is_node(e)
                && !claimed.contains(&e.id)
                && matches!(
                    e.kind,
                    ElementKind::Entity
                        | ElementKind::AssociativeEntity
                        | ElementKind::Relationship
                )
        })
        .map(|e| e.id)
        .collect();
    for id in owners {
        let tree = attr_tree(diagram, id, &mut claimed);
        let Some(core) = diagram.get(id) else {
            continue;
        };
        blocks.push(make_block(
            diagram,
            core,
            tree,
            sats.get(&id).map(Vec::as_slice).unwrap_or(&[]),
            sides.get(&id).copied(),
            opts.horizontal,
        ));
    }
    let rest: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| is_node(e) && !claimed.contains(&e.id))
        .map(|e| e.id)
        .collect();
    for id in rest {
        if claimed.contains(&id) {
            continue;
        }
        let tree = if matches!(
            diagram.get(id).map(|e| &e.kind),
            Some(ElementKind::Attribute(_))
        ) {
            attr_tree(diagram, id, &mut claimed)
        } else {
            Vec::new()
        };
        claimed.insert(id);
        let Some(core) = diagram.get(id) else {
            continue;
        };
        blocks.push(make_block(diagram, core, tree, &[], None, opts.horizontal));
    }
    let index: HashMap<ElementId, usize> = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.core, i))
        .collect();
    let kind = |id: ElementId| diagram.get(id).map(|e| e.kind.clone());

    let mut edges: Vec<(usize, usize)> = Vec::new();
    let mut covered: HashSet<(ElementId, ElementId)> = HashSet::new();
    let cover = |from: ElementId, to: ElementId, covered: &mut HashSet<(ElementId, ElementId)>| {
        covered.insert((from, to));
        covered.insert((to, from));
    };
    for block in &blocks {
        let id = block.core;
        match kind(id) {
            Some(ElementKind::Relationship) | Some(ElementKind::AssociativeEntity) => {
                let mut legs: Vec<(u8, usize, ElementId)> = diagram
                    .legs(id)
                    .into_iter()
                    .map(|l| {
                        (
                            cardinal_core::convert::card_ordinal(l.card.unwrap_or(Card::ZeroMany)),
                            index.get(&l.entity).copied().unwrap_or(usize::MAX),
                            l.entity,
                        )
                    })
                    .collect();
                legs.sort();
                legs.dedup_by_key(|l| l.2);
                let me = index[&id];
                for (i, (_, oi, other)) in legs.iter().enumerate() {
                    if *oi == usize::MAX {
                        continue;
                    }
                    if i == 0 {
                        edges.push((*oi, me));
                    } else {
                        edges.push((me, *oi));
                    }
                    cover(id, *other, &mut covered);
                }
            }
            Some(ElementKind::Specialization(_)) | Some(ElementKind::Union(_)) => {
                let general = diagram.triangle_general(id);
                let me = index[&id];
                for neighbor in diagram.neighbors(id) {
                    let Some(&ni) = index.get(&neighbor) else {
                        continue;
                    };
                    if Some(neighbor) == general {
                        edges.push((ni, me));
                    } else {
                        edges.push((me, ni));
                    }
                    cover(id, neighbor, &mut covered);
                }
            }
            _ => {}
        }
    }
    line_edges(diagram, &index, &mut covered, &mut edges);

    let sizes: Vec<(f32, f32)> = blocks.iter().map(|b| (b.extent.w, b.extent.h)).collect();
    let params = layered(false, opts.horizontal);
    let anchors: Vec<f32> = blocks
        .iter()
        .map(|b| {
            if opts.horizontal {
                b.core_size.1 / 2.0 - b.extent.y
            } else {
                b.core_size.0 / 2.0 - b.extent.x
            }
        })
        .collect();
    let pts = sugiyama::layout_anchored(&sizes, &anchors, &edges, &params);

    for (i, block) in blocks.iter().enumerate() {
        let (cw, ch) = block.core_size;
        let cx = snap(pts[i].x + MARGIN - block.extent.x + cw / 2.0, GRID);
        let cy = snap(pts[i].y + MARGIN - block.extent.y + ch / 2.0, GRID);
        let core_at = Point::new(cx - cw / 2.0, cy - ch / 2.0);
        place(diagram, block.core, core_at);
        if let Some(element) = diagram.get_mut(block.core) {
            if let ElementKind::Specialization(specialization)
            | ElementKind::Union(specialization) = &mut element.kind
            {
                specialization.direction = [0, 3][opts.horizontal as usize];
            }
        }
        keep_table_size(diagram, block.core, block.core_size);
        for (aid, rect, dir) in &block.attrs {
            let at = Point::new(core_at.x + rect.x, core_at.y + rect.y);
            place(diagram, *aid, at);
            if let Some(element) = diagram.get_mut(*aid) {
                element.bounds.w = rect.w;
                element.bounds.h = rect.h;
                if let ElementKind::Attribute(attribute) = &mut element.kind {
                    attribute.direction = *dir;
                }
            }
        }
    }
    reset_lines(diagram);
}

mod blocks;
mod crossings;

use blocks::*;
use crossings::*;

#[cfg(test)]
mod tests;
