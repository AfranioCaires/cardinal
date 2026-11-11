use cardinal_core::bpmn::{gateway, task_type, trigger, Gateway, TaskType, Trigger};
use cardinal_core::shapes::Bpmn;
use cardinal_core::{Element, Point, Rect};

use super::*;
use crate::render::glyphs;

/// Height of one line of a BPMN label.
const LINE: f32 = 15.0;
/// Size of a task's type icon and of a subprocess's plus box.
const ICON: f32 = 16.0;

/// Draws BPMN element `e` of kind `k`: events as thin, double or thick circles with their trigger inside, gateways
/// as diamonds with their marker, tasks with their type icon, collapsed subprocesses with a plus, data objects as
/// folded pages, and pools and lanes with their name down a band on the left.
pub(super) fn bpmn(cx: &mut Ctx, e: &Element, k: Bpmn, s: &Style) {
    let b = s.b;
    let stroke = cx.stroke(s.ink);
    let thick = stroke.map(|st| Stroke { width: 3.0, ..st });
    match k {
        Bpmn::Start | Bpmn::Intermediate | Bpmn::End => {
            let ring = [stroke, thick][(k == Bpmn::End) as usize];
            path(cx, glyphs::ellipse(b), true, Some(s.fill), ring);
            if k == Bpmn::Intermediate {
                path(cx, glyphs::ellipse(b.inflate(-3.0)), true, None, stroke);
            }
            let filled = k == Bpmn::End;
            trigger_icon(cx, trigger(e), b.inflate(-b.w * 0.26), filled, s);
            below(cx, e, s, b);
        }
        Bpmn::Gateway => {
            path(cx, glyphs::diamond(b), true, Some(s.fill), stroke);
            gateway_marker(cx, gateway(e), b, thick, s);
            let lines = super::wrap(e.text.trim(), b.w + 90.0, 12.0);
            let top = b.y - 6.0 - lines.len() as f32 * LINE;
            text_lines(
                cx,
                e,
                s,
                Rect::new(b.x - 45.0, top, b.w + 90.0, 0.0),
                &lines,
                12.0,
            );
        }
        Bpmn::Task | Bpmn::Subprocess => {
            path(
                cx,
                glyphs::rounded(b, 10.0f32.min(b.h * 0.2)),
                true,
                Some(s.fill),
                stroke,
            );
            task_icon(
                cx,
                task_type(e),
                Rect::new(b.x + 7.0, b.y + 7.0, ICON, ICON),
                s,
            );
            let mut r = b.inflate(-10.0);
            if k == Bpmn::Subprocess {
                let plus = Rect::new(b.center().x - 7.0, b.bottom() - 18.0, 14.0, 14.0);
                path(cx, glyphs::rect(plus), true, None, stroke);
                cross(cx, plus.inflate(-3.0), false, stroke);
                r.h -= 12.0;
            }
            let lines: Vec<String> = e
                .text
                .lines()
                .flat_map(|l| super::wrap(l.trim(), r.w, 12.5))
                .collect();
            let top = r.center().y - lines.len() as f32 * LINE / 2.0;
            text_lines(cx, e, s, Rect::new(r.x, top, r.w, 0.0), &lines, 12.5);
        }
        Bpmn::DataObject => {
            let fold = (b.w * 0.3).min(12.0);
            let page = vec![
                Point::new(b.x, b.y),
                Point::new(b.right() - fold, b.y),
                Point::new(b.right(), b.y + fold),
                Point::new(b.right(), b.bottom()),
                Point::new(b.x, b.bottom()),
            ];
            path(cx, page, true, Some(s.fill), stroke);
            let corner = vec![
                Point::new(b.right() - fold, b.y),
                Point::new(b.right() - fold, b.y + fold),
                Point::new(b.right(), b.y + fold),
            ];
            path(cx, corner, false, None, stroke);
            below(cx, e, s, b);
        }
        Bpmn::Pool | Bpmn::Lane => {
            path(cx, glyphs::rect(b), true, Some(s.fill), stroke);
            let band = glyphs::BPMN_BAND.min(b.w / 3.0);
            path(
                cx,
                vec![
                    Point::new(b.x + band, b.y),
                    Point::new(b.x + band, b.bottom()),
                ],
                false,
                None,
                stroke,
            );
            let name: Vec<char> = e.text.lines().next().unwrap_or("").trim().chars().collect();
            let step = 13.0;
            let mut y = b.center().y - name.len() as f32 * step / 2.0;
            for c in name {
                cx.text(
                    Rect::new(b.x, y, band, step),
                    c.to_string(),
                    11.5,
                    s.tc,
                    Align::Center,
                    false,
                    true,
                );
                y += step;
            }
        }
    }
}

/// Pushes the path through `pts`.
fn path(cx: &mut Ctx, pts: Vec<Point>, closed: bool, fill: Option<Rgba>, stroke: Option<Stroke>) {
    cx.out.push(Prim::Path {
        pts,
        closed,
        fill,
        stroke,
    });
}

/// Writes `lines` of the text of `e` one under the other from the top of `r`, centered across it.
fn text_lines(cx: &mut Ctx, e: &Element, s: &Style, r: Rect, lines: &[String], size: f32) {
    let mut y = r.y;
    for line in lines {
        cx.label(
            e,
            Rect::new(r.x, y, r.w, LINE),
            line,
            s.tc,
            size,
            false,
            Align::Center,
        );
        y += LINE;
    }
}

/// Writes the name of `e` under its picture `b`, as events and data objects carry it.
fn below(cx: &mut Ctx, e: &Element, s: &Style, b: Rect) {
    let w = b.w + 84.0;
    let lines: Vec<String> = e
        .text
        .lines()
        .flat_map(|l| super::wrap(l.trim(), w, 12.0))
        .collect();
    text_lines(
        cx,
        e,
        s,
        Rect::new(b.center().x - w / 2.0, b.bottom() + 4.0, w, 0.0),
        &lines,
        12.0,
    );
}

/// Two strokes crossing in `r`: an X when `diagonal` holds, else a plus.
fn cross(cx: &mut Ctx, r: Rect, diagonal: bool, stroke: Option<Stroke>) {
    let c = r.center();
    let strokes = [
        [
            (Point::new(c.x, r.y), Point::new(c.x, r.bottom())),
            (Point::new(r.x, c.y), Point::new(r.right(), c.y)),
        ],
        [
            (Point::new(r.x, r.y), Point::new(r.right(), r.bottom())),
            (Point::new(r.right(), r.y), Point::new(r.x, r.bottom())),
        ],
    ][diagonal as usize];
    for (a, b) in strokes {
        path(cx, vec![a, b], false, None, stroke);
    }
}

/// The marker inside a gateway filling `b`: an X, a plus or a circle.
fn gateway_marker(cx: &mut Ctx, g: Gateway, b: Rect, thick: Option<Stroke>, s: &Style) {
    let inner = Rect::new(b.x + b.w * 0.32, b.y + b.h * 0.32, b.w * 0.36, b.h * 0.36);
    match g {
        Gateway::Exclusive => cross(cx, inner, true, thick),
        Gateway::Parallel => cross(cx, inner.inflate(2.0), false, thick),
        Gateway::Inclusive => {
            let ring = thick.map(|st| Stroke { width: 2.5, ..st });
            path(
                cx,
                glyphs::ellipse(inner.inflate(2.0)),
                true,
                Some(s.fill),
                ring,
            );
        }
    }
}

/// The picture of trigger `t` filling `r`, filled in for events that throw rather than catch.
fn trigger_icon(cx: &mut Ctx, t: Trigger, r: Rect, filled: bool, s: &Style) {
    let stroke = cx.stroke(s.ink);
    let fill = filled.then_some(s.ink);
    match t {
        Trigger::None => {}
        Trigger::Message => envelope(
            cx,
            Rect::new(r.x, r.y + r.h * 0.18, r.w, r.h * 0.64),
            filled,
            s,
        ),
        Trigger::Timer => {
            path(cx, glyphs::ellipse(r), true, Some(s.fill), stroke);
            let c = r.center();
            let hands = vec![
                Point::new(c.x, r.y + r.h * 0.18),
                c,
                Point::new(r.right() - r.w * 0.22, c.y),
            ];
            path(cx, hands, false, None, stroke);
        }
        Trigger::Error => {
            let p = |x: f32, y: f32| Point::new(r.x + r.w * x, r.y + r.h * y);
            let bolt = vec![
                p(0.1, 0.9),
                p(0.35, 0.2),
                p(0.6, 0.55),
                p(0.9, 0.1),
                p(0.65, 0.8),
                p(0.4, 0.45),
            ];
            path(cx, bolt, true, fill, stroke);
        }
    }
}

/// An envelope filling `r`, solid when `filled` holds.
fn envelope(cx: &mut Ctx, r: Rect, filled: bool, s: &Style) {
    let stroke = cx.stroke(s.ink);
    path(
        cx,
        glyphs::rect(r),
        true,
        Some([s.fill, s.ink][filled as usize]),
        stroke,
    );
    let flap = vec![
        Point::new(r.x, r.y),
        Point::new(r.center().x, r.y + r.h * 0.55),
        Point::new(r.right(), r.y),
    ];
    let line = stroke.map(|st| Stroke {
        color: [s.ink, s.fill][filled as usize],
        ..st
    });
    path(cx, flap, false, None, line);
}

/// The icon of task type `t` filling `r`.
fn task_icon(cx: &mut Ctx, t: TaskType, r: Rect, s: &Style) {
    let stroke = cx.stroke(s.ink);
    let p = |x: f32, y: f32| Point::new(r.x + r.w * x, r.y + r.h * y);
    match t {
        TaskType::None => {}
        TaskType::User => {
            path(
                cx,
                glyphs::ellipse(Rect::new(r.x + r.w * 0.3, r.y, r.w * 0.4, r.h * 0.4)),
                true,
                Some(s.fill),
                stroke,
            );
            let body: Vec<Point> = (0..=12)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
                    p(0.5 + 0.45 * a.cos(), 1.0 + 0.55 * a.sin())
                })
                .collect();
            path(cx, body, true, Some(s.fill), stroke);
        }
        TaskType::Service => {
            let teeth: Vec<Point> = (0..16)
                .map(|i| {
                    let a = std::f32::consts::PI * i as f32 / 8.0;
                    let radius = [0.5, 0.36][i % 2];
                    p(0.5 + radius * a.cos(), 0.5 + radius * a.sin())
                })
                .collect();
            path(cx, teeth, true, Some(s.fill), stroke);
            path(
                cx,
                glyphs::ellipse(Rect::new(
                    r.x + r.w * 0.36,
                    r.y + r.h * 0.36,
                    r.w * 0.28,
                    r.h * 0.28,
                )),
                true,
                None,
                stroke,
            );
        }
        TaskType::Manual => {
            path(
                cx,
                glyphs::rounded(Rect::new(r.x, r.y + r.h * 0.35, r.w * 0.6, r.h * 0.6), 2.0),
                true,
                Some(s.fill),
                stroke,
            );
            for (y, len) in [(0.42, 1.0), (0.6, 1.0), (0.78, 0.92)] {
                path(cx, vec![p(0.6, y), p(len, y)], false, None, stroke);
            }
            path(cx, vec![p(0.25, 0.35), p(0.45, 0.08)], false, None, stroke);
        }
        TaskType::Script => {
            path(
                cx,
                glyphs::rect(Rect::new(r.x + r.w * 0.15, r.y, r.w * 0.7, r.h)),
                true,
                Some(s.fill),
                stroke,
            );
            for y in [0.25, 0.5, 0.75] {
                path(cx, vec![p(0.3, y), p(0.7, y)], false, None, stroke);
            }
        }
        TaskType::Send | TaskType::Receive => {
            envelope(
                cx,
                Rect::new(r.x, r.y + r.h * 0.15, r.w, r.h * 0.7),
                t == TaskType::Send,
                s,
            );
        }
    }
}
