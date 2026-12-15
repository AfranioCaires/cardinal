//! A uniform grid over the drawn geometry of a diagram, so that hit testing and the other pointer lookups visit only
//! the elements near the pointer instead of every element.

use super::hit::resolve;
use super::*;
use crate::geom::{Point, Rect};
use crate::model::*;
use std::borrow::Cow;

/// Slack added around every indexed box, for outlines that reach a unit past their bounds.
const MARGIN: f32 = 2.0;
/// Boxes that cover more cells than this are kept in a short list that every query scans instead.
const MOST_CELLS: usize = 36;
/// Smallest side of a cell, in diagram units.
const LEAST_CELL: f32 = 16.0;

/// Everything a hit test needs from one revision of a diagram: where each element can be hit, the routes of its lines
/// and the boxes of its cardinality labels.
///
/// Built once per revision with [`HitIndex::build`] and valid only for the diagram it was built from; [`matches`]
/// catches a different element count, but an edit that keeps the count must be followed by a new build.
///
/// [`matches`]: HitIndex::matches
#[derive(Debug)]
pub struct HitIndex {
    count: usize,
    boxes: Vec<Rect>,
    routes: Vec<Option<Box<[Point]>>>,
    labels: Vec<Option<Rect>>,
    origin: Point,
    cell: f32,
    columns: usize,
    rows: usize,
    cells: Vec<Vec<u32>>,
    large: Vec<u32>,
}

impl HitIndex {
    /// Measures every element of `diagram` and files it under the cells it touches.
    pub fn build(diagram: &Diagram) -> HitIndex {
        let count = diagram.elements.len();
        let mut boxes = Vec::with_capacity(count);
        let mut routes = Vec::with_capacity(count);
        let mut labels = Vec::with_capacity(count);
        crate::route::with_routes(diagram, || {
            for element in &diagram.elements {
                let (area, route, label) = measure(diagram, element);
                boxes.push(area.inflate(MARGIN));
                routes.push(route);
                labels.push(label);
            }
        });
        let finite: Vec<&Rect> = boxes.iter().filter(|b| is_finite(b)).collect();
        let (mut low, mut high) = (Point::new(0.0, 0.0), Point::new(0.0, 0.0));
        if let Some(first) = finite.first() {
            low = Point::new(first.x, first.y);
            high = Point::new(first.right(), first.bottom());
        }
        for b in &finite {
            low = Point::new(low.x.min(b.x), low.y.min(b.y));
            high = Point::new(high.x.max(b.right()), high.y.max(b.bottom()));
        }
        let mut sides: Vec<f32> = finite.iter().map(|b| b.w.max(b.h)).collect();
        sides.sort_by(f32::total_cmp);
        let typical = sides.get(sides.len() / 2).copied().unwrap_or(0.0);
        let mut cell = typical.max(LEAST_CELL);
        let budget = count.saturating_mul(4).saturating_add(64);
        let (mut columns, mut rows);
        loop {
            columns = cells_along(high.x - low.x, cell);
            rows = cells_along(high.y - low.y, cell);
            if columns.saturating_mul(rows) <= budget {
                break;
            }
            cell *= 1.5;
        }
        let mut index = HitIndex {
            count,
            boxes,
            routes,
            labels,
            origin: low,
            cell,
            columns,
            rows,
            cells: vec![Vec::new(); columns * rows],
            large: Vec::new(),
        };
        for at in 0..count {
            let Some(area) = index.boxes.get(at).copied() else {
                continue;
            };
            let Some(((first_column, first_row), (last_column, last_row))) = index.span(&area)
            else {
                index.large.push(at as u32);
                continue;
            };
            let covered = (last_column - first_column + 1) * (last_row - first_row + 1);
            if covered > MOST_CELLS {
                index.large.push(at as u32);
                continue;
            }
            for row in first_row..=last_row {
                for column in first_column..=last_column {
                    if let Some(cell) = index.cells.get_mut(row * index.columns + column) {
                        cell.push(at as u32);
                    }
                }
            }
        }
        index
    }

    /// Whether the index was built from a diagram with as many elements as `diagram` has.
    pub fn matches(&self, diagram: &Diagram) -> bool {
        self.count == diagram.elements.len()
    }

    /// The cells `area` touches as ((first column, first row), (last column, last row)), or `None` when `area` is not
    /// finite or lies outside the grid.
    fn span(&self, area: &Rect) -> Option<((usize, usize), (usize, usize))> {
        if !is_finite(area) {
            return None;
        }
        let along = |value: f32, origin: f32, cells: usize| {
            let at = ((value - origin) / self.cell).floor();
            (at >= 0.0).then(|| (at as usize).min(cells.saturating_sub(1)))
        };
        let reaches = |value: f32, origin: f32| (value - origin) / self.cell >= 0.0;
        if !reaches(area.right(), self.origin.x) || !reaches(area.bottom(), self.origin.y) {
            return None;
        }
        let first_column = along(area.x, self.origin.x, self.columns).unwrap_or(0);
        let first_row = along(area.y, self.origin.y, self.rows).unwrap_or(0);
        let last_column = along(area.right(), self.origin.x, self.columns)?;
        let last_row = along(area.bottom(), self.origin.y, self.rows)?;
        Some(((first_column, first_row), (last_column, last_row)))
    }

    /// Positions in the diagram, in paint order, of the elements whose box lies within `reach` of `point`. Also
    /// returns elements slightly farther, so callers still apply their exact test.
    pub fn near(&self, point: Point, reach: f32) -> Vec<usize> {
        let area = Rect::new(point.x - reach, point.y - reach, 2.0 * reach, 2.0 * reach);
        let mut found: Vec<u32> = self.large.clone();
        if let Some(((first_column, first_row), (last_column, last_row))) = self.span(&area) {
            for row in first_row..=last_row {
                for column in first_column..=last_column {
                    if let Some(cell) = self.cells.get(row * self.columns + column) {
                        found.extend_from_slice(cell);
                    }
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
            .into_iter()
            .map(|at| at as usize)
            .filter(|&at| {
                self.boxes.get(at).is_some_and(|b| {
                    b.x <= area.right()
                        && area.x <= b.right()
                        && b.y <= area.bottom()
                        && area.y <= b.bottom()
                })
            })
            .collect()
    }

    /// [`hit`] answered from the index: same element, same order, same tolerances.
    pub fn hit(&self, diagram: &Diagram, point: Point, tol: f32) -> Option<Hit> {
        if !self.matches(diagram) {
            return super::hit(diagram, point, tol);
        }
        self.lookup(diagram, point, tol, |e| diagram.pickable(e))
    }

    /// [`hit_any`] answered from the index.
    pub fn hit_any(&self, diagram: &Diagram, point: Point, tol: f32) -> Option<Hit> {
        if !self.matches(diagram) {
            return super::hit_any(diagram, point, tol);
        }
        self.lookup(diagram, point, tol, |e| diagram.shown(e))
    }

    fn lookup(
        &self,
        diagram: &Diagram,
        point: Point,
        tol: f32,
        pick: impl Fn(&Element) -> bool,
    ) -> Option<Hit> {
        let near = self.near(point, tol);
        let order = near
            .iter()
            .filter_map(|&at| diagram.elements.get(at).map(|e| (at, e)))
            .filter(|(_, e)| pick(e) && !matches!(e.kind, ElementKind::Group))
            .collect();
        let containers = near.iter().rev().filter_map(|&at| diagram.elements.get(at));
        resolve(
            diagram,
            point,
            tol,
            order,
            containers,
            |at, element| match self.routes.get(at) {
                Some(Some(route)) => Cow::Borrowed(&route[..]),
                _ => Cow::Owned(drawn_route(diagram, element)),
            },
            |at, element| {
                self.labels
                    .get(at)
                    .copied()
                    .flatten()
                    .unwrap_or_else(|| card_rect(diagram, element))
            },
        )
    }
}

/// Where `element` can be hit, with its drawn route when it is a line and its box when it is a cardinality label.
fn measure(diagram: &Diagram, element: &Element) -> (Rect, Option<Box<[Point]>>, Option<Rect>) {
    match &element.kind {
        ElementKind::Line(_) => {
            let route = drawn_route(diagram, element);
            let area = route
                .iter()
                .fold(None::<Rect>, |area, p| {
                    let here = Rect::new(p.x, p.y, 0.0, 0.0);
                    Some(area.map_or(here, |a| a.union(&here)))
                })
                .unwrap_or_else(|| Rect::new(element.bounds.x, element.bounds.y, 0.0, 0.0));
            (area, Some(route.into_boxed_slice()), None)
        }
        ElementKind::Cardinality(_) => {
            let label = card_rect(diagram, element);
            (label, None, Some(label))
        }
        _ => {
            let drawn = drawn_bounds(element);
            let area = drawn
                .union(&element.bounds)
                .union(&turned_box(drawn, turn(element)));
            (area, None, None)
        }
    }
}

fn is_finite(rect: &Rect) -> bool {
    [rect.x, rect.y, rect.w, rect.h]
        .iter()
        .all(|v| v.is_finite())
}

fn cells_along(length: f32, cell: f32) -> usize {
    ((length / cell).ceil() as usize).saturating_add(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small deterministic generator, so a failure repeats.
    struct Dice(u64);

    impl Dice {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }

        fn below(&mut self, limit: u64) -> u64 {
            self.next() % limit.max(1)
        }

        fn between(&mut self, low: f32, high: f32) -> f32 {
            low + (high - low) * (self.next() % 10_000) as f32 / 10_000.0
        }
    }

    fn random_diagram(seed: u64, kind: DiagramKind, count: usize) -> Diagram {
        let mut dice = Dice(seed);
        let mut diagram = Diagram::new(kind, "random");
        let hidden = diagram.add_layer("hidden", "base");
        let locked = diagram.add_layer("locked", "base");
        if let Some(layer) = diagram.layers.iter_mut().find(|l| l.id == hidden) {
            layer.hidden = true;
        }
        if let Some(layer) = diagram.layers.iter_mut().find(|l| l.id == locked) {
            layer.locked = true;
        }
        let layer_ids: Vec<LayerId> = diagram.layers.iter().map(|l| l.id).collect();
        let span = 40.0 * (count as f32).sqrt();
        let mut boxes = Vec::new();
        for _ in 0..count {
            let bounds = Rect::new(
                dice.between(0.0, span),
                dice.between(0.0, span),
                dice.between(4.0, 160.0),
                dice.between(4.0, 90.0),
            );
            let kind = match dice.below(11) {
                0 => ElementKind::Entity,
                1 => ElementKind::Relationship,
                2 => ElementKind::Attribute(Attribute::default()),
                3 => ElementKind::Specialization(Specialization::default()),
                4 => ElementKind::Text,
                5 => ElementKind::Group,
                6 => ElementKind::Table(Table {
                    fields: vec![Field::default(); dice.below(6) as usize],
                    ..Table::default()
                }),
                7 => ElementKind::Legend { items: Vec::new() },
                _ => ElementKind::Shape {
                    shape: ["free_rectangle", "diamond", "ellipse", "rounded"]
                        [dice.below(4) as usize]
                        .into(),
                },
            };
            let id = diagram.add(kind, bounds, "x");
            boxes.push(id);
            if let Some(element) = diagram.get_mut(id) {
                element.rotation = [0.0, 0.0, 30.0, 90.0][dice.below(4) as usize];
                element.locked = dice.below(10) == 0;
                element.container = dice.below(12) == 0;
                element.layer = layer_ids.get(dice.below(3) as usize).copied();
            }
        }
        let mut lines = Vec::new();
        for _ in 0..count / 2 {
            let from = boxes[dice.below(boxes.len() as u64) as usize];
            let to = boxes[dice.below(boxes.len() as u64) as usize];
            let free = dice.below(4) == 0;
            let id = diagram.add(
                ElementKind::Line(Line {
                    a: LineEnd {
                        element: (!free).then_some(from),
                        ..Default::default()
                    },
                    line_end: LineEnd {
                        element: (!free).then_some(to),
                        ..Default::default()
                    },
                    points: if free {
                        vec![
                            Point::new(dice.between(0.0, span), dice.between(0.0, span)),
                            Point::new(dice.between(0.0, span), dice.between(0.0, span)),
                        ]
                    } else {
                        Vec::new()
                    },
                    ..Line::default()
                }),
                Rect::default(),
                "",
            );
            lines.push(id);
            if let Some(element) = diagram.get_mut(id) {
                element.layer = layer_ids.get(dice.below(3) as usize).copied();
            }
        }
        for line in lines.iter().take(count / 6) {
            let id = diagram.add(
                ElementKind::Cardinality(CardLabel {
                    line: Some(*line),
                    manual: dice.below(2) == 0,
                    at_b: dice.below(2) == 0,
                    ..CardLabel::default()
                }),
                Rect::new(dice.between(0.0, span), dice.between(0.0, span), 20.0, 15.0),
                "",
            );
            if let Some(element) = diagram.get_mut(id) {
                element.layer = layer_ids.get(dice.below(3) as usize).copied();
            }
        }
        diagram
    }

    #[test]
    fn indexed_hits_match_the_full_scan_on_random_diagrams() {
        let kinds = [
            DiagramKind::Conceptual,
            DiagramKind::Logical,
            DiagramKind::Flowchart,
        ];
        for (round, kind) in kinds.into_iter().enumerate() {
            for (seed, count) in [(1u64, 6usize), (7, 40), (99, 150), (2026, 400)] {
                let diagram = random_diagram(seed + round as u64, kind, count);
                let index = HitIndex::build(&diagram);
                let span = 40.0 * (count as f32).sqrt();
                let mut dice = Dice(seed ^ 0x5eed);
                for _ in 0..600 {
                    let point = Point::new(
                        dice.between(-20.0, span + 160.0),
                        dice.between(-20.0, span + 90.0),
                    );
                    let tol = [0.5, 4.0, 30.0][dice.below(3) as usize];
                    assert_eq!(
                        index.hit(&diagram, point, tol),
                        hit(&diagram, point, tol),
                        "hit {kind:?} seed {seed} at {point:?} tol {tol}"
                    );
                    assert_eq!(
                        index.hit_any(&diagram, point, tol),
                        hit_any(&diagram, point, tol),
                        "hit_any {kind:?} seed {seed} at {point:?} tol {tol}"
                    );
                }
            }
        }
    }

    #[test]
    fn near_returns_every_element_whose_drawn_bounds_are_within_reach() {
        let diagram = random_diagram(5, DiagramKind::Flowchart, 200);
        let index = HitIndex::build(&diagram);
        let mut dice = Dice(11);
        for _ in 0..300 {
            let point = Point::new(dice.between(0.0, 600.0), dice.between(0.0, 600.0));
            let reach = dice.between(1.0, 60.0);
            let found = index.near(point, reach);
            let shapes = diagram.elements.iter().enumerate().filter(|(_, e)| {
                !matches!(e.kind, ElementKind::Line(_) | ElementKind::Cardinality(_))
            });
            for (at, element) in shapes {
                let overlaps = drawn_bounds(element).inflate(reach).contains(point);
                assert!(
                    !overlaps || found.contains(&at),
                    "element {at} within {reach} of {point:?} was left out"
                );
            }
            assert!(found.windows(2).all(|pair| pair[0] < pair[1]));
        }
    }

    #[test]
    fn an_empty_diagram_has_nothing_to_hit() {
        let diagram = Diagram::new(DiagramKind::Flowchart, "empty");
        let index = HitIndex::build(&diagram);
        assert_eq!(index.hit(&diagram, Point::new(5.0, 5.0), 4.0), None);
        assert!(index.near(Point::new(5.0, 5.0), 4.0).is_empty());
    }

    #[test]
    fn an_index_of_another_element_count_falls_back_to_the_full_scan() {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "grows");
        let index = HitIndex::build(&diagram);
        let id = diagram.add(
            ElementKind::Shape {
                shape: "free_rectangle".into(),
            },
            Rect::new(0.0, 0.0, 50.0, 50.0),
            "",
        );
        assert!(!index.matches(&diagram));
        assert_eq!(
            index.hit(&diagram, Point::new(25.0, 25.0), 4.0),
            Some(Hit::Element(id))
        );
    }
}
