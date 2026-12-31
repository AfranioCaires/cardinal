use std::f32::consts::TAU;

use cardinal_core::shapes::Icon;
use cardinal_core::{Point, Rect};

use super::glyphs::Part;

/// A polyline in unit coordinates, closed or open.
type Unit = (&'static [(f32, f32)], bool);

const MONITOR: &[Unit] = &[
    (
        &[(0.05, 0.12), (0.95, 0.12), (0.95, 0.7), (0.05, 0.7)],
        true,
    ),
    (&[(0.5, 0.7), (0.5, 0.86)], false),
    (&[(0.28, 0.88), (0.72, 0.88)], false),
];
const PHONE: &[Unit] = &[
    (
        &[(0.28, 0.04), (0.72, 0.04), (0.72, 0.96), (0.28, 0.96)],
        true,
    ),
    (&[(0.42, 0.13), (0.58, 0.13)], false),
    (&[(0.45, 0.85), (0.55, 0.85)], false),
];
const GATEWAY: &[Unit] = &[
    (&[(0.3, 0.92), (0.3, 0.08), (0.7, 0.08), (0.7, 0.92)], false),
    (&[(0.02, 0.5), (0.96, 0.5)], false),
    (&[(0.8, 0.36), (0.96, 0.5), (0.8, 0.64)], false),
];
const BALANCER: &[Unit] = &[
    (&[(0.5, 0.3), (0.12, 0.74)], false),
    (&[(0.5, 0.3), (0.5, 0.74)], false),
    (&[(0.5, 0.3), (0.88, 0.74)], false),
];
const BOLT: &[Unit] = &[(
    &[
        (0.6, 0.03),
        (0.22, 0.56),
        (0.47, 0.56),
        (0.38, 0.97),
        (0.78, 0.42),
        (0.53, 0.42),
    ],
    true,
)];
const QUEUE: &[Unit] = &[
    (&[(0.03, 0.3), (0.97, 0.3), (0.97, 0.7), (0.03, 0.7)], true),
    (&[(0.27, 0.3), (0.27, 0.7)], false),
    (&[(0.5, 0.3), (0.5, 0.7)], false),
    (&[(0.73, 0.3), (0.73, 0.7)], false),
];
const BUCKET: &[Unit] = &[(
    &[(0.12, 0.26), (0.26, 0.92), (0.74, 0.92), (0.88, 0.26)],
    false,
)];
const SHIELD: &[Unit] = &[
    (
        &[
            (0.5, 0.04),
            (0.88, 0.18),
            (0.84, 0.58),
            (0.5, 0.96),
            (0.16, 0.58),
            (0.12, 0.18),
        ],
        true,
    ),
    (&[(0.32, 0.5), (0.46, 0.64), (0.7, 0.36)], false),
];

/// Ellipses of an icon as center and the two radii in unit coordinates, each drawn after its polylines.
fn circles(icon: Icon) -> &'static [(f32, f32, f32, f32)] {
    match icon {
        Icon::Balancer => &[
            (0.5, 0.18, 0.12, 0.12),
            (0.12, 0.84, 0.1, 0.1),
            (0.5, 0.84, 0.1, 0.1),
            (0.88, 0.84, 0.1, 0.1),
        ],
        Icon::Gear => &[(0.5, 0.5, 0.33, 0.33), (0.5, 0.5, 0.13, 0.13)],
        Icon::Bucket => &[(0.5, 0.26, 0.38, 0.09)],
        Icon::Globe => &[(0.5, 0.5, 0.44, 0.44), (0.5, 0.5, 0.18, 0.44)],
        _ => &[],
    }
}

fn lines(icon: Icon) -> &'static [Unit] {
    match icon {
        Icon::Monitor => MONITOR,
        Icon::Phone => PHONE,
        Icon::Gateway => GATEWAY,
        Icon::Balancer => BALANCER,
        Icon::Bolt => BOLT,
        Icon::Queue => QUEUE,
        Icon::Bucket => BUCKET,
        Icon::Shield => SHIELD,
        Icon::Gear | Icon::Globe => &[],
    }
}

/// The strokes of icon `icon` fitted in the square `bounds`. Every part is an outline; none is filled.
pub fn icon(icon: Icon, bounds: Rect) -> Vec<Part> {
    let at = |x: f32, y: f32| Point::new(bounds.x + x * bounds.w, bounds.y + y * bounds.h);
    let mut out: Vec<Part> = lines(icon)
        .iter()
        .map(|(pts, closed)| outline(pts.iter().map(|&(x, y)| at(x, y)).collect(), *closed))
        .collect();
    for &(cx, cy, rx, ry) in circles(icon) {
        let ring = (0..24)
            .map(|step| {
                let angle = step as f32 / 24.0 * TAU;
                at(cx + rx * angle.cos(), cy + ry * angle.sin())
            })
            .collect();
        out.push(outline(ring, true));
    }
    match icon {
        Icon::Gear => out.extend((0..8).map(|step| {
            let angle = step as f32 / 8.0 * TAU;
            outline(
                vec![
                    at(0.5 + 0.33 * angle.cos(), 0.5 + 0.33 * angle.sin()),
                    at(0.5 + 0.47 * angle.cos(), 0.5 + 0.47 * angle.sin()),
                ],
                false,
            )
        })),
        Icon::Globe => out.push(outline(vec![at(0.06, 0.5), at(0.94, 0.5)], false)),
        _ => {}
    }
    out
}

fn outline(pts: Vec<Point>, closed: bool) -> Part {
    Part {
        pts,
        closed,
        solid: false,
        dashed: false,
    }
}
