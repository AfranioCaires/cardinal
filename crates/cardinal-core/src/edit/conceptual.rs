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
    d: &mut Diagram,
    a: ElementId,
    b: ElementId,
) -> Result<Vec<ElementId>, String> {
    let ka = d
        .get(a)
        .ok_or(tr!("core.link.missing_element"))?
        .kind
        .clone();
    let kb = d
        .get(b)
        .ok_or(tr!("core.link.missing_element"))?
        .kind
        .clone();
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
        (x, y) if is_entity(x) && is_entity(y) => {
            if a == b {
                return Ok(self_relationship(d, a));
            }
            let (ra, rb) = (d.get(a).unwrap().bounds, d.get(b).unwrap().bounds);
            let mid = Point::new(
                (ra.center().x + rb.center().x) / 2.0,
                (ra.center().y + rb.center().y) / 2.0,
            );
            let r = create(d, K::Relationship, mid);
            let l1 = add_line(d, a, r, true);
            let c1 = add_card(d, l1, Card::ZeroMany, false);
            let l2 = add_line(d, b, r, true);
            let c2 = add_card(d, l2, Card::ZeroMany, false);
            Ok(vec![r, l1, c1, l2, c2])
        }
        (x, K::Relationship) | (K::Relationship, x) if is_entity(x) => {
            let (e, r) = if is_entity(&ka) { (a, b) } else { (b, a) };
            let already = d
                .lines_of(r)
                .filter(|l| {
                    l.line()
                        .is_some_and(|l| l.a.element == Some(e) || l.b.element == Some(e))
                })
                .count();
            let others = d
                .neighbors(r)
                .into_iter()
                .filter(|n| *n != e && d.get(*n).is_some_and(|x| is_entity(&x.kind)))
                .count();
            if already >= 2 || (already == 1 && others > 0) {
                return Err(tr!("core.link.already_in_relationship").into());
            }
            let l = add_line(d, e, r, true);
            let c = add_card(
                d,
                l,
                if already == 1 {
                    Card::ZeroOne
                } else {
                    Card::ZeroMany
                },
                false,
            );
            Ok(vec![l, c])
        }
        (K::Relationship, K::Relationship) => Err(tr!("core.link.relationship_to_entities").into()),
        (K::Attribute(_), _) | (_, K::Attribute(_)) => {
            if a == b {
                return Err(tr!("core.link.attribute_self").into());
            }
            if matches!(ka, K::Specialization(_) | K::Union(_))
                || matches!(kb, K::Specialization(_) | K::Union(_))
            {
                return Err(tr!("core.link.attribute_targets").into());
            }
            let (attr, owner) = if matches!(ka, K::Attribute(_)) {
                (a, b)
            } else {
                (b, a)
            };
            Ok(vec![add_line(d, owner, attr, true)])
        }
        (x, K::Specialization(_) | K::Union(_)) | (K::Specialization(_) | K::Union(_), x) => {
            if !matches!(x, K::Entity) {
                return Err(tr!("core.link.specialization_entities").into());
            }
            let (e, t) = if matches!(ka, K::Entity) {
                (a, b)
            } else {
                (b, a)
            };
            if d.lines_of(t).any(|l| {
                l.line()
                    .is_some_and(|l| l.a.element == Some(e) || l.b.element == Some(e))
            }) {
                return Err(tr!("core.link.already_specialized").into());
            }
            let has_general = d.triangle_general(t).is_some();
            if let Some(K::Specialization(s) | K::Union(s)) = d.get_mut(t).map(|x| &mut x.kind) {
                if !has_general {
                    s.general = Some(e);
                }
            }
            Ok(vec![add_line(d, e, t, false)])
        }
        _ => Err(tr!("core.link.not_in_notation").into()),
    }
}

/// Adds a relationship from entity `e` back to itself, placed to its right with `(0,1)` and `(0,n)` labels. Panics if `e` does not exist.
pub fn self_relationship(d: &mut Diagram, e: ElementId) -> Vec<ElementId> {
    let b = d.get(e).unwrap().bounds;
    let r = create(
        d,
        ElementKind::Relationship,
        Point::new(b.right() + 50.0 + 55.0, b.center().y),
    );
    if let Some(x) = d.get_mut(r) {
        x.text = tr!("core.new_name.self_relationship").into();
        x.bounds.w = diamond_width(&x.text, x.bounds.w);
    }
    let l1 = add_line(d, e, r, true);
    let c1 = add_card(d, l1, Card::ZeroOne, false);
    let l2 = add_line(d, e, r, true);
    let c2 = add_card(d, l2, Card::ZeroMany, false);
    vec![r, l1, c1, l2, c2]
}

/// Adds an attribute near `owner` and links it, or floats it at `at` when `owner` is `None` or cannot own attributes.
///
/// The side of the owner is picked from which half of it `at` falls in.
pub fn attach_attribute(
    d: &mut Diagram,
    owner: Option<ElementId>,
    at: Point,
    identifier: bool,
) -> Vec<ElementId> {
    let attr = ElementKind::Attribute(Attribute {
        identifier,
        ..Attribute::default()
    });
    let Some(o) = owner
        .and_then(|o| d.get(o))
        .map(|o| (o.id, layout::drawn_bounds(o), o.kind.clone()))
    else {
        let id = create(d, attr, at);
        return vec![id];
    };
    let (oid, ob, okind) = o;
    if !matches!(
        okind,
        ElementKind::Entity
            | ElementKind::AssociativeEntity
            | ElementKind::Relationship
            | ElementKind::Attribute(_)
    ) {
        return vec![create(d, attr, at)];
    }
    let left = at.x < ob.center().x;
    let y = at.y.clamp(ob.y - 30.0, ob.bottom() + 16.0) - 7.0;
    place_attribute(
        d,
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
pub fn add_attribute(d: &mut Diagram, owner: ElementId, text: &str) -> Vec<ElementId> {
    let (text, identifier) = match text.trim().strip_prefix('*') {
        Some(rest) => (rest.trim(), true),
        None => (text.trim(), false),
    };
    let (name, data_type) = match text.split_once(':') {
        Some((n, ty)) => (n.trim(), ty.trim()),
        None => (text, ""),
    };
    let Some((ob, ok)) = d.get(owner).map(|o| {
        (
            layout::drawn_bounds(o),
            matches!(
                o.kind,
                ElementKind::Entity
                    | ElementKind::AssociativeEntity
                    | ElementKind::Relationship
                    | ElementKind::Attribute(_)
            ),
        )
    }) else {
        return Vec::new();
    };
    if !ok || name.is_empty() {
        return Vec::new();
    }
    let center = ob.center().x;
    let (mut left_n, mut right_n) = (0, 0);
    for n in d.neighbors(owner) {
        if let Some(e) = d
            .get(n)
            .filter(|e| matches!(e.kind, ElementKind::Attribute(_)))
        {
            if e.bounds.center().x < center {
                left_n += 1;
            } else {
                right_n += 1;
            }
        }
    }
    let made = place_attribute(d, owner, ob, left_n < right_n, ob.y - 7.0, name, identifier);
    if let Some(ElementKind::Attribute(a)) = made
        .first()
        .and_then(|id| d.get_mut(*id))
        .map(|e| &mut e.kind)
    {
        a.data_type = data_type.to_string();
    }
    made
}

fn place_attribute(
    d: &mut Diagram,
    owner: ElementId,
    ob: Rect,
    left: bool,
    y: f32,
    name: &str,
    identifier: bool,
) -> Vec<ElementId> {
    let w = attribute_width(name);
    let (x, dir) = if left {
        (ob.x - 28.0 - w, 1u8)
    } else {
        (ob.right() + 28.0, 0u8)
    };
    let taken = |y: f32| {
        d.elements.iter().any(|e| {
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
        y += 20.0;
    }
    let a = Attribute {
        identifier,
        direction: dir,
        ..Attribute::default()
    };
    let id = d.add(
        ElementKind::Attribute(a),
        Rect::new(x.round(), y.round(), w, 14.0),
        name,
    );
    let l = add_line(d, owner, id, true);
    vec![id, l]
}

/// Adds an exclusive specialization triangle under entity `general` plus one new child entity. Returns the triangle, its line, the child and the child's line. Panics if `general` does not exist.
pub fn specialize(d: &mut Diagram, general: ElementId) -> Vec<ElementId> {
    let b = d.get(general).unwrap().bounds;
    let t = create(
        d,
        ElementKind::Specialization(Specialization {
            general: Some(general),
            exclusive: true,
            ..Default::default()
        }),
        Point::new(b.center().x, b.bottom() + 40.0),
    );
    let l = add_line(d, general, t, false);
    let child = create(
        d,
        ElementKind::Entity,
        Point::new(b.center().x, b.bottom() + 40.0 + 16.0 + 30.0 + 29.0),
    );
    let l2 = add_line(d, child, t, false);
    vec![t, l, child, l2]
}
