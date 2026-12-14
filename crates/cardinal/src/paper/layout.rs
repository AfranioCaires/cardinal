//! Laying out the open paper with Typst and rasterizing its pages, off the main thread, a short while after the
//! last change. A page whose SVG did not change keeps its picture.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use cardinal_core::paper::{BlockId, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::ModelId;
use cardinal_core::Diagram;
use cardinal_paper::{BlockMark, Date, Markup};
use gpui::{AppContext, Context, ImageId, RenderImage, Task, Window};

use crate::workspace::Workspace;

/// How long typing must pause before the pages are laid out again.
const SETTLE: Duration = Duration::from_millis(250);
/// Most device pixels per point a page is drawn at; finer adds memory and no sharpness on screen.
const MAX_SCALE: f32 = 2.5;
/// Pixels per point the template covers on the start screen are drawn at.
const COVER_SCALE: f32 = 0.5;

/// Pages either side of the current one that are drawn before they are scrolled to.
const DRAW_AHEAD: usize = 2;
/// Pages either side of the current one whose pictures are kept; farther ones are freed and drawn again on return.
// A page's picture takes about 6 MB at 133%: the 49 pages of the QA document took 310 MB when all of them were
// drawn as soon as the paper opened.
const KEEP_AROUND: usize = 4;

/// How many compiled paper layouts stay cached while a paper is open, so switching templates, aesthetics or undo
/// steps back and forth is instant.
const MAX_CACHED_LAYOUTS: usize = 8;
/// How many recently drawn page pictures stay cached across template/aesthetic switches while a paper is open: one
/// keep window and the cover, so the cache never holds more than the budget [`KEEP_AROUND`] measures.
const MAX_CACHED_IMAGES: usize = 2 * KEEP_AROUND + 2;
/// How many diagram SVGs stay cached while building markup across template/aesthetic switches.
const MAX_CACHED_SVGS: usize = 16;

/// One laid-out page: its size in points, its SVG and, while it is near the view, its picture.
pub(crate) struct Page {
    pub w: f32,
    pub h: f32,
    hash: u64,
    svg: Arc<str>,
    pub image: Option<Arc<RenderImage>>,
    /// Whether drawing the SVG failed, so it is not tried again.
    failed: bool,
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
    /// Held while this layout is wanted; the background work stops drawing pages once it is dropped.
    _wanted: Option<Arc<()>>,
}

/// The page being drawn in the background: document, paper, revision and page index.
#[derive(Default)]
pub(crate) struct Drawing {
    page: Option<(u64, ModelId, u64, usize)>,
    _task: Option<Task<()>>,
}

/// The pages that should have a picture when the view is around page `current` of `count`, nearest first: every
/// page in the grid, else the pages [`DRAW_AHEAD`] around the current one, then the first page, which the PDF
/// dialog shows as the cover.
pub(crate) fn wanted_pages(current: usize, count: usize, grid: bool) -> Vec<usize> {
    if grid {
        return (0..count).collect();
    }
    let mut pages = vec![current];
    for distance in 1..=DRAW_AHEAD {
        pages.extend(current.checked_add(distance));
        pages.extend(current.checked_sub(distance));
    }
    pages.push(0);
    let mut wanted: Vec<usize> = Vec::new();
    for page in pages.into_iter().filter(|page| *page < count) {
        if !wanted.contains(&page) {
            wanted.push(page);
        }
    }
    wanted
}

/// Whether page `index` keeps its picture while the view is around page `current`.
pub(crate) fn keeps_picture(index: usize, current: usize, grid: bool) -> bool {
    grid || index == 0 || index.abs_diff(current) <= KEEP_AROUND
}

/// What the background work hands back.
struct Laid {
    pages: Vec<Page>,
    marks: Vec<BlockMark>,
    error: Option<String>,
}

/// What identifies one compiled state of a paper: the document, a hash of everything its markup reads (the paper,
/// the project pieces and the live diagrams), the content language and the date.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct LayoutKey {
    doc: u64,
    content: u64,
}

/// Feeds what `serde_json` writes straight into a hasher, so a state is fingerprinted without a copy of it.
struct HashWriter(std::collections::hash_map::DefaultHasher);

impl std::io::Write for HashWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.write(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl LayoutKey {
    /// The key of `paper` in `doc`. The active model is read from the live diagram, which the stored project may
    /// not have caught up with.
    pub(crate) fn of(doc: &crate::doc::Document, paper: &Paper, today: Date) -> Self {
        let project = doc.project_ref();
        let mut writer = HashWriter(std::collections::hash_map::DefaultHasher::new());
        let models = project.models.iter().map(|model| {
            let diagram = if model.id == doc.active_model {
                &doc.diagram
            } else {
                &model.diagram
            };
            (&model.id, diagram, &model.views)
        });
        let papers = project.papers.iter().map(|p| (&p.id, &p.name));
        let written = serde_json::to_writer(
            &mut writer,
            &(
                paper,
                &project.author,
                papers.collect::<Vec<_>>(),
                models.collect::<Vec<_>>(),
                &project.links,
                &project.settings,
            ),
        );
        let mut hasher = writer.0;
        cardinal_i18n::language().hash(&mut hasher);
        (today.year, today.month, today.day).hash(&mut hasher);
        // A state that cannot be written gets a hash no other has, so it is laid out again instead of matched.
        if written.is_err() {
            static UNIQUE: AtomicU64 = AtomicU64::new(0);
            UNIQUE.fetch_add(1, Ordering::Relaxed).hash(&mut hasher);
        }
        Self {
            doc: doc.id,
            content: hasher.finish(),
        }
    }
}

/// One compiled page without its rasterized picture.
#[derive(Clone)]
pub(crate) struct CachedPage {
    pub w: f32,
    pub h: f32,
    pub hash: u64,
    pub svg: Arc<str>,
}

/// Compiled pages, block marks and margins kept for reuse across switches.
#[derive(Clone)]
pub(crate) struct CachedLayout {
    pub pages: Vec<CachedPage>,
    pub marks: Vec<BlockMark>,
    pub margins: (f32, f32),
    pub error: Option<String>,
}

impl CachedLayout {
    fn from_laid(laid: &Laid, margins: (f32, f32)) -> Self {
        Self {
            pages: laid
                .pages
                .iter()
                .map(|page| CachedPage {
                    w: page.w,
                    h: page.h,
                    hash: page.hash,
                    svg: page.svg.clone(),
                })
                .collect(),
            marks: laid.marks.clone(),
            margins,
            error: laid.error.clone(),
        }
    }

    fn to_pages(&self, images: &ImageCache, active: Option<&Layout>, scale: f32) -> Vec<Page> {
        let scale_bits = (scale * 100.0) as u32;
        self.pages
            .iter()
            .map(|page| {
                let image = active
                    .filter(|layout| layout.scale == scale)
                    .and_then(|layout| layout.pages.iter().find(|p| p.hash == page.hash))
                    .and_then(|p| p.image.clone())
                    .or_else(|| images.get(page.hash, scale_bits));
                Page {
                    w: page.w,
                    h: page.h,
                    hash: page.hash,
                    svg: page.svg.clone(),
                    image,
                    failed: false,
                }
            })
            .collect()
    }
}

/// Bounded LRU cache of compiled paper layouts.
#[derive(Default)]
pub(crate) struct LayoutCache {
    entries: Vec<(LayoutKey, CachedLayout)>,
}

impl LayoutCache {
    pub(crate) fn get(&mut self, key: &LayoutKey) -> Option<CachedLayout> {
        let pos = self
            .entries
            .iter()
            .position(|(existing, _)| existing == key)?;
        let entry = self.entries.remove(pos);
        let value = entry.1.clone();
        self.entries.push(entry);
        Some(value)
    }

    pub(crate) fn insert(&mut self, key: LayoutKey, value: CachedLayout) {
        if let Some(pos) = self
            .entries
            .iter()
            .position(|(existing, _)| existing == &key)
        {
            self.entries.remove(pos);
        }
        if self.entries.len() >= MAX_CACHED_LAYOUTS {
            self.entries.remove(0);
        }
        self.entries.push((key, value));
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Bounded LRU cache of rasterized page pictures, keyed by `(svg_hash, scale_bits)`.
#[derive(Default)]
pub(crate) struct ImageCache {
    entries: Vec<((u64, u32), Arc<RenderImage>)>,
}

impl ImageCache {
    pub(crate) fn get(&self, hash: u64, scale_bits: u32) -> Option<Arc<RenderImage>> {
        self.entries
            .iter()
            .find(|((h, s), _)| *h == hash && *s == scale_bits)
            .map(|(_, image)| image.clone())
    }

    pub(crate) fn contains(&self, id: ImageId) -> bool {
        self.entries.iter().any(|(_, image)| image.id == id)
    }

    /// Keeps `image` for `(hash, scale_bits)` and returns the picture it pushed out, which the caller must free
    /// once nothing shows it.
    pub(crate) fn insert(
        &mut self,
        hash: u64,
        scale_bits: u32,
        image: Arc<RenderImage>,
    ) -> Option<Arc<RenderImage>> {
        let key = (hash, scale_bits);
        if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
            let (_, replaced) = self.entries.remove(pos);
            let same = replaced.id == image.id;
            self.entries.push((key, image));
            return (!same).then_some(replaced);
        }
        let evicted = (self.entries.len() >= MAX_CACHED_IMAGES).then(|| self.entries.remove(0).1);
        self.entries.push((key, image));
        evicted
    }

    pub(crate) fn take_all(&mut self) -> Vec<Arc<RenderImage>> {
        self.entries.drain(..).map(|(_, image)| image).collect()
    }
}

/// Bounded LRU cache of exported diagram SVGs reused across markup builds. Clones share the entries.
#[derive(Clone, Default)]
pub(crate) struct DiagramSvgCache {
    entries: Arc<Mutex<Vec<(ModelId, Diagram, DiagramCrop, Vec<u8>)>>>,
}

impl DiagramSvgCache {
    pub(crate) fn get(
        &self,
        model: &ModelId,
        diagram: &Diagram,
        crop: DiagramCrop,
    ) -> Option<Vec<u8>> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let pos = entries
            .iter()
            .position(|(m, d, c, _)| m == model && *c == crop && d == diagram)?;
        let entry = entries.remove(pos);
        let bytes = entry.3.clone();
        entries.push(entry);
        Some(bytes)
    }

    pub(crate) fn insert(
        &self,
        model: ModelId,
        diagram: Diagram,
        crop: DiagramCrop,
        bytes: Vec<u8>,
    ) {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pos) = entries
            .iter()
            .position(|(m, _, c, _)| *m == model && *c == crop)
        {
            entries.remove(pos);
        }
        if entries.len() >= MAX_CACHED_SVGS {
            entries.remove(0);
        }
        entries.push((model, diagram, crop, bytes));
    }

    pub(crate) fn clear(&self) {
        self.entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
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
        if pixel.alpha() == 255 {
            data.extend([pixel.blue(), pixel.green(), pixel.red(), 255]);
        } else {
            let color = pixel.demultiply();
            data.extend([color.blue(), color.green(), color.red(), color.alpha()]);
        }
    }
    let buffer = image::RgbaImage::from_raw(pixmap.width(), pixmap.height(), data)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

/// Compiles `markup` and draws only the visible page `current` at `scale`, reusing the pictures in `reuse` by the
/// hash of their SVG. Neighbouring pages are drawn afterwards by `paper_draw_pages`. `None` when the layout stopped
/// being wanted before its compilation began.
fn lay_out(
    markup: Markup,
    today: Date,
    scale: f32,
    reuse: HashMap<u64, Arc<RenderImage>>,
    current: usize,
    wanted: &Weak<()>,
) -> Option<Laid> {
    let compiled = cardinal_paper::compile_if(&markup, today, || wanted.strong_count() > 0)?;
    let pages = match compiled {
        Ok(pages) => pages,
        Err(error) => {
            return Some(Laid {
                pages: Vec::new(),
                marks: Vec::new(),
                error: Some(error.to_string()),
            })
        }
    };
    let immediate = current.min(pages.len().saturating_sub(1));
    let drawn = (0..pages.len())
        .take_while(|_| wanted.strong_count() > 0)
        .filter_map(|i| {
            let svg = pages.svg(i)?;
            let (w, h) = pages.page_size(i)?;
            let hash = hash_of(&svg);
            let image = reuse
                .get(&hash)
                .cloned()
                .or_else(|| (i == immediate).then(|| rasterize(&svg, scale)).flatten());
            Some(Page {
                w,
                h,
                hash,
                svg: svg.into(),
                image,
                failed: false,
            })
        })
        .collect();
    Some(Laid {
        pages: drawn,
        marks: pages.block_marks(),
        error: None,
    })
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
    /// Bytes of the page pictures and template covers the paper view keeps.
    #[cfg(feature = "perf")]
    pub(crate) fn paper_picture_bytes(&self) -> u64 {
        use crate::render::picture::bytes_of;
        let pages = self
            .paper
            .layout
            .iter()
            .flat_map(|layout| &layout.pages)
            .filter_map(|page| page.image.as_deref());
        let covers = &self.paper.covers;
        let previews = covers
            .previews
            .values()
            .flat_map(|preview| preview.pages.iter().map(|(_, image)| &**image));
        pages
            .chain(covers.images.values().map(|image| &**image))
            .chain(covers.aesthetics.values().map(|image| &**image))
            .chain(previews)
            .map(bytes_of)
            .sum()
    }

    /// Starts laying out the open paper when its revision or the screen's scale changed since the last layout. Typing
    /// waits for a brief pause; template, aesthetic and property changes lay out immediately in the background and reuse
    /// any previously compiled layout and rasterized page pictures.
    pub(crate) fn paper_relayout(&mut self, window: &Window, cx: &mut Context<Self>) {
        let scale = (super::ZOOM * window.scale_factor()).min(MAX_SCALE);
        let scale_bits = (scale * 100.0) as u32;
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.active_paper.clone() else {
            return;
        };
        let key = (doc.id, paper.clone(), doc.rev, scale_bits);
        if self.paper.pending.key.as_ref() == Some(&key) {
            return;
        }
        let current = self.paper.layout.as_ref().is_some_and(|l| {
            l.doc == key.0 && l.paper == key.1 && l.rev == key.2 && l.scale == scale
        });
        if current {
            return;
        }
        let today = super::today();
        let (doc_id, rev) = (doc.id, doc.rev);
        if let Some(paper_model) = doc.paper().cloned() {
            let layout_key = LayoutKey::of(doc, &paper_model, today);
            if let Some(cached) = self.paper.layout_cache.get(&layout_key) {
                let pages =
                    cached.to_pages(&self.paper.image_cache, self.paper.layout.as_ref(), scale);
                let current_page = self.paper_current_page().min(pages.len().saturating_sub(1));
                let visible_ready = pages.is_empty()
                    || cached.error.is_some()
                    || pages.get(current_page).is_some_and(|p| p.image.is_some());
                if visible_ready {
                    self.paper.pending = Pending::default();
                    self.paper.drawing = Drawing::default();
                    let layout = Layout {
                        doc: doc_id,
                        paper,
                        rev,
                        scale,
                        pages,
                        marks: cached.marks,
                        margins: cached.margins,
                        error: cached.error,
                    };
                    self.set_paper_layout(layout, false, cx);
                    self.cache_layout_images(scale_bits, cx);
                    return;
                }
                let svg = pages.get(current_page).map(|p| p.svg.clone());
                let task = cx.spawn(async move |this, cx| {
                    let drawn = cx
                        .background_executor()
                        .spawn(async move { svg.and_then(|svg| rasterize(&svg, scale)) })
                        .await;
                    let Some(entity) = this.upgrade() else { return };
                    entity.update(cx, |this, cx| {
                        let mut pages = cached.to_pages(
                            &this.paper.image_cache,
                            this.paper.layout.as_ref(),
                            scale,
                        );
                        if let (Some(slot), Some(image)) = (pages.get_mut(current_page), drawn) {
                            slot.image = Some(image);
                        }
                        let layout = Layout {
                            doc: doc_id,
                            paper,
                            rev,
                            scale,
                            pages,
                            marks: cached.marks,
                            margins: cached.margins,
                            error: cached.error,
                        };
                        this.paper_laid_out(layout, cx);
                        this.cache_layout_images(scale_bits, cx);
                    });
                });
                self.paper.pending = Pending {
                    key: Some(key),
                    _task: Some(task),
                    _wanted: None,
                };
                return;
            }
        }
        let settle = self.paper.settle_rev == Some(rev);
        let wanted = Arc::new(());
        let watch = Arc::downgrade(&wanted);
        let task = cx.spawn(async move |this, cx| {
            if settle {
                cx.background_executor().timer(SETTLE).await;
            }
            let Some(entity) = this.upgrade() else { return };
            let job = entity.update(cx, |this, _| {
                let doc = this.docs.iter().find(|d| d.id == doc_id)?;
                let paper_model = doc.project_ref().paper(&paper)?.clone();
                let layout_key = LayoutKey::of(doc, &paper_model, today);
                let mut reuse: HashMap<u64, Arc<RenderImage>> = this
                    .paper
                    .image_cache
                    .entries
                    .iter()
                    .filter(|((_, s), _)| *s == scale_bits)
                    .map(|((h, _), image)| (*h, image.clone()))
                    .collect();
                if let Some(existing) = this.paper.layout.as_ref().filter(|l| l.scale == scale) {
                    for page in &existing.pages {
                        if let Some(image) = &page.image {
                            reuse.insert(page.hash, image.clone());
                        }
                    }
                }
                let svgs = this.paper.diagram_svgs.clone();
                let current_page = this.paper_current_page();
                Some((
                    layout_key,
                    paper_model,
                    doc.project(),
                    reuse,
                    doc.rev,
                    current_page,
                    svgs,
                ))
            });
            let Some((layout_key, paper_model, project, reuse, rev, current_page, svgs)) = job
            else {
                return;
            };
            let result = cx
                .background_executor()
                .spawn(async move {
                    let markup = super::markup_cached(&paper_model, &project, &svgs)?;
                    let laid = lay_out(markup, today, scale, reuse, current_page, &watch)?;
                    Some((paper_model, laid))
                })
                .await;
            let Some((paper_model, laid)) = result else {
                return;
            };
            entity.update(cx, |this, cx| {
                let margins = aesthetic_margins(&paper_model);
                let cached = CachedLayout::from_laid(&laid, margins);
                this.paper.layout_cache.insert(layout_key, cached);
                let layout = Layout {
                    doc: doc_id,
                    paper,
                    rev,
                    scale,
                    pages: laid.pages,
                    marks: laid.marks,
                    margins,
                    error: laid.error,
                };
                this.paper_laid_out(layout, cx);
                this.cache_layout_images(scale_bits, cx);
            });
        });
        self.paper.pending = Pending {
            key: Some(key),
            _task: Some(task),
            _wanted: Some(wanted),
        };
    }

    /// Frees the pages and Typst's memoized results once no paper is shown, so only a visible paper holds them; the
    /// paper is laid out again when it comes back.
    pub(crate) fn paper_release_hidden(&mut self, cx: &mut Context<Self>) {
        if self.paper_is_open() {
            return;
        }
        let busy = self.paper.layout.is_some()
            || self.paper.pending.key.is_some()
            || !self.paper.layout_cache.entries.is_empty()
            || !self.paper.image_cache.entries.is_empty();
        self.paper.pending = Pending::default();
        self.paper.drawing = Drawing::default();
        self.paper.settle_rev = None;
        self.paper.layout_cache.clear();
        self.paper.diagram_svgs.clear();
        if !busy {
            return;
        }
        let mut images: Vec<_> = self
            .paper
            .layout
            .take()
            .into_iter()
            .flat_map(|layout| layout.pages)
            .filter_map(|page| page.image)
            .collect();
        for cached in self.paper.image_cache.take_all() {
            if !images.iter().any(|existing| existing.id == cached.id) {
                images.push(cached);
            }
        }
        // Deferred so the window being updated is back among the app's windows, where drop_image finds its atlas.
        cx.defer(move |cx| {
            for image in images {
                cx.drop_image(image, None);
            }
        });
        cx.background_spawn(async { cardinal_paper::forget_layouts() })
            .detach();
    }

    /// Takes a new layout, freeing the pictures of pages that changed.
    fn paper_laid_out(&mut self, layout: Layout, cx: &mut Context<Self>) {
        self.set_paper_layout(layout, true, cx);
    }

    fn set_paper_layout(&mut self, mut layout: Layout, notify: bool, cx: &mut Context<Self>) {
        if layout.margins == (0.0, 0.0) {
            if let Some(paper) = self.doc().and_then(|d| d.paper()) {
                layout.margins = aesthetic_margins(paper);
            }
        }
        if layout.error.is_some() {
            if let Some(old) = self.paper.layout.as_mut() {
                old.error = layout.error;
                if notify {
                    cx.notify();
                }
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
                if !kept.contains(&image.id) && !self.paper.image_cache.contains(image.id) {
                    cx.drop_image(image, None);
                }
            }
        }
        self.paper.layout = Some(layout);
        if notify {
            cx.notify();
        }
    }

    /// Caches the pictures of the shown layout's pages inside the keep window. Runs after the layout is installed so
    /// a picture the layout shows is never mistaken for an evicted one.
    fn cache_layout_images(&mut self, scale_bits: u32, cx: &mut Context<Self>) {
        let current = self.paper_current_page();
        if self.paper_grid() {
            return;
        }
        let images: Vec<_> = self
            .paper
            .layout
            .iter()
            .flat_map(|layout| layout.pages.iter().enumerate())
            .filter(|(index, _)| keeps_picture(*index, current, false))
            .filter_map(|(_, page)| Some((page.hash, page.image.clone()?)))
            .collect();
        for (hash, image) in images {
            self.cache_page_image(hash, scale_bits, image, cx);
        }
    }

    fn cache_page_image(
        &mut self,
        hash: u64,
        scale_bits: u32,
        image: Arc<RenderImage>,
        cx: &mut Context<Self>,
    ) {
        if let Some(pushed_out) = self.paper.image_cache.insert(hash, scale_bits, image) {
            let still_shown = self.paper.layout.as_ref().is_some_and(|layout| {
                layout
                    .pages
                    .iter()
                    .any(|p| p.image.as_ref().is_some_and(|img| img.id == pushed_out.id))
            });
            if !still_shown {
                cx.drop_image(pushed_out, None);
            }
        }
    }

    /// Frees the pictures of pages far from the view and starts drawing, in the background, the nearest page the
    /// view wants that has none yet.
    pub(crate) fn paper_draw_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.paper_current_page();
        let grid = self.paper_grid();
        let Some(doc) = self.doc() else { return };
        let (doc_id, paper) = (doc.id, doc.active_paper.clone());
        let Some(layout) = self
            .paper
            .layout
            .as_mut()
            .filter(|l| l.doc == doc_id && Some(&l.paper) == paper.as_ref())
        else {
            return;
        };
        for (index, page) in layout.pages.iter_mut().enumerate() {
            if keeps_picture(index, current, grid) {
                continue;
            }
            if let Some(image) = page.image.take() {
                if !self.paper.image_cache.contains(image.id) {
                    cx.drop_image(image, Some(window));
                }
            }
        }
        let scale_bits = (layout.scale * 100.0) as u32;
        let index = loop {
            let next = wanted_pages(current, layout.pages.len(), grid)
                .into_iter()
                .find(|i| {
                    layout
                        .pages
                        .get(*i)
                        .is_some_and(|p| p.image.is_none() && !p.failed)
                });
            let Some(index) = next else { return };
            let Some(page) = layout.pages.get_mut(index) else {
                return;
            };
            let Some(image) = self.paper.image_cache.get(page.hash, scale_bits) else {
                break index;
            };
            page.image = Some(image);
            cx.notify();
        };
        let key = (layout.doc, layout.paper.clone(), layout.rev, index);
        if self.paper.drawing.page.as_ref() == Some(&key) {
            return;
        }
        let Some(page) = layout.pages.get(index) else {
            return;
        };
        let (svg, scale) = (page.svg.clone(), layout.scale);
        let drawn = key.clone();
        let task = cx.spawn(async move |this, cx| {
            let image = cx
                .background_executor()
                .spawn(async move { rasterize(&svg, scale) })
                .await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| this.paper_page_drawn(drawn, image, cx));
        });
        self.paper.drawing = Drawing {
            page: Some(key),
            _task: Some(task),
        };
    }

    /// Takes the picture of a page drawn in the background, if the layout it was drawn for is still shown.
    fn paper_page_drawn(
        &mut self,
        key: (u64, ModelId, u64, usize),
        image: Option<Arc<RenderImage>>,
        cx: &mut Context<Self>,
    ) {
        self.paper.drawing = Drawing::default();
        let (doc, paper, rev, index) = key;
        let mut scale_bits = None;
        let page = self
            .paper
            .layout
            .as_mut()
            .filter(|l| l.doc == doc && l.paper == paper && l.rev == rev)
            .and_then(|l| {
                let page = l.pages.get_mut(index)?;
                page.failed = image.is_none();
                page.image = image;
                scale_bits = Some((l.scale * 100.0) as u32);
                Some(())
            });
        if let (Some(_), Some(scale_bits)) = (page, scale_bits) {
            self.cache_layout_images(scale_bits, cx);
        }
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

fn aesthetic_margins(paper: &Paper) -> (f32, f32) {
    const POINTS_PER_MM: f32 = 72.0 / 25.4;
    super::aesthetic_of(paper).map_or((0.0, 0.0), |aesthetic| {
        (
            aesthetic.page.margin_right * POINTS_PER_MM,
            aesthetic.page.margin_bottom * POINTS_PER_MM,
        )
    })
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

#[cfg(test)]
mod tests {
    use super::{keeps_picture, wanted_pages, ImageCache};
    use gpui::RenderImage;
    use std::sync::Arc;

    fn picture() -> Arc<RenderImage> {
        let buffer = image::RgbaImage::new(1, 1);
        Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]))
    }

    #[test]
    fn caching_a_picture_again_hands_back_the_one_it_replaced() {
        let mut cache = ImageCache::default();
        let (old, new) = (picture(), picture());
        assert!(cache.insert(1, 100, old.clone()).is_none());
        assert!(cache.insert(1, 100, old.clone()).is_none());
        let replaced = cache.insert(1, 100, new.clone());
        assert_eq!(replaced.map(|image| image.id), Some(old.id));
        assert!(cache.contains(new.id));
        assert!(!cache.contains(old.id));
    }

    #[test]
    fn the_picture_cache_holds_no_more_than_one_keep_window() {
        let mut cache = ImageCache::default();
        for hash in 0..40 {
            cache.insert(hash, 100, picture());
        }
        assert!(cache.entries.len() <= 2 * super::KEEP_AROUND + 2);
    }

    #[test]
    fn the_view_wants_the_current_page_first_then_its_neighbours_then_the_cover() {
        assert_eq!(wanted_pages(10, 49, false), vec![10, 11, 9, 12, 8, 0]);
    }

    #[test]
    fn wanted_pages_stay_inside_the_paper() {
        assert_eq!(wanted_pages(0, 2, false), vec![0, 1]);
        assert_eq!(wanted_pages(4, 5, false), vec![4, 3, 2, 0]);
        assert!(wanted_pages(0, 0, false).is_empty());
    }

    #[test]
    fn the_grid_wants_every_page() {
        assert_eq!(wanted_pages(3, 5, true), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn pictures_far_from_the_view_are_freed_except_the_cover() {
        assert!(keeps_picture(14, 10, false));
        assert!(!keeps_picture(15, 10, false));
        assert!(!keeps_picture(5, 10, false));
        assert!(keeps_picture(0, 10, false));
        assert!(keeps_picture(40, 0, true));
    }
}
