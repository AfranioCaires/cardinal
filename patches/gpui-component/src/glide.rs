//! A highlight that glides from row to row of a menu or a list instead of
//! blinking off one row and on at the next.

use std::time::Duration;

use gpui::{Bounds, Pixels, point, px, size};
use gpui_base::Easing;
use instant::Instant;

/// Where a row highlight is and where it is heading.
#[derive(Clone, Debug, Default)]
pub(crate) struct RowGlide {
    /// The row it heads for, by the caller's index, and that row's bounds.
    to: Option<(usize, Bounds<Pixels>)>,
    /// Where the glide started and when; `None` once the highlight rests.
    from: Option<(Bounds<Pixels>, Instant, Duration)>,
}

impl RowGlide {
    /// Sends the highlight to `target` and returns where it is now and
    /// whether it still moves.
    ///
    /// A highlight that was hidden appears on its row without travelling; one
    /// already showing glides there over `duration`. A row that only moved
    /// because the layout or the scroll did takes its highlight along at once.
    pub(crate) fn head(
        &mut self,
        target: Option<(usize, Bounds<Pixels>)>,
        now: Instant,
        duration: Duration,
        easing: &Easing,
    ) -> (Option<Bounds<Pixels>>, bool) {
        if target != self.to {
            let current = self.sample(now, easing).0;
            let glides = match (self.to, target, current) {
                (Some((was, _)), Some((index, _)), Some(_)) => was != index,
                _ => false,
            };
            self.from = match current {
                Some(current) if glides && !duration.is_zero() => Some((current, now, duration)),
                _ => None,
            };
            self.to = target;
        }
        self.sample(now, easing)
    }

    fn sample(&self, now: Instant, easing: &Easing) -> (Option<Bounds<Pixels>>, bool) {
        let Some((_, to)) = self.to else {
            return (None, false);
        };
        let Some((from, started, duration)) = self.from else {
            return (Some(to), false);
        };
        let elapsed = if now > started {
            now - started
        } else {
            Duration::ZERO
        };
        let t = elapsed.as_secs_f32() / duration.as_secs_f32();
        if t >= 1. {
            return (Some(to), false);
        }
        let k = easing.sample(t);
        let lerp = |a: Pixels, b: Pixels| a + (b - a) * k;
        let bounds = Bounds {
            origin: point(
                lerp(from.origin.x, to.origin.x),
                lerp(from.origin.y, to.origin.y),
            ),
            size: size(
                lerp(from.size.width, to.size.width).max(px(0.)),
                lerp(from.size.height, to.size.height).max(px(0.)),
            ),
        };
        (Some(bounds), true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(y: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(0.), px(y)),
            size: size(px(100.), px(28.)),
        }
    }

    #[test]
    fn a_highlight_appears_in_place_glides_between_rows_and_follows_a_scroll_at_once() {
        let easing = Easing::Linear;
        let start = Instant::now();
        let mut glide = RowGlide::default();
        let duration = Duration::from_millis(100);
        assert_eq!(
            glide.head(Some((0, row(0.))), start, duration, &easing),
            (Some(row(0.)), false)
        );
        let (midway, moving) = glide.head(Some((1, row(28.))), start, duration, &easing);
        assert_eq!((midway, moving), (Some(row(0.)), true));
        let (half, _) = glide.head(
            Some((1, row(28.))),
            start + Duration::from_millis(50),
            duration,
            &easing,
        );
        assert_eq!(half, Some(row(14.)));
        let scrolled = glide.head(
            Some((1, row(10.))),
            start + Duration::from_millis(60),
            duration,
            &easing,
        );
        assert_eq!(scrolled, (Some(row(10.)), false));
        assert_eq!(glide.head(None, start, duration, &easing), (None, false));
        assert_eq!(
            glide.head(Some((3, row(84.))), start, duration, &easing),
            (Some(row(84.)), false)
        );
    }
}
