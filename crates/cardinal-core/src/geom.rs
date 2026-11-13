//! Plain 2-D geometry: [`Point`], [`Rect`] and [`Color`].
//!
//! Coordinates are `f32` diagram units with the origin at the top left and `y`
//! growing downward; zoom and pan are applied by the renderer, not here.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn offset(self, dx: f32, dy: f32) -> Self {
        Self::new(self.x + dx, self.y + dy)
    }
    pub fn distance(self, o: Point) -> f32 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2)).sqrt()
    }
}

/// Axis-aligned rectangle from its top-left corner and size. Width and height are expected to be non-negative.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn center(&self) -> Point {
        Point::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    /// Whether `p` lies inside or on the edge.
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }
    /// Whether the interiors overlap; rectangles that only touch do not intersect.
    /// The area `self` and `o` share, or `None` when they don't overlap.
    pub fn intersection(&self, o: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        let (r, b) = (self.right().min(o.right()), self.bottom().min(o.bottom()));
        (r >= x && b >= y).then(|| Rect::new(x, y, r - x, b - y))
    }

    pub fn intersects(&self, o: &Rect) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
    pub fn translate(self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }
    /// Smallest rectangle containing both.
    pub fn union(&self, o: &Rect) -> Rect {
        let x = self.x.min(o.x);
        let y = self.y.min(o.y);
        Rect::new(
            x,
            y,
            self.right().max(o.right()) - x,
            self.bottom().max(o.bottom()) - y,
        )
    }
    /// Grows the rectangle by `d` on every side; a negative `d` shrinks it.
    pub fn inflate(&self, d: f32) -> Rect {
        Rect::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
    /// Rectangle spanning two opposite corners given in any order.
    pub fn from_points(a: Point, b: Point) -> Rect {
        Rect::new(
            a.x.min(b.x),
            a.y.min(b.y),
            (a.x - b.x).abs(),
            (a.y - b.y).abs(),
        )
    }
}

/// Straight (non-premultiplied) RGBA color, one byte per channel in that order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

impl Color {
    pub const BLACK: Color = Color(0, 0, 0, 255);
    pub const WHITE: Color = Color(255, 255, 255, 255);

    /// Parses brModelo 3 `"r,g,b[,a]"` text. Channels are clamped to 0..=255 and a missing alpha is opaque; `None` if r, g or b is not a number.
    pub fn parse_legacy(s: &str) -> Option<Color> {
        let mut it = s.split(',').map(|p| p.trim().parse::<i32>().ok());
        let r = it.next()??;
        let g = it.next()??;
        let b = it.next()??;
        let a = it.next().flatten().unwrap_or(255);
        let c = |v: i32| v.clamp(0, 255) as u8;
        Some(Color(c(r), c(g), c(b), c(a)))
    }

    // Unpacks java.awt.Color.getRGB(), laid out 0xAARRGGBB.
    /// Unpacks a `java.awt.Color.getRGB()` value.
    pub fn from_argb(v: i32) -> Color {
        let v = v as u32;
        Color((v >> 16) as u8, (v >> 8) as u8, v as u8, (v >> 24) as u8)
    }

    /// Packs as `0xRRGGBBAA`.
    pub fn to_rgba_u32(self) -> u32 {
        (self.0 as u32) << 24 | (self.1 as u32) << 16 | (self.2 as u32) << 8 | self.3 as u32
    }
}
