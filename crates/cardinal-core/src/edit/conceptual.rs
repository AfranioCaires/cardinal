//! Conceptual-diagram editing that follows Heuser's notation rules.

use super::*;
use crate::geom::{Point, Rect};
use crate::layout;
use crate::model::*;
use cardinal_i18n::tr;

/// Connects two elements of a conceptual diagram, deciding what to create from their kinds.
///
/// Returns the ids created, or a localized error when the pair is not valid in the
/// notation. Entity to entity creates a relationship between them with `(0,n)` labels
/// (an entity to itself makes a self-relationship). Entity to relationship adds a leg and
/// refuses a third participation of the same entity. Anything to an attribute adds the
/// attribute line, entities to a specialization triangle attach the child, or set
/// the general entity when the triangle has none yet.
pub fn connect_conceptual(
    diagram: &mut Diagram,
    source: ElementId,
    target: ElementId,
) -> Result<Vec<ElementId>, String> {
    let (ka, ra) = diagram
        .get(source)
        .map(|e| (e.kind.clone(), e.bounds))
        .ok_or(tr!("core.link.missing_element"))?;
    let (kb, rb) = diagram
        .get(target)
        .map(|e| (e.kind.clone(), e.bounds))
        .ok_or(tr!("core.link.missing_element"))?;
    use ElementKind as K;
    let not_connectable = |k: &K| {
        matches!(
            k,
            K::Text
                | K::Legend { .. }
                | K::Cardinality(_)
                | K::Line(_)
                | K::Table(_)
                | K::Shape { .. }
        )
    };
    if not_connectable(&ka) || not_connectable(&kb) {
        return Err(tr!("core.link.no_links").into());
    }
    match (&ka, &kb) {
        (source_kind, target_kind) if source_kind.is_entity() && target_kind.is_entity() => {
            if source == target {
                return Ok(self_relationship(diagram, source));
            }
            let mid = Point::new(
                (ra.center().x + rb.center().x) / 2.0,
                (ra.center().y + rb.center().y) / 2.0,
            );
            let relationship = create(diagram, K::Relationship, mid);
            let l1 = add_line(diagram, source, relationship, true);
            let c1 = add_card(diagram, l1, Card::ZeroMany, false);
            let l2 = add_line(diagram, target, relationship, true);
            let c2 = add_card(diagram, l2, Card::ZeroMany, false);
            Ok(vec![relationship, l1, c1, l2, c2])
        }
        (other, K::Relationship) | (K::Relationship, other) if other.is_entity() => {
            let (entity, relationship) = if ka.is_entity() {
                (source, target)
            } else {
                (target, source)
            };
            let already = diagram
                .lines_of(relationship)
                .filter(|l| {
                    l.line().is_some_and(|l| {
                        l.a.element == Some(entity) || l.line_end.element == Some(entity)
                    })
                })
                .count();
            let others = diagram
                .neighbors(relationship)
                .into_iter()
                .filter(|n| *n != entity && diagram.get(*n).is_some_and(|x| x.kind.is_entity()))
                .count();
            if already >= 2 || (already == 1 && others > 0) {
                return Err(tr!("core.link.already_in_relationship").into());
            }
            let line = add_line(diagram, entity, relationship, true);
            let element_id = add_card(
                diagram,
                line,
                if already == 1 {
                    Card::ZeroOne
                } else {
                    Card::ZeroMany
                },
                false,
            );
            Ok(vec![line, element_id])
        }
        (K::Relationship, K::Relationship) => Err(tr!("core.link.relationship_to_entities").into()),
        (K::Attribute(_), _) | (_, K::Attribute(_)) => {
            if source == target {
                return Err(tr!("core.link.attribute_self").into());
            }
            if matches!(ka, K::Specialization(_) | K::Union(_))
                || matches!(kb, K::Specialization(_) | K::Union(_))
            {
                return Err(tr!("core.link.attribute_targets").into());
            }
            let (attr, owner) = if matches!(ka, K::Attribute(_)) {
                (source, target)
            } else {
                (target, source)
            };
            Ok(vec![add_line(diagram, owner, attr, true)])
        }
        (other, K::Specialization(_) | K::Union(_))
        | (K::Specialization(_) | K::Union(_), other) => {
            if !matches!(other, K::Entity) {
                return Err(tr!("core.link.specialization_entities").into());
            }
            let (entity, triangle) = if matches!(ka, K::Entity) {
                (source, target)
            } else {
                (target, source)
            };
            if diagram.lines_of(triangle).any(|l| {
                l.line().is_some_and(|l| {
                    l.a.element == Some(entity) || l.line_end.element == Some(entity)
                })
            }) {
                return Err(tr!("core.link.already_specialized").into());
            }
            let has_general = diagram.triangle_general(triangle).is_some();
            if let Some(K::Specialization(specialization) | K::Union(specialization)) =
                diagram.get_mut(triangle).map(|x| &mut x.kind)
            {
                if !has_general {
                    specialization.general = Some(entity);
                }
            }
            Ok(vec![add_line(diagram, entity, triangle, false)])
        }
        _ => Err(tr!("core.link.not_in_notation").into()),
    }
}

/// Adds a relationship from entity `entity` back to itself, placed to its right with `(0,1)` and `(0,n)` labels. Adds
/// nothing if `entity` does not exist.
pub fn self_relationship(diagram: &mut Diagram, entity: ElementId) -> Vec<ElementId> {
    let Some(bounds) = diagram.get(entity).map(|x| x.bounds) else {
        return Vec::new();
    };
    let relationship = create(
        diagram,
        ElementKind::Relationship,
        Point::new(bounds.right() + 50.0 + 55.0, bounds.center().y),
    );
    if let Some(element) = diagram.get_mut(relationship) {
        element.text = tr!("core.new_name.self_relationship").into();
        element.bounds.w = diamond_width(&element.text, element.bounds.w);
    }
    let l1 = add_line(diagram, entity, relationship, true);
    let c1 = add_card(diagram, l1, Card::ZeroOne, false);
    let l2 = add_line(diagram, entity, relationship, true);
    let c2 = add_card(diagram, l2, Card::ZeroMany, false);
    vec![relationship, l1, c1, l2, c2]
}

/// Adds an attribute near `owner` and links it, or floats it at `at` when `owner` is `None` or cannot own attributes.
///
/// The side of the owner is picked from which half of it `at` falls in.
pub fn attach_attribute(
    diagram: &mut Diagram,
    owner: Option<ElementId>,
    at: Point,
    identifier: bool,
) -> Vec<ElementId> {
    let attr = ElementKind::Attribute(Attribute {
        identifier,
        ..Attribute::default()
    });
    let Some(found) = owner
        .and_then(|o| diagram.get(o))
        .map(|o| (o.id, layout::drawn_bounds(o), o.kind.clone()))
    else {
        let id = create(diagram, attr, at);
        return vec![id];
    };
    let (oid, ob, okind) = found;
    if !okind.takes_attributes() {
        return vec![create(diagram, attr, at)];
    }
    let left = at.x < ob.center().x;
    let y = at.y.clamp(ob.y - 30.0, ob.bottom() + 16.0) - 7.0;
    place_attribute(
        diagram,
        oid,
        ob,
        left,
        y,
        tr!("core.new_name.attribute"),
        identifier,
    )
}

/// Adds an attribute written in the quick syntax `*name: TYPE`.
///
/// A leading `*` marks an identifier and everything after the first `:` is the data
/// type. The side with fewer attributes receives it. Returns nothing when `owner`
/// cannot own attributes or the name is empty.
///
/// # Examples
///
/// ```
/// use cardinal_core::{edit, DiagramKind, ElementKind, Point, Diagram};
///
/// let mut d = Diagram::new(DiagramKind::Conceptual, "demo");
/// let customer = edit::create(&mut d, ElementKind::Entity, Point::new(200.0, 200.0));
/// let ids = edit::add_attribute(&mut d, customer, "*id: INT");
/// assert_eq!(ids.len(), 2);
/// assert_eq!(d.get(ids[0]).unwrap().text, "id");
/// ```
pub fn add_attribute(diagram: &mut Diagram, owner: ElementId, text: &str) -> Vec<ElementId> {
    let (text, identifier) = match text.trim().strip_prefix('*') {
        Some(rest) => (rest.trim(), true),
        None => (text.trim(), false),
    };
    let (name, data_type) = match text.split_once(':') {
        Some((name, ty)) => (name.trim(), ty.trim()),
        None => (text, ""),
    };
    let Some((ob, ok)) = diagram
        .get(owner)
        .map(|o| (layout::drawn_bounds(o), o.kind.takes_attributes()))
    else {
        return Vec::new();
    };
    if !ok || name.is_empty() {
        return Vec::new();
    }
    let center = ob.center().x;
    let (mut left_n, mut right_n) = (0, 0);
    for neighbor in diagram.neighbors(owner) {
        if let Some(element) = diagram
            .get(neighbor)
            .filter(|e| matches!(e.kind, ElementKind::Attribute(_)))
        {
            if element.bounds.center().x < center {
                left_n += 1;
            } else {
                right_n += 1;
            }
        }
    }
    let made = place_attribute(
        diagram,
        owner,
        ob,
        left_n < right_n,
        ob.y - 7.0,
        name,
        identifier,
    );
    if let Some(ElementKind::Attribute(attribute)) = made
        .first()
        .and_then(|id| diagram.get_mut(*id))
        .map(|e| &mut e.kind)
    {
        attribute.data_type = data_type.to_string();
    }
    made
}

fn place_attribute(
    diagram: &mut Diagram,
    owner: ElementId,
    ob: Rect,
    left: bool,
    y: f32,
    name: &str,
    identifier: bool,
) -> Vec<ElementId> {
    let w = attribute_width(name);
    let (x, dir) = if left {
        (ob.x - ATTRIBUTE_GAP - w, 1u8)
    } else {
        (ob.right() + ATTRIBUTE_GAP, 0u8)
    };
    let taken = |y: f32| {
        diagram.elements.iter().any(|e| {
            matches!(e.kind, ElementKind::Attribute(_))
                && (e.bounds.y - y).abs() < 18.0
                && e.bounds.x < x + w + 10.0
                && e.bounds.right() > x - 10.0
        })
    };
    let mut y = y;
    for _ in 0..60 {
        if !taken(y) {
            break;
        }
        y += ATTRIBUTE_ROW;
    }
    let attribute = Attribute {
        identifier,
        direction: dir,
        ..Attribute::default()
    };
    let id = diagram.add(
        ElementKind::Attribute(attribute),
        Rect::new(x.round(), y.round(), w, ATTRIBUTE_H),
        name,
    );
    let element_id = add_line(diagram, owner, id, true);
    vec![id, element_id]
}

/// Adds an exclusive specialization triangle under entity `general` plus one new child entity. Returns the triangle, its line, the child and the child's line, or nothing if `general` does not exist.
pub fn specialize(diagram: &mut Diagram, general: ElementId) -> Vec<ElementId> {
    let Some(bounds) = diagram.get(general).map(|e| e.bounds) else {
        return Vec::new();
    };
    let triangle = create(
        diagram,
        ElementKind::Specialization(Specialization {
            general: Some(general),
            exclusive: true,
            ..Default::default()
        }),
        Point::new(bounds.center().x, bounds.bottom() + 40.0),
    );
    let element_id = add_line(diagram, general, triangle, false);
    let child = create(
        diagram,
        ElementKind::Entity,
        Point::new(
            bounds.center().x,
            bounds.bottom() + 40.0 + 16.0 + 30.0 + 29.0,
        ),
    );
    let l2 = add_line(diagram, child, triangle, false);
    vec![triangle, element_id, child, l2]
}
