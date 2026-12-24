//! The diagram-level appearance presets, applied to the primitives of each shape after it is drawn.
use cardinal_core::extra::mermaid::ThemeColors;
use cardinal_core::extra::StylePreset;
use gpui::Rgba;

use super::{mix, Prim, Stroke};
use crate::theme::Tokens;

/// Offset of the drop shadow of [`StylePreset::Shadow`], in diagram units.
const SHADOW: f32 = 4.0;
/// How far the wash of [`StylePreset::Watercolor`] bleeds past the outline, in diagram units.
const BLEED: f32 = 2.0;

const CLEAR: Rgba = Rgba {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.0,
};

fn filled(prim: &Prim) -> bool {
    match prim {
        Prim::Rect { fill, .. } | Prim::Ellipse { fill, .. } => fill.is_some_and(|f| f.a > 0.0),
        Prim::Path { fill, closed, .. } => *closed && fill.is_some_and(|f| f.a > 0.0),
        _ => false,
    }
}

fn parts(prim: &mut Prim) -> Option<(&mut Option<Rgba>, &mut Option<Stroke>)> {
    match prim {
        Prim::Rect { fill, stroke, .. }
        | Prim::Ellipse { fill, stroke, .. }
        | Prim::Path { fill, stroke, .. } => Some((fill, stroke)),
        _ => None,
    }
}

/// A copy of `prim` moved by `(dx, dy)` and grown by `grow`, painted as `color` without an outline.
fn silhouette(prim: &Prim, dx: f32, dy: f32, grow: f32, color: Rgba) -> Prim {
    let mut copy = prim.clone();
    match &mut copy {
        Prim::Rect {
            r, fill, stroke, ..
        }
        | Prim::Ellipse { r, fill, stroke } => {
            *r = cardinal_core::Rect::new(
                r.x + dx - grow,
                r.y + dy - grow,
                r.w + 2.0 * grow,
                r.h + 2.0 * grow,
            );
            *fill = Some(color);
            *stroke = None;
        }
        Prim::Path {
            pts, fill, stroke, ..
        } => {
            for point in pts {
                point.x += dx;
                point.y += dy;
            }
            *fill = Some(color);
            *stroke = None;
        }
        _ => {}
    }
    copy
}

/// Restyles the primitives of `out` from `from`, which draw one shape, as `preset` says. A shape with a fill or a
/// border of its own (`own`) keeps its colors: only the shadow, which recolors nothing, reaches it.
pub(super) fn apply(
    out: &mut Vec<Prim>,
    from: usize,
    preset: StylePreset,
    own: bool,
    tokens: &Tokens,
) {
    if preset == StylePreset::Standard || (own && preset != StylePreset::Shadow) {
        return;
    }
    let behind: Vec<Prim> = out
        .iter()
        .skip(from)
        .filter(|prim| filled(prim))
        .flat_map(|prim| match preset {
            StylePreset::Shadow => Some(silhouette(
                prim,
                SHADOW,
                SHADOW,
                0.0,
                Rgba {
                    a: 0.2,
                    ..tokens.ink
                },
            )),
            StylePreset::Watercolor => {
                let wash = fill_color(prim).map_or(tokens.sheet, |fill| Rgba { a: 0.25, ..fill });
                Some(silhouette(prim, 0.0, 1.0, BLEED, wash))
            }
            _ => None,
        })
        .collect();
    for prim in out.iter_mut().skip(from) {
        let Some((fill, stroke)) = parts(prim) else {
            continue;
        };
        let Some(color) = fill.filter(|f| f.a > 0.0) else {
            continue;
        };
        match preset {
            StylePreset::Standard | StylePreset::Shadow => {}
            StylePreset::Pastel => {
                *fill = Some(mix(color, tokens.sheet, 0.6));
                if let Some(stroke) = stroke {
                    stroke.color = mix(stroke.color, color, 0.5);
                }
            }
            StylePreset::Bold => {
                *fill = Some(mix(color, tokens.ink, 0.18));
                if let Some(stroke) = stroke {
                    stroke.width *= 1.8;
                }
            }
            StylePreset::Outline => {
                *fill = Some(CLEAR);
                let line = mix(color, tokens.ink, 0.45);
                match stroke {
                    Some(stroke) => {
                        stroke.color = line;
                        stroke.width *= 1.3;
                    }
                    None => {
                        *stroke = Some(Stroke {
                            color: line,
                            width: 1.5,
                            dash: None,
                        })
                    }
                }
            }
            StylePreset::Watercolor => {
                *fill = Some(Rgba {
                    a: color.a * 0.55,
                    ..mix(color, tokens.sheet, 0.25)
                });
                if let Some(stroke) = stroke {
                    stroke.color.a *= 0.6;
                    stroke.width *= 0.8;
                }
            }
        }
    }
    out.splice(from..from, behind);
}

fn fill_color(prim: &Prim) -> Option<Rgba> {
    match prim {
        Prim::Rect { fill, .. } | Prim::Ellipse { fill, .. } | Prim::Path { fill, .. } => *fill,
        _ => None,
    }
}

/// Paints the primitives of one shape, or of one line when `line`, in the colours of a Mermaid theme. Filled parts
/// take the theme's fill, outlines its border (a line's stroke its line colour) and text its text colour.
pub(super) fn mermaid_theme(prims: &mut [Prim], theme: &ThemeColors, line: bool) {
    let outline = if line { theme.line } else { theme.border }.map(super::rgba);
    let fill = (!line).then_some(theme.fill).flatten().map(super::rgba);
    let text = theme.text.map(super::rgba);
    for prim in prims {
        let shape_filled = filled(prim);
        let head = matches!(prim, Prim::Path { .. });
        if let Some((prim_fill, stroke)) = parts(prim) {
            if let (Some(color), true) = (fill, shape_filled) {
                *prim_fill = Some(color);
            }
            if let (Some(color), Some(stroke)) = (outline, stroke.as_mut()) {
                stroke.color = color;
            }
            if line && head {
                if let (Some(color), Some(painted)) = (outline, prim_fill.as_mut()) {
                    if painted.a > 0.0 {
                        *painted = color;
                    }
                }
            }
        } else if let (Prim::Text(label), Some(color)) = (prim, text) {
            label.color = color;
        }
    }
}

#[cfg(test)]
mod tests {
    use cardinal_core::extra::{set_style_preset, StylePreset};
    use cardinal_core::{Color, Diagram, DiagramKind, ElementKind, Rect};

    use crate::render::scene::{build, Paint, Prim};
    use crate::theme::Tokens;

    fn drawn(preset: StylePreset) -> Vec<Prim> {
        drawn_with(preset, None)
    }

    fn drawn_with(preset: StylePreset, fill: Option<Color>) -> Vec<Prim> {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "test");
        let id = diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 120.0, 50.0), "A");
        if let Some(element) = diagram.get_mut(id) {
            element.style.fill = fill;
        }
        set_style_preset(&mut diagram.extra, preset);
        build(&diagram, &Paint::plain(&Tokens::light()))
    }

    #[test]
    fn an_element_with_its_own_fill_keeps_it_under_every_preset() {
        let own = Some(Color(200, 40, 40, 255));
        let standard = format!("{:?}", drawn_with(StylePreset::Standard, own));
        for preset in [
            StylePreset::Pastel,
            StylePreset::Bold,
            StylePreset::Outline,
            StylePreset::Watercolor,
        ] {
            assert_eq!(
                format!("{:?}", drawn_with(preset, own)),
                standard,
                "{preset:?}"
            );
        }
    }

    fn fills(prims: &[Prim]) -> Vec<f32> {
        prims
            .iter()
            .filter_map(|prim| match prim {
                Prim::Rect { fill, .. } | Prim::Ellipse { fill, .. } | Prim::Path { fill, .. } => {
                    fill.map(|f| f.a)
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_shadow_preset_draws_a_copy_of_each_shape_behind_it() {
        assert!(drawn(StylePreset::Shadow).len() > drawn(StylePreset::Standard).len());
    }

    #[test]
    fn the_outline_preset_leaves_shapes_unfilled() {
        assert!(fills(&drawn(StylePreset::Standard))
            .iter()
            .any(|a| *a > 0.0));
        assert!(fills(&drawn(StylePreset::Outline))
            .iter()
            .all(|a| *a == 0.0));
    }

    #[test]
    fn pastel_and_bold_change_the_fill_colour() {
        let color = |preset| {
            drawn(preset).iter().find_map(|prim| match prim {
                Prim::Rect { fill, .. } => *fill,
                _ => None,
            })
        };
        let standard = color(StylePreset::Standard).map(|c| (c.r, c.g, c.b));
        assert_ne!(
            color(StylePreset::Pastel).map(|c| (c.r, c.g, c.b)),
            standard
        );
        assert_ne!(color(StylePreset::Bold).map(|c| (c.r, c.g, c.b)), standard);
    }

    #[test]
    fn the_watercolor_preset_washes_the_fill_out() {
        let alpha = |prims: &[Prim]| fills(prims).into_iter().fold(0.0, f32::max);
        assert!(alpha(&drawn(StylePreset::Watercolor)) < alpha(&drawn(StylePreset::Standard)));
    }

    #[test]
    fn a_mermaid_theme_paints_shapes_without_colours_of_their_own() {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "test");
        diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 120.0, 50.0), "A");
        let own = diagram.add(ElementKind::Entity, Rect::new(200.0, 0.0, 120.0, 50.0), "B");
        let red = Color(200, 40, 40, 255);
        if let Some(element) = diagram.get_mut(own) {
            element.style.fill = Some(red);
        }
        diagram.extra.insert(
            cardinal_core::extra::mermaid::CONFIG.into(),
            "theme: forest".into(),
        );
        let painted: Vec<Option<gpui::Rgba>> = build(&diagram, &Paint::plain(&Tokens::light()))
            .iter()
            .filter_map(|prim| match prim {
                Prim::Rect { fill, .. } => Some(*fill),
                _ => None,
            })
            .collect();
        let forest = crate::render::scene::rgba(Color(0xcd, 0xe4, 0x98, 255));
        assert!(painted.contains(&Some(forest)), "{painted:?}");
        assert!(painted.contains(&Some(crate::render::scene::rgba(red))));
    }
}
