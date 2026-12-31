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

/// Height of the bar at the top of `widget`: the title bar, tool bar or tab strip, or zero.
fn bar(widget: Widget, rect: Rect) -> f32 {
    let h = match widget {
        Widget::Window => TITLE_H,
        Widget::Browser => BAR_H,
        Widget::Tabs => TAB_H,
        _ => 0.0,
    };
    h.min(rect.h * 0.3)
}

/// Side of the mark of a check box, radio button or switch drawn in `rect`.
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

/// The tabs of a strip of `count` tabs over `rect`, left to right.
pub fn tab_rects(rect: Rect, count: usize) -> Vec<Rect> {
    let h = bar(Widget::Tabs, rect);
    let w = (rect.w / count.max(1) as f32).min(TAB_W);
    (0..count)
        .map(|i| Rect::new(rect.x + i as f32 * w, rect.y, w, h))
        .collect()
}

/// Row height and number of rows of a table with `lines` text lines drawn in `rect`: rows keep their height and empty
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

/// The parts of widget `widget` drawn in `area`, with `text` laying out tabs and table rows and `icon` naming the
/// symbol of an icon.
pub fn parts(widget: Widget, area: Rect, text: &str, icon: &str) -> Vec<Part> {
    let at = Point::new;
    let cy = area.center().y;
    match widget {
        Widget::Window | Widget::Browser => {
            let h = bar(widget, area);
            let mut out = vec![
                part(rounded(area, 6.0f32.min(area.h * 0.1)), true, false),
                stroke_only(vec![at(area.x, area.y + h), at(area.right(), area.y + h)]),
            ];
            let radius = (h * 0.28).min(3.5);
            for i in 0..3 {
                let center = at(
                    area.x + 10.0f32.min(area.w * 0.08) * (i as f32 + 1.0),
                    area.y + h / 2.0,
                );
                out.push(part(
                    ellipse(Rect::new(
                        center.x - radius,
                        center.y - radius,
                        radius * 2.0,
                        radius * 2.0,
                    )),
                    true,
                    true,
                ));
            }
            if widget == Widget::Browser {
                let left = (DOTS_W + 12.0).min(area.w * 0.3);
                let field = Rect::new(
                    area.x + left,
                    area.y + h * 0.2,
                    area.w - left - 10.0f32.min(area.w * 0.05),
                    h * 0.6,
                );
                out.push(part(rounded(field, field.h / 2.0), true, false));
            }
            out
        }
        Widget::Phone => {
            let rad = 22.0f32.min(area.w * 0.14);
            let slot = Rect::new(
                area.center().x - area.w * 0.12,
                area.y + rad * 0.45,
                area.w * 0.24,
                (rad * 0.22).max(1.0),
            );
            let home = area.bottom() - rad * 0.5;
            vec![
                part(rounded(area, rad), true, false),
                part(rounded(slot, slot.h / 2.0), true, true),
                stroke_only(vec![
                    at(area.center().x - area.w * 0.15, home),
                    at(area.center().x + area.w * 0.15, home),
                ]),
            ]
        }
        Widget::Panel => vec![part(rounded(area, 6.0f32.min(area.h * 0.1)), true, false)],
        Widget::Button => vec![part(rounded(area, 6.0f32.min(area.h / 2.0)), true, false)],
        Widget::Input => vec![part(rounded(area, 4.0f32.min(area.h / 4.0)), true, false)],
        Widget::Select => {
            let point = at(area.right() - CHEVRON_W.min(area.w * 0.3) / 2.0, cy);
            let size = (area.h * 0.14).min(4.0);
            vec![
                part(rounded(area, 4.0f32.min(area.h / 4.0)), true, false),
                stroke_only(vec![
                    at(point.x - size, point.y - size / 2.0),
                    at(point.x, point.y + size / 2.0),
                    at(point.x + size, point.y - size / 2.0),
                ]),
            ]
        }
        Widget::Checkbox => {
            let side = mark(area);
            let square = Rect::new(area.x, cy - side / 2.0, side, side);
            vec![
                part(rounded(square, side * 0.15), true, false),
                stroke_only(vec![
                    at(square.x + side * 0.22, cy),
                    at(square.x + side * 0.42, cy + side * 0.22),
                    at(square.x + side * 0.78, cy - side * 0.24),
                ]),
            ]
        }
        Widget::Radio => {
            let side = mark(area);
            let bounds = Rect::new(area.x, cy - side / 2.0, side, side);
            vec![
                part(ellipse(bounds), true, false),
                part(ellipse(bounds.inflate(-side * 0.28)), true, true),
            ]
        }
        Widget::Toggle => {
            let side = mark(area);
            let track = Rect::new(area.x, cy - side / 2.0, side * 1.8, side);
            let knob = Rect::new(track.right() - side, track.y, side, side).inflate(-side * 0.18);
            vec![
                part(rounded(track, side / 2.0), true, false),
                part(ellipse(knob), true, true),
            ]
        }
        Widget::Tabs => {
            let tabs = tab_rects(area, tab_names(text).len());
            let first = tabs[0];
            let mut out = vec![part(
                vec![
                    at(area.x, first.bottom()),
                    at(area.x, area.y),
                    at(first.right(), area.y),
                    at(first.right(), first.bottom()),
                    at(area.right(), first.bottom()),
                    at(area.right(), area.bottom()),
                    at(area.x, area.bottom()),
                ],
                true,
                false,
            )];
            let lift = first.h * 0.12;
            for tab in &tabs[1..] {
                out.push(stroke_only(vec![
                    at(tab.x, tab.bottom()),
                    at(tab.x, tab.y + lift),
                    at(tab.right(), tab.y + lift),
                    at(tab.right(), tab.bottom()),
                ]));
            }
            out
        }
        Widget::Table => {
            let (h, rows) = table_rows(area, text.lines().count());
            let cols = table_columns(text);
            let mut out = vec![part(rect(area), true, false)];
            for i in 1..rows {
                let y = area.y + i as f32 * h;
                out.push(stroke_only(vec![at(area.x, y), at(area.right(), y)]));
            }
            for j in 1..cols {
                let x = area.x + j as f32 * area.w / cols as f32;
                out.push(stroke_only(vec![at(x, area.y), at(x, area.bottom())]));
            }
            out
        }
        Widget::Image => vec![
            part(rect(area), true, false),
            stroke_only(vec![at(area.x, area.y), at(area.right(), area.bottom())]),
            stroke_only(vec![at(area.right(), area.y), at(area.x, area.bottom())]),
        ],
        Widget::Icon => symbol(icon, area),
    }
}

/// The strokes of icon `name` (one of [`cardinal_core::shapes::UI_ICONS`]) inside the square centered in `rect`.
fn symbol(name: &str, rect: Rect) -> Vec<Part> {
    let side = rect.w.min(rect.h);
    let bounds = Rect::new(
        rect.center().x - side / 2.0,
        rect.center().y - side / 2.0,
        side,
        side,
    );
    let at = |x: f32, y: f32| Point::new(bounds.x + x * side, bounds.y + y * side);
    let line = |pts: &[(f32, f32)]| stroke_only(pts.iter().map(|&(x, y)| at(x, y)).collect());
    let circle = |x: f32, y: f32, rad: f32| {
        part(
            ellipse(Rect::new(
                bounds.x + (x - rad) * side,
                bounds.y + (y - rad) * side,
                rad * 2.0 * side,
                rad * 2.0 * side,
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
            for step in 0..8 {
                let angle = step as f32 * std::f32::consts::FRAC_PI_4;
                let (sn, cs) = angle.sin_cos();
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

/// Where the text of widget `widget` drawn in `rect` goes, for the label and the inline editor.
pub fn label_rect(widget: Widget, rect: Rect) -> Rect {
    let side = mark(rect);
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
            Rect::new(rect.x + side + 8.0, rect.y, rect.w - side - 8.0, rect.h)
        }
        Widget::Toggle => Rect::new(
            rect.x + side * 1.8 + 8.0,
            rect.y,
            rect.w - side * 1.8 - 8.0,
            rect.h,
        ),
        Widget::Tabs => Rect::new(rect.x, rect.y, rect.w, bar(widget, rect)),
        Widget::Table => rect,
        Widget::Button | Widget::Phone | Widget::Image | Widget::Icon => rect.inflate(-4.0),
    }
}
