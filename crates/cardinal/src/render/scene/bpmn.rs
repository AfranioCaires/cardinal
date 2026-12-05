use cardinal_core::bpmn::{gateway, task_type, trigger, Gateway, TaskType, Trigger};
use cardinal_core::shapes::Bpmn;
use cardinal_core::{Element, Point, Rect};

use super::*;
use crate::render::glyphs;

/// Height of one line of a BPMN label.
const LINE: f32 = 15.0;
/// Size of a task's type icon and of a subprocess's plus box.
const ICON: f32 = 16.0;

/// Draws BPMN element `element` of kind `bpmn`: events as thin, double or thick circles with their trigger inside,
/// gateways as diamonds with their marker, tasks with their type icon, collapsed subprocesses with a plus, data objects
/// as folded pages, and pools and lanes with their name down a band on the left.
pub(super) fn bpmn(cx: &mut Ctx, element: &Element, bpmn: Bpmn, style: &Style) {
    let bounds = style.bounds;
    let stroke = cx.outline(style.ink);
    let thick = stroke.map(|st| Stroke { width: 3.0, ..st });
    match bpmn {
        Bpmn::Start | Bpmn::Intermediate | Bpmn::End => {
            let ring = [stroke, thick][(bpmn == Bpmn::End) as usize];
            path(cx, glyphs::ellipse(bounds), true, Some(style.fill), ring);
            if bpmn == Bpmn::Intermediate {
                path(
                    cx,
                    glyphs::ellipse(bounds.inflate(-3.0)),
                    true,
                    None,
                    stroke,
                );
            }
            let filled = bpmn == Bpmn::End;
            trigger_icon(
                cx,
                trigger(element),
                bounds.inflate(-bounds.w * 0.26),
                filled,
                style,
            );
            below(cx, element, style, bounds);
        }
        Bpmn::Gateway => {
            path(cx, glyphs::diamond(bounds), true, Some(style.fill), stroke);
            gateway_marker(cx, gateway(element), bounds, thick, style);
            let lines = super::wrap(element.text.trim(), bounds.w + 90.0, 12.0);
            let top = bounds.y - 6.0 - lines.len() as f32 * LINE;
            text_lines(
                cx,
                element,
                style,
                Rect::new(bounds.x - 45.0, top, bounds.w + 90.0, 0.0),
                &lines,
                12.0,
            );
        }
        Bpmn::Task | Bpmn::Subprocess => {
            path(
                cx,
                glyphs::rounded(bounds, 10.0f32.min(bounds.h * 0.2)),
                true,
                Some(style.fill),
                stroke,
            );
            task_icon(
                cx,
                task_type(element),
                Rect::new(bounds.x + 7.0, bounds.y + 7.0, ICON, ICON),
                style,
            );
            let mut rect = bounds.inflate(-10.0);
            if bpmn == Bpmn::Subprocess {
                let plus = Rect::new(bounds.center().x - 7.0, bounds.bottom() - 18.0, 14.0, 14.0);
                path(cx, glyphs::rect(plus), true, None, stroke);
                cross(cx, plus.inflate(-3.0), false, stroke);
                rect.h -= 12.0;
            }
            cx.centered_lines(element, rect, style.tc, 12.5, LINE);
        }
        Bpmn::DataObject => {
            let fold = (bounds.w * 0.3).min(12.0);
            let page = vec![
                Point::new(bounds.x, bounds.y),
                Point::new(bounds.right() - fold, bounds.y),
                Point::new(bounds.right(), bounds.y + fold),
                Point::new(bounds.right(), bounds.bottom()),
                Point::new(bounds.x, bounds.bottom()),
            ];
            path(cx, page, true, Some(style.fill), stroke);
            let corner = vec![
                Point::new(bounds.right() - fold, bounds.y),
                Point::new(bounds.right() - fold, bounds.y + fold),
                Point::new(bounds.right(), bounds.y + fold),
            ];
            path(cx, corner, false, None, stroke);
            below(cx, element, style, bounds);
        }
        Bpmn::Pool | Bpmn::Lane => {
            path(cx, glyphs::rect(bounds), true, Some(style.fill), stroke);
            let band = glyphs::BPMN_BAND.min(bounds.w / 3.0);
            path(
                cx,
                vec![
                    Point::new(bounds.x + band, bounds.y),
                    Point::new(bounds.x + band, bounds.bottom()),
                ],
                false,
                None,
                stroke,
            );
            let name: Vec<char> = element
                .text
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .chars()
                .collect();
            let step = 13.0;
            let mut y = bounds.center().y - name.len() as f32 * step / 2.0;
            for letter in name {
                cx.text(
                    Rect::new(bounds.x, y, band, step),
                    letter.to_string(),
                    11.5,
                    style.tc,
                    Align::Center,
                    false,
                    true,
                );
                y += step;
            }
        }
    }
}

fn path(cx: &mut Ctx, pts: Vec<Point>, closed: bool, fill: Option<Rgba>, stroke: Option<Stroke>) {
    cx.out.push(Prim::Path {
        pts,
        closed,
        fill,
        stroke,
    });
}

/// Writes `lines` of the text of `element` one under the other from the top of `rect`, centered across it.
fn text_lines(
    cx: &mut Ctx,
    element: &Element,
    style: &Style,
    rect: Rect,
    lines: &[String],
    size: f32,
) {
    let mut y = rect.y;
    for line in lines {
        cx.label(
            element,
            Rect::new(rect.x, y, rect.w, LINE),
            line,
            style.tc,
            size,
            false,
            Align::Center,
        );
        y += LINE;
    }
}

/// Writes the name of `element` under its picture `bounds`, as events and data objects carry it.
fn below(cx: &mut Ctx, element: &Element, style: &Style, bounds: Rect) {
    let w = bounds.w + 84.0;
    let lines: Vec<String> = element
        .text
        .lines()
        .flat_map(|l| super::wrap(l.trim(), w, 12.0))
        .collect();
    text_lines(
        cx,
        element,
        style,
        Rect::new(bounds.center().x - w / 2.0, bounds.bottom() + 4.0, w, 0.0),
        &lines,
        12.0,
    );
}

/// Two strokes crossing in `rect`: an X when `diagonal` holds, else a plus.
fn cross(cx: &mut Ctx, rect: Rect, diagonal: bool, stroke: Option<Stroke>) {
    let point = rect.center();
    let strokes = [
        [
            (
                Point::new(point.x, rect.y),
                Point::new(point.x, rect.bottom()),
            ),
            (
                Point::new(rect.x, point.y),
                Point::new(rect.right(), point.y),
            ),
        ],
        [
            (
                Point::new(rect.x, rect.y),
                Point::new(rect.right(), rect.bottom()),
            ),
            (
                Point::new(rect.right(), rect.y),
                Point::new(rect.x, rect.bottom()),
            ),
        ],
    ][diagonal as usize];
    for (start, point) in strokes {
        path(cx, vec![start, point], false, None, stroke);
    }
}

/// The marker inside a gateway filling `bounds`: an X, a plus or a circle.
fn gateway_marker(
    cx: &mut Ctx,
    gateway: Gateway,
    bounds: Rect,
    thick: Option<Stroke>,
    style: &Style,
) {
    let inner = Rect::new(
        bounds.x + bounds.w * 0.32,
        bounds.y + bounds.h * 0.32,
        bounds.w * 0.36,
        bounds.h * 0.36,
    );
    match gateway {
        Gateway::Exclusive => cross(cx, inner, true, thick),
        Gateway::Parallel => cross(cx, inner.inflate(2.0), false, thick),
        Gateway::Inclusive => {
            let ring = thick.map(|st| Stroke { width: 2.5, ..st });
            path(
                cx,
                glyphs::ellipse(inner.inflate(2.0)),
                true,
                Some(style.fill),
                ring,
            );
        }
    }
}

/// The picture of trigger `trigger` filling `rect`, filled in for events that throw rather than catch.
fn trigger_icon(cx: &mut Ctx, trigger: Trigger, rect: Rect, filled: bool, style: &Style) {
    let stroke = cx.outline(style.ink);
    let fill = filled.then_some(cx.solid(style.ink));
    match trigger {
        Trigger::None => {}
        Trigger::Message => envelope(
            cx,
            Rect::new(rect.x, rect.y + rect.h * 0.18, rect.w, rect.h * 0.64),
            filled,
            style,
        ),
        Trigger::Timer => {
            path(cx, glyphs::ellipse(rect), true, Some(style.fill), stroke);
            let point = rect.center();
            let hands = vec![
                Point::new(point.x, rect.y + rect.h * 0.18),
                point,
                Point::new(rect.right() - rect.w * 0.22, point.y),
            ];
            path(cx, hands, false, None, stroke);
        }
        Trigger::Error => {
            let at = |x: f32, y: f32| Point::new(rect.x + rect.w * x, rect.y + rect.h * y);
            let bolt = vec![
                at(0.1, 0.9),
                at(0.35, 0.2),
                at(0.6, 0.55),
                at(0.9, 0.1),
                at(0.65, 0.8),
                at(0.4, 0.45),
            ];
            path(cx, bolt, true, fill, stroke);
        }
    }
}

/// An envelope filling `rect`, solid when `filled` holds.
fn envelope(cx: &mut Ctx, rect: Rect, filled: bool, style: &Style) {
    let stroke = cx.outline(style.ink);
    path(
        cx,
        glyphs::rect(rect),
        true,
        Some([style.fill, cx.solid(style.ink)][filled as usize]),
        stroke,
    );
    let flap = vec![
        Point::new(rect.x, rect.y),
        Point::new(rect.center().x, rect.y + rect.h * 0.55),
        Point::new(rect.right(), rect.y),
    ];
    let line = stroke.map(|st| Stroke {
        color: [cx.solid(style.ink), style.fill][filled as usize],
        ..st
    });
    path(cx, flap, false, None, line);
}

/// The icon of task type `task_type` filling `rect`.
fn task_icon(cx: &mut Ctx, task_type: TaskType, rect: Rect, style: &Style) {
    let stroke = cx.outline(style.ink);
    let at = |x: f32, y: f32| Point::new(rect.x + rect.w * x, rect.y + rect.h * y);
    match task_type {
        TaskType::None => {}
        TaskType::User => {
            path(
                cx,
                glyphs::ellipse(Rect::new(
                    rect.x + rect.w * 0.3,
                    rect.y,
                    rect.w * 0.4,
                    rect.h * 0.4,
                )),
                true,
                Some(style.fill),
                stroke,
            );
            let body: Vec<Point> = (0..=12)
                .map(|i| {
                    let angle = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
                    at(0.5 + 0.45 * angle.cos(), 1.0 + 0.55 * angle.sin())
                })
                .collect();
            path(cx, body, true, Some(style.fill), stroke);
        }
        TaskType::Service => {
            let teeth: Vec<Point> = (0..16)
                .map(|i| {
                    let angle = std::f32::consts::PI * i as f32 / 8.0;
                    let radius = [0.5, 0.36][i % 2];
                    at(0.5 + radius * angle.cos(), 0.5 + radius * angle.sin())
                })
                .collect();
            path(cx, teeth, true, Some(style.fill), stroke);
            path(
                cx,
                glyphs::ellipse(Rect::new(
                    rect.x + rect.w * 0.36,
                    rect.y + rect.h * 0.36,
                    rect.w * 0.28,
                    rect.h * 0.28,
                )),
                true,
                None,
                stroke,
            );
        }
        TaskType::Manual => {
            path(
                cx,
                glyphs::rounded(
                    Rect::new(rect.x, rect.y + rect.h * 0.35, rect.w * 0.6, rect.h * 0.6),
                    2.0,
                ),
                true,
                Some(style.fill),
                stroke,
            );
            for (y, len) in [(0.42, 1.0), (0.6, 1.0), (0.78, 0.92)] {
                path(cx, vec![at(0.6, y), at(len, y)], false, None, stroke);
            }
            path(
                cx,
                vec![at(0.25, 0.35), at(0.45, 0.08)],
                false,
                None,
                stroke,
            );
        }
        TaskType::Script => {
            path(
                cx,
                glyphs::rect(Rect::new(
                    rect.x + rect.w * 0.15,
                    rect.y,
                    rect.w * 0.7,
                    rect.h,
                )),
                true,
                Some(style.fill),
                stroke,
            );
            for y in [0.25, 0.5, 0.75] {
                path(cx, vec![at(0.3, y), at(0.7, y)], false, None, stroke);
            }
        }
        TaskType::Send | TaskType::Receive => {
            envelope(
                cx,
                Rect::new(rect.x, rect.y + rect.h * 0.15, rect.w, rect.h * 0.7),
                task_type == TaskType::Send,
                style,
            );
        }
    }
}
