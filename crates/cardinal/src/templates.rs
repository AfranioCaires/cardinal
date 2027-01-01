//! The starters of the start screen, which live in `cardinal-editor`, and the templates the user saved.

pub use cardinal_editor::templates::*;

/// Templates the user saved from their own diagrams.
pub mod mine;

#[cfg(test)]
mod tests {
    use cardinal_core::{Point, Rect};

    use super::*;
    use crate::render::scene::{build, Paint, Prim};
    use crate::theme::Tokens;

    /// `color` laid over `back`.
    fn over(color: cardinal_scene::Rgba, back: cardinal_scene::Rgba) -> cardinal_scene::Rgba {
        let mix = |top: f32, bottom: f32| top * color.a + bottom * (1.0 - color.a);
        cardinal_scene::Rgba {
            r: mix(color.r, back.r),
            g: mix(color.g, back.g),
            b: mix(color.b, back.b),
            a: 1.0,
        }
    }

    fn ratio(a: cardinal_scene::Rgba, b: cardinal_scene::Rgba) -> f32 {
        let color = |c: cardinal_scene::Rgba| {
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            cardinal_core::Color(byte(c.r), byte(c.g), byte(c.b), 255)
        };
        cardinal_core::palette::contrast_ratio(color(a), color(b))
    }

    /// What is painted under `at` before primitive `upto`: the last opaque filled shape there, or the sheet.
    fn backdrop(
        prims: &[Prim],
        upto: usize,
        at: Point,
        sheet: cardinal_scene::Rgba,
    ) -> cardinal_scene::Rgba {
        let filled = |prim: &Prim| match prim {
            Prim::Rect { r, fill, .. } | Prim::Ellipse { r, fill, .. } => {
                fill.filter(|f| f.a >= 0.5 && r.contains(at))
            }
            Prim::Path {
                pts,
                closed: true,
                fill,
                ..
            } => {
                let (min, max) = pts.iter().fold(
                    (
                        Point::new(f32::MAX, f32::MAX),
                        Point::new(f32::MIN, f32::MIN),
                    ),
                    |(min, max), p| {
                        (
                            Point::new(min.x.min(p.x), min.y.min(p.y)),
                            Point::new(max.x.max(p.x), max.y.max(p.y)),
                        )
                    },
                );
                fill.filter(|f| f.a >= 0.5 && Rect::from_points(min, max).contains(at))
            }
            _ => None,
        };
        prims
            .get(..upto)
            .unwrap_or_default()
            .iter()
            .rev()
            .find_map(filled)
            .map_or(sheet, |fill| over(fill, sheet))
    }

    fn center(prim: &Prim) -> Option<Point> {
        match prim {
            Prim::Rect { r, .. } | Prim::Ellipse { r, .. } => Some(r.center()),
            Prim::Path { pts, .. } => {
                let n = pts.len().max(1) as f32;
                let sum = pts.iter().fold(Point::new(0.0, 0.0), |s, p| {
                    Point::new(s.x + p.x, s.y + p.y)
                });
                Some(Point::new(sum.x / n, sum.y / n))
            }
            Prim::Text(text) => Some(text.rect.center()),
            _ => None,
        }
    }

    /// Every outline of every template stands 3:1 against what is behind it, and every label 4.5:1, on the canvas
    /// in the light and the dark theme (WCAG 2.2, 1.4.11 and 1.4.3).
    #[test]
    fn every_template_reads_on_the_canvas_in_both_themes() {
        let mut failures = Vec::new();
        for tokens in [Tokens::light(), Tokens::dark()] {
            let paint = Paint::plain(tokens.palette())
                .for_screen(1.0, cardinal_core::palette::ColorVision::Standard);
            for template in Template::ALL {
                let prims = build(&template.build(), &paint);
                for (i, prim) in prims.iter().enumerate() {
                    let Some(at) = center(prim) else { continue };
                    let back = backdrop(&prims, i, at, tokens.palette().sheet);
                    let (color, least) = match prim {
                        Prim::Text(text) if !text.text.trim().is_empty() => (text.color, 4.5),
                        Prim::Rect {
                            stroke: Some(stroke),
                            ..
                        }
                        | Prim::Ellipse {
                            stroke: Some(stroke),
                            ..
                        }
                        | Prim::Path {
                            stroke: Some(stroke),
                            ..
                        } if stroke.color.a > 0.0 => (stroke.color, 3.0),
                        _ => continue,
                    };
                    let found = ratio(over(color, back), back);
                    // A mark outlined in its own fill color, like an arrowhead, has nothing to stand against.
                    let own_fill = found == 1.0 && least < 4.5;
                    if found < least && !own_fill {
                        let hex = |c: cardinal_scene::Rgba| {
                            format!(
                                "#{:02X}{:02X}{:02X}/{:.2}",
                                (c.r * 255.0) as u8,
                                (c.g * 255.0) as u8,
                                (c.b * 255.0) as u8,
                                c.a
                            )
                        };
                        let what = match prim {
                            Prim::Text(text) => format!("text {:?}", text.text),
                            Prim::Rect { .. } => "rect".to_string(),
                            Prim::Ellipse { .. } => "ellipse".to_string(),
                            _ => "path".to_string(),
                        };
                        failures.push(format!(
                            "{} {template:?} #{i} {what} {} on {}: {found:.2} < {least}",
                            if tokens.dark { "dark" } else { "light" },
                            hex(color),
                            hex(back)
                        ));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
