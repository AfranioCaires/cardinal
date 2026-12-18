use crate::theme::tokens::space;
use cardinal_core::extra::{FillStyle, StrokeStyle};
use cardinal_core::{extra, Bends, Color, Element, ElementKind, Font, LinePath};
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, IntoElement, Styled};

use super::row;
use crate::inspector::colors::swatch;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

const fn hex(v: u32) -> Color {
    Color((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)
}

/// Excalidraw's quick stroke colors; the first is its default ink, stored as the theme's own.
pub(super) const STROKES: [Color; 5] = [
    hex(0x1e1e1e),
    hex(0xe03131),
    hex(0x2f9e44),
    hex(0x1971c2),
    hex(0xf08c00),
];

/// Excalidraw's quick background colors; the first is see-through.
const BACKGROUNDS: [Color; 5] = [
    Color(0, 0, 0, 0),
    hex(0xffc9c9),
    hex(0xb2f2bb),
    hex(0xa5d8ff),
    hex(0xffec99),
];

/// Thin, bold and extra bold, in diagram units; Excalidraw's 1, 2 and 4 pixel pens.
pub(super) const WIDTHS: [f32; 3] = [0.5, 1.0, 2.0];
const SIZES: [f32; 4] = [16.0, 20.0, 28.0, 36.0];
const FAMILIES: [&str; 3] = [Font::HAND_FAMILY, Font::SANS_FAMILY, Font::CODE_FAMILY];

/// The position of `v` in `options`, or `fallback` when it is not there.
pub(super) fn index_of<T: PartialEq>(options: &[T], v: &T, fallback: usize) -> usize {
    options.iter().position(|o| o == v).unwrap_or(fallback)
}

/// The width of the outline of `element`, in diagram units.
pub(super) fn width_of(element: &Element) -> f32 {
    match element.line() {
        Some(line) => line.width,
        None => extra::stroke_width(&element.extra).unwrap_or(1.0),
    }
}

pub(super) fn dash_of(element: &Element) -> StrokeStyle {
    match StrokeStyle::of(&element.extra) {
        StrokeStyle::Solid if element.line().is_some_and(|l| l.dashed) => StrokeStyle::Dashed,
        s => s,
    }
}

/// Sets the outline dash of `element`, keeping a line's own dashed flag in step.
pub(super) fn set_dash(element: &mut Element, dash: StrokeStyle) {
    dash.store(&mut element.extra);
    if let Some(line) = element.line_mut() {
        line.dashed = dash != StrokeStyle::Solid;
    }
}

/// Sets the outline width of `element`.
pub(super) fn set_width(element: &mut Element, w: f32) {
    match element.line_mut() {
        Some(line) => line.width = w,
        None => {
            element
                .extra
                .insert(extra::STROKE_WIDTH.into(), w.to_string());
        }
    }
}

/// Whether `element` is drawn as a rectangle, whose corners can be rounded.
fn has_corners(element: &Element) -> bool {
    element.glyph() == Some(cardinal_core::shapes::Glyph::Rect)
}

impl Workspace {
    /// Excalidraw's properties for the selection: stroke and background colors, fill, pen width, dash, sloppiness,
    /// edges and font, each showing the value of `element`, the first selected element.
    pub(super) fn section_sketch(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let line = element.line().is_some();
        let text = matches!(element.kind, ElementKind::Text);
        let shape = !line && !text;
        let mut out = Vec::new();
        let ink = element
            .style
            .border
            .or(element.style.text_color.filter(|_| text));
        out.push(row(
            tokens,
            tr!("inspector.sketch.stroke"),
            self.sketch_swatches(tokens, "sk-stroke", &STROKES, ink, true, cx),
        ));
        if shape {
            out.push(row(
                tokens,
                tr!("inspector.sketch.background"),
                self.sketch_swatches(tokens, "sk-bg", &BACKGROUNDS, element.style.fill, false, cx),
            ));
            let fill = FillStyle::of(&element.extra);
            out.push(self.sketch_pick(
                tokens,
                "sk-fill",
                tr!("inspector.sketch.fill"),
                &[
                    tr!("inspector.sketch.fill_hachure"),
                    tr!("inspector.sketch.fill_cross"),
                    tr!("inspector.sketch.fill_solid"),
                ],
                index_of(&FillStyle::ALL, &fill, 2),
                cx,
                |element, i| {
                    FillStyle::ALL[i].store(&mut element.extra);
                },
            ));
        }
        if !text {
            out.push(self.sketch_pick(
                tokens,
                "sk-width",
                tr!("inspector.sketch.width"),
                &[
                    tr!("inspector.sketch.width_thin"),
                    tr!("inspector.sketch.width_bold"),
                    tr!("inspector.sketch.width_extra"),
                ],
                index_of(&WIDTHS, &width_of(element), 1),
                cx,
                |e, i| set_width(e, WIDTHS[i]),
            ));
            out.push(self.sketch_pick(
                tokens,
                "sk-dash",
                tr!("inspector.sketch.dash"),
                &[
                    tr!("inspector.sketch.dash_solid"),
                    tr!("inspector.sketch.dash_dashed"),
                    tr!("inspector.sketch.dash_dotted"),
                ],
                index_of(&StrokeStyle::ALL, &dash_of(element), 0),
                cx,
                |e, i| set_dash(e, StrokeStyle::ALL[i]),
            ));
            let rough = extra::roughness(&element.extra).unwrap_or(1).min(2) as usize;
            out.push(self.sketch_pick(
                tokens,
                "sk-rough",
                tr!("inspector.sketch.sloppiness"),
                &[
                    tr!("inspector.sketch.sloppy_architect"),
                    tr!("inspector.sketch.sloppy_artist"),
                    tr!("inspector.sketch.sloppy_cartoonist"),
                ],
                rough,
                cx,
                |element, i| {
                    extra::set_roughness(&mut element.extra, i as u8);
                },
            ));
        }
        if has_corners(element) {
            let round = extra::rounded(&element.extra);
            out.push(self.sketch_pick(
                tokens,
                "sk-edges",
                tr!("inspector.sketch.edges"),
                &[
                    tr!("inspector.sketch.edges_sharp"),
                    tr!("inspector.sketch.edges_round"),
                ],
                round as usize,
                cx,
                |element, i| {
                    extra::set_rounded(&mut element.extra, i == 1);
                },
            ));
        }
        let freehand = extra::freehand(&element.extra);
        if let Some(line) = element.line().filter(|_| !freehand) {
            let kind = if line.path == LinePath::Orthogonal {
                2
            } else {
                (line.bends == Bends::Curved) as usize
            };
            out.push(self.sketch_pick(
                tokens,
                "sk-arrow",
                tr!("inspector.sketch.arrow_type"),
                &[
                    tr!("inspector.sketch.arrow_sharp"),
                    tr!("inspector.sketch.arrow_curved"),
                    tr!("inspector.sketch.arrow_elbow"),
                ],
                kind,
                cx,
                |element, i| {
                    if let Some(line) = element.line_mut() {
                        line.path =
                            [LinePath::Straight, LinePath::Straight, LinePath::Orthogonal][i];
                        line.bends = [Bends::Sharp, Bends::Curved, Bends::Sharp][i];
                        if i == 2 {
                            line.points.truncate(2);
                            line.smart = true;
                        }
                    }
                },
            ));
        }
        if !line || !element.text.trim().is_empty() {
            let font = element.style.font.clone().unwrap_or_default();
            out.push(self.sketch_pick(
                tokens,
                "sk-size",
                tr!("inspector.sketch.font_size"),
                &["S", "M", "L", "XL"],
                index_of(&SIZES, &font.size, 1),
                cx,
                |e, i| font_of(e).size = SIZES[i],
            ));
            out.push(self.sketch_pick(
                tokens,
                "sk-family",
                tr!("inspector.sketch.font_family"),
                &[
                    tr!("inspector.sketch.family_hand"),
                    tr!("inspector.sketch.family_normal"),
                    tr!("inspector.sketch.family_code"),
                ],
                index_of(&FAMILIES, &font.family.as_str(), 0),
                cx,
                |e, i| font_of(e).family = FAMILIES[i].into(),
            ));
        }
        out
    }

    /// A captioned segmented control whose pick `apply` writes onto every selected element as one edit.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sketch_pick(
        &self,
        tokens: &Tokens,
        id: &str,
        caption: &str,
        options: &[&str],
        selected: usize,
        cx: &mut Context<Self>,
        apply: impl Fn(&mut Element, usize) + Copy + 'static,
    ) -> AnyElement {
        let me = cx.entity().downgrade();
        let control = ui::segmented(tokens, id, options, selected, move |i, _, cx| {
            // The workspace is gone when the update fails, and with it the control that was clicked.
            me.update(cx, |this, cx| this.restyle_each(cx, move |e| apply(e, i)))
                .ok();
        });
        row(tokens, caption, control)
    }

    /// A row of quick color swatches; `stroke` sets the outline (and a text box's text), otherwise the fill.
    ///
    /// Excalidraw's default ink is stored as no color so it follows the theme, and the see-through background
    /// is drawn crossed out.
    fn sketch_swatches(
        &self,
        tokens: &Tokens,
        id: &str,
        colors: &[Color],
        current: Option<Color>,
        stroke: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let picked = |i: usize, c: Color| match current {
            Some(cur) => cur == c || (cur.3 == 0 && c.3 == 0),
            None => stroke && i == 0,
        };
        div()
            .flex()
            .gap(px(space::TIGHT))
            .children(colors.iter().copied().enumerate().map(|(i, color)| {
                let shown = Some(color).filter(|c| c.3 > 0);
                let stored = (!(stroke && i == 0)).then_some(color);
                swatch(
                    tokens,
                    format!("{id}-{i}"),
                    shown,
                    None,
                    picked(i, color),
                    20.0,
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.restyle_each(cx, move |element| {
                        if !stroke {
                            element.style.fill = stored;
                            return;
                        }
                        if matches!(element.kind, ElementKind::Text) {
                            element.style.text_color = stored;
                        } else {
                            element.style.border = stored;
                        }
                    })
                }))
            }))
            .into_any_element()
    }

    /// Runs `change` on every selected element as one undoable edit.
    pub(super) fn restyle_each(
        &mut self,
        cx: &mut Context<Self>,
        change: impl Fn(&mut Element) + 'static,
    ) {
        let Some(ids) = self.doc().map(|d| d.selection.clone()) else {
            return;
        };
        self.edit_doc(tr!("inspector.edit.look"), cx, move |diagram| {
            for id in &ids {
                if let Some(element) = diagram.get_mut(*id) {
                    change(element);
                }
            }
        });
    }
}

/// The font of `element`, created from Excalidraw's defaults when it has none.
fn font_of(element: &mut Element) -> &mut Font {
    element.style.font.get_or_insert_with(|| Font {
        family: Font::HAND_FAMILY.into(),
        size: 20.0,
        bold: false,
        italic: false,
    })
}
