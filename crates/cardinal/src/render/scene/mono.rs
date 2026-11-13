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
    /// The tones of theme `t`: its sheet as paper, its ink, and a pale wash of ink between them.
    pub fn of(t: &Tokens) -> Self {
        Tones {
            paper: t.sheet,
            tint: super::mix(t.sheet, t.ink, 0.13),
            ink: t.ink,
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
    fn pick(self, k: &Tones, alpha: f32) -> Rgba {
        let c = [k.paper, k.tint, k.ink][self as usize];
        Rgba { a: alpha, ..c }
    }
}

/// The tone of fill `c`: near white stays paper, dark becomes ink, anything between becomes the tint.
fn fill_tone(c: Rgba) -> Tone {
    let l = lum(c);
    if l > 0.93 {
        return Tone::Paper;
    }
    [Tone::Ink, Tone::Tint][(l > 0.45) as usize]
}

/// The tone of text or an outline `c`: light marks stay light so they still read on the ink fills they sit on.
fn mark_tone(c: Rgba) -> Tone {
    [Tone::Ink, Tone::Paper][(lum(c) > 0.62) as usize]
}

fn recolor_stroke(s: &mut Option<Stroke>, k: &Tones) {
    if let Some(s) = s {
        s.color = mark_tone(s.color).pick(k, s.color.a);
    }
}

fn recolor_fill(f: &mut Option<Rgba>, k: &Tones) {
    if let Some(c) = f {
        *c = fill_tone(*c).pick(k, c.a);
    }
}

/// Redraws `prims`, built with the light theme, in the three tones `k`: every hue is dropped, fills keep only
/// whether they were blank, pale or dark, and service icons become plain outlined squares.
pub fn monochrome(prims: &mut [Prim], k: &Tones) {
    for p in prims.iter_mut() {
        match p {
            Prim::Rect { fill, stroke, .. }
            | Prim::Ellipse { fill, stroke, .. }
            | Prim::Path { fill, stroke, .. } => {
                recolor_fill(fill, k);
                recolor_stroke(stroke, k);
            }
            Prim::Clip(_) => {}
            Prim::Text(t) => {
                t.color = mark_tone(t.color).pick(k, t.color.a);
                for run in t.runs.iter_mut() {
                    run.color = run.color.map(|c| mark_tone(c).pick(k, c.a));
                }
            }
            Prim::Image { r, .. } => {
                let s = r.w.min(r.h);
                let square =
                    cardinal_core::Rect::new(r.x + (r.w - s) / 2.0, r.y + (r.h - s) / 2.0, s, s);
                *p = Prim::Rect {
                    r: square,
                    fill: Some(k.tint),
                    stroke: Some(Stroke {
                        color: k.ink,
                        width: 1.2,
                        dash: None,
                    }),
                    radius: s * 0.2,
                };
            }
            Prim::Picture { frame, .. } => {
                *p = Prim::Rect {
                    r: *frame,
                    fill: Some(k.tint),
                    stroke: Some(Stroke {
                        color: k.ink,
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
        let k = Tones::of(&Tokens::light());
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
                icon: "aws-lambda",
            },
        ];
        monochrome(&mut prims, &k);
        let Prim::Rect { fill, stroke, .. } = &prims[0] else {
            panic!()
        };
        assert_eq!(fill.unwrap(), k.tint);
        assert_eq!(stroke.unwrap().color, k.ink);
        let Prim::Ellipse { fill, .. } = &prims[1] else {
            panic!()
        };
        assert_eq!(fill.unwrap(), k.ink);
        assert!(matches!(prims[2], Prim::Rect { .. }));
        assert!(matches!(mark_tone(c(1.0, 1.0, 1.0)), Tone::Paper));
    }
}
