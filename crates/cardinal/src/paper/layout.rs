//! Laying out the open paper with Typst and rasterizing its pages, off the main thread, a short while after the
//! last change. A page whose SVG did not change keeps its picture.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

use cardinal_core::paper::BlockId;
use cardinal_core::project::ModelId;
use cardinal_paper::{BlockMark, Date, Markup};
use gpui::{Context, RenderImage, Task, Window};

use crate::workspace::Workspace;

/// How long typing must pause before the pages are laid out again.
const SETTLE: Duration = Duration::from_millis(250);
/// Most device pixels per point a page is drawn at; finer adds memory and no sharpness on screen.
const MAX_SCALE: f32 = 2.5;
/// Pixels per point the template covers on the start screen are drawn at.
const COVER_SCALE: f32 = 0.5;

/// One laid-out page: its size in points and its picture.
pub(crate) struct Page {
    pub w: f32,
    pub h: f32,
    hash: u64,
    pub image: Option<Arc<RenderImage>>,
}

/// The pages of one revision of one paper.
pub(crate) struct Layout {
    pub doc: u64,
    pub paper: ModelId,
    pub rev: u64,
    /// Device pixels per point the pictures were drawn at.
    scale: f32,
    pub pages: Vec<Page>,
    marks: Vec<BlockMark>,
    /// Right and bottom margins, in points.
    margins: (f32, f32),
    /// Why the paper could not be laid out, when it could not.
    pub error: Option<String>,
}

/// Where a block sits on its page, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlockRect {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Layout {
    /// The block starting closest above `y` on page `page`, or the last one started on an earlier page.
    pub fn block_at(&self, page: usize, y: f32) -> Option<BlockId> {
        self.marks
            .iter()
            .rev()
            .find(|m| m.page < page || (m.page == page && m.y <= y + 2.0))
            .or_else(|| self.marks.iter().find(|m| m.page == page))
            .map(|m| m.block)
    }

    /// The area of block `block`: from its marker to the next block's, or to the bottom margin of its page.
    pub fn block_rect(&self, block: BlockId) -> Option<BlockRect> {
        let at = self.marks.iter().position(|m| m.block == block)?;
        let mark = self.marks.get(at)?;
        let page = self.pages.get(mark.page)?;
        let (right, bottom) = self.margins;
        let bottom = page.h - bottom;
        let end = self
            .marks
            .get(at + 1)
            .filter(|next| next.page == mark.page)
            .map_or(bottom, |next| next.y);
        Some(BlockRect {
            page: mark.page,
            x: mark.x,
            y: mark.y,
            w: (page.w - right - mark.x).max(24.0),
            h: (end - mark.y).max(12.0),
        })
    }

    /// The page block `block` starts on.
    pub fn page_of(&self, block: BlockId) -> Option<usize> {
        self.marks.iter().find(|m| m.block == block).map(|m| m.page)
    }
}

/// The layout being made, and which revision it is for.
#[derive(Default)]
pub(crate) struct Pending {
    key: Option<(u64, ModelId, u64, u32)>,
    _task: Option<Task<()>>,
}

/// What the background work hands back.
struct Laid {
    pages: Vec<Page>,
    marks: Vec<BlockMark>,
    error: Option<String>,
}

fn hash_of(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// Draws SVG `text` at `scale` pixels per unit.
pub(crate) fn rasterize(text: &str, scale: f32) -> Option<Arc<RenderImage>> {
    let options = resvg::usvg::Options {
        fontdb: crate::render::export::system_fonts(),
        ..Default::default()
    };
    let tree = resvg::usvg::Tree::from_str(text, &options).ok()?;
    let size = tree.size();
    let (w, h) = (
        (size.width() * scale).ceil() as u32,
        (size.height() * scale).ceil() as u32,
    );
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let mut data = Vec::with_capacity(pixmap.data().len());
    for pixel in pixmap.pixels() {
        let color = pixel.demultiply();
        data.extend([color.red(), color.green(), color.blue(), color.alpha()]);
    }
    let buffer = image::RgbaImage::from_raw(pixmap.width(), pixmap.height(), data)?;
    Some(crate::render::picture::gpui_image(buffer))
}

/// Compiles `markup` and draws its pages at `scale`, reusing the pictures in `reuse` by the hash of their SVG.
fn lay_out(markup: Markup, today: Date, scale: f32, reuse: HashMap<u64, Arc<RenderImage>>) -> Laid {
    let pages = match cardinal_paper::compile(&markup, today) {
        Ok(pages) => pages,
        Err(error) => {
            return Laid {
                pages: Vec::new(),
                marks: Vec::new(),
                error: Some(error.to_string()),
            }
        }
    };
    let drawn = (0..pages.len())
        .filter_map(|i| {
            let svg = pages.svg(i)?;
            let (w, h) = pages.page_size(i)?;
            let hash = hash_of(&svg);
            let image = reuse.get(&hash).cloned().or_else(|| rasterize(&svg, scale));
            Some(Page { w, h, hash, image })
        })
        .collect();
    Laid {
        pages: drawn,
        marks: pages.block_marks(),
        error: None,
    }
}

/// The pages the large preview of a template shows, beside its cover.
pub(crate) struct Preview {
    /// Pages after the cover, each with its index counted from 0.
    pub pages: Vec<(usize, Arc<RenderImage>)>,
    /// How many pages the template has.
    pub count: usize,
    /// Its top-level headings with the page each starts on, counted from 1.
    pub sections: Vec<(String, usize)>,
}

/// The covers of the bundled templates for the start screen, by language and slug.
#[derive(Default)]
pub(crate) struct Covers {
    pub images: HashMap<(String, String), Arc<RenderImage>>,
    /// What the large preview of a template shows.
    pub previews: HashMap<(String, String), Preview>,
    started: Option<String>,
    _task: Option<Task<()>>,
    /// The cover of a sample document in each aesthetic, by slug, for the aesthetic picker.
    pub aesthetics: HashMap<String, Arc<RenderImage>>,
    aesthetics_started: bool,
    _aesthetics_task: Option<Task<()>>,
}

impl Workspace {
    /// Starts laying out the open paper when its revision or the screen's scale changed since the last layout. The
    /// first layout of a paper starts at once; later ones wait for typing to settle.
    pub(crate) fn paper_relayout(&mut self, window: &Window, cx: &mut Context<Self>) {
        let scale = (super::ZOOM * window.scale_factor()).min(MAX_SCALE);
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.active_paper.clone() else {
            return;
        };
        let key = (doc.id, paper.clone(), doc.rev, (scale * 100.0) as u32);
        if self.paper.pending.key.as_ref() == Some(&key) {
            return;
        }
        let current = self.paper.layout.as_ref().is_some_and(|l| {
            l.doc == key.0 && l.paper == key.1 && l.rev == key.2 && l.scale == scale
        });
        if current {
            return;
        }
        let fresh = !self
            .paper
            .layout
            .as_ref()
            .is_some_and(|l| l.doc == key.0 && l.paper == key.1);
        let doc_id = doc.id;
        let task = cx.spawn(async move |this, cx| {
            if !fresh {
                cx.background_executor().timer(SETTLE).await;
            }
            let Some(entity) = this.upgrade() else { return };
            let job = entity.update(cx, |this, _| {
                let doc = this.docs.iter().find(|d| d.id == doc_id)?;
                let project = doc.project();
                let markup = super::markup(project.paper(&paper)?, &project)?;
                let reuse: HashMap<u64, Arc<RenderImage>> = this
                    .paper
                    .layout
                    .as_ref()
                    .filter(|l| l.scale == scale)
                    .map(|l| {
                        l.pages
                            .iter()
                            .filter_map(|p| Some((p.hash, p.image.clone()?)))
                            .collect()
                    })
                    .unwrap_or_default();
                Some((markup, reuse, doc.rev))
            });
            let Some((markup, reuse, rev)) = job else {
                return;
            };
            let today = super::today();
            let laid = cx
                .background_executor()
                .spawn(async move { lay_out(markup, today, scale, reuse) })
                .await;
            entity.update(cx, |this, cx| {
                let layout = Layout {
                    doc: doc_id,
                    paper,
                    rev,
                    scale,
                    pages: laid.pages,
                    marks: laid.marks,
                    margins: (0.0, 0.0),
                    error: laid.error,
                };
                this.paper_laid_out(layout, cx);
            });
        });
        self.paper.pending = Pending {
            key: Some(key),
            _task: Some(task),
        };
    }

    /// Takes a new layout, freeing the pictures of pages that changed.
    fn paper_laid_out(&mut self, mut layout: Layout, cx: &mut Context<Self>) {
        if let Some(aesthetic) = self
            .doc()
            .and_then(|d| d.paper())
            .and_then(super::aesthetic_of)
        {
            const POINTS_PER_MM: f32 = 72.0 / 25.4;
            layout.margins = (
                aesthetic.page.margin_right * POINTS_PER_MM,
                aesthetic.page.margin_bottom * POINTS_PER_MM,
            );
        }
        if layout.error.is_some() {
            if let Some(old) = self.paper.layout.as_mut() {
                old.error = layout.error;
                cx.notify();
                return;
            }
        }
        let kept: Vec<_> = layout
            .pages
            .iter()
            .filter_map(|p| p.image.as_ref().map(|i| i.id))
            .collect();
        if let Some(old) = self.paper.layout.take() {
            for image in old.pages.into_iter().filter_map(|p| p.image) {
                if !kept.contains(&image.id) {
                    cx.drop_image(image, None);
                }
            }
        }
        self.paper.layout = Some(layout);
        cx.notify();
    }

    /// Draws a cover in each bundled aesthetic once, for the aesthetic picker.
    pub(crate) fn paper_aesthetic_covers(&mut self, cx: &mut Context<Self>) {
        if self.paper.covers.aesthetics_started {
            return;
        }
        self.paper.covers.aesthetics_started = true;
        let sample = self
            .doc()
            .and_then(|d| d.paper())
            .map(aesthetic_sample)
            .unwrap_or_else(|| cardinal_core::paper::Paper::new(ModelId("m1".into()), ""));
        let jobs: Vec<(String, Markup)> = cardinal_paper::Aesthetic::builtin_slugs()
            .filter_map(|slug| {
                let project = cardinal_core::project::Project::new(sample.name.clone());
                let mut paper = sample.clone();
                paper.props.aesthetic = slug.to_string();
                Some((slug.to_string(), super::markup(&paper, &project)?))
            })
            .collect();
        let task = cx.spawn(async move |this, cx| {
            let today = super::today();
            let drawn = cx
                .background_executor()
                .spawn(async move {
                    jobs.into_iter()
                        .filter_map(|(slug, markup)| {
                            let pages = cardinal_paper::compile(&markup, today).ok()?;
                            Some((slug, rasterize(&pages.svg(0)?, COVER_SCALE)?))
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                this.paper.covers.aesthetics.extend(drawn);
                cx.notify();
            });
        });
        self.paper.covers._aesthetics_task = Some(task);
    }

    /// Draws the cover of every bundled template in the content language once, for the start screen.
    pub(crate) fn paper_covers(&mut self, cx: &mut Context<Self>) {
        let language = cardinal_i18n::language().to_string();
        if self.paper.covers.started.as_deref() == Some(language.as_str()) {
            return;
        }
        self.paper.covers.started = Some(language.clone());
        let jobs: Vec<(String, cardinal_core::paper::Paper, Markup)> =
            cardinal_paper::builtin_templates(&language)
                .into_iter()
                .filter_map(Result::ok)
                .filter(|t| t.slug != super::BLANK_TEMPLATE)
                .filter_map(|t| {
                    let project = cardinal_core::project::Project::new(t.name.clone());
                    let paper = t.paper(ModelId("m1".into()), t.name.clone());
                    let markup = super::markup(&paper, &project)?;
                    Some((t.slug, paper, markup))
                })
                .collect();
        let task = cx.spawn(async move |this, cx| {
            let today = super::today();
            let drawn = cx
                .background_executor()
                .spawn(async move {
                    jobs.into_iter()
                        .filter_map(|(slug, paper, markup)| {
                            let pages = cardinal_paper::compile(&markup, today).ok()?;
                            let marks = pages.block_marks();
                            let inner = inner_page(&paper, &marks, pages.len());
                            let shown = [Some(1), inner]
                                .into_iter()
                                .flatten()
                                .filter(|i| *i < pages.len())
                                .filter_map(|i| Some((i, rasterize(&pages.svg(i)?, COVER_SCALE)?)))
                                .collect();
                            let preview = Preview {
                                pages: shown,
                                count: pages.len(),
                                sections: cardinal_paper::sections(&paper, &marks),
                            };
                            Some((slug, rasterize(&pages.svg(0)?, COVER_SCALE)?, preview))
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                for (slug, image, preview) in drawn {
                    let key = (language.clone(), slug);
                    this.paper.covers.previews.insert(key.clone(), preview);
                    this.paper.covers.images.insert(key, image);
                }
                cx.notify();
            });
        });
        self.paper.covers._task = Some(task);
    }
}

/// The page the large preview shows after the contents: the first one past it with a diagram, else the third.
fn inner_page(
    paper: &cardinal_core::paper::Paper,
    marks: &[BlockMark],
    count: usize,
) -> Option<usize> {
    let diagram = paper
        .blocks
        .iter()
        .filter(|b| matches!(b.kind, cardinal_core::paper::BlockKind::Diagram { .. }))
        .filter_map(|b| marks.iter().find(|m| m.block == b.id))
        .map(|m| m.page)
        .find(|page| *page >= 2);
    diagram.or((count > 2).then_some(2))
}

/// The start of `paper` as every aesthetic draws it in the properties: its cover labels and the first text blocks,
/// without the blocks that read a model.
pub(super) fn aesthetic_sample(paper: &cardinal_core::paper::Paper) -> cardinal_core::paper::Paper {
    use cardinal_core::paper::BlockKind;
    let mut sample = cardinal_core::paper::Paper::new(paper.id.clone(), paper.name.clone());
    sample.props = paper.props.clone();
    let text_blocks = paper.blocks.iter().filter(|block| {
        matches!(
            block.kind,
            BlockKind::Heading { .. }
                | BlockKind::Paragraph { .. }
                | BlockKind::ListItem { .. }
                | BlockKind::Table { .. }
                | BlockKind::Quote { .. }
        )
    });
    for block in text_blocks.take(SAMPLE_BLOCKS) {
        sample.push(block.kind.clone());
    }
    sample
}

const SAMPLE_BLOCKS: usize = 12;
