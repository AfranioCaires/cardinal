//! BPMN pools laid out as the notation draws them: lanes stacked across each pool, and flow objects in columns along
//! the sequence flow, one past the furthest object flowing into each. Text imports and [`crate::arrange`] share it.

use std::collections::{HashMap, HashSet};

use cardinal_core::bpmn::part_of;
use cardinal_core::extra::{flow_direction, FlowDirection};
use cardinal_core::shapes::Bpmn;
use cardinal_core::{Diagram, ElementId, ElementKind, Point, Rect};

/// Width of a column of flow objects.
const COLUMN: f32 = 170.0;
/// Height of a row of flow objects in a lane.
const ROW: f32 = 110.0;
/// Width of the title band on the left of a pool or a lane.
const BAND: f32 = 30.0;
/// Space between pools.
const GAP: f32 = 40.0;
/// Length of one letter of a pool's or lane's title, written down its band one letter under the other.
const TITLE_LETTER: f32 = 13.0;
/// Room above and below such a title.
const TITLE_ROOM: f32 = 24.0;

/// A pool or a lane, and the flow objects it holds directly. The top level is an area without an element.
#[derive(Debug, Default)]
pub struct Area {
    pub id: Option<ElementId>,
    pub lanes: Vec<Area>,
    pub objects: Vec<ElementId>,
}

impl Area {
    fn all_objects(&self, out: &mut Vec<ElementId>) {
        out.extend(&self.objects);
        for lane in &self.lanes {
            lane.all_objects(out);
        }
    }
}

/// Lays out the pools of `top` stacked from `origin`, then the flow objects outside every pool below them, in columns
/// along `pairs`: right to left when `direction` is left, left to right otherwise, since lanes drawn across can only
/// show a flow along them. Every line is reset to a straight segment for the router.
pub fn lay_out(
    diagram: &mut Diagram,
    top: &Area,
    pairs: &[(ElementId, ElementId)],
    direction: FlowDirection,
    origin: Point,
) {
    let mut objects = Vec::new();
    top.all_objects(&mut objects);
    let data: HashSet<ElementId> = objects
        .iter()
        .copied()
        .filter(|id| diagram.get(*id).and_then(part_of) == Some(Bpmn::DataObject))
        .collect();
    let flow: Vec<ElementId> = objects
        .iter()
        .copied()
        .filter(|id| !data.contains(id))
        .collect();
    let steps: Vec<(ElementId, ElementId)> = pairs
        .iter()
        .copied()
        .filter(|(from, to)| !data.contains(from) && !data.contains(to))
        .collect();
    let mut column = columns(&flow, &steps);
    // A branch that ends at once (an end event after a gateway) goes under the step it leaves, as BPMN is drawn by
    // hand, instead of taking the next column where the branch that goes on runs past it.
    for &id in &flow {
        if steps.iter().any(|(from, _)| *from == id) {
            continue;
        }
        let mut before = steps
            .iter()
            .filter(|(_, to)| *to == id)
            .map(|(from, _)| *from);
        let (Some(from), None) = (before.next(), before.next()) else {
            continue;
        };
        if steps.iter().filter(|(source, _)| *source == from).count() < 2 {
            continue;
        }
        if let Some(at) = column.get(&from).copied() {
            column.insert(id, at);
        }
    }
    for &id in &data {
        let partner = pairs
            .iter()
            .find_map(|&(from, to)| match (from == id, to == id) {
                (true, _) => Some(to),
                (_, true) => Some(from),
                _ => None,
            });
        let at = partner.and_then(|p| column.get(&p).copied()).unwrap_or(0);
        column.insert(id, at);
    }
    let count = column.values().copied().max().unwrap_or(0) + 1;
    if direction == FlowDirection::Left {
        for at in column.values_mut() {
            *at = count - 1 - *at;
        }
    }
    let width = 3.0 * BAND + count as f32 * COLUMN;
    let mut y = origin.y;
    for area in &top.lanes {
        y += pool(diagram, area, &column, &data, (origin.x, y), width) + GAP;
    }
    if !top.objects.is_empty() {
        band(diagram, top, &column, &data, (origin.x + 2.0 * BAND, y));
    }
    crate::layered::straighten(diagram, |_, _| true);
}

/// Organizes a BPMN diagram: its pools, the lanes each holds and the flow objects in them, from the top-left corner
/// its drawing had.
pub(crate) fn layout_bpmn(diagram: &mut Diagram) {
    let part = |id: ElementId| diagram.get(id).and_then(part_of);
    let nodes: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| crate::is_node(e) && !matches!(e.kind, ElementKind::Legend { .. }))
        .map(|e| e.id)
        .collect();
    let Some(start) = nodes
        .iter()
        .filter_map(|id| diagram.get(*id).map(|e| e.bounds))
        .reduce(|a, b| a.union(&b))
    else {
        return;
    };
    let owner = |id: ElementId| diagram.get(id).and_then(|e| e.owner);
    let mut top = Area::default();
    for &pool in nodes.iter().filter(|id| part(**id) == Some(Bpmn::Pool)) {
        let mut area = Area {
            id: Some(pool),
            ..Area::default()
        };
        for &lane in nodes
            .iter()
            .filter(|id| part(**id) == Some(Bpmn::Lane) && owner(**id) == Some(pool))
        {
            area.lanes.push(Area {
                id: Some(lane),
                ..Area::default()
            });
        }
        top.lanes.push(area);
    }
    let containers: Vec<ElementId> = top
        .lanes
        .iter()
        .flat_map(|pool| {
            pool.id
                .into_iter()
                .chain(pool.lanes.iter().filter_map(|l| l.id))
        })
        .collect();
    for &id in nodes.iter().filter(|id| !containers.contains(id)) {
        let held = diagram
            .owner_path(id)
            .into_iter()
            .skip(1)
            .find(|o| containers.contains(o));
        let area = top.lanes.iter_mut().find_map(|pool| {
            if pool.id == held && held.is_some() {
                return Some(pool);
            }
            pool.lanes
                .iter_mut()
                .find(|lane| lane.id == held && held.is_some())
        });
        match area {
            Some(area) => area.objects.push(id),
            None => top.objects.push(id),
        }
    }
    let pairs: Vec<(ElementId, ElementId)> = diagram
        .elements
        .iter()
        .filter_map(|e| {
            let line = e.line()?;
            Some((line.a.element?, line.line_end.element?))
        })
        .collect();
    let direction = match flow_direction(&diagram.extra) {
        Some(FlowDirection::Left) => FlowDirection::Left,
        _ => FlowDirection::Right,
    };
    lay_out(
        diagram,
        &top,
        &pairs,
        direction,
        Point::new(start.x, start.y),
    );
    let legends: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Legend { .. }))
        .map(|e| e.id)
        .collect();
    for legend in legends {
        cardinal_core::edit::arrange_legend(diagram, legend);
    }
}

fn visit(
    id: ElementId,
    pairs: &[(ElementId, ElementId)],
    done: &mut HashMap<ElementId, bool>,
    forward: &mut Vec<(ElementId, ElementId)>,
) {
    done.insert(id, false);
    for &(from, to) in pairs.iter().filter(|(from, _)| *from == id) {
        match done.get(&to) {
            Some(false) => {}
            Some(true) => forward.push((from, to)),
            None => {
                forward.push((from, to));
                visit(to, pairs, done, forward);
            }
        }
    }
    done.insert(id, true);
}

/// The column of every flow object: one past the furthest object flowing into it, the connections that loop back
/// left out.
fn columns(objects: &[ElementId], pairs: &[(ElementId, ElementId)]) -> HashMap<ElementId, usize> {
    let mut done = HashMap::new();
    let mut forward = Vec::new();
    let sources = objects
        .iter()
        .filter(|id| !pairs.iter().any(|(_, to)| to == *id));
    for &id in sources.chain(objects.iter()) {
        if !done.contains_key(&id) {
            visit(id, pairs, &mut done, &mut forward);
        }
    }
    let mut column: HashMap<ElementId, usize> = objects.iter().map(|id| (*id, 0)).collect();
    for _ in 0..objects.len() {
        let mut changed = false;
        for (from, to) in &forward {
            let next = column.get(from).map_or(0, |c| c + 1).min(objects.len());
            if column.get(to).is_some_and(|c| *c < next) {
                column.insert(*to, next);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    column
}

/// Lays the flow objects of `area` out in one band from `(x, y)`, in their columns, each `data` object under the
/// steps of its column; returns its height.
fn band(
    diagram: &mut Diagram,
    area: &Area,
    column: &HashMap<ElementId, usize>,
    data: &HashSet<ElementId>,
    (x, y): (f32, f32),
) -> f32 {
    let mut rows: HashMap<usize, usize> = HashMap::new();
    let (steps, records): (Vec<&ElementId>, Vec<&ElementId>) =
        area.objects.iter().partition(|id| !data.contains(id));
    for id in steps.into_iter().chain(records) {
        let at = column.get(id).copied().unwrap_or(0);
        let row = rows.entry(at).or_default();
        if let Some(element) = diagram.get_mut(*id) {
            let (w, h) = (element.bounds.w, element.bounds.h);
            element.bounds = Rect::new(
                x + at as f32 * COLUMN + (COLUMN - w) / 2.0,
                y + *row as f32 * ROW + (ROW - h) / 2.0,
                w,
                h,
            );
        }
        *row += 1;
    }
    rows.values().copied().max().unwrap_or(1).max(1) as f32 * ROW
}

/// Lays a pool out at `(x, y)`, `width` wide: its lanes stacked, then the objects it holds outside lanes. Returns
/// its height.
fn pool(
    diagram: &mut Diagram,
    area: &Area,
    column: &HashMap<ElementId, usize>,
    data: &HashSet<ElementId>,
    (x, y): (f32, f32),
    width: f32,
) -> f32 {
    let mut height = 0.0;
    for lane in &area.lanes {
        let h = band(diagram, lane, column, data, (x + 2.0 * BAND, y + height))
            .max(title_length(diagram, lane.id));
        if let Some(element) = lane.id.and_then(|id| diagram.get_mut(id)) {
            element.bounds = Rect::new(x + BAND, y + height, width - BAND, h);
        }
        height += h;
    }
    if !area.objects.is_empty() || area.lanes.is_empty() {
        height += band(diagram, area, column, data, (x + BAND, y + height));
    }
    let height = height.max(title_length(diagram, area.id));
    if let Some(element) = area.id.and_then(|id| diagram.get_mut(id)) {
        element.bounds = Rect::new(x, y, width, height);
    }
    height
}

/// How long the title of pool or lane `id` runs down its band, with room at both ends.
fn title_length(diagram: &Diagram, id: Option<ElementId>) -> f32 {
    let letters = id
        .and_then(|id| diagram.get(id))
        .map_or(0, |e| e.text.chars().filter(|c| !c.is_whitespace()).count());
    letters as f32 * TITLE_LETTER + 2.0 * TITLE_ROOM
}
