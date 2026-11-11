use std::collections::HashMap;

use cardinal_i18n::tr;

use crate::edit::{connect_shapes, create_shape};
use crate::extra::{COLLAPSED, FOLDED};
use crate::geom::{Color, Point, Rect};
use crate::model::*;

/// Branch colors of a mind map, one per main branch in turn: saturated enough to tell apart, dark enough for
/// lines on a light canvas and light enough on a dark one.
pub const BRANCH_COLORS: [Color; 8] = [
    Color(0xe0, 0x31, 0x31, 255),
    Color(0x19, 0x71, 0xc2, 255),
    Color(0x2f, 0x9e, 0x44, 255),
    Color(0xe8, 0x89, 0x0c, 255),
    Color(0x91, 0x3d, 0x88, 255),
    Color(0x0c, 0x85, 0x99, 255),
    Color(0xc2, 0x25, 0x5c, 255),
    Color(0x66, 0x8f, 0x00, 255),
];

/// Whether `e` is a topic of a mind map, central or not.
pub fn is_topic(e: &Element) -> bool {
    matches!(&e.kind, ElementKind::Shape { shape } if shape.starts_with("mind_"))
}

/// The parent of every topic of `d`, following its lines from parent (end `a`) to child (end `b`). A topic keeps
/// the first parent found; lines that would close a cycle are ignored.
pub fn parents(d: &Diagram) -> HashMap<ElementId, ElementId> {
    let mut parent: HashMap<ElementId, ElementId> = HashMap::new();
    for l in d.elements.iter().filter_map(|e| e.line()) {
        let (Some(a), Some(b)) = (l.a.element, l.b.element) else {
            continue;
        };
        let topics = [a, b].iter().all(|id| d.get(*id).is_some_and(is_topic));
        if topics && a != b && !parent.contains_key(&b) && !descends(&parent, a, b) {
            parent.insert(b, a);
        }
    }
    parent
}

/// Whether `a` is `b` or sits below it under `parent`.
fn descends(parent: &HashMap<ElementId, ElementId>, a: ElementId, b: ElementId) -> bool {
    let mut at = Some(a);
    while let Some(x) = at {
        if x == b {
            return true;
        }
        at = parent.get(&x).copied();
    }
    false
}

/// The children of `id` under `parent`, top to bottom as they are drawn now.
pub fn children(
    d: &Diagram,
    parent: &HashMap<ElementId, ElementId>,
    id: ElementId,
) -> Vec<ElementId> {
    let mut kids: Vec<ElementId> = parent
        .iter()
        .filter(|(_, p)| **p == id)
        .map(|(c, _)| *c)
        .collect();
    let y = |c: &ElementId| d.get(*c).map_or(0.0, |e| e.bounds.center().y);
    kids.sort_by(|a, b| y(a).total_cmp(&y(b)).then(a.cmp(b)));
    kids
}

/// `id` and every topic below it under `parent`.
pub fn subtree(parent: &HashMap<ElementId, ElementId>, id: ElementId) -> Vec<ElementId> {
    let mut out = vec![id];
    let mut i = 0;
    while i < out.len() {
        let at = out[i];
        out.extend(parent.iter().filter(|(_, p)| **p == at).map(|(c, _)| *c));
        i += 1;
    }
    out
}

/// The central topic `id` hangs from.
pub fn root_of(parent: &HashMap<ElementId, ElementId>, id: ElementId) -> ElementId {
    let mut at = id;
    while let Some(p) = parent.get(&at) {
        at = *p;
    }
    at
}

/// Adds an empty topic under `parent` and links it, and returns the topic. Below the central topic it goes on the
/// side with fewer topics, right on a tie; deeper down it goes on its parent's side, under the last child. The
/// caller lays the map out again.
pub fn add_topic(d: &mut Diagram, parent: ElementId) -> Result<ElementId, String> {
    let links = parents(d);
    let p = d
        .get(parent)
        .filter(|e| is_topic(e))
        .map(|e| e.bounds)
        .ok_or(tr!("core.link.missing_element"))?;
    let root = root_of(&links, parent);
    let rc = d.get(root).map_or(p.center(), |e| e.bounds.center());
    let right =
        [p.center().x >= rc.x, lighter_side_is_right(d, &links, root)][(root == parent) as usize];
    let below = children(d, &links, parent)
        .last()
        .and_then(|c| d.get(*c))
        .map_or(p.center().y, |e| e.bounds.bottom() + 20.0);
    let def = crate::shapes::def("mind_topic").expect("the mind map topic is defined");
    let dx = p.w / 2.0 + 80.0 + def.size.0 / 2.0;
    let at = Point::new(p.center().x + [-dx, dx][right as usize], below);
    let id = create_shape(d, def, at);
    if let Some(e) = d.get_mut(id) {
        e.set_text(String::new());
    }
    connect_shapes(d, parent, id)?;
    Ok(id)
}

/// Whether the right side of central topic `root` has no more topics than the left.
fn lighter_side_is_right(
    d: &Diagram,
    links: &HashMap<ElementId, ElementId>,
    root: ElementId,
) -> bool {
    let rc = d.get(root).map_or(0.0, |e| e.bounds.center().x);
    let mut count = [0usize; 2];
    for c in children(d, links, root) {
        let on_right = d.get(c).is_some_and(|e| e.bounds.center().x >= rc);
        count[on_right as usize] += subtree(links, c).len();
    }
    count[1] <= count[0]
}

/// Folds the branch below topic `id` away, or shows it again. Folded topics and their lines carry [`FOLDED`]
/// naming the topic that hides them, so a branch folded inside another one stays folded when the outer one opens.
pub fn set_collapsed(d: &mut Diagram, id: ElementId, collapsed: bool) {
    let links = parents(d);
    let below: Vec<ElementId> = subtree(&links, id).into_iter().skip(1).collect();
    let lines: Vec<ElementId> = d
        .elements
        .iter()
        .filter(|e| {
            e.line()
                .is_some_and(|l| l.b.element.is_some_and(|b| below.contains(&b)))
        })
        .map(|e| e.id)
        .collect();
    let mark = id.0.to_string();
    for x in below.iter().chain(&lines) {
        let Some(e) = d.get_mut(*x) else { continue };
        if collapsed {
            e.extra.entry(FOLDED.into()).or_insert_with(|| mark.clone());
            continue;
        }
        if e.extra.get(FOLDED) == Some(&mark) {
            e.extra.remove(FOLDED);
        }
    }
    if let Some(e) = d.get_mut(id) {
        if collapsed && !below.is_empty() {
            e.extra.insert(COLLAPSED.into(), "1".into());
        } else {
            e.extra.remove(COLLAPSED);
        }
    }
}

/// Where the fold button of topic `id` sits: a small circle just past its side away from its parent, on the
/// branch. `None` for a central topic or a topic without children.
pub fn fold_badge(
    d: &Diagram,
    links: &HashMap<ElementId, ElementId>,
    id: ElementId,
) -> Option<Rect> {
    let p = *links.get(&id)?;
    if !links.values().any(|x| *x == id) {
        return None;
    }
    let (b, pb) = (d.get(id)?.bounds, d.get(p)?.bounds);
    let right = b.center().x >= pb.center().x;
    let x = [b.x - 10.0, b.right() + 10.0][right as usize];
    Some(Rect::new(x - 7.0, b.center().y - 7.0, 14.0, 14.0))
}

/// How many topics folding topic `id` hides.
pub fn folded_count(d: &Diagram, id: ElementId) -> usize {
    let mark = id.0.to_string();
    d.elements
        .iter()
        .filter(|e| is_topic(e) && e.extra.get(FOLDED) == Some(&mark))
        .count()
}

/// Colors each main branch of the mind maps in `d`: the topic that starts it keeps a border color it was given,
/// or takes the next of [`BRANCH_COLORS`], and every topic and line below it takes the same color.
pub fn paint_branches(d: &mut Diagram) {
    let links = parents(d);
    let roots: Vec<ElementId> = d
        .elements
        .iter()
        .filter(|e| is_topic(e) && !links.contains_key(&e.id))
        .map(|e| e.id)
        .collect();
    let mut color: HashMap<ElementId, Color> = HashMap::new();
    for r in roots {
        for (i, main) in children(d, &links, r).into_iter().enumerate() {
            let own = d.get(main).and_then(|e| e.style.border);
            let c = own.unwrap_or(BRANCH_COLORS[i % BRANCH_COLORS.len()]);
            color.extend(subtree(&links, main).into_iter().map(|t| (t, c)));
        }
    }
    for e in d.elements.iter_mut() {
        let target = e.line().map_or(Some(e.id), |l| l.b.element);
        if let Some(c) = target.and_then(|t| color.get(&t)) {
            e.style.border = Some(*c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> (Diagram, ElementId) {
        let mut d = Diagram::new(DiagramKind::MindMap, "t");
        let def = crate::shapes::def("mind_root").unwrap();
        let root = create_shape(&mut d, def, Point::new(0.0, 0.0));
        (d, root)
    }

    #[test]
    fn main_topics_alternate_sides_and_children_follow_their_parent() {
        let (mut d, root) = map();
        let a = add_topic(&mut d, root).unwrap();
        let b = add_topic(&mut d, root).unwrap();
        let x = |d: &Diagram, id| d.get(id).unwrap().bounds.center().x;
        assert!(x(&d, a) > 0.0 && x(&d, b) < 0.0, "first right, then left");
        let b1 = add_topic(&mut d, b).unwrap();
        assert!(x(&d, b1) < x(&d, b));
        let links = parents(&d);
        assert_eq!(links[&b1], b);
        assert_eq!(root_of(&links, b1), root);
        assert!(d
            .elements
            .iter()
            .filter_map(|e| e.line())
            .all(|l| !l.b.arrow));
    }

    #[test]
    fn folding_hides_a_branch_and_keeps_inner_folds() {
        let (mut d, root) = map();
        let a = add_topic(&mut d, root).unwrap();
        let a1 = add_topic(&mut d, a).unwrap();
        let a11 = add_topic(&mut d, a1).unwrap();
        set_collapsed(&mut d, a1, true);
        set_collapsed(&mut d, a, true);
        assert_eq!(folded_count(&d, a), 1);
        assert!(!d.shown(d.get(a11).unwrap()));
        set_collapsed(&mut d, a, false);
        assert!(d.shown(d.get(a1).unwrap()));
        assert!(!d.shown(d.get(a11).unwrap()), "the inner fold stays");
        assert!(d.get(a).unwrap().extra.get(COLLAPSED).is_none());
    }

    #[test]
    fn each_main_branch_gets_its_own_color() {
        let (mut d, root) = map();
        let a = add_topic(&mut d, root).unwrap();
        let a1 = add_topic(&mut d, a).unwrap();
        let b = add_topic(&mut d, root).unwrap();
        paint_branches(&mut d);
        let border = |id| d.get(id).unwrap().style.border;
        assert_eq!(border(a), border(a1));
        assert_ne!(border(a), border(b));
        assert_eq!(border(root), None);
    }
}
