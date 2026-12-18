//! A set of choices (a side bar's rows, a row of filter chips) whose hover and selection highlights are each one
//! surface that glides from item to item, instead of a fill that blinks off one item and on at the next.
use std::time::Duration;

use gpui::{
    div, px, AnyElement, App, Bounds, Div, ElementId, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, Point, RenderOnce, Rgba, StatefulInteractiveElement as _, Styled,
    Window,
};
use web_time::Instant;

use super::motion::{self, Glide};
use crate::theme::tokens::{Bezier, Motion};

/// Builds a [`Track`] laid out by `base` (its flex direction, gaps and padding).
pub fn track(id: impl Into<ElementId>, base: Div) -> Track {
    Track {
        id: id.into(),
        base,
        items: Vec::new(),
        selected: None,
        selected_fill: None,
        hover_fill: None,
        radius: px(0.0),
    }
}

/// The items, drawn without fills of their own, over the gliding highlights.
#[derive(IntoElement)]
pub struct Track {
    id: ElementId,
    base: Div,
    items: Vec<AnyElement>,
    selected: Option<usize>,
    selected_fill: Option<Rgba>,
    hover_fill: Option<Rgba>,
    radius: Pixels,
}

impl Track {
    pub fn item(mut self, item: impl IntoElement) -> Self {
        self.items.push(item.into_any_element());
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.items
            .extend(items.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// The selected item, under a highlight of `fill`.
    pub fn selected(mut self, selected: Option<usize>, fill: Rgba) -> Self {
        self.selected = selected;
        self.selected_fill = Some(fill);
        self
    }

    /// The fill under the item the pointer is on.
    pub fn hover(mut self, fill: Rgba) -> Self {
        self.hover_fill = Some(fill);
        self
    }

    pub fn rounded(mut self, radius: Pixels) -> Self {
        self.radius = radius;
        self
    }
}

/// The highlights' positions are read from the items' last layout, so the children ahead of the items are counted.
const PROBE: usize = 0;
const AHEAD: usize = 3;

#[derive(Default)]
struct TrackState {
    /// The items' bounds in the window, from their last layout.
    items: Vec<Bounds<Pixels>>,
    /// Where the highlights' coordinates start, in the window.
    origin: Point<Pixels>,
    hovered: Option<usize>,
    hover: Highlight,
    selection: Highlight,
}

/// One gliding highlight: its rectangle relative to the track and its opacity.
#[derive(Default)]
struct Highlight {
    rect: Option<[Glide; 4]>,
    alpha: Option<Glide>,
    /// The item it last headed for, and that item's bounds then.
    on: Option<(usize, [f32; 4])>,
}

/// One frame of a [`Highlight`].
struct Placed {
    rect: [f32; 4],
    alpha: f32,
    moving: bool,
}

impl Highlight {
    /// Sends the highlight to `target` (`None` fades it out where it is) and samples it at `now`. A highlight that
    /// was hidden appears on its item without travelling; one already showing glides over `travel`. An item that only
    /// moved because the layout did takes the highlight with it at once.
    fn head(
        &mut self,
        target: Option<(usize, [f32; 4])>,
        now: Instant,
        travel: Duration,
        fade: Duration,
        curve: Bezier,
    ) -> Option<Placed> {
        let alpha = self.alpha.get_or_insert_with(|| Glide::new(0.0, now));
        let showing = alpha.sample(now, curve).0 > 0.01;
        if let Some((index, rect)) = target {
            let relaid = self.on.is_some_and(|(on, was)| on == index && was != rect);
            let snap = !showing || relaid;
            match (&mut self.rect, snap) {
                (Some(glides), false) => {
                    for (glide, to) in glides.iter_mut().zip(rect) {
                        glide.retarget(to, now, travel, curve);
                    }
                }
                (glides, _) => *glides = Some(rect.map(|value| Glide::new(value, now))),
            }
            alpha.retarget(1.0, now, fade, curve);
            self.on = Some((index, rect));
        } else {
            alpha.retarget(0.0, now, fade, curve);
            self.on = None;
        }
        let (alpha, fading) = alpha.sample(now, curve);
        let glides = self.rect.as_ref()?;
        let mut moving = fading;
        let rect = glides.map(|glide| {
            let (value, still_moving) = glide.sample(now, curve);
            moving |= still_moving;
            value
        });
        Some(Placed {
            rect,
            alpha,
            moving,
        })
    }
}

fn relative(bounds: Bounds<Pixels>, origin: Point<Pixels>) -> [f32; 4] {
    [
        f32::from(bounds.origin.x - origin.x),
        f32::from(bounds.origin.y - origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height),
    ]
}

fn surface(placed: &Placed, fill: Rgba, radius: Pixels) -> Div {
    let [x, y, w, h] = placed.rect;
    div()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(w))
        .h(px(h))
        .rounded(radius)
        .bg(Rgba {
            a: fill.a * placed.alpha,
            ..fill
        })
}

impl RenderOnce for Track {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| TrackState::default());
        let tokens: Motion = motion::tokens(cx);
        let now = motion::now(cx);
        let (hover, selection) = state.update(cx, |track, _| {
            let target = |index: Option<usize>, track: &TrackState| {
                index.and_then(|index| {
                    let bounds = track.items.get(index)?;
                    Some((index, relative(*bounds, track.origin)))
                })
            };
            let hover_target = target(track.hovered, track);
            let selection_target = target(self.selected, track);
            let curve = tokens.easing_move;
            let hover = track
                .hover
                .head(hover_target, now, tokens.glide, tokens.fast, curve);
            let selection =
                track
                    .selection
                    .head(selection_target, now, tokens.slide, Duration::ZERO, curve);
            (hover, selection)
        });
        if hover.as_ref().is_some_and(|placed| placed.moving)
            || selection.as_ref().is_some_and(|placed| placed.moving)
        {
            window.request_animation_frame();
        }
        let radius = self.radius;
        let hover = hover
            .zip(self.hover_fill)
            .map(|(placed, fill)| surface(&placed, fill, radius));
        let selection = selection
            .zip(self.selected_fill)
            .map(|(placed, fill)| surface(&placed, fill, radius));
        let on_layout = state.clone();
        let on_move = state.clone();
        let on_leave = state;
        self.base
            .relative()
            .child(div().absolute().left_0().top_0().size_0())
            .child(hover.unwrap_or_else(div))
            .child(selection.unwrap_or_else(div))
            .children(self.items)
            .on_children_prepainted(move |bounds, _, cx| {
                on_layout.update(cx, |track, cx| {
                    let origin = bounds.get(PROBE).map(|probe| probe.origin);
                    let items = bounds.get(AHEAD..).unwrap_or_default();
                    if origin != Some(track.origin) || items != track.items.as_slice() {
                        track.origin = origin.unwrap_or_default();
                        track.items = items.to_vec();
                        cx.notify();
                    }
                })
            })
            .on_mouse_move(move |event, _, cx| {
                on_move.update(cx, |track, cx| {
                    let hovered = track
                        .items
                        .iter()
                        .position(|bounds| bounds.contains(&event.position));
                    if hovered != track.hovered {
                        track.hovered = hovered;
                        cx.notify();
                    }
                })
            })
            .id(self.id)
            .on_hover(move |hovered, _, cx| {
                if !hovered {
                    on_leave.update(cx, |track, cx| {
                        if track.hovered.take().is_some() {
                            cx.notify();
                        }
                    })
                }
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_highlight_appears_in_place_then_glides_to_the_next_item_and_fades_where_it_is() {
        let curve = Motion::new(false).easing_move;
        let start = Instant::now();
        let mut highlight = Highlight::default();
        let first = [0.0, 0.0, 100.0, 32.0];
        let placed = highlight
            .head(Some((0, first)), start, ms(150), ms(120), curve)
            .unwrap();
        assert_eq!(placed.rect, first, "a hidden highlight does not travel in");
        assert!(placed.moving && placed.alpha < 1.0);

        let later = start + ms(200);
        let second = [0.0, 36.0, 100.0, 32.0];
        let midway = highlight
            .head(Some((1, second)), later, ms(150), ms(120), curve)
            .unwrap();
        assert_eq!(
            midway.rect, first,
            "the glide starts where the highlight is"
        );
        let gliding = highlight
            .head(Some((1, second)), later + ms(50), ms(150), ms(120), curve)
            .unwrap();
        assert!(
            0.0 < gliding.rect[1] && gliding.rect[1] < 36.0,
            "{:?}",
            gliding.rect
        );
        let landed = highlight
            .head(Some((1, second)), later + ms(150), ms(150), ms(120), curve)
            .unwrap();
        assert_eq!((landed.rect, landed.moving), (second, false));

        let leaving = later + ms(400);
        highlight.head(None, leaving, ms(150), ms(120), curve);
        let gone = highlight
            .head(None, leaving + ms(120), ms(150), ms(120), curve)
            .unwrap();
        assert_eq!((gone.rect, gone.alpha), (second, 0.0));
    }

    #[test]
    fn an_item_moved_by_the_layout_takes_its_highlight_along_at_once() {
        let curve = Motion::new(false).easing_move;
        let start = Instant::now();
        let mut highlight = Highlight::default();
        highlight.head(
            Some((2, [0.0, 0.0, 80.0, 28.0])),
            start,
            ms(250),
            ms(120),
            curve,
        );
        let wider = [0.0, 0.0, 120.0, 28.0];
        let placed = highlight
            .head(Some((2, wider)), start + ms(300), ms(250), ms(120), curve)
            .unwrap();
        assert_eq!(placed.rect, wider);
    }
}
