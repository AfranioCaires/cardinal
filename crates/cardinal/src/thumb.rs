use std::cell::RefCell;
use std::collections::HashMap;

use cardinal_core::{DiagramKind, Point};
use gpui::{
    canvas, point, px, Bounds, IntoElement, PaintedPath, PathBuilder, Pixels, Rgba, Styled, Window,
};

use cardinal_editor::kinds::{sketch, sketch_extent as extent, Mark, SKETCH_H as H, SKETCH_W as W};

use crate::render::glyphs;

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
}
