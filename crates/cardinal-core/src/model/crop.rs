use serde::{Deserialize, Serialize};

use crate::geom::Rect;

/// The part of an image an element shows, in pixels of the image as stored, as Excalidraw keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Width of the whole image, in pixels.
    pub natural_w: f32,
    /// Height of the whole image, in pixels.
    pub natural_h: f32,
}

impl Crop {
    /// The smallest part that can be shown, in pixels of the image.
    const MIN: f32 = 4.0;

    /// The whole of an image `natural_w` by `natural_h` pixels.
    pub fn whole_image(natural_w: f32, natural_h: f32) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: natural_w,
            h: natural_h,
            natural_w,
            natural_h,
        }
    }

    /// Where the whole image lies on the page when its cropped part is drawn over `shown`.
    pub fn whole(&self, shown: Rect) -> Rect {
        let (kx, ky) = (shown.w / self.w.max(1e-3), shown.h / self.h.max(1e-3));
        Rect::new(
            shown.x - self.x * kx,
            shown.y - self.y * ky,
            self.natural_w * kx,
            self.natural_h * ky,
        )
    }

    /// The crop that shows the part `shown` of an image drawn whole over `whole`, kept inside the image.
    pub fn showing(&self, shown: Rect, whole: Rect) -> Self {
        let (kx, ky) = (
            self.natural_w / whole.w.max(1e-3),
            self.natural_h / whole.h.max(1e-3),
        );
        let x = ((shown.x - whole.x) * kx).clamp(0.0, self.natural_w - Self::MIN);
        let y = ((shown.y - whole.y) * ky).clamp(0.0, self.natural_h - Self::MIN);
        Self {
            x,
            y,
            w: (shown.w * kx).clamp(Self::MIN, self.natural_w - x),
            h: (shown.h * ky).clamp(Self::MIN, self.natural_h - y),
            ..*self
        }
    }

    /// Whether it shows the whole image.
    pub fn is_whole(&self) -> bool {
        self.x <= 0.5
            && self.y <= 0.5
            && self.w >= self.natural_w - 0.5
            && self.h >= self.natural_h - 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_image_lies_around_what_is_shown() {
        let c = Crop {
            x: 50.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
            natural_w: 200.0,
            natural_h: 100.0,
        };
        let whole = c.whole(Rect::new(10.0, 10.0, 50.0, 50.0));
        assert_eq!(whole, Rect::new(-15.0, 10.0, 100.0, 50.0));
        let back = c.showing(Rect::new(10.0, 10.0, 50.0, 50.0), whole);
        assert_eq!(back, c);
        let wider = c.showing(Rect::new(-40.0, 10.0, 200.0, 50.0), whole);
        assert_eq!((wider.x, wider.w), (0.0, 200.0));
        assert!(wider.is_whole());
    }
}
