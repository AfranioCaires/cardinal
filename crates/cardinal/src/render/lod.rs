//! The canvas's scene with less detail when zoomed out ([`cardinal_core::lod`]): text too small to read is not
//! drawn, small elements keep their outline without icons, elements smaller still become one rectangle of their color, and long
//! strokes lose the points that would not move them by a fraction of a pixel.

use cardinal_core::lod::{self, Band};
use cardinal_core::{ElementId, Point, Rect};
use cardinal_scene::Rgba;

use super::scene::{Part, Prim, Stroke};

/// The on-screen sizes, in pixels, below which an element loses detail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// Below it an element is one rectangle.
    pub tiny: f32,
    /// Below it an element has no icons.
    pub small: f32,
    /// Below it, as a font size on screen, text is not drawn.
    pub text: f32,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            tiny: lod::TINY_PX,
            small: lod::SMALL_PX,
            text: lod::TEXT_PX,
        }
    }
}

/// `prims`, drawn element by element as `parts` says, with the detail of `band`, and the parts of the result.
/// `solid` says which elements may become a rectangle: shapes may, lines may not. Primitives outside every part
/// are kept as they are.
pub fn reduce(
    prims: &[Prim],
    parts: &[Part],
    band: Band,
    sizes: Sizes,
    solid: impl Fn(ElementId) -> bool,
) -> (Vec<Prim>, Vec<Part>) {
    let zoom = band.zoom();
    let mut out = Vec::with_capacity(prims.len());
    let mut out_parts = Vec::with_capacity(parts.len());
    let mut cursor = 0;
    for (id, range) in parts {
        out.extend_from_slice(prims.get(cursor..range.start).unwrap_or_default());
        cursor = range.end.max(cursor);
        let Some(piece) = prims.get(range.clone()) else {
            continue;
        };
        let from = out.len();
        let size = extent(piece).map_or(0.0, |r| r.w.max(r.h) * zoom);
        let block = (solid(*id) && size < sizes.tiny)
            .then(|| extent(piece).zip(color_of(piece, zoom)))
            .flatten();
        if let Some((rect, color)) = block {
            let clipped = matches!(piece.first(), Some(Prim::Clip(Some(_))));
            if let (true, Some(first)) = (clipped, piece.first()) {
                out.push(first.clone());
            }
            out.push(Prim::Rect {
                r: rect,
                fill: Some(color),
                stroke: None,
                radius: 0.0,
            });
            if clipped {
                out.push(Prim::Clip(None));
            }
        } else {
            let small = size < sizes.small;
            for prim in piece {
                match prim {
                    Prim::Text(text) if text.size * zoom < sizes.text => {}
                    Prim::Image { .. } if small => {}
                    Prim::Path {
                        pts,
                        closed,
                        fill,
                        stroke,
                    } if pts.len() >= lod::SIMPLIFY_FROM => out.push(Prim::Path {
                        pts: lod::simplify(pts, lod::STRAY_PX / zoom),
                        closed: *closed,
                        fill: *fill,
                        stroke: *stroke,
                    }),
                    other => out.push(other.clone()),
                }
            }
        }
        out_parts.push((*id, from..out.len()));
    }
    out.extend_from_slice(prims.get(cursor..).unwrap_or_default());
    (out, out_parts)
}

/// What the primitives of one element cover, in diagram units; `None` when they draw nothing.
fn extent(piece: &[Prim]) -> Option<Rect> {
    piece
        .iter()
        .filter_map(|prim| match prim {
            Prim::Rect { r, .. }
            | Prim::Ellipse { r, .. }
            | Prim::Image { r, .. }
            | Prim::Picture { frame: r, .. } => Some(*r),
            Prim::Path { pts, .. } => Rect::around(pts),
            Prim::Text(text) => Some(text.rect),
            Prim::Clip(_) => None,
        })
        .reduce(|sum, rect| sum.union(&rect))
}

/// The color one element shows when it is a few pixels big at `zoom`: the average of its fills and strokes, each
/// weighted by the pixels it covers, as opaque as they cover the element. `None` when it holds a picture, whose
/// color is not known here, or covers nothing.
fn color_of(piece: &[Prim], zoom: f32) -> Option<Rgba> {
    let stroke_px = |stroke: &Stroke| (stroke.width * zoom).max(0.75);
    let mut sum = [0.0f32; 3];
    let mut weight = 0.0f32;
    let mut add = |color: Rgba, pixels: f32| {
        let w = pixels * color.a;
        sum[0] += color.r * w;
        sum[1] += color.g * w;
        sum[2] += color.b * w;
        weight += w;
    };
    for prim in piece {
        match prim {
            Prim::Rect {
                r, fill, stroke, ..
            } => {
                fill.inspect(|fill| add(*fill, r.w * r.h * zoom * zoom));
                if let Some(stroke) = stroke {
                    add(stroke.color, 2.0 * (r.w + r.h) * zoom * stroke_px(stroke));
                }
            }
            Prim::Ellipse { r, fill, stroke } => {
                let quarter = std::f32::consts::FRAC_PI_4;
                fill.inspect(|fill| add(*fill, quarter * r.w * r.h * zoom * zoom));
                if let Some(stroke) = stroke {
                    add(
                        stroke.color,
                        quarter * 2.0 * (r.w + r.h) * zoom * stroke_px(stroke),
                    );
                }
            }
            Prim::Path {
                pts,
                closed,
                fill,
                stroke,
            } => {
                if let (true, Some(fill)) = (*closed, fill) {
                    add(*fill, area(pts) * zoom * zoom);
                }
                if let Some(stroke) = stroke {
                    add(
                        stroke.color,
                        length(pts, *closed) * zoom * stroke_px(stroke),
                    );
                }
            }
            Prim::Picture { .. } => return None,
            Prim::Text(_) | Prim::Image { .. } | Prim::Clip(_) => {}
        }
    }
    let covered = extent(piece).map_or(0.0, |r| (r.w * zoom).max(1.0) * (r.h * zoom).max(1.0));
    (weight > 0.0).then(|| Rgba {
        r: sum[0] / weight,
        g: sum[1] / weight,
        b: sum[2] / weight,
        a: (weight / covered).min(1.0),
    })
}

/// The area a closed polyline encloses (the shoelace formula).
fn area(pts: &[Point]) -> f32 {
    let twice: f32 = pts
        .iter()
        .zip(pts.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum();
    (twice / 2.0).abs()
}

fn length(pts: &[Point], closed: bool) -> f32 {
    let open: f32 = pts.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
    match (closed, pts.first(), pts.last()) {
        (true, Some(first), Some(last)) => open + first.distance(*last),
        _ => open,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::scene::{Align, TextPrim};

    fn black() -> Rgba {
        Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        }
    }

    fn white() -> Rgba {
        Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        }
    }

    /// A 100 by 60 box with a black border, a label and an icon, as element 1.
    fn shape() -> Vec<Prim> {
        let r = Rect::new(0.0, 0.0, 100.0, 60.0);
        vec![
            Prim::Rect {
                r,
                fill: Some(white()),
                stroke: Some(Stroke {
                    color: black(),
                    width: 1.0,
                    dash: None,
                }),
                radius: 4.0,
            },
            Prim::Text(TextPrim {
                rect: r,
                text: "Step".into(),
                size: 12.0,
                bold: false,
                italic: false,
                mono: false,
                family: None,
                color: black(),
                align: Align::Center,
                runs: Vec::new(),
            }),
            Prim::Image {
                r: Rect::new(40.0, 10.0, 20.0, 20.0),
                icon: crate::render::services::find("aws/ec2").unwrap().into(),
            },
        ]
    }

    fn band(zoom: f32) -> Band {
        Band::of(None, zoom).unwrap()
    }

    #[test]
    fn a_large_element_keeps_everything() {
        let prims = shape();
        let (out, parts) = reduce(
            &prims,
            &[(ElementId(1), 0..3)],
            band(0.9),
            Sizes::default(),
            |_| true,
        );
        assert_eq!(out.len(), 3);
        assert_eq!(parts, vec![(ElementId(1), 0..3)]);
    }

    #[test]
    fn a_small_element_keeps_its_outline_without_text_or_icons() {
        let prims = shape();
        let (out, parts) = reduce(
            &prims,
            &[(ElementId(1), 0..3)],
            band(0.15),
            Sizes::default(),
            |_| true,
        );
        assert!(matches!(
            out.as_slice(),
            [Prim::Rect {
                stroke: Some(_),
                ..
            }]
        ));
        assert_eq!(parts, vec![(ElementId(1), 0..1)]);
    }

    #[test]
    fn a_short_label_keeps_its_text_while_it_can_be_read() {
        let label = vec![Prim::Text(TextPrim {
            rect: Rect::new(0.0, 0.0, 24.0, 16.0),
            text: "Sim".into(),
            size: 12.0,
            bold: false,
            italic: false,
            mono: false,
            family: None,
            color: black(),
            align: Align::Center,
            runs: Vec::new(),
        })];
        let (out, _) = reduce(
            &label,
            &[(ElementId(1), 0..1)],
            band(0.7),
            Sizes::default(),
            |_| true,
        );
        assert!(matches!(out.as_slice(), [Prim::Text(_)]));
    }

    #[test]
    fn a_tiny_shape_becomes_one_rectangle_of_its_mixed_color() {
        let mut prims = shape();
        prims.insert(0, Prim::Clip(None));
        let (out, parts) = reduce(
            &prims,
            &[(ElementId(1), 1..4)],
            band(0.02),
            Sizes::default(),
            |_| true,
        );
        let [Prim::Clip(None), Prim::Rect {
            r,
            fill: Some(fill),
            stroke: None,
            ..
        }] = out.as_slice()
        else {
            panic!("{out:?}");
        };
        assert_eq!(*r, Rect::new(0.0, 0.0, 100.0, 60.0));
        assert!(
            fill.r < 0.9 && fill.r > 0.1,
            "white with a black border, {fill:?}"
        );
        assert_eq!(parts, vec![(ElementId(1), 1..2)]);
    }

    #[test]
    fn a_tiny_line_stays_a_line() {
        let prims = vec![Prim::Path {
            pts: vec![Point::new(0.0, 0.0), Point::new(50.0, 0.0)],
            closed: false,
            fill: None,
            stroke: Some(Stroke {
                color: black(),
                width: 1.0,
                dash: None,
            }),
        }];
        let (out, _) = reduce(
            &prims,
            &[(ElementId(2), 0..1)],
            band(0.02),
            Sizes::default(),
            |_| false,
        );
        assert!(matches!(out.as_slice(), [Prim::Path { .. }]));
    }

    #[test]
    fn a_long_stroke_loses_the_points_it_does_not_need() {
        let pts: Vec<Point> = (0..200)
            .map(|i| Point::new(i as f32, (i % 2) as f32 * 0.5))
            .collect();
        let prims = vec![Prim::Path {
            pts: pts.clone(),
            closed: false,
            fill: None,
            stroke: None,
        }];
        let (out, _) = reduce(
            &prims,
            &[(ElementId(3), 0..1)],
            band(0.15),
            Sizes::default(),
            |_| false,
        );
        let [Prim::Path { pts: kept, .. }] = out.as_slice() else {
            panic!("{out:?}");
        };
        assert!(kept.len() < 10, "{} points", kept.len());
        let (out, _) = reduce(
            &prims,
            &[(ElementId(3), 0..1)],
            band(0.9),
            Sizes::default(),
            |_| false,
        );
        let [Prim::Path { pts: kept, .. }] = out.as_slice() else {
            panic!("{out:?}");
        };
        assert_eq!(kept.len(), pts.len());
    }
}
