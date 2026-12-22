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
    pub fn distance(self, point: Point) -> f32 {
        ((self.x - point.x).powi(2) + (self.y - point.y).powi(2)).sqrt()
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
    /// The smallest rectangle holding every point of `pts`, or `None` when there are none.
    pub fn around(pts: &[Point]) -> Option<Rect> {
        let first = *pts.first()?;
        let (lo, hi) = pts.iter().fold((first, first), |(lo, hi), q| {
            (
                Point::new(lo.x.min(q.x), lo.y.min(q.y)),
                Point::new(hi.x.max(q.x), hi.y.max(q.y)),
            )
        });
        Some(Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y))
    }
    /// Corners of the inscribed diamond, clockwise from the top.
    pub fn diamond(&self) -> [Point; 4] {
        let center = self.center();
        [
            Point::new(center.x, self.y),
            Point::new(self.right(), center.y),
            Point::new(center.x, self.bottom()),
            Point::new(self.x, center.y),
        ]
    }
    /// `count` points evenly spaced around the inscribed ellipse, clockwise from the right.
    pub fn ellipse_points(&self, count: usize) -> Vec<Point> {
        let point = self.center();
        (0..count)
            .map(|i| {
                let angle = i as f32 / count as f32 * std::f32::consts::TAU;
                Point::new(
                    point.x + self.w / 2.0 * angle.cos(),
                    point.y + self.h / 2.0 * angle.sin(),
                )
            })
            .collect()
    }
    /// Whether `point` lies inside or on the edge.
    pub fn contains(&self, point: Point) -> bool {
        point.x >= self.x
            && point.x <= self.right()
            && point.y >= self.y
            && point.y <= self.bottom()
    }
    /// The area `self` and `rect` share, or `None` when they don't overlap.
    pub fn intersection(&self, rect: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(rect.x), self.y.max(rect.y));
        let (right, bottom) = (
            self.right().min(rect.right()),
            self.bottom().min(rect.bottom()),
        );
        (right >= x && bottom >= y).then(|| Rect::new(x, y, right - x, bottom - y))
    }

    /// Whether the interiors overlap; rectangles that only touch do not intersect.
    pub fn intersects(&self, rect: &Rect) -> bool {
        self.x < rect.right()
            && rect.x < self.right()
            && self.y < rect.bottom()
            && rect.y < self.bottom()
    }
    pub fn translate(self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }
    /// Smallest rectangle containing both.
    pub fn union(&self, rect: &Rect) -> Rect {
        let x = self.x.min(rect.x);
        let y = self.y.min(rect.y);
        Rect::new(
            x,
            y,
            self.right().max(rect.right()) - x,
            self.bottom().max(rect.bottom()) - y,
        )
    }
    /// Grows the rectangle by `margin` on every side; a negative `margin` shrinks it.
    pub fn inflate(&self, margin: f32) -> Rect {
        Rect::new(
            self.x - margin,
            self.y - margin,
            self.w + 2.0 * margin,
            self.h + 2.0 * margin,
        )
    }
    /// Rectangle spanning two opposite corners given in any order.
    pub fn from_points(corner: Point, opposite: Point) -> Rect {
        Rect::new(
            corner.x.min(opposite.x),
            corner.y.min(opposite.y),
            (corner.x - opposite.x).abs(),
            (corner.y - opposite.y).abs(),
        )
    }
}

/// The opaque color `0xRRGGBB`.
pub const fn rgb(hex: u32) -> Color {
    Color((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255)
}

/// Straight (non-premultiplied) RGBA color, one byte per channel in that order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

impl Color {
    pub const BLACK: Color = Color(0, 0, 0, 255);
    pub const WHITE: Color = Color(255, 255, 255, 255);

    /// Parses brModelo 3 `"r,g,b[,a]"` text. Channels are clamped to 0..=255 and a missing alpha is opaque; `None` if r, g or b is not a number.
    pub fn parse_brmodelo(text: &str) -> Option<Color> {
        let mut it = text.split(',').map(|p| p.trim().parse::<i32>().ok());
        let red = it.next()??;
        let green = it.next()??;
        let blue = it.next()??;
        let alpha = it.next().flatten().unwrap_or(255);
        let channel = |v: i32| v.clamp(0, 255) as u8;
        Some(Color(
            channel(red),
            channel(green),
            channel(blue),
            channel(alpha),
        ))
    }

    /// Formats as brModelo 3 `"r,g,b,a"` text, the inverse of [`Color::parse_brmodelo`].
    pub fn to_brmodelo(self) -> String {
        format!("{},{},{},{}", self.0, self.1, self.2, self.3)
    }

    /// Unpacks a `java.awt.Color.getRGB()` value, laid out `0xAARRGGBB`.
    pub fn from_argb(argb: i32) -> Color {
        let bits = argb as u32;
        Color(
            (bits >> 16) as u8,
            (bits >> 8) as u8,
            bits as u8,
            (bits >> 24) as u8,
        )
    }

    /// Parses `#rgb`, `#rrggbb` or `#rrggbbaa`, with or without the `#`; a missing alpha is opaque.
    ///
    /// ```
    /// use cardinal_core::Color;
    ///
    /// assert_eq!(Color::from_hex("#0a0"), Some(Color(0, 170, 0, 255)));
    /// assert_eq!(Color::from_hex("FF000080"), Some(Color(255, 0, 0, 128)));
    /// assert_eq!(Color::from_hex("red"), None);
    /// ```
    pub fn from_hex(code: &str) -> Option<Color> {
        let text = code.trim();
        let hex = text.strip_prefix('#').unwrap_or(text);
        let digit = |i: usize, n: usize| u8::from_str_radix(hex.get(i..i + n)?, 16).ok();
        match hex.len() {
            3 => Some(Color(
                digit(0, 1)? * 17,
                digit(1, 1)? * 17,
                digit(2, 1)? * 17,
                255,
            )),
            6 => Some(Color(digit(0, 2)?, digit(2, 2)?, digit(4, 2)?, 255)),
            8 => Some(Color(
                digit(0, 2)?,
                digit(2, 2)?,
                digit(4, 2)?,
                digit(6, 2)?,
            )),
            _ => None,
        }
    }

    /// `#RRGGBB` in upper case, leaving alpha out.
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }

    /// `#RRGGBB` in upper case, or `#RRGGBBAA` when the color is not opaque.
    pub fn to_hex_alpha(self) -> String {
        match self.3 {
            255 => self.to_hex(),
            a => format!("{}{a:02X}", self.to_hex()),
        }
    }
}
