//! Cardinal's core for JavaScript: the web reader opens a `.cardinal` file here, lists its models, and asks for
//! what to paint.
//!
//! The API is batched per frame: one [`Reader::scene`] call returns every primitive in view, as JSON. `JSON.parse`
//! is the browser's fastest path from wasm to JavaScript objects (one string copy, then native parsing), where
//! `serde-wasm-bindgen` crosses the boundary once per field; a flat `Float32Array` would be smaller still, but text
//! runs, fonts and colours would then travel in side tables that both ends have to keep in step.

use std::collections::HashMap;

use cardinal_core::paper::Paper;
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_core::{Point, Rect};
use cardinal_paper::{Date, Pages};
use cardinal_scene::scene::{self, Align, Paint, Prim, Stroke, TextPrim};
use cardinal_scene::{Palette, Rgba};
use serde::Serialize;
use wasm_bindgen::prelude::*;

pub mod deck;
pub mod editor;
mod home;
mod shell;
pub mod writer;

/// Text smaller than this many pixels on screen is sent as a bar instead, as the desktop canvas draws it.
const GREEK_BELOW_PX: f32 = 5.5;

/// What the reader lists in its sidebar.
#[derive(Serialize, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// The diagram kind as the file names it (`flowchart`, `conceptual`…), or `paper` for a document.
    pub kind: String,
}

/// A stroke as the painter takes it: a CSS colour, a width in diagram units and an optional dash.
#[derive(Serialize, Debug)]
pub struct Line {
    color: String,
    width: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    dash: Option<[f32; 2]>,
}

/// A stretch of text in one style, with the font family already chosen.
#[derive(Serialize, Debug)]
pub struct Piece {
    text: String,
    font: String,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    highlight: Option<String>,
}

/// One primitive for the canvas painter, in diagram units. The tag `k` names the kind.
#[derive(Serialize, Debug)]
#[serde(tag = "k")]
pub enum Shape {
    #[serde(rename = "rect")]
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        #[serde(skip_serializing_if = "Option::is_none")]
        fill: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        stroke: Option<Line>,
    },
    #[serde(rename = "ellipse")]
    Ellipse {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        #[serde(skip_serializing_if = "Option::is_none")]
        fill: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        stroke: Option<Line>,
    },
    /// `points` holds x and y in turn.
    #[serde(rename = "path")]
    Path {
        points: Vec<f32>,
        closed: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        fill: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        stroke: Option<Line>,
    },
    /// One line of text, centred vertically in its box and aligned within it (`left`, `center` or `right`).
    #[serde(rename = "text")]
    Text {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        size: f32,
        align: &'static str,
        pieces: Vec<Piece>,
    },
    /// Text too small to read at this zoom: a faint rounded bar where it would be.
    #[serde(rename = "bar")]
    Bar {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: String,
    },
    /// An image stretched over its box and shown inside `frame`; `src` is a key for [`Reader::image`].
    #[serde(rename = "image")]
    Image {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        frame: [f32; 4],
        radius: f32,
        src: String,
    },
    /// Clips what follows to the box until the matching `unclip`.
    #[serde(rename = "clip")]
    Clip { x: f32, y: f32, w: f32, h: f32 },
    #[serde(rename = "unclip")]
    Unclip,
}

/// The `#rrggbbaa` of `color`.
pub fn css(color: Rgba) -> String {
    let byte = |channel: f32| (channel.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        byte(color.r),
        byte(color.g),
        byte(color.b),
        byte(color.a)
    )
}

fn line(stroke: &Option<Stroke>) -> Option<Line> {
    stroke.as_ref().map(|stroke| Line {
        color: css(stroke.color),
        width: stroke.width,
        dash: stroke.dash,
    })
}

thread_local! {
    /// The theme family and accent the settings chose, as [`shell::set_theme`] last set them.
    static THEME: std::cell::RefCell<(String, String)> = std::cell::RefCell::default();
}

/// The palette of the chosen theme family and accent, light or dark.
pub fn palette(dark: bool) -> Palette {
    THEME.with_borrow(|(family, accent)| {
        cardinal_scene::themes::family(family)
            .resolve(dark, accent)
            .palette()
    })
}

/// The sheet a page is drawn on in the dark theme, as `#rrggbb`: the chosen family's panel, as the desktop draws its
/// pages on the panel (`paper::sheet`).
pub fn dark_sheet() -> String {
    THEME.with_borrow(|(family, accent)| {
        let panel = cardinal_scene::themes::family(family)
            .resolve(true, accent)
            .panel;
        css(panel)
            .get(..7)
            .unwrap_or(cardinal_paper::labels::DARK_SHEET)
            .to_string()
    })
}

/// Draws the diagrams a document shows, as SVG in the light or the dark palette.
pub fn diagram_art(
    project: &Project,
    dark: bool,
) -> impl Fn(&ModelId, &DiagramCrop) -> Option<Vec<u8>> + '_ {
    move |model, crop| {
        let diagram = &project.model(model)?.diagram;
        let area = match crop {
            DiagramCrop::Whole => None,
            DiagramCrop::Area(area) => Some(*area),
        };
        Some(cardinal_scene::svg::svg(diagram, palette(dark), None, "", "", area).into_bytes())
    }
}

/// How far `prim` reaches, with its stroke and, for text, room for glyphs that overhang their box.
fn extent(prim: &Prim) -> Rect {
    let pad = |stroke: &Option<Stroke>| stroke.as_ref().map_or(0.0, |s| s.width);
    match prim {
        Prim::Rect { r, stroke, .. } | Prim::Ellipse { r, stroke, .. } => r.inflate(pad(stroke)),
        Prim::Path { pts, stroke, .. } => {
            Rect::around(pts).map_or(Rect::default(), |r| r.inflate(pad(stroke) + 1.0))
        }
        Prim::Text(text) => text.rect.inflate(text.size * 2.0),
        Prim::Image { r, .. } | Prim::Picture { r, .. } => *r,
        Prim::Clip(_) => Rect::default(),
    }
}

fn text_shape(text: &TextPrim, zoom: f32) -> Shape {
    if text.size * zoom < GREEK_BELOW_PX {
        let w = (text.text.chars().count() as f32 * text.size * scene::CHAR_EM)
            .min(text.rect.w.max(text.size));
        let h = text.size * 0.42;
        let x = match text.align {
            Align::Left => text.rect.x,
            Align::Center => text.rect.x + (text.rect.w - w) / 2.0,
            Align::Right => text.rect.right() - w,
        };
        let color = Rgba {
            a: text.color.a * 0.28,
            ..text.color
        };
        return Shape::Bar {
            x,
            y: text.rect.y + (text.rect.h - h) / 2.0,
            w,
            h,
            color: css(color),
        };
    }
    let font = |mono: bool| {
        text.family.clone().unwrap_or_else(|| {
            if mono {
                cardinal_scene::svg::MONO_FONT.to_string()
            } else {
                cardinal_scene::svg::UI_FONT.to_string()
            }
        })
    };
    Shape::Text {
        x: text.rect.x,
        y: text.rect.y,
        w: text.rect.w,
        h: text.rect.h,
        size: text.size,
        align: match text.align {
            Align::Left => "left",
            Align::Center => "center",
            Align::Right => "right",
        },
        pieces: text
            .pieces()
            .into_iter()
            .map(|piece| Piece {
                text: piece.text.to_string(),
                font: font(piece.mono),
                bold: piece.bold,
                italic: piece.italic,
                underline: piece.underline,
                strike: piece.strike,
                color: css(piece.color),
                highlight: piece.highlight.map(css),
            })
            .collect(),
    }
}

/// The primitives of `prims` that reach into `view`, as the painter takes them at `zoom` pixels per unit. Every
/// image met is added to `images` under its key.
pub fn shapes(
    prims: &[Prim],
    view: Rect,
    zoom: f32,
    images: &mut HashMap<String, String>,
) -> Vec<Shape> {
    let flat = |pts: &[Point]| pts.iter().flat_map(|p| [p.x, p.y]).collect();
    prims
        .iter()
        .filter(|prim| matches!(prim, Prim::Clip(_)) || extent(prim).intersects(&view))
        .map(|prim| match prim {
            Prim::Rect {
                r,
                fill,
                stroke,
                radius,
            } => Shape::Rect {
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
                radius: *radius,
                fill: fill.map(css),
                stroke: line(stroke),
            },
            Prim::Ellipse { r, fill, stroke } => Shape::Ellipse {
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
                fill: fill.map(css),
                stroke: line(stroke),
            },
            Prim::Path {
                pts,
                closed,
                fill,
                stroke,
            } => Shape::Path {
                points: flat(pts),
                closed: *closed,
                fill: fill.filter(|_| *closed).map(css),
                stroke: line(stroke),
            },
            Prim::Text(text) => text_shape(text, zoom),
            Prim::Image { r, icon } => {
                let key = format!("icon:{}", icon.id());
                images.entry(key.clone()).or_insert_with(|| {
                    let data = base64::Engine::encode(
                        &base64::engine::general_purpose::STANDARD,
                        icon.source().as_bytes(),
                    );
                    format!("data:image/svg+xml;base64,{data}")
                });
                Shape::Image {
                    x: r.x,
                    y: r.y,
                    w: r.w,
                    h: r.h,
                    frame: [r.x, r.y, r.w, r.h],
                    radius: 0.0,
                    src: key,
                }
            }
            Prim::Picture {
                r,
                pic,
                frame,
                radius,
                ..
            } => {
                let key = format!("picture:{}", pic.id());
                images
                    .entry(key.clone())
                    .or_insert_with(|| pic.url().to_string());
                Shape::Image {
                    x: r.x,
                    y: r.y,
                    w: r.w,
                    h: r.h,
                    frame: [frame.x, frame.y, frame.w, frame.h],
                    radius: *radius,
                    src: key,
                }
            }
            Prim::Clip(Some(r)) => Shape::Clip {
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
            },
            Prim::Clip(None) => Shape::Unclip,
        })
        .collect()
}

/// An open project and what has been drawn from it, with no JavaScript in its types so it can be tested natively.
pub struct Library {
    project: Project,
    /// The primitives of each model in each theme, built once: the reader does not edit.
    scenes: HashMap<(ModelId, bool), Vec<Prim>>,
    images: HashMap<String, String>,
    pages: Option<Pages>,
}

impl Library {
    /// Opens the bytes of a `.cardinal` file.
    pub fn open(bytes: &[u8]) -> Result<Library, String> {
        let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
        let project = cardinal_core::format::read(text).map_err(|error| error.to_string())?;
        Ok(Library::from_project(project))
    }

    pub fn from_project(project: Project) -> Library {
        Library {
            project,
            scenes: HashMap::new(),
            images: HashMap::new(),
            pages: None,
        }
    }

    pub fn name(&self) -> &str {
        &self.project.name
    }

    /// The diagrams and then the documents of the project.
    pub fn entries(&self) -> Vec<Entry> {
        let kind = |model: &cardinal_core::project::Model| {
            serde_json::to_value(model.diagram.kind)
                .ok()
                .and_then(|value| value.as_str().map(str::to_string))
                .unwrap_or_default()
        };
        let models = self.project.models.iter().map(|model| Entry {
            id: model.id.0.clone(),
            name: model.diagram.name.clone(),
            kind: kind(model),
        });
        let papers = self.project.papers.iter().map(|paper| Entry {
            id: paper.id.0.clone(),
            name: paper.name.clone(),
            kind: "paper".to_string(),
        });
        models.chain(papers).collect()
    }

    fn prims(&mut self, model: &str, dark: bool) -> Option<&Vec<Prim>> {
        let id = ModelId(model.to_string());
        let diagram = &self.project.model(&id)?.diagram;
        let key = (id, dark);
        if !self.scenes.contains_key(&key) {
            let paint = Paint {
                keep_ink: true,
                ..Paint::plain(palette(dark))
            }
            .for_screen(1.0, cardinal_core::palette::ColorVision::Standard);
            self.scenes
                .insert(key.clone(), scene::build(diagram, &paint));
        }
        self.scenes.get(&key)
    }

    /// The primitives of model `model` that reach into `view`, drawn at `zoom` pixels per unit.
    pub fn scene(&mut self, model: &str, view: Rect, zoom: f32, dark: bool) -> Vec<Shape> {
        let mut images = std::mem::take(&mut self.images);
        let shapes = self
            .prims(model, dark)
            .map(|prims| shapes(prims, view, zoom, &mut images))
            .unwrap_or_default();
        self.images = images;
        shapes
    }

    /// Everything model `model` draws, for fitting it in view.
    pub fn bounds(&mut self, model: &str, dark: bool) -> Option<Rect> {
        let id = ModelId(model.to_string());
        self.prims(model, dark)?;
        let prims = self.scenes.get(&(id.clone(), dark))?;
        let diagram = &self.project.model(&id)?.diagram;
        Some(scene::bounds_of(diagram, prims))
    }

    /// The image behind key `key` of a shape already returned, as a URL.
    pub fn image(&self, key: &str) -> Option<&str> {
        self.images.get(key).map(String::as_str)
    }

    fn paper(&self, id: &str) -> Option<&Paper> {
        self.project.paper(&ModelId(id.to_string()))
    }

    /// Lays out document `paper` as the desktop shows it, on a dark sheet when `dark`, and returns its page count.
    pub fn lay_out(&mut self, paper: &str, dark: bool, today: Date) -> Result<usize, String> {
        let document = self.paper(paper).ok_or_else(|| paper.to_string())?;
        let project = &self.project;
        let svg = diagram_art(project, dark);
        let sheet = dark.then(dark_sheet);
        let markup = cardinal_paper::labels::markup_with(document, project, sheet.as_deref(), &svg)
            .ok_or_else(|| document.name.clone())?;
        let pages = cardinal_paper::compile(&markup, today).map_err(|error| error.to_string())?;
        let count = pages.len();
        self.pages = Some(pages);
        Ok(count)
    }

    /// Page `index` of the document laid out last, as SVG.
    pub fn page(&self, index: usize) -> Option<String> {
        self.pages.as_ref()?.svg(index)
    }

    /// The width and height in points of page `index` of the document laid out last.
    pub fn page_size(&self, index: usize) -> Option<(f32, f32)> {
        self.pages.as_ref()?.page_size(index)
    }
}

/// A `.cardinal` file opened for the web reader.
#[wasm_bindgen]
pub struct Reader(Library);

fn json<T: Serialize>(value: &T) -> Result<String, JsError> {
    serde_json::to_string(value).map_err(|error| JsError::new(&error.to_string()))
}

#[wasm_bindgen]
impl Reader {
    /// Opens the bytes of a `.cardinal` file.
    pub fn open(bytes: &[u8]) -> Result<Reader, JsError> {
        Library::open(bytes)
            .map(Reader)
            .map_err(|error| JsError::new(&error))
    }

    /// The project's name.
    pub fn name(&self) -> String {
        self.0.name().to_string()
    }

    /// JSON array of `{id, name, kind}`: the diagrams, then the documents (kind `paper`).
    pub fn models(&self) -> Result<String, JsError> {
        json(&self.0.entries())
    }

    /// JSON array of the shapes of model `model` that reach into the view rectangle (diagram units), at `zoom`
    /// pixels per unit, in the light or the dark theme.
    pub fn scene(
        &mut self,
        model: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        zoom: f32,
        dark: bool,
    ) -> Result<String, JsError> {
        json(&self.0.scene(model, Rect::new(x, y, w, h), zoom, dark))
    }

    /// `[x, y, w, h]` of everything model `model` draws; empty for an unknown model.
    pub fn bounds(&mut self, model: &str, dark: bool) -> Vec<f32> {
        self.0
            .bounds(model, dark)
            .map(|r| vec![r.x, r.y, r.w, r.h])
            .unwrap_or_default()
    }

    /// The URL of image `key`, named by a shape of a scene already returned.
    pub fn image(&self, key: &str) -> Option<String> {
        self.0.image(key).map(str::to_string)
    }

    /// Lays out document `paper` for the date given, and returns its page count.
    pub fn lay_out(
        &mut self,
        paper: &str,
        dark: bool,
        year: i32,
        month: u8,
        day: u8,
    ) -> Result<usize, JsError> {
        self.0
            .lay_out(paper, dark, Date { year, month, day })
            .map_err(|error| JsError::new(&error))
    }

    /// Page `index` of the document laid out last, as SVG.
    pub fn page(&self, index: usize) -> Option<String> {
        self.0.page(index)
    }

    /// `[width, height]` in points of page `index` of the document laid out last; empty when there is none.
    pub fn page_size(&self, index: usize) -> Vec<f32> {
        self.0
            .page_size(index)
            .map(|(w, h)| vec![w, h])
            .unwrap_or_default()
    }
}

/// Sets the language the core writes documents' own words in (the cover, captions, dates), such as `pt-BR`.
#[wasm_bindgen]
pub fn set_language(code: &str) {
    cardinal_i18n::set_language(code);
}

/// JSON object of the theme colours the reader paints around a diagram, as `#rrggbbaa`.
#[wasm_bindgen]
pub fn theme(dark: bool) -> Result<String, JsError> {
    let palette = palette(dark);
    let colors: HashMap<&str, String> = [
        ("sheet", palette.sheet),
        ("ink", palette.ink),
        ("inkMuted", palette.ink_muted),
        ("accent", palette.accent),
        ("hairline", palette.hairline_strong),
    ]
    .into_iter()
    .map(|(name, color)| (name, css(color)))
    .collect();
    json(&colors)
}

#[cfg(test)]
mod tests;
