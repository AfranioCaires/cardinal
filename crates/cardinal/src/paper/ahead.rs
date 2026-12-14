//! Typing shown in the frame of the key, ahead of Typst. Laying out a long paper again takes Typst longer than a
//! frame, so while it works the line being edited is redrawn over the old page: the typed text is shaped with the
//! line's own font, size and color, and the rest of the line is the old page's picture of it, moved by the change in
//! width. A line that grows past the margin runs over it until Typst's pages land and replace the drawing. The caret
//! and the selection follow the edited line.

use std::sync::Arc;

use cardinal_core::paper::selection::{self, Target};
use cardinal_core::paper::{Block, BlockKind, Paper};
use cardinal_paper::{Ink, LineEdit, TextMap};
use gpui::{
    canvas, div, img, point, prelude::*, px, AnyElement, Font, FontStyle, FontWeight, Hsla,
    ObjectFit, RenderImage, Rgba, ShapedLine, SharedString, TextAlign, TextRun, Window,
};

use crate::workspace::Workspace;

/// Room left around the edited line's glyphs when it is redrawn, in points, for accents and descenders.
const BLEED: f32 = 1.0;

/// An edit of the open paper drawn ahead of its layout.
#[derive(Clone)]
pub(crate) struct Ahead {
    /// The revision of the document it shows, and of the layout it is drawn over.
    pub rev: u64,
    pub layout_rev: u64,
    /// The layout's text map with the edit in it, for the caret and the selection.
    pub map: Arc<TextMap>,
    /// `None` when the text is back to what was laid out, so the old page is already right.
    pub edit: Option<LineEdit>,
}

/// Whether `before` and `after` are the same block but for the text of `target`.
fn same_but_text(before: &Block, after: &Block, target: Target) -> bool {
    if before.id != after.id || before.align != after.align {
        return false;
    }
    match (&before.kind, &after.kind) {
        (BlockKind::Heading { level: a, .. }, BlockKind::Heading { level: b, .. }) => a == b,
        (
            BlockKind::ListItem {
                ordered: a,
                level: x,
                ..
            },
            BlockKind::ListItem {
                ordered: b,
                level: y,
                ..
            },
        ) => a == b && x == y,
        (BlockKind::Code { lang: a, .. }, BlockKind::Code { lang: b, .. }) => a == b,
        (BlockKind::Table { rows: a }, BlockKind::Table { rows: b }) => {
            a.len() == b.len()
                && a.iter().zip(b).enumerate().all(|(row, (x, y))| {
                    x.len() == y.len()
                        && x.iter().zip(y).enumerate().all(|(column, (p, q))| {
                            p == q
                                || target
                                    == Target::Cell {
                                        block: before.id,
                                        row,
                                        column,
                                    }
                        })
                })
        }
        (a, b) => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

/// The text of `target` before and after, when `after` is `before` with only that text changed.
fn changed_text<'a>(
    before: &'a Paper,
    after: &'a Paper,
    target: Target,
) -> Option<(&'a str, &'a str)> {
    let block = target.block();
    let same = before.blocks.len() == after.blocks.len()
        && before.blocks.iter().zip(&after.blocks).all(|(old, new)| {
            if old.id == block {
                same_but_text(old, new, target)
            } else {
                old == new
            }
        });
    if !same {
        return None;
    }
    Some((
        selection::text(before, target)?,
        selection::text(after, target)?,
    ))
}

/// The font `ink` names, as the window's text system finds it.
fn font(ink: &Ink) -> Font {
    Font {
        family: SharedString::from(ink.family.clone()),
        features: Default::default(),
        fallbacks: None,
        weight: FontWeight(f32::from(ink.weight)),
        style: if ink.italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        },
    }
}

fn color(ink: &Ink) -> Rgba {
    let [r, g, b, a] = ink.color.map(|v| f32::from(v) / 255.0);
    Rgba { r, g, b, a }
}

/// `text` shaped in `ink` at `scale` pixels per point.
fn shape(window: &Window, text: &str, ink: &Ink, scale: f32) -> ShapedLine {
    let run = TextRun {
        len: text.len(),
        font: font(ink),
        color: Hsla::from(color(ink)),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window.text_system().shape_line(
        SharedString::from(text.to_string()),
        px(ink.size * scale),
        &[run],
        None,
    )
}

/// The color of the page behind the edited line: the lightest of the page's pixels just above and below the line's
/// glyphs, where the leading between lines shows the background.
fn paper_color(image: &RenderImage, edit: &LineEdit, device_scale: f32) -> Option<Rgba> {
    let bytes = image.as_bytes(0)?;
    let size = image.size(0);
    let (width, height) = (size.width.0.max(0) as usize, size.height.0.max(0) as usize);
    let line = &edit.line;
    let points = [
        (edit.from_x, line.top - BLEED),
        (edit.from_x, line.bottom + BLEED),
        (line.right() + BLEED, line.top - BLEED),
    ];
    points
        .iter()
        .filter_map(|(x, y)| {
            let (column, row) = ((x * device_scale) as usize, (y * device_scale) as usize);
            if column >= width || row >= height {
                return None;
            }
            let at = (row * width + column) * 4;
            let [b, g, r, _] = <[u8; 4]>::try_from(bytes.get(at..at + 4)?).ok()?;
            Some(Rgba {
                r: f32::from(r) / 255.0,
                g: f32::from(g) / 255.0,
                b: f32::from(b) / 255.0,
                a: 1.0,
            })
        })
        .max_by(|a, b| (a.r + a.g + a.b).total_cmp(&(b.r + b.g + b.b)))
}

impl Workspace {
    /// Works out the edit of the open paper to draw ahead of its layout, if there is one: the caret's text changed
    /// within one laid-out line since the pages were laid out, and nothing else did.
    pub(crate) fn paper_update_ahead(&mut self, window: &Window) {
        let ahead = self.paper_ahead_now(window);
        self.paper.ahead = ahead;
    }

    fn paper_ahead_now(&self, window: &Window) -> Option<Ahead> {
        let doc = self.doc()?;
        let layout = self.current_layout()?;
        if layout.rev == doc.rev {
            return None;
        }
        if let Some(ahead) = self
            .paper
            .ahead
            .as_ref()
            .filter(|a| a.rev == doc.rev && a.layout_rev == layout.rev)
        {
            return Some(ahead.clone());
        }
        let target = self.paper_caret()?.focus.target;
        let (before, after) = changed_text(layout.laid.as_deref()?, doc.paper()?, target)?;
        if before == after {
            return Some(Ahead {
                rev: doc.rev,
                layout_rev: layout.rev,
                map: layout.text.clone(),
                edit: None,
            });
        }
        let scale = self.paper_scale();
        let (map, edit) = layout.text.edited(target, before, after, |text, ink| {
            let shaped = shape(window, text, ink, scale);
            text.char_indices()
                .map(|(at, _)| at)
                .chain(std::iter::once(text.len()))
                .map(|at| (at, f32::from(shaped.x_for_index(at)) / scale))
                .collect()
        })?;
        layout.pages.get(edit.line.page)?.image.as_ref()?;
        Some(Ahead {
            rev: doc.rev,
            layout_rev: layout.rev,
            map: Arc::new(map),
            edit: Some(edit),
        })
    }

    /// The edit drawn ahead of the layout, when it shows the document as it is now.
    pub(crate) fn paper_ahead(&self) -> Option<&Ahead> {
        let doc = self.doc()?;
        let layout = self.current_layout()?;
        self.paper
            .ahead
            .as_ref()
            .filter(|a| a.rev == doc.rev && a.layout_rev == layout.rev)
    }

    /// What page `page` draws over its picture for the edit ahead of the layout: the background over the old line,
    /// the old picture of the rest of the line moved by the change in width, and the typed text.
    pub(crate) fn render_ahead(&self, page: usize, scale: f32) -> Vec<AnyElement> {
        let Some(edit) = self
            .paper_ahead()
            .and_then(|a| a.edit.clone())
            .filter(|edit| edit.line.page == page)
        else {
            return Vec::new();
        };
        let Some(layout) = self.current_layout() else {
            return Vec::new();
        };
        let Some((sheet, image)) = layout
            .pages
            .get(page)
            .and_then(|p| Some((p, p.image.clone()?)))
        else {
            return Vec::new();
        };
        let (from_x, typed_w) = (edit.from_x, (edit.new_rest_x - edit.from_x).max(0.0));
        let line = &edit.line;
        let (top, bottom) = (line.top - BLEED, line.bottom + BLEED);
        let rest = (line.right() - edit.old_rest_x).max(0.0) + BLEED;
        let right = (edit.new_rest_x + rest).max(line.right() + BLEED);
        let background = paper_color(&image, &edit, layout.scale).unwrap_or(Rgba {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        });
        let height = (bottom - top) * scale;
        let cover = div()
            .absolute()
            .left(px(edit.from_x * scale))
            .top(px(top * scale))
            .w(px((right - edit.from_x) * scale))
            .h(px(height))
            .bg(background);
        let moved = div()
            .absolute()
            .left(px(edit.new_rest_x * scale))
            .top(px(top * scale))
            .w(px(rest * scale))
            .h(px(height))
            .overflow_hidden()
            .child(
                img(gpui::ImageSource::Render(image))
                    .absolute()
                    .left(px(-edit.old_rest_x * scale))
                    .top(px(-top * scale))
                    .w(px(sheet.w * scale))
                    .h(px(sheet.h * scale))
                    .object_fit(ObjectFit::Fill),
            );
        let baseline = (line.baseline - top) * scale;
        let typed = canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                if edit.inserted.is_empty() {
                    return;
                }
                let shaped = shape(window, &edit.inserted, &edit.ink, scale);
                let origin = point(
                    bounds.origin.x,
                    bounds.origin.y + px(baseline) - shaped.ascent,
                );
                let line_height = shaped.ascent + shaped.descent;
                // A line that cannot be painted stays as the old page shows it until Typst's layout lands.
                shaped
                    .paint(origin, line_height, TextAlign::Left, None, window, cx)
                    .ok();
            },
        )
        .absolute()
        .left(px(from_x * scale))
        .top(px(top * scale))
        .w(px(typed_w * scale))
        .h(px(height));
        vec![
            cover.into_any_element(),
            moved.into_any_element(),
            typed.into_any_element(),
        ]
    }
}
