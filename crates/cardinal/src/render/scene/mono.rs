use gpui::Rgba;

use super::{lum, Prim, Stroke};
use crate::theme::Tokens;

/// The three tones a monochrome picture is drawn in.
#[derive(Clone, Copy)]
pub struct Tones {
    pub paper: Rgba,
    pub tint: Rgba,
    pub ink: Rgba,
}

impl Tones {
    /// The tones of theme `tokens`: its sheet as paper, its ink, and a pale wash of ink between them.
    pub fn of(tokens: &Tokens) -> Self {
        Tones {
            paper: tokens.sheet,
            tint: super::mix(tokens.sheet, tokens.ink, 0.13),
            ink: tokens.ink,
        }
    }
}

/// Which of the three tones a color of a light-theme picture becomes.
#[derive(Clone, Copy)]
enum Tone {
    Paper,
    Tint,
    Ink,
}

impl Tone {
    fn pick(self, tones: &Tones, alpha: f32) -> Rgba {
        let color = [tones.paper, tones.tint, tones.ink][self as usize];
        Rgba { a: alpha, ..color }
    }
}

/// The tone of fill `color`: near white stays paper, dark becomes ink, anything between becomes the tint.
fn fill_tone(color: Rgba) -> Tone {
    let luma = lum(color);
    if luma > 0.93 {
        return Tone::Paper;
    }
    [Tone::Ink, Tone::Tint][(luma > 0.45) as usize]
}

/// The tone of text or an outline `color`: light marks stay light so they still read on the ink fills they sit on.
fn mark_tone(color: Rgba) -> Tone {
    [Tone::Ink, Tone::Paper][(lum(color) > 0.62) as usize]
}

fn recolor_stroke(slot: &mut Option<Stroke>, tones: &Tones) {
    if let Some(stroke) = slot {
        stroke.color = mark_tone(stroke.color).pick(tones, stroke.color.a);
    }
}

fn recolor_fill(slot: &mut Option<Rgba>, tones: &Tones) {
    if let Some(color) = slot {
        *color = fill_tone(*color).pick(tones, color.a);
    }
}

/// Redraws `prims`, built with the light theme, in the three tones `tones`: every hue is dropped, fills keep only
/// whether they were blank, pale or dark, and service icons become plain outlined squares.
pub fn monochrome(prims: &mut [Prim], tones: &Tones) {
    for prim in prims.iter_mut() {
        match prim {
            Prim::Rect { fill, stroke, .. }
            | Prim::Ellipse { fill, stroke, .. }
            | Prim::Path { fill, stroke, .. } => {
                recolor_fill(fill, tones);
                recolor_stroke(stroke, tones);
            }
            Prim::Clip(_) => {}
            Prim::Text(text) => {
                text.color = mark_tone(text.color).pick(tones, text.color.a);
                for run in text.runs.iter_mut() {
                    run.color = run.color.map(|c| mark_tone(c).pick(tones, c.a));
                }
            }
            Prim::Image { r, .. } => {
                let side = r.w.min(r.h);
                let square = cardinal_core::Rect::new(
                    r.x + (r.w - side) / 2.0,
                    r.y + (r.h - side) / 2.0,
                    side,
                    side,
                );
                *prim = Prim::Rect {
                    r: square,
                    fill: Some(tones.tint),
                    stroke: Some(Stroke {
                        color: tones.ink,
                        width: 1.2,
                        dash: None,
                    }),
                    radius: side * 0.2,
                };
            }
            Prim::Picture { frame, .. } => {
                *prim = Prim::Rect {
                    r: *frame,
                    fill: Some(tones.tint),
                    stroke: Some(Stroke {
                        color: tones.ink,
                        width: 1.2,
                        dash: None,
                    }),
                    radius: frame.w.min(frame.h) * 0.06,
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(r: f32, g: f32, b: f32) -> Rgba {
        Rgba { r, g, b, a: 1.0 }
    }

    #[test]
    fn hues_fall_into_three_tones_and_light_text_stays_light() {
        let tones = Tones::of(&Tokens::light());
        let mut prims = vec![
            Prim::Rect {
                r: cardinal_core::Rect::new(0.0, 0.0, 10.0, 10.0),
                fill: Some(c(0.97, 0.65, 0.29)),
                stroke: Some(Stroke {
                    color: c(0.8, 0.2, 0.2),
                    width: 1.0,
                    dash: None,
                }),
                radius: 0.0,
            },
            Prim::Ellipse {
                r: cardinal_core::Rect::new(0.0, 0.0, 10.0, 10.0),
                fill: Some(c(0.48, 0.29, 0.82)),
                stroke: None,
            },
            Prim::Image {
                r: cardinal_core::Rect::new(0.0, 0.0, 20.0, 10.0),
                icon: crate::render::services::find("aws/lambda").unwrap().into(),
            },
        ];
        monochrome(&mut prims, &tones);
        let Prim::Rect { fill, stroke, .. } = &prims[0] else {
            panic!()
        };
        assert_eq!(fill.unwrap(), tones.tint);
        assert_eq!(stroke.unwrap().color, tones.ink);
        let Prim::Ellipse { fill, .. } = &prims[1] else {
            panic!()
        };
        assert_eq!(fill.unwrap(), tones.ink);
        assert!(matches!(prims[2], Prim::Rect { .. }));
        assert!(matches!(mark_tone(c(1.0, 1.0, 1.0)), Tone::Paper));
    }
}
