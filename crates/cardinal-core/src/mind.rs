use std::collections::HashMap;

use cardinal_i18n::tr;

use crate::edit::{connect_shapes, create_shape};
use crate::extra::FOLDED;
use crate::geom::{Color, Point, Rect};
use crate::model::*;

/// Branch colors of a mind map, one per main branch in turn: saturated enough to tell apart, dark enough for
/// lines on a light canvas and light enough on a dark one.
pub const BRANCH_COLORS: [Color; 8] = [
    Color(0xe0, 0x31, 0x31, 255),
    Color(0x19, 0x71, 0xc2, 255),
    Color(0x2f, 0x9e, 0x44, 255),
    Color(0xb2, 0x6a, 0x00, 255),
    Color(0x91, 0x3d, 0x88, 255),
    Color(0x0c, 0x85, 0x99, 255),
    Color(0xc2, 0x25, 0x5c, 255),
    Color(0x66, 0x8f, 0x00, 255),
];

/// Whether `element` is a topic of a mind map, central or not.
pub fn is_topic(element: &Element) -> bool {
    element
        .shape_def()
        .is_some_and(|d| d.kind == DiagramKind::MindMap)
}

/// The parent of every topic of `diagram`, following its lines from parent (end `a`) to child (end `b`). A topic keeps
/// the first parent found; lines that would close a cycle are ignored.
pub fn parents(diagram: &Diagram) -> HashMap<ElementId, ElementId> {
    let mut parent: HashMap<ElementId, ElementId> = HashMap::new();
    for line in diagram.elements.iter().filter_map(|e| e.line()) {
        let (Some(from), Some(to)) = (line.a.element, line.line_end.element) else {
            continue;
        };
        let topics = [from, to]
            .iter()
            .all(|id| diagram.get(*id).is_some_and(is_topic));
        if topics && from != to && !parent.contains_key(&to) && !descends(&parent, from, to) {
            parent.insert(to, from);
        }
    }
    parent
}

/// Whether `topic` is `ancestor` or sits below it under `parent`.
fn descends(parent: &HashMap<ElementId, ElementId>, topic: ElementId, ancestor: ElementId) -> bool {
    let mut at = Some(topic);
    while let Some(current) = at {
        if current == ancestor {
            return true;
        }
        at = parent.get(&current).copied();
    }
    false
}

/// The children of `id` under `parent`, top to bottom as they are drawn now.
pub fn children(
    diagram: &Diagram,
    parent: &HashMap<ElementId, ElementId>,
    id: ElementId,
) -> Vec<ElementId> {
    let mut kids: Vec<ElementId> = parent
        .iter()
        .filter(|(_, p)| **p == id)
        .map(|(c, _)| *c)
        .collect();
    let y = |c: &ElementId| diagram.get(*c).map_or(0.0, |e| e.bounds.center().y);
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
    while let Some(element_id) = parent.get(&at) {
        at = *element_id;
    }
    at
}

/// Adds an empty topic under `parent` and links it, and returns the topic. Below the central topic it goes on the
/// side with fewer topics, right on a tie; deeper down it goes on its parent's side, under the last child. The
/// caller lays the map out again.
pub fn add_topic(diagram: &mut Diagram, parent: ElementId) -> Result<ElementId, String> {
    let links = parents(diagram);
    let rect = diagram
        .get(parent)
        .filter(|e| is_topic(e))
        .map(|e| e.bounds)
        .ok_or(tr!("core.link.missing_element"))?;
    let root = root_of(&links, parent);
    let rc = diagram
        .get(root)
        .map_or(rect.center(), |e| e.bounds.center());
    let right = [
        rect.center().x >= rc.x,
        lighter_side_is_right(diagram, &links, root),
    ][(root == parent) as usize];
    let below = children(diagram, &links, parent)
        .last()
        .and_then(|c| diagram.get(*c))
        .map_or(rect.center().y, |e| e.bounds.bottom() + 20.0);
    let def = crate::shapes::def("mind_topic").ok_or(tr!("core.link.missing_element"))?;
    let dx = rect.w / 2.0 + 80.0 + def.size.0 / 2.0;
    let at = Point::new(rect.center().x + [-dx, dx][right as usize], below);
    let id = create_shape(diagram, def, at);
    if let Some(element) = diagram.get_mut(id) {
        element.set_text(String::new());
    }
    connect_shapes(diagram, parent, id)?;
    Ok(id)
}

/// Whether the right side of central topic `root` has no more topics than the left.
fn lighter_side_is_right(
    diagram: &Diagram,
    links: &HashMap<ElementId, ElementId>,
    root: ElementId,
) -> bool {
    let rc = diagram.get(root).map_or(0.0, |e| e.bounds.center().x);
    let mut count = [0usize; 2];
    for child in children(diagram, links, root) {
        let on_right = diagram
            .get(child)
            .is_some_and(|e| e.bounds.center().x >= rc);
        count[on_right as usize] += subtree(links, child).len();
    }
    count[1] <= count[0]
}

/// Folds the branch below topic `id` away, or shows it again. Folded topics and their lines carry [`FOLDED`]
/// naming the topic that hides them, so a branch folded inside another one stays folded when the outer one opens.
pub fn set_collapsed(diagram: &mut Diagram, id: ElementId, collapsed: bool) {
    let links = parents(diagram);
    let below: Vec<ElementId> = subtree(&links, id).into_iter().skip(1).collect();
    let lines: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| {
            e.line()
                .is_some_and(|l| l.line_end.element.is_some_and(|b| below.contains(&b)))
        })
        .map(|e| e.id)
        .collect();
    let mark = id.0.to_string();
    for hidden in below.iter().chain(&lines) {
        let Some(element) = diagram.get_mut(*hidden) else {
            continue;
        };
        if collapsed {
            element
                .extra
                .entry(FOLDED.into())
                .or_insert_with(|| mark.clone());
            continue;
        }
        if element.extra.get(FOLDED) == Some(&mark) {
            element.extra.remove(FOLDED);
        }
    }
    if let Some(element) = diagram.get_mut(id) {
        crate::extra::set_collapsed(&mut element.extra, collapsed && !below.is_empty());
    }
}

/// Where the fold button of topic `id` sits: a small circle just past its side away from its parent, on the
/// branch. `None` for a central topic or a topic without children.
pub fn fold_badge(
    diagram: &Diagram,
    links: &HashMap<ElementId, ElementId>,
    id: ElementId,
) -> Option<Rect> {
    let element_id = *links.get(&id)?;
    if !links.values().any(|x| *x == id) {
        return None;
    }
    let (bounds, pb) = (diagram.get(id)?.bounds, diagram.get(element_id)?.bounds);
    let right = bounds.center().x >= pb.center().x;
    let x = [bounds.x - 10.0, bounds.right() + 10.0][right as usize];
    Some(Rect::new(x - 7.0, bounds.center().y - 7.0, 14.0, 14.0))
}

/// How many topics folding topic `id` hides.
pub fn folded_count(diagram: &Diagram, id: ElementId) -> usize {
    let mark = id.0.to_string();
    diagram
        .elements
        .iter()
        .filter(|e| is_topic(e) && e.extra.get(FOLDED) == Some(&mark))
        .count()
}

/// Colors each main branch of the mind maps in `diagram`: the topic that starts it keeps a border color it was given,
/// or takes the next of [`BRANCH_COLORS`], and every topic and line below it takes the same color.
pub fn paint_branches(diagram: &mut Diagram) {
    let links = parents(diagram);
    let roots: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| is_topic(e) && !links.contains_key(&e.id))
        .map(|e| e.id)
        .collect();
    let mut color: HashMap<ElementId, Color> = HashMap::new();
    for root in roots {
        for (i, main) in children(diagram, &links, root).into_iter().enumerate() {
            let own = diagram.get(main).and_then(|e| e.style.border);
            let branch_color = own.unwrap_or(BRANCH_COLORS[i % BRANCH_COLORS.len()]);
            color.extend(subtree(&links, main).into_iter().map(|t| (t, branch_color)));
        }
    }
    for element in diagram.elements.iter_mut() {
        let target = element
            .line()
            .map_or(Some(element.id), |l| l.line_end.element);
        if let Some(branch_color) = target.and_then(|t| color.get(&t)) {
            element.style.border = Some(*branch_color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> (Diagram, ElementId) {
        let mut diagram = Diagram::new(DiagramKind::MindMap, "t");
        let def = crate::shapes::def("mind_root").unwrap();
        let root = create_shape(&mut diagram, def, Point::new(0.0, 0.0));
        (diagram, root)
    }

    #[test]
    fn main_topics_alternate_sides_and_children_follow_their_parent() {
        let (mut diagram, root) = map();
        let right = add_topic(&mut diagram, root).unwrap();
        let left = add_topic(&mut diagram, root).unwrap();
        let center_x = |d: &Diagram, id| d.get(id).unwrap().bounds.center().x;
        assert!(
            center_x(&diagram, right) > 0.0 && center_x(&diagram, left) < 0.0,
            "first right, then left"
        );
        let b1 = add_topic(&mut diagram, left).unwrap();
        assert!(center_x(&diagram, b1) < center_x(&diagram, left));
        let links = parents(&diagram);
        assert_eq!(links[&b1], left);
        assert_eq!(root_of(&links, b1), root);
        assert!(diagram
            .elements
            .iter()
            .filter_map(|e| e.line())
            .all(|l| !l.line_end.arrow));
    }

    #[test]
    fn folding_hides_a_branch_and_keeps_inner_folds() {
        let (mut diagram, root) = map();
        let element_id = add_topic(&mut diagram, root).unwrap();
        let a1 = add_topic(&mut diagram, element_id).unwrap();
        let a11 = add_topic(&mut diagram, a1).unwrap();
        set_collapsed(&mut diagram, a1, true);
        set_collapsed(&mut diagram, element_id, true);
        assert_eq!(folded_count(&diagram, element_id), 1);
        assert!(!diagram.shown(diagram.get(a11).unwrap()));
        set_collapsed(&mut diagram, element_id, false);
        assert!(diagram.shown(diagram.get(a1).unwrap()));
        assert!(
            !diagram.shown(diagram.get(a11).unwrap()),
            "the inner fold stays"
        );
        assert!(!diagram
            .get(element_id)
            .unwrap()
            .extra
            .contains_key(crate::extra::COLLAPSED));
    }

    #[test]
    fn each_main_branch_gets_its_own_color() {
        let (mut diagram, root) = map();
        let first = add_topic(&mut diagram, root).unwrap();
        let a1 = add_topic(&mut diagram, first).unwrap();
        let second = add_topic(&mut diagram, root).unwrap();
        paint_branches(&mut diagram);
        let border = |id| diagram.get(id).unwrap().style.border;
        assert_eq!(border(first), border(a1));
        assert_ne!(border(first), border(second));
        assert_eq!(border(root), None);
    }

    #[test]
    fn every_branch_color_stands_out_on_a_light_canvas() {
        let canvas = Color(0xfa, 0xfa, 0xfa, 255);
        for color in BRANCH_COLORS {
            assert!(
                crate::palette::contrast_ratio(color, canvas) >= 3.0,
                "{color:?}"
            );
        }
    }
}
