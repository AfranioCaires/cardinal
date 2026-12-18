//! Level of detail: how much of a drawing is worth drawing at a zoom.
//!
//! Zoom is cut into bands of half an octave below 1. Every decision in a band is taken at the band's highest zoom,
//! so it never removes something that would be bigger on screen than the threshold allows, and a band is only left
//! a quarter of a band past its edge, so zooming back and forth across an edge does not switch the detail on every
//! frame. At zoom 1 and above there is no band: everything is drawn as it is.

use crate::geom::Point;

/// Below this many pixels on screen an element is drawn as one rectangle of its color.
pub const TINY_PX: f32 = 4.0;
/// Below this many pixels on screen an element is drawn without its icons.
pub const SMALL_PX: f32 = 24.0;
/// Text whose font is smaller than this many pixels on screen is not drawn.
pub const TEXT_PX: f32 = 4.0;
/// Below this many pixels on screen a picture is drawn as a rectangle of its color.
pub const PICTURE_TINY_PX: f32 = 8.0;
/// How far, in screen pixels, a simplified stroke may stray from the stroke drawn.
pub const STRAY_PX: f32 = 0.25;
/// Strokes with fewer points are drawn as they are.
pub const SIMPLIFY_FROM: usize = 16;

/// How far past its edge, in bands, the zoom goes before the band changes.
const HYSTERESIS: f32 = 0.25;

/// A band of zoom below 1, half an octave wide: band `b` holds the zooms from `2^(b/2)` up to `2^((b+1)/2)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Band(i16);

impl Band {
    /// The band to draw `zoom` in, after `previous`: `previous` while `zoom` stays within a quarter band of it, and
    /// `None`, full detail, from zoom 1 up.
    pub fn of(previous: Option<Band>, zoom: f32) -> Option<Band> {
        if !(zoom > 0.0 && zoom < 1.0) {
            return None;
        }
        let at = 2.0 * zoom.log2();
        if let Some(band) = previous {
            let low = f32::from(band.0) - HYSTERESIS;
            let high = f32::from(band.0) + 1.0 + HYSTERESIS;
            if (low..high).contains(&at) {
                return previous;
            }
        }
        Some(Band(at.floor().max(f32::from(i16::MIN)) as i16))
    }

    /// The highest zoom of the band, at which its decisions are taken.
    pub fn zoom(self) -> f32 {
        ((f32::from(self.0) + 1.0) / 2.0).exp2().min(1.0)
    }
}

/// The points of `pts` that keep the polyline within `tolerance` of itself (Douglas and Peucker, 1973), first and
/// last always kept.
pub fn simplify(pts: &[Point], tolerance: f32) -> Vec<Point> {
    let (Some(first), Some(last)) = (pts.first(), pts.last()) else {
        return Vec::new();
    };
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    for end in [0, pts.len() - 1] {
        if let Some(k) = keep.get_mut(end) {
            *k = true;
        }
    }
    let mut spans = vec![(0, pts.len() - 1)];
    while let Some((from, to)) = spans.pop() {
        let (Some(a), Some(b)) = (pts.get(from), pts.get(to)) else {
            continue;
        };
        let farthest = (from + 1..to)
            .filter_map(|i| pts.get(i).map(|p| (i, off_segment(*p, *a, *b))))
            .max_by(|x, y| x.1.total_cmp(&y.1));
        let Some((i, distance)) = farthest else {
            continue;
        };
        if distance > tolerance {
            if let Some(k) = keep.get_mut(i) {
                *k = true;
            }
            spans.push((from, i));
            spans.push((i, to));
        }
    }
    let kept: Vec<Point> = pts
        .iter()
        .zip(&keep)
        .filter(|(_, k)| **k)
        .map(|(p, _)| *p)
        .collect();
    if kept.len() < 2 {
        return vec![*first, *last];
    }
    kept
}

/// Tells a canvas zoomed out below 1 when it is being panned, so the paths painted for one place can be shifted to
/// the next instead of being built again, and when it has come to rest and is painted afresh.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Panning {
    /// The scene, zoom and origin of the last frame.
    last: Option<(u64, f32, Point)>,
    moving: bool,
}

impl Panning {
    /// Notes a frame of scene `scene` at `zoom`, its origin at `origin` on screen, and says whether to paint it
    /// shifted: the same scene, at the same zoom below 1, has moved since the view last rested.
    pub fn frame(&mut self, scene: u64, zoom: f32, origin: Point) -> bool {
        let same = self
            .last
            .is_some_and(|(last, at_zoom, _)| last == scene && at_zoom == zoom);
        let moved = same && self.last.is_some_and(|(_, _, at)| at != origin);
        self.moving = (self.moving && same) || moved;
        self.last = Some((scene, zoom, origin));
        self.moving && zoom < 1.0
    }

    /// Notes that the view came to rest, and says whether it was being panned and so needs painting afresh.
    pub fn rest(&mut self) -> bool {
        std::mem::take(&mut self.moving)
    }
}

/// Distance from `p` to the segment from `a` to `b`.
fn off_segment(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length = dx * dx + dy * dy;
    if length == 0.0 {
        return p.distance(a);
    }
    let t = (((p.x - a.x) * dx + (p.y - a.y) * dy) / length).clamp(0.0, 1.0);
    p.distance(Point::new(a.x + t * dx, a.y + t * dy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_detail_from_zoom_one_up() {
        assert_eq!(Band::of(None, 1.0), None);
        assert_eq!(Band::of(None, 3.0), None);
        assert_eq!(Band::of(Band::of(None, 0.9), 1.01), None);
        assert_eq!(Band::of(None, 0.0), None);
    }

    #[test]
    fn a_band_is_half_an_octave_judged_at_its_top() {
        let band = Band::of(None, 0.9).unwrap();
        assert_eq!(band.zoom(), 1.0);
        let band = Band::of(None, 0.6).unwrap();
        assert!((band.zoom() - 0.5f32.sqrt()).abs() < 1e-6);
        let band = Band::of(None, 0.15).unwrap();
        assert!(band.zoom() >= 0.15 && band.zoom() < 0.15 * 2f32.sqrt());
    }

    #[test]
    fn a_band_holds_a_quarter_band_past_its_edges() {
        let band = Band::of(None, 0.6);
        let edge = 0.5f32.sqrt();
        assert_eq!(Band::of(band, edge * 1.02), band);
        assert_eq!(Band::of(band, 0.499), band);
        assert_ne!(Band::of(band, edge * 1.2), band);
        assert_ne!(Band::of(band, 0.4), band);
        let below = Band::of(None, 0.49);
        assert_eq!(Band::of(below, 0.51), below);
    }

    #[test]
    fn a_zoomed_out_scene_is_shifted_once_it_moves_and_until_it_rests() {
        let mut panning = Panning::default();
        let at = |x: f32| Point::new(x, 0.0);
        assert!(!panning.frame(1, 0.2, at(0.0)));
        assert!(!panning.frame(1, 0.2, at(0.0)));
        assert!(panning.frame(1, 0.2, at(5.0)));
        assert!(panning.frame(1, 0.2, at(5.0)));
        assert!(panning.rest());
        assert!(!panning.frame(1, 0.2, at(5.0)));
        assert!(!panning.rest());
        assert!(panning.frame(1, 0.2, at(9.0)));
    }

    #[test]
    fn a_new_scene_or_zoom_is_painted_afresh() {
        let mut panning = Panning::default();
        let at = |x: f32| Point::new(x, 0.0);
        panning.frame(1, 0.2, at(0.0));
        assert!(panning.frame(1, 0.2, at(5.0)));
        assert!(!panning.frame(2, 0.2, at(5.0)), "an edit, theme or band");
        assert!(panning.frame(2, 0.2, at(6.0)));
        assert!(!panning.frame(2, 0.25, at(9.0)), "a zoom");
        assert!(!panning.rest());
    }

    #[test]
    fn a_scene_at_full_zoom_is_never_shifted() {
        let mut panning = Panning::default();
        panning.frame(1, 1.0, Point::new(0.0, 0.0));
        assert!(!panning.frame(1, 1.0, Point::new(5.0, 0.0)));
    }

    #[test]
    fn simplifying_keeps_the_ends_and_the_corners() {
        let straight: Vec<Point> = (0..20).map(|i| Point::new(i as f32, 0.0)).collect();
        assert_eq!(
            simplify(&straight, 0.1),
            vec![Point::new(0.0, 0.0), Point::new(19.0, 0.0)]
        );
        let corner = [
            Point::new(0.0, 0.0),
            Point::new(5.0, 0.05),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
        ];
        assert_eq!(
            simplify(&corner, 0.1),
            vec![corner[0], corner[2], corner[3]]
        );
        assert_eq!(simplify(&corner, 0.01), corner.to_vec());
        assert_eq!(simplify(&corner[..1], 1.0), vec![corner[0]]);
        assert!(simplify(&[], 1.0).is_empty());
    }

    #[test]
    fn a_simplified_stroke_stays_within_the_tolerance() {
        let wave: Vec<Point> = (0..400)
            .map(|i| {
                let x = i as f32 * 0.5;
                Point::new(x, (x * 0.3).sin() * 20.0)
            })
            .collect();
        let kept = simplify(&wave, 0.5);
        assert!(kept.len() < wave.len() / 4, "{} points kept", kept.len());
        for p in &wave {
            let nearest = kept
                .windows(2)
                .map(|pair| off_segment(*p, pair[0], pair[1]))
                .fold(f32::INFINITY, f32::min);
            assert!(nearest <= 0.5 + 1e-4, "{p:?} is {nearest} away");
        }
    }
}
