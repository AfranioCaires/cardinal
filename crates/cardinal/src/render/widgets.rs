use cardinal_core::shapes::Widget;
use cardinal_core::{Point, Rect};

use super::glyphs::{ellipse, part, rect, rounded, stroke_only, Part};

/// Height of a window's title bar.
const TITLE_H: f32 = 24.0;
/// Height of a browser's tool bar, which holds the address field.
const BAR_H: f32 = 32.0;
/// Height of a tab.
const TAB_H: f32 = 28.0;
/// Widest a tab gets when the strip has room to spare.
const TAB_W: f32 = 120.0;
/// Height of a table row while the rows fit.
const ROW_H: f32 = 24.0;
/// Side of the box, dot or knob of check boxes, radio buttons and switches.
const MARK: f32 = 14.0;
/// Width of the chevron end of a drop-down.
const CHEVRON_W: f32 = 24.0;
/// Room the three window buttons take at the left of a title bar.
const DOTS_W: f32 = 44.0;

/// Text shown on the rail icons and anywhere a widget is drawn without an element.
pub const SAMPLE_TABS: &str = "A | B | C";
/// Rows of the sample table.
pub const SAMPLE_TABLE: &str = "a | b\nc | d";

/// Height of the bar at the top of `w`: the title bar, tool bar or tab strip, or zero.
fn bar(widget: Widget, rect: Rect) -> f32 {
    let h = match widget {
        Widget::Window => TITLE_H,
        Widget::Browser => BAR_H,
        Widget::Tabs => TAB_H,
        _ => 0.0,
    };
    h.min(rect.h * 0.3)
}

/// Side of the mark of a check box, radio button or switch drawn in `r`.
fn mark(rect: Rect) -> f32 {
    MARK.min(rect.h)
}

/// The cells of one line of a tab strip or table: the text between `|` separators, trimmed.
pub fn cells(line: &str) -> Vec<&str> {
    line.split('|').map(str::trim).collect()
}

/// The tab names of a tab strip with text `text`: every `|`-separated piece of every line.
pub fn tab_names(text: &str) -> Vec<&str> {
    let names: Vec<&str> = text
        .lines()
        .flat_map(cells)
        .filter(|c| !c.is_empty())
        .collect();
    if names.is_empty() {
        return vec![""];
    }
    names
}

/// The tabs of a strip of `n` tabs over `r`, left to right.
pub fn tab_rects(rect: Rect, n: usize) -> Vec<Rect> {
    let h = bar(Widget::Tabs, rect);
    let w = (rect.w / n.max(1) as f32).min(TAB_W);
    (0..n)
        .map(|i| Rect::new(rect.x + i as f32 * w, rect.y, w, h))
        .collect()
}

/// Row height and number of rows of a table with `lines` text lines drawn in `r`: rows keep their height and empty
/// ones fill the rest, unless the text needs more rows than fit.
pub fn table_rows(rect: Rect, lines: usize) -> (f32, usize) {
    let fit = ((rect.h / ROW_H).floor() as usize).max(1);
    if lines > fit {
        (rect.h / lines as f32, lines)
    } else {
        (ROW_H, fit)
    }
}

/// Number of columns of a table with text `text`: the most cells on any line.
pub fn table_columns(text: &str) -> usize {
    text.lines()
        .map(|l| cells(l).len())
        .max()
        .unwrap_or(1)
        .max(1)
}

/// The parts of widget `w` drawn in `r`, with `text` laying out tabs and table rows and `icon` naming the symbol
/// of an icon.
pub fn parts(widget: Widget, r: Rect, text: &str, icon: &str) -> Vec<Part> {
    let p = Point::new;
    let cy = r.center().y;
    match widget {
        Widget::Window | Widget::Browser => {
            let h = bar(widget, r);
            let mut out = vec![
                part(rounded(r, 6.0f32.min(r.h * 0.1)), true, false),
                stroke_only(vec![p(r.x, r.y + h), p(r.right(), r.y + h)]),
            ];
            let d = (h * 0.28).min(3.5);
            for i in 0..3 {
                let c = p(
                    r.x + 10.0f32.min(r.w * 0.08) * (i as f32 + 1.0),
                    r.y + h / 2.0,
                );
                out.push(part(
                    ellipse(Rect::new(c.x - d, c.y - d, d * 2.0, d * 2.0)),
                    true,
                    true,
                ));
            }
            if widget == Widget::Browser {
                let left = (DOTS_W + 12.0).min(r.w * 0.3);
                let field = Rect::new(
                    r.x + left,
                    r.y + h * 0.2,
                    r.w - left - 10.0f32.min(r.w * 0.05),
                    h * 0.6,
                );
                out.push(part(rounded(field, field.h / 2.0), true, false));
            }
            out
        }
        Widget::Phone => {
            let rad = 22.0f32.min(r.w * 0.14);
            let slot = Rect::new(
                r.center().x - r.w * 0.12,
                r.y + rad * 0.45,
                r.w * 0.24,
                (rad * 0.22).max(1.0),
            );
            let home = r.bottom() - rad * 0.5;
            vec![
                part(rounded(r, rad), true, false),
                part(rounded(slot, slot.h / 2.0), true, true),
                stroke_only(vec![
                    p(r.center().x - r.w * 0.15, home),
                    p(r.center().x + r.w * 0.15, home),
                ]),
            ]
        }
        Widget::Panel => vec![part(rounded(r, 6.0f32.min(r.h * 0.1)), true, false)],
        Widget::Button => vec![part(rounded(r, 6.0f32.min(r.h / 2.0)), true, false)],
        Widget::Input => vec![part(rounded(r, 4.0f32.min(r.h / 4.0)), true, false)],
        Widget::Select => {
            let point = p(r.right() - CHEVRON_W.min(r.w * 0.3) / 2.0, cy);
            let s = (r.h * 0.14).min(4.0);
            vec![
                part(rounded(r, 4.0f32.min(r.h / 4.0)), true, false),
                stroke_only(vec![
                    p(point.x - s, point.y - s / 2.0),
                    p(point.x, point.y + s / 2.0),
                    p(point.x + s, point.y - s / 2.0),
                ]),
            ]
        }
        Widget::Checkbox => {
            let m = mark(r);
            let b = Rect::new(r.x, cy - m / 2.0, m, m);
            vec![
                part(rounded(b, m * 0.15), true, false),
                stroke_only(vec![
                    p(b.x + m * 0.22, cy),
                    p(b.x + m * 0.42, cy + m * 0.22),
                    p(b.x + m * 0.78, cy - m * 0.24),
                ]),
            ]
        }
        Widget::Radio => {
            let m = mark(r);
            let bounds = Rect::new(r.x, cy - m / 2.0, m, m);
            vec![
                part(ellipse(bounds), true, false),
                part(ellipse(bounds.inflate(-m * 0.28)), true, true),
            ]
        }
        Widget::Toggle => {
            let m = mark(r);
            let track = Rect::new(r.x, cy - m / 2.0, m * 1.8, m);
            let knob = Rect::new(track.right() - m, track.y, m, m).inflate(-m * 0.18);
            vec![
                part(rounded(track, m / 2.0), true, false),
                part(ellipse(knob), true, true),
            ]
        }
        Widget::Tabs => {
            let tabs = tab_rects(r, tab_names(text).len());
            let first = tabs[0];
            let mut out = vec![part(
                vec![
                    p(r.x, first.bottom()),
                    p(r.x, r.y),
                    p(first.right(), r.y),
                    p(first.right(), first.bottom()),
                    p(r.right(), first.bottom()),
                    p(r.right(), r.bottom()),
                    p(r.x, r.bottom()),
                ],
                true,
                false,
            )];
            let lift = first.h * 0.12;
            for t in &tabs[1..] {
                out.push(stroke_only(vec![
                    p(t.x, t.bottom()),
                    p(t.x, t.y + lift),
                    p(t.right(), t.y + lift),
                    p(t.right(), t.bottom()),
                ]));
            }
            out
        }
        Widget::Table => {
            let (h, rows) = table_rows(r, text.lines().count());
            let cols = table_columns(text);
            let mut out = vec![part(rect(r), true, false)];
            for i in 1..rows {
                let y = r.y + i as f32 * h;
                out.push(stroke_only(vec![p(r.x, y), p(r.right(), y)]));
            }
            for j in 1..cols {
                let x = r.x + j as f32 * r.w / cols as f32;
                out.push(stroke_only(vec![p(x, r.y), p(x, r.bottom())]));
            }
            out
        }
        Widget::Image => vec![
            part(rect(r), true, false),
            stroke_only(vec![p(r.x, r.y), p(r.right(), r.bottom())]),
            stroke_only(vec![p(r.right(), r.y), p(r.x, r.bottom())]),
        ],
        Widget::Icon => symbol(icon, r),
    }
}

/// The strokes of icon `name` (one of [`cardinal_core::shapes::UI_ICONS`]) inside the square centered in `r`.
fn symbol(name: &str, rect: Rect) -> Vec<Part> {
    let s = rect.w.min(rect.h);
    let bounds = Rect::new(rect.center().x - s / 2.0, rect.center().y - s / 2.0, s, s);
    let at = |x: f32, y: f32| Point::new(bounds.x + x * s, bounds.y + y * s);
    let line = |pts: &[(f32, f32)]| stroke_only(pts.iter().map(|&(x, y)| at(x, y)).collect());
    let circle = |x: f32, y: f32, rad: f32| {
        part(
            ellipse(Rect::new(
                bounds.x + (x - rad) * s,
                bounds.y + (y - rad) * s,
                rad * 2.0 * s,
                rad * 2.0 * s,
            )),
            true,
            false,
        )
    };
    match name {
        "menu" => vec![
            line(&[(0.15, 0.25), (0.85, 0.25)]),
            line(&[(0.15, 0.5), (0.85, 0.5)]),
            line(&[(0.15, 0.75), (0.85, 0.75)]),
        ],
        "user" => vec![
            circle(0.5, 0.32, 0.18),
            line(&[
                (0.15, 0.9),
                (0.2, 0.72),
                (0.35, 0.6),
                (0.65, 0.6),
                (0.8, 0.72),
                (0.85, 0.9),
            ]),
        ],
        "home" => vec![
            line(&[(0.1, 0.5), (0.5, 0.12), (0.9, 0.5)]),
            line(&[
                (0.22, 0.4),
                (0.22, 0.88),
                (0.42, 0.88),
                (0.42, 0.62),
                (0.58, 0.62),
                (0.58, 0.88),
                (0.78, 0.88),
                (0.78, 0.4),
            ]),
        ],
        "settings" => {
            let mut out = vec![circle(0.5, 0.5, 0.2)];
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                let (sn, cs) = a.sin_cos();
                out.push(line(&[
                    (0.5 + cs * 0.28, 0.5 + sn * 0.28),
                    (0.5 + cs * 0.42, 0.5 + sn * 0.42),
                ]));
            }
            out
        }
        "close" => vec![
            line(&[(0.2, 0.2), (0.8, 0.8)]),
            line(&[(0.8, 0.2), (0.2, 0.8)]),
        ],
        "plus" => vec![
            line(&[(0.5, 0.15), (0.5, 0.85)]),
            line(&[(0.15, 0.5), (0.85, 0.5)]),
        ],
        "heart" => vec![part(
            [
                (0.5, 0.88),
                (0.14, 0.52),
                (0.1, 0.34),
                (0.18, 0.18),
                (0.34, 0.14),
                (0.5, 0.28),
                (0.66, 0.14),
                (0.82, 0.18),
                (0.9, 0.34),
                (0.86, 0.52),
            ]
            .iter()
            .map(|&(x, y)| at(x, y))
            .collect(),
            true,
            false,
        )],
        _ => vec![
            circle(0.42, 0.42, 0.26),
            line(&[(0.62, 0.62), (0.88, 0.88)]),
        ],
    }
}

/// Where the text of widget `w` drawn in `r` goes, for the label and the inline editor.
pub fn label_rect(widget: Widget, rect: Rect) -> Rect {
    let m = mark(rect);
    match widget {
        Widget::Window => Rect::new(
            rect.x + DOTS_W,
            rect.y,
            rect.w - DOTS_W - 8.0,
            bar(widget, rect),
        ),
        Widget::Browser => {
            let h = bar(widget, rect);
            let left = (DOTS_W + 22.0).min(rect.w * 0.35);
            Rect::new(rect.x + left, rect.y, rect.w - left - 16.0, h)
        }
        Widget::Panel => Rect::new(rect.x + 10.0, rect.y + 6.0, rect.w - 20.0, 20.0),
        Widget::Input => Rect::new(rect.x + 8.0, rect.y, rect.w - 16.0, rect.h),
        Widget::Select => Rect::new(rect.x + 8.0, rect.y, rect.w - 8.0 - CHEVRON_W, rect.h),
        Widget::Checkbox | Widget::Radio => {
            Rect::new(rect.x + m + 8.0, rect.y, rect.w - m - 8.0, rect.h)
        }
        Widget::Toggle => Rect::new(
            rect.x + m * 1.8 + 8.0,
            rect.y,
            rect.w - m * 1.8 - 8.0,
            rect.h,
        ),
        Widget::Tabs => Rect::new(rect.x, rect.y, rect.w, bar(widget, rect)),
        Widget::Table => rect,
        Widget::Button | Widget::Phone | Widget::Image | Widget::Icon => rect.inflate(-4.0),
    }
}
