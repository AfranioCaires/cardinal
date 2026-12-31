use std::f32::consts::{PI, TAU};

use cardinal_core::shapes::Device;
use cardinal_core::{Point, Rect};

use super::glyphs::{part, rect, Part};

/// A polyline in unit coordinates of the device's box, closed or open.
type Unit = (&'static [(f32, f32)], bool);

const SWITCH: &[Unit] = &[(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], true)];
const FIREWALL: &[Unit] = &[
    (&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], true),
    (&[(0.0, 0.333), (1.0, 0.333)], false),
    (&[(0.0, 0.667), (1.0, 0.667)], false),
    (&[(0.33, 0.0), (0.33, 0.333)], false),
    (&[(0.67, 0.0), (0.67, 0.333)], false),
    (&[(0.17, 0.333), (0.17, 0.667)], false),
    (&[(0.5, 0.333), (0.5, 0.667)], false),
    (&[(0.83, 0.333), (0.83, 0.667)], false),
    (&[(0.33, 0.667), (0.33, 1.0)], false),
    (&[(0.67, 0.667), (0.67, 1.0)], false),
];
const SERVER: &[Unit] = &[
    (&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], true),
    (&[(0.14, 0.2), (0.86, 0.2)], false),
    (&[(0.14, 0.36), (0.86, 0.36)], false),
    (&[(0.14, 0.52), (0.86, 0.52)], false),
];
const RACK: &[Unit] = &[
    (&[(0.0, 0.0), (1.0, 0.0), (1.0, 0.95), (0.0, 0.95)], true),
    (
        &[(0.12, 0.05), (0.88, 0.05), (0.88, 0.9), (0.12, 0.9)],
        false,
    ),
    (&[(0.12, 0.2), (0.88, 0.2)], false),
    (&[(0.12, 0.35), (0.88, 0.35)], false),
    (&[(0.12, 0.5), (0.88, 0.5)], false),
    (&[(0.12, 0.65), (0.88, 0.65)], false),
    (&[(0.12, 0.8), (0.88, 0.8)], false),
    (&[(0.1, 0.95), (0.1, 1.0)], false),
    (&[(0.9, 0.95), (0.9, 1.0)], false),
];
const ACCESS_POINT: &[Unit] = &[(
    &[(0.12, 0.62), (0.88, 0.62), (0.88, 0.94), (0.12, 0.94)],
    true,
)];
const WORKSTATION: &[Unit] = &[
    (&[(0.04, 0.0), (0.96, 0.0), (0.96, 0.7), (0.04, 0.7)], true),
    (&[(0.5, 0.7), (0.5, 0.88)], false),
    (
        &[(0.26, 0.92), (0.74, 0.92), (0.74, 1.0), (0.26, 1.0)],
        true,
    ),
];
const PRINTER: &[Unit] = &[
    (
        &[(0.22, 0.36), (0.22, 0.02), (0.78, 0.02), (0.78, 0.36)],
        false,
    ),
    (&[(0.0, 0.36), (1.0, 0.36), (1.0, 0.8), (0.0, 0.8)], true),
    (
        &[(0.22, 0.66), (0.78, 0.66), (0.78, 1.0), (0.22, 1.0)],
        true,
    ),
    (&[(0.32, 0.8), (0.68, 0.8)], false),
    (&[(0.32, 0.9), (0.6, 0.9)], false),
];

fn lines(device: Device) -> &'static [Unit] {
    match device {
        Device::Switch => SWITCH,
        Device::Firewall => FIREWALL,
        Device::Server => SERVER,
        Device::Rack => RACK,
        Device::AccessPoint => ACCESS_POINT,
        Device::Workstation => WORKSTATION,
        Device::Printer => PRINTER,
        Device::Router => &[],
    }
}

/// Small solid dots of a device as center and radius in unit coordinates: ports, lights and buttons.
fn dots(device: Device) -> &'static [(f32, f32, f32)] {
    match device {
        Device::Switch => &[
            (0.14, 0.62, 0.05),
            (0.28, 0.62, 0.05),
            (0.42, 0.62, 0.05),
            (0.56, 0.62, 0.05),
            (0.7, 0.62, 0.05),
            (0.84, 0.62, 0.05),
        ],
        Device::Server => &[(0.76, 0.84, 0.07)],
        Device::AccessPoint => &[(0.78, 0.78, 0.05)],
        Device::Printer => &[(0.86, 0.5, 0.04)],
        _ => &[],
    }
}

/// The strokes of device `device` filling `bounds`. Closed parts take the element's fill and dots the ink.
pub fn parts(device: Device, bounds: Rect) -> Vec<Part> {
    let at = |x: f32, y: f32| Point::new(bounds.x + x * bounds.w, bounds.y + y * bounds.h);
    let mut out: Vec<Part> = lines(device)
        .iter()
        .map(|(pts, closed)| part(pts.iter().map(|&(x, y)| at(x, y)).collect(), *closed, false))
        .collect();
    let side = bounds.w.min(bounds.h);
    for &(x, y, radius) in dots(device) {
        let center = at(x, y);
        out.push(part(
            ring(center, radius * side, radius * side, 0.0, TAU, 12),
            true,
            true,
        ));
    }
    match device {
        Device::Router => out.extend(router(bounds)),
        Device::AccessPoint => out.extend((1..=3).map(|step| {
            let point = at(0.5, 0.56);
            let radius = side * (0.13 + 0.12 * step as f32);
            part(
                ring(point, radius, radius, PI * 1.2, PI * 1.8, 10),
                false,
                false,
            )
        })),
        _ => {}
    }
    out
}

/// A router: a flat drum whose top carries four arrows, two pointing in and two out.
fn router(bounds: Rect) -> Vec<Part> {
    let cap = bounds.h * 0.4;
    let top = Rect::new(bounds.x, bounds.y, bounds.w, cap);
    let mut side = vec![
        Point::new(bounds.x, bounds.y + cap / 2.0),
        Point::new(bounds.x, bounds.bottom() - cap / 2.0),
    ];
    side.extend(ring(
        Point::new(bounds.center().x, bounds.bottom() - cap / 2.0),
        bounds.w / 2.0,
        cap / 2.0,
        PI,
        0.0,
        16,
    ));
    side.push(Point::new(bounds.right(), bounds.y + cap / 2.0));
    let mut out = vec![
        part(side, true, false),
        part(super::glyphs::ellipse(top), true, false),
    ];
    let point = top.center();
    let (dx, dy) = (bounds.w * 0.2, cap * 0.32);
    let arrow = |from: Point, to: Point| {
        let (ux, uy) = (to.x - from.x, to.y - from.y);
        let length = (ux * ux + uy * uy).sqrt().max(0.01);
        let (ux, uy) = (ux / length, uy / length);
        let h = (bounds.w * 0.06).min(5.0);
        vec![
            part(vec![from, to], false, false),
            part(
                vec![
                    Point::new(to.x - ux * h - uy * h * 0.7, to.y - uy * h + ux * h * 0.7),
                    to,
                    Point::new(to.x - ux * h + uy * h * 0.7, to.y - uy * h - ux * h * 0.7),
                ],
                false,
                false,
            ),
        ]
    };
    let at = Point::new;
    for (from, to) in [
        (
            at(point.x - dx * 0.3, point.y - dy * 0.3),
            at(point.x - dx, point.y - dy),
        ),
        (
            at(point.x + dx * 0.3, point.y + dy * 0.3),
            at(point.x + dx, point.y + dy),
        ),
        (
            at(point.x + dx, point.y - dy),
            at(point.x + dx * 0.3, point.y - dy * 0.3),
        ),
        (
            at(point.x - dx, point.y + dy),
            at(point.x - dx * 0.3, point.y + dy * 0.3),
        ),
    ] {
        out.extend(arrow(from, to));
    }
    out
}

/// Points along the ellipse arc around `point` with radii `rx`, `ry` from angle `a0` to `a1`, ends included.
fn ring(point: Point, rx: f32, ry: f32, a0: f32, a1: f32, steps: usize) -> Vec<Point> {
    (0..=steps)
        .map(|step| {
            let angle = a0 + (a1 - a0) * step as f32 / steps as f32;
            Point::new(point.x + rx * angle.cos(), point.y + ry * angle.sin())
        })
        .collect()
}

/// The frame of a zone filling `bounds`.
pub fn zone(bounds: Rect) -> Vec<Part> {
    let mut frame = part(rect(bounds), true, false);
    frame.dashed = true;
    vec![frame]
}

/// Where the name and address of a device drawn in `rect` go: below it, wider than it.
pub fn device_label(rect: Rect) -> Rect {
    cardinal_core::shapes::Glyph::Device(Device::Router)
        .caption(rect)
        .unwrap_or(rect)
}

/// Where the name and address block of a zone filling `rect` go: along its top left.
pub fn zone_label(rect: Rect) -> Rect {
    Rect::new(rect.x + 10.0, rect.y + 6.0, (rect.w - 20.0).max(0.0), 18.0)
}
