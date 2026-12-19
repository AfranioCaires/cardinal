use std::cell::RefCell;
use std::collections::HashMap;

use cardinal_core::shapes::Glyph;
use cardinal_core::{DiagramKind, Point, Rect};
use gpui::{
    canvas, point, px, Bounds, IntoElement, PaintedPath, PathBuilder, Pixels, Rgba, Styled, Window,
};

use crate::render::glyphs;

/// Width and height of the box the sketches are drawn in, scaled to fit the card.
const W: f32 = 120.0;
const H: f32 = 70.0;

/// One stroke of a template sketch.
enum Mark {
    Shape(Glyph, Rect),
    Line(Vec<Point>),
    Dashed(Vec<Point>),
}

fn shape(glyph: Glyph, x: f32, y: f32, w: f32, h: f32) -> Mark {
    Mark::Shape(glyph, Rect::new(x, y, w, h))
}

fn line(pts: &[(f32, f32)]) -> Mark {
    Mark::Line(pts.iter().map(|&(x, y)| Point::new(x, y)).collect())
}

fn dashed(pts: &[(f32, f32)]) -> Mark {
    Mark::Dashed(pts.iter().map(|&(x, y)| Point::new(x, y)).collect())
}

/// A tiny drawing of what a new diagram of `kind` typically looks like.
fn sketch(kind: DiagramKind) -> Vec<Mark> {
    use Glyph::*;
    match kind {
        DiagramKind::Conceptual => vec![
            shape(Rect, 4.0, 24.0, 34.0, 22.0),
            shape(Diamond, 44.0, 20.0, 32.0, 30.0),
            shape(Rect, 82.0, 24.0, 34.0, 22.0),
            line(&[(38.0, 35.0), (44.0, 35.0)]),
            line(&[(76.0, 35.0), (82.0, 35.0)]),
            shape(Ellipse, 12.0, 4.0, 18.0, 10.0),
            line(&[(21.0, 14.0), (21.0, 24.0)]),
        ],
        DiagramKind::Logical => vec![
            shape(Rect, 8.0, 8.0, 40.0, 54.0),
            line(&[(8.0, 20.0), (48.0, 20.0)]),
            shape(Rect, 72.0, 8.0, 40.0, 40.0),
            line(&[(72.0, 20.0), (112.0, 20.0)]),
            line(&[(48.0, 32.0), (72.0, 32.0)]),
        ],
        DiagramKind::Document => vec![
            shape(Rect, 6.0, 6.0, 46.0, 58.0),
            line(&[(6.0, 16.0), (52.0, 16.0)]),
            line(&[(12.0, 26.0), (40.0, 26.0)]),
            line(&[(18.0, 36.0), (46.0, 36.0)]),
            line(&[(18.0, 46.0), (46.0, 46.0)]),
            line(&[(12.0, 36.0), (12.0, 52.0)]),
            shape(Rect, 74.0, 14.0, 40.0, 34.0),
            line(&[(74.0, 24.0), (114.0, 24.0)]),
            dashed(&[(52.0, 26.0), (74.0, 30.0)]),
        ],
        DiagramKind::Flowchart => vec![
            shape(Stadium, 44.0, 2.0, 32.0, 12.0),
            shape(Rect, 42.0, 22.0, 36.0, 14.0),
            shape(Diamond, 46.0, 42.0, 28.0, 22.0),
            shape(Rect, 92.0, 46.0, 24.0, 14.0),
            line(&[(60.0, 14.0), (60.0, 22.0)]),
            line(&[(60.0, 36.0), (60.0, 42.0)]),
            line(&[(74.0, 53.0), (92.0, 53.0)]),
        ],
        DiagramKind::Activity => vec![
            shape(Dot, 6.0, 30.0, 10.0, 10.0),
            shape(Rounded, 26.0, 24.0, 30.0, 22.0),
            shape(Bar, 64.0, 16.0, 4.0, 38.0),
            shape(Rounded, 78.0, 10.0, 28.0, 16.0),
            shape(Rounded, 78.0, 44.0, 28.0, 16.0),
            line(&[(16.0, 35.0), (26.0, 35.0)]),
            line(&[(56.0, 35.0), (64.0, 35.0)]),
            line(&[(68.0, 18.0), (78.0, 18.0)]),
            line(&[(68.0, 52.0), (78.0, 52.0)]),
        ],
        DiagramKind::Wbs => vec![
            shape(Rect, 44.0, 4.0, 32.0, 14.0),
            shape(Rect, 6.0, 48.0, 30.0, 14.0),
            shape(Rect, 45.0, 48.0, 30.0, 14.0),
            shape(Rect, 84.0, 48.0, 30.0, 14.0),
            line(&[(60.0, 18.0), (60.0, 48.0)]),
            line(&[(21.0, 48.0), (21.0, 33.0), (99.0, 33.0), (99.0, 48.0)]),
        ],
        DiagramKind::Free => vec![
            shape(Ellipse, 12.0, 14.0, 30.0, 30.0),
            shape(Rounded, 58.0, 12.0, 46.0, 28.0),
            shape(Note, 70.0, 46.0, 30.0, 20.0),
            line(&[(42.0, 29.0), (58.0, 26.0)]),
        ],
        DiagramKind::Excalidraw => vec![
            shape(Rounded, 6.0, 20.0, 32.0, 24.0),
            shape(Diamond, 46.0, 16.0, 30.0, 32.0),
            shape(Ellipse, 86.0, 20.0, 28.0, 24.0),
            line(&[(38.0, 32.0), (46.0, 32.0)]),
            line(&[(76.0, 32.0), (86.0, 32.0)]),
            line(&[(12.0, 56.0), (24.0, 50.0), (36.0, 58.0), (50.0, 52.0)]),
        ],
        DiagramKind::Bpmn => vec![
            shape(Rect, 2.0, 4.0, 116.0, 62.0),
            shape(Ellipse, 12.0, 26.0, 12.0, 12.0),
            shape(Rounded, 34.0, 22.0, 26.0, 20.0),
            shape(Rounded, 72.0, 22.0, 18.0, 20.0),
            shape(Ellipse, 100.0, 26.0, 12.0, 12.0),
            line(&[(24.0, 32.0), (34.0, 32.0)]),
            line(&[(60.0, 32.0), (72.0, 32.0)]),
            line(&[(90.0, 32.0), (100.0, 32.0)]),
        ],
        DiagramKind::EventStorming => vec![
            shape(Rect, 2.0, 2.0, 116.0, 32.0),
            shape(Rect, 2.0, 38.0, 116.0, 32.0),
            shape(Rect, 8.0, 10.0, 16.0, 16.0),
            shape(Rect, 30.0, 10.0, 16.0, 16.0),
            shape(Rect, 52.0, 10.0, 22.0, 16.0),
            shape(Rect, 80.0, 10.0, 16.0, 16.0),
            shape(Rect, 60.0, 46.0, 16.0, 16.0),
            shape(Rect, 82.0, 46.0, 22.0, 16.0),
        ],
        DiagramKind::Dfd => vec![
            shape(Rect, 4.0, 26.0, 24.0, 18.0),
            shape(Rounded, 44.0, 20.0, 30.0, 30.0),
            shape(Rect, 90.0, 8.0, 28.0, 12.0),
            shape(Rect, 90.0, 50.0, 28.0, 12.0),
            line(&[(28.0, 35.0), (44.0, 35.0)]),
            line(&[(74.0, 28.0), (90.0, 14.0)]),
            line(&[(74.0, 42.0), (90.0, 56.0)]),
        ],
        DiagramKind::C4 => vec![
            shape(Ellipse, 12.0, 6.0, 12.0, 12.0),
            shape(Rounded, 4.0, 16.0, 28.0, 18.0),
            shape(Rect, 42.0, 4.0, 52.0, 62.0),
            shape(Rounded, 48.0, 10.0, 40.0, 18.0),
            shape(Rounded, 48.0, 36.0, 40.0, 18.0),
            shape(Rounded, 100.0, 36.0, 18.0, 18.0),
            line(&[(32.0, 25.0), (48.0, 19.0)]),
            line(&[(68.0, 28.0), (68.0, 36.0)]),
            line(&[(88.0, 45.0), (100.0, 45.0)]),
        ],
        DiagramKind::Network => vec![
            shape(Cloud, 4.0, 4.0, 30.0, 20.0),
            shape(Rect, 46.0, 8.0, 24.0, 12.0),
            shape(Rect, 82.0, 10.0, 34.0, 8.0),
            shape(Rounded, 40.0, 32.0, 78.0, 34.0),
            shape(Rect, 50.0, 40.0, 14.0, 20.0),
            shape(Rect, 72.0, 40.0, 14.0, 20.0),
            shape(Rect, 94.0, 40.0, 14.0, 20.0),
            line(&[(34.0, 14.0), (46.0, 14.0)]),
            line(&[(70.0, 14.0), (82.0, 14.0)]),
            line(&[(99.0, 18.0), (99.0, 32.0)]),
        ],
        DiagramKind::MindMap => vec![
            shape(Ellipse, 42.0, 26.0, 36.0, 18.0),
            shape(Rounded, 92.0, 8.0, 26.0, 11.0),
            shape(Rounded, 92.0, 30.0, 26.0, 11.0),
            shape(Rounded, 92.0, 52.0, 26.0, 11.0),
            shape(Rounded, 2.0, 14.0, 26.0, 11.0),
            shape(Rounded, 2.0, 44.0, 26.0, 11.0),
            line(&[(78.0, 35.0), (85.0, 35.0), (85.0, 13.0), (92.0, 13.0)]),
            line(&[(78.0, 35.0), (92.0, 35.0)]),
            line(&[(78.0, 35.0), (85.0, 35.0), (85.0, 57.0), (92.0, 57.0)]),
            line(&[(42.0, 35.0), (35.0, 35.0), (35.0, 19.0), (28.0, 19.0)]),
            line(&[(42.0, 35.0), (35.0, 35.0), (35.0, 49.0), (28.0, 49.0)]),
        ],
        DiagramKind::Tree => vec![
            shape(Diamond, 4.0, 22.0, 34.0, 24.0),
            shape(Diamond, 52.0, 6.0, 30.0, 20.0),
            shape(Rounded, 52.0, 44.0, 30.0, 16.0),
            shape(Rounded, 94.0, 2.0, 24.0, 12.0),
            shape(Rounded, 94.0, 20.0, 24.0, 12.0),
            line(&[(38.0, 34.0), (52.0, 16.0)]),
            line(&[(38.0, 34.0), (52.0, 52.0)]),
            line(&[(82.0, 16.0), (94.0, 8.0)]),
            line(&[(82.0, 16.0), (94.0, 26.0)]),
        ],
        DiagramKind::OrgChart => vec![
            shape(Person, 4.0, 26.0, 34.0, 16.0),
            shape(Person, 52.0, 6.0, 34.0, 14.0),
            shape(Person, 52.0, 28.0, 34.0, 14.0),
            shape(Person, 52.0, 50.0, 34.0, 14.0),
            shape(Person, 94.0, 50.0, 24.0, 14.0),
            line(&[(38.0, 34.0), (45.0, 34.0), (45.0, 13.0), (52.0, 13.0)]),
            line(&[(45.0, 34.0), (52.0, 35.0)]),
            line(&[(45.0, 34.0), (45.0, 57.0), (52.0, 57.0)]),
            line(&[(86.0, 57.0), (94.0, 57.0)]),
        ],
        DiagramKind::Wireframe => vec![
            shape(Rounded, 4.0, 4.0, 70.0, 62.0),
            line(&[(4.0, 14.0), (74.0, 14.0)]),
            shape(Rounded, 12.0, 22.0, 54.0, 9.0),
            shape(Rounded, 12.0, 36.0, 54.0, 9.0),
            shape(Rounded, 40.0, 52.0, 26.0, 9.0),
            shape(Rounded, 84.0, 4.0, 32.0, 62.0),
            line(&[(84.0, 20.0), (116.0, 20.0)]),
            line(&[(84.0, 30.0), (116.0, 30.0)]),
            line(&[(84.0, 40.0), (116.0, 40.0)]),
            line(&[(100.0, 20.0), (100.0, 40.0)]),
        ],
        DiagramKind::SystemDesign => vec![
            shape(Rounded, 4.0, 24.0, 28.0, 22.0),
            shape(Rounded, 46.0, 24.0, 28.0, 22.0),
            shape(Cylinder, 90.0, 6.0, 24.0, 24.0),
            shape(Rounded, 88.0, 42.0, 28.0, 20.0),
            line(&[(32.0, 35.0), (46.0, 35.0)]),
            line(&[(74.0, 30.0), (90.0, 20.0)]),
            line(&[(74.0, 40.0), (88.0, 50.0)]),
        ],
        DiagramKind::Class => vec![
            shape(Rect, 40.0, 2.0, 40.0, 28.0),
            line(&[(40.0, 11.0), (80.0, 11.0)]),
            line(&[(40.0, 20.0), (80.0, 20.0)]),
            shape(Rect, 8.0, 46.0, 36.0, 22.0),
            shape(Rect, 76.0, 46.0, 36.0, 22.0),
            shape(Triangle, 55.0, 30.0, 10.0, 7.0),
            line(&[(60.0, 37.0), (60.0, 40.0)]),
            line(&[(26.0, 46.0), (26.0, 40.0), (94.0, 40.0), (94.0, 46.0)]),
        ],
        DiagramKind::UseCase => vec![
            shape(Actor, 4.0, 18.0, 16.0, 34.0),
            shape(Rect, 34.0, 4.0, 82.0, 62.0),
            shape(Ellipse, 48.0, 12.0, 52.0, 18.0),
            shape(Ellipse, 48.0, 40.0, 52.0, 18.0),
            line(&[(20.0, 30.0), (48.0, 21.0)]),
            dashed(&[(74.0, 30.0), (74.0, 40.0)]),
        ],
        DiagramKind::Sequence => vec![
            shape(Rect, 10.0, 4.0, 34.0, 12.0),
            shape(Rect, 76.0, 4.0, 34.0, 12.0),
            dashed(&[(27.0, 16.0), (27.0, 68.0)]),
            dashed(&[(93.0, 16.0), (93.0, 68.0)]),
            line(&[(27.0, 30.0), (93.0, 30.0)]),
            line(&[(88.0, 27.0), (93.0, 30.0), (88.0, 33.0)]),
            dashed(&[(27.0, 50.0), (93.0, 50.0)]),
            line(&[(32.0, 47.0), (27.0, 50.0), (32.0, 53.0)]),
        ],
        DiagramKind::State => vec![
            shape(Dot, 4.0, 30.0, 10.0, 10.0),
            shape(Rounded, 24.0, 24.0, 32.0, 22.0),
            shape(Rounded, 70.0, 24.0, 32.0, 22.0),
            shape(Bullseye, 108.0, 30.0, 10.0, 10.0),
            line(&[(14.0, 35.0), (24.0, 35.0)]),
            line(&[(56.0, 35.0), (70.0, 35.0)]),
            line(&[(102.0, 35.0), (108.0, 35.0)]),
            line(&[(40.0, 24.0), (40.0, 12.0), (86.0, 12.0), (86.0, 24.0)]),
        ],
    }
}

/// Maps the sketch box onto `bounds` at the scale that fits the whole box, so every sketch is drawn at the same
/// scale, and centers the drawing itself.
struct Fit {
    x: f32,
    y: f32,
    k: f32,
}

impl Fit {
    fn new(bounds: Bounds<Pixels>, marks: &[Mark]) -> Self {
        let (bw, bh) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let k = (bw / W).min(bh / H);
        let drawn = extent(marks);
        Fit {
            x: f32::from(bounds.origin.x) + (bw - drawn.w * k) / 2.0 - drawn.x * k,
            y: f32::from(bounds.origin.y) + (bh - drawn.h * k) / 2.0 - drawn.y * k,
            k,
        }
    }

    fn at(&self, position: Point) -> gpui::Point<Pixels> {
        point(
            px(self.x + position.x * self.k),
            px(self.y + position.y * self.k),
        )
    }
}

/// The box the strokes of `marks` cover; the whole sketch box when there are none.
fn extent(marks: &[Mark]) -> Rect {
    let mut corners = marks.iter().flat_map(|mark| match mark {
        Mark::Shape(_, rect) => vec![
            Point::new(rect.x, rect.y),
            Point::new(rect.right(), rect.bottom()),
        ],
        Mark::Line(points) | Mark::Dashed(points) => points.clone(),
    });
    let Some(first) = corners.next() else {
        return Rect::new(0.0, 0.0, W, H);
    };
    let (min, max) = corners.fold((first, first), |(min, max), at| {
        (
            Point::new(min.x.min(at.x), min.y.min(at.y)),
            Point::new(max.x.max(at.x), max.y.max(at.y)),
        )
    });
    Rect::new(min.x, min.y, max.x - min.x, max.y - min.y)
}

fn stroke(fit: &Fit, pts: &[Point], closed: bool, dashed: bool) -> Option<gpui::Path> {
    let (first, rest) = pts.split_first()?;
    let mut path_builder = PathBuilder::stroke(px(1.0));
    if dashed {
        path_builder = path_builder.dash_array(&[px(3.0), px(3.0)]);
    }
    path_builder.move_to(fit.at(*first));
    for point in rest {
        path_builder.line_to(fit.at(*point));
    }
    if closed {
        path_builder.close();
    }
    path_builder.build().ok()
}

fn fill(fit: &Fit, pts: &[Point]) -> Option<gpui::Path> {
    let (first, rest) = pts.split_first()?;
    let mut path_builder = PathBuilder::fill();
    path_builder.move_to(fit.at(*first));
    for point in rest {
        path_builder.line_to(fit.at(*point));
    }
    path_builder.close();
    path_builder.build().ok()
}

/// The paths of one sketch, binned where it was first painted.
struct Binned {
    origin: gpui::Point<Pixels>,
    paths: Vec<PaintedPath>,
}

/// A sketch by its kind, its size and scale, and its tones.
type SketchKey = (DiagramKind, [u32; 5]);

/// Sketches cached before the cache starts over, more than every kind in every size a screen shows.
const SKETCHES_KEPT: usize = 256;

thread_local! {
    // The start screen paints the sketch of every kind on each frame of a scroll. Building and binning their paths
    // again each time kept the "Tudo" page over a 5 ms frame on a quarter of its frames.
    static SKETCHES: RefCell<HashMap<SketchKey, Binned>> = RefCell::default();
}

fn tone(color: Rgba) -> u32 {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    byte(color.r) << 24 | byte(color.g) << 16 | byte(color.b) << 8 | byte(color.a)
}

/// The paths of the sketch of `kind` fitted to `bounds`.
fn sketch_paths(
    kind: DiagramKind,
    ink: Rgba,
    paper: Rgba,
    bounds: Bounds<Pixels>,
    window: &Window,
) -> Vec<PaintedPath> {
    let marks = sketch(kind);
    let fit = Fit::new(bounds, &marks);
    let mut paths = Vec::new();
    let mut add = |path: Option<gpui::Path>, color: Rgba| {
        if let Some(path) = path {
            paths.push(window.prepare_path(path, color));
        }
    };
    for mark in &marks {
        match mark {
            Mark::Shape(glyph, rect) => {
                for part in glyphs::parts(*glyph, *rect) {
                    if part.closed {
                        add(fill(&fit, &part.pts), if part.solid { ink } else { paper });
                    }
                    add(stroke(&fit, &part.pts, part.closed, part.dashed), ink);
                }
            }
            Mark::Line(pts) => add(stroke(&fit, pts, false, false), ink),
            Mark::Dashed(pts) => add(stroke(&fit, pts, false, true), ink),
        }
    }
    paths
}

/// An element that fills its parent with the sketch of `kind`, in `ink` on a `paper` background.
pub fn thumbnail(kind: DiagramKind, ink: Rgba, paper: Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if !window.content_mask().bounds.intersects(&bounds) {
                return;
            }
            let key = (
                kind,
                [
                    f32::from(bounds.size.width).to_bits(),
                    f32::from(bounds.size.height).to_bits(),
                    window.scale_factor().to_bits(),
                    tone(ink),
                    tone(paper),
                ],
            );
            SKETCHES.with(|sketches| {
                let mut sketches = sketches.borrow_mut();
                if !sketches.contains_key(&key) {
                    if sketches.len() >= SKETCHES_KEPT {
                        sketches.clear();
                    }
                    let paths = sketch_paths(kind, ink, paper, bounds, window);
                    sketches.insert(
                        key,
                        Binned {
                            origin: bounds.origin,
                            paths,
                        },
                    );
                }
                if let Some(binned) = sketches.get(&key) {
                    let offset = bounds.origin - binned.origin;
                    for path in &binned.paths {
                        window.paint_prepared_path(path, 1.0, offset);
                    }
                }
            });
        },
    )
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sketch_is_drawn_centered_in_its_card() {
        let bounds = Bounds::new(point(px(0.0), px(0.0)), gpui::size(px(240.0), px(140.0)));
        for kind in DiagramKind::ALL {
            let marks = sketch(kind);
            let fit = Fit::new(bounds, &marks);
            let drawn = extent(&marks);
            let left = fit.at(Point::new(drawn.x, drawn.y));
            let right = fit.at(Point::new(drawn.right(), drawn.bottom()));
            let center_x = (f32::from(left.x) + f32::from(right.x)) / 2.0;
            let center_y = (f32::from(left.y) + f32::from(right.y)) / 2.0;
            assert!((center_x - 120.0).abs() < 0.01, "{kind:?} x {center_x}");
            assert!((center_y - 70.0).abs() < 0.01, "{kind:?} y {center_y}");
        }
    }

    #[test]
    fn sketches_stay_inside_their_box() {
        for kind in DiagramKind::ALL {
            for mark in sketch(kind) {
                let pts = match mark {
                    Mark::Shape(_, rect) => {
                        vec![
                            Point::new(rect.x, rect.y),
                            Point::new(rect.right(), rect.bottom()),
                        ]
                    }
                    Mark::Line(points) | Mark::Dashed(points) => points,
                };
                for point in pts {
                    assert!(
                        point.x >= 0.0 && point.x <= W && point.y >= 0.0 && point.y <= H,
                        "{kind:?} {point:?}"
                    );
                }
            }
        }
    }
}
