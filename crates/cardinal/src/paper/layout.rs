//! Laying out the open paper with Typst and rasterizing its pages, off the main thread. A change is laid out as soon
//! as the layout before it is done, so typing never waits for Typst and only the latest revision is laid out next.
//! A state laid out before, such as a template or aesthetic switched back to, is taken from a cache without Typst,
//! and a page whose laid-out content did not change keeps its picture.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use cardinal_core::paper::{BlockId, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_core::Diagram;
use cardinal_paper::{BlockMark, CoverField, CoverGhost, Date, Markup, Pages, Session, TextMap};
use gpui::{AppContext, Context, ImageId, RenderImage, Task, Window};

use super::cover_cache::CoverFile;
use crate::render::picture::free_textures;
use crate::workspace::Workspace;

/// Most device pixels per point a page is drawn at. An A4 page is then 2380 × 3368 pixels, 32 MB, and up to nine
/// pages are kept around the current one.
const MAX_SCALE: f32 = 4.0;
/// The zooms a page is drawn for. Each zoom is drawn at the next step up, so a zoom by the wheel draws the pages
/// again only when it crosses a step.
const DRAWN_ZOOMS: [f32; 8] = [0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0];

/// Device pixels per point the pages are drawn at, for a window scale of `screen` and the editor's `zoom`.
pub(crate) fn raster_scale(screen: f32, zoom: f32) -> f32 {
    let drawn = DRAWN_ZOOMS
        .into_iter()
        .find(|step| zoom <= *step)
        .unwrap_or(zoom);
    (super::ZOOM * drawn * screen).min(MAX_SCALE)
}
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

/// One laid-out page: its size in points, the hash of what it shows and, while it is near the view, its picture.
pub(crate) struct Page {
    pub w: f32,
    pub h: f32,
    hash: u64,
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
    pub scale: f32,
    pub pages: Vec<Page>,
    /// The paper as it was laid out, which an edit drawn ahead of the next layout is measured from.
    pub laid: Option<Arc<Paper>>,
    marks: Vec<BlockMark>,
    /// The cover texts that can be changed in place, and where they are drawn.
    pub covers: Vec<CoverField>,
    /// What is drawn over the cover for the texts it leaves empty.
    pub ghosts: Vec<CoverGhost>,
    /// The laid-out document, which pages are drawn from as they come near the view.
    source: Option<Arc<Pages>>,
    /// Where the paper's text lies on the pages.
    pub text: Arc<TextMap>,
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

    /// Where the text column of page `page` ends on the right, in points from the page's left edge.
    pub fn text_right(&self, page: usize) -> Option<f32> {
        Some(self.pages.get(page)?.w - self.margins.0)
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
    /// Whether the layout of `key` came back, so the next revision may start.
    landed: bool,
    _task: Option<Task<()>>,
    /// Held while this layout is wanted; the background work stops drawing pages once it is dropped.
    _wanted: Option<Arc<()>>,
}

/// The Typst world of the paper last laid out, kept so the next compilation of the same paper is incremental.
#[derive(Default)]
pub(crate) struct Sessions {
    kept: Option<(u64, ModelId, Session)>,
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
    source: Option<Arc<Pages>>,
    marks: Vec<BlockMark>,
    covers: Vec<CoverField>,
    ghosts: Vec<CoverGhost>,
    text: TextMap,
    /// Right and bottom margins of the paper's aesthetic, in points.
    margins: (f32, f32),
    error: Option<String>,
    session: Option<Session>,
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
}

/// Compiled pages, block marks, text map and margins kept for reuse across switches.
#[derive(Clone)]
pub(crate) struct CachedLayout {
    pub pages: Vec<CachedPage>,
    laid: Option<Arc<Paper>>,
    source: Option<Arc<Pages>>,
    text: Arc<TextMap>,
    pub marks: Vec<BlockMark>,
    pub covers: Vec<CoverField>,
    pub ghosts: Vec<CoverGhost>,
    pub margins: (f32, f32),
    pub error: Option<String>,
}

impl CachedLayout {
    fn from_laid(laid: &Laid, text: Arc<TextMap>, paper: Option<Arc<Paper>>) -> Self {
        Self {
            laid: paper,
            pages: laid
                .pages
                .iter()
                .map(|page| CachedPage {
                    w: page.w,
                    h: page.h,
                    hash: page.hash,
                })
                .collect(),
            source: laid.source.clone(),
            text,
            marks: laid.marks.clone(),
            covers: laid.covers.clone(),
            ghosts: laid.ghosts.clone(),
            margins: laid.margins,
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

/// Bounded LRU cache of rasterized page pictures, keyed by `(page_hash, scale_bits)`.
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

/// What [`lay_out`] works from: the paper's project as it is now, with the live diagram, the Typst world of its last
/// layout and the diagram pictures earlier layouts drew.
struct Job {
    project: Project,
    paper: ModelId,
    session: Option<Session>,
    svgs: DiagramSvgCache,
    /// Whether the pages are drawn for the dark theme.
    dark: bool,
}

/// Writes the markup of the job's paper and compiles it, in the job's session when it has one, then draws only the
/// visible page `current` at `scale`, reusing the pictures in `reuse` by the hash of their page. Neighbouring pages
/// are drawn afterwards by `paper_draw_pages`. `None` when the layout stopped being wanted before its compilation
/// began, or the paper is gone.
fn lay_out(
    job: Job,
    today: Date,
    scale: f32,
    reuse: HashMap<u64, Arc<RenderImage>>,
    current: usize,
    wanted: &Weak<()>,
) -> Option<Laid> {
    let paper = job.project.paper(&job.paper)?;
    let markup = super::markup_cached(paper, &job.project, &job.svgs, job.dark)?;
    let margins = aesthetic_margins(paper);
    let still_wanted = || wanted.strong_count() > 0;
    if !still_wanted() {
        return None;
    }
    let mut session = job.session.or_else(|| Session::new(&markup, today).ok());
    // Asked again once the compilation before this one is done: switching papers quickly queued a layout of every
    // paper passed by, each compiled in full while the queue held about 9 MB per switch.
    let compiled = match session.as_mut() {
        Some(session) => session.compile_if(&markup, still_wanted),
        None => cardinal_paper::compile_if(&markup, today, still_wanted),
    }?;
    let pages = match compiled {
        Ok(pages) => pages,
        Err(error) => {
            return Some(Laid {
                pages: Vec::new(),
                source: None,
                marks: Vec::new(),
                covers: Vec::new(),
                ghosts: Vec::new(),
                text: TextMap::default(),
                margins,
                error: Some(error.to_string()),
                session,
            })
        }
    };
    let immediate = current.min(pages.len().saturating_sub(1));
    let drawn = (0..pages.len())
        .take_while(|_| wanted.strong_count() > 0)
        .filter_map(|i| {
            let (w, h) = pages.page_size(i)?;
            let hash = pages.page_hash(i)?;
            let image = reuse.get(&hash).cloned().or_else(|| {
                (i == immediate)
                    .then(|| rasterize(&pages.svg(i)?, scale))
                    .flatten()
            });
            Some(Page {
                w,
                h,
                hash,
                image,
                failed: false,
            })
        })
        .collect();
    Some(Laid {
        pages: drawn,
        marks: pages.block_marks(),
        covers: pages.cover_fields(),
        ghosts: pages.cover_ghosts(),
        text: pages.text_map(),
        source: Some(Arc::new(pages)),
        margins,
        error: None,
        session,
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

/// The pictures of a bundled template's large preview on the start screen, by language and slug.
#[derive(Default)]
pub(crate) struct Covers {
    pub images: HashMap<(String, String), Arc<RenderImage>>,
    /// What the large preview of a template shows.
    pub previews: HashMap<(String, String), Preview>,
    /// The template being drawn, by language and slug.
    drawing: Option<(String, String)>,
    _task: Option<Task<()>>,
    /// The cover of a sample document in each aesthetic, by slug, for the aesthetic picker.
    pub aesthetics: HashMap<String, Arc<RenderImage>>,
    aesthetics_started: bool,
    _aesthetics_task: Option<Task<()>>,
    /// The first page of every bundled template, by language and slug, for the cards of the start screen.
    pub thumbs: HashMap<(String, String), Arc<RenderImage>>,
    /// The language whose thumbnails are drawn or being drawn.
    thumbs_language: Option<String>,
    _thumbs_task: Option<Task<()>>,
}

impl Covers {
    /// Takes the pictures of the last large preview out.
    fn take_preview(&mut self) -> Vec<Arc<RenderImage>> {
        let pages = self.previews.drain().flat_map(|(_, preview)| preview.pages);
        let mut images: Vec<_> = pages.map(|(_, image)| image).collect();
        images.extend(self.images.drain().map(|(_, image)| image));
        images
    }

    /// Takes every picture out.
    fn take_all(&mut self) -> Vec<Arc<RenderImage>> {
        let mut images = self.take_preview();
        images.extend(self.thumbs.drain().map(|(_, image)| image));
        images.extend(self.aesthetics.drain().map(|(_, image)| image));
        images
    }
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
            .chain(covers.thumbs.values().map(|image| &**image))
            .chain(covers.aesthetics.values().map(|image| &**image))
            .chain(previews)
            .map(bytes_of)
            .sum()
    }

    /// Starts laying out the open paper when its revision or the screen's scale changed since the last layout. While
    /// a layout of the same paper is being made the next one waits for it, then lays out the latest revision. A state
    /// laid out before is taken from the layout cache instead of Typst; only its visible page may need drawing.
    pub(crate) fn paper_relayout(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.paper_follow_theme(cx);
        let scale = raster_scale(window.scale_factor(), self.paper.zoom);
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
        let busy = !self.paper.pending.landed
            && self
                .paper
                .pending
                .key
                .as_ref()
                .is_some_and(|k| k.0 == key.0 && k.1 == key.1 && k.3 == key.3);
        if busy {
            return;
        }
        let Some(paper_model) = doc.paper() else {
            return;
        };
        let today = super::today();
        let layout_key = LayoutKey::of(doc, paper_model, today);
        let snapshot = Arc::new(paper_model.clone());
        if let Some(cached) = self.paper.layout_cache.get(&layout_key) {
            self.paper_show_cached(key, cached, scale, cx);
            return;
        }
        let doc_id = key.0;
        let session = match self.paper.sessions.kept.take() {
            Some((kept_doc, kept, session)) if kept_doc == doc_id && kept == paper => Some(session),
            _ => None,
        };
        let Some(project) = self.doc().map(|doc| doc.project()) else {
            return;
        };
        let job = Job {
            project,
            paper: paper.clone(),
            session,
            svgs: self.paper.diagram_svgs.clone(),
            dark: self.paper.dark,
        };
        let dark = self.paper.dark;
        let mut reuse: HashMap<u64, Arc<RenderImage>> = self
            .paper
            .image_cache
            .entries
            .iter()
            .filter(|((_, s), _)| *s == scale_bits)
            .map(|((h, _), image)| (*h, image.clone()))
            .collect();
        if let Some(existing) = self.paper.layout.as_ref().filter(|l| l.scale == scale) {
            for page in &existing.pages {
                if let Some(image) = &page.image {
                    reuse.insert(page.hash, image.clone());
                }
            }
        }
        let current_page = self.paper_current_page();
        let rev = key.2;
        let wanted = Arc::new(());
        let watch = Arc::downgrade(&wanted);
        let task = cx.spawn(async move |this, cx| {
            let laid = cx
                .background_executor()
                .spawn(async move { lay_out(job, today, scale, reuse, current_page, &watch) })
                .await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                // Laid out in the tone the theme had before it flipped; the flip already asked for a new layout.
                if this.paper.dark != dark {
                    return;
                }
                this.paper.pending.landed = true;
                let Some(mut laid) = laid else {
                    cx.notify();
                    return;
                };
                if let Some(session) = laid.session.take() {
                    this.paper.sessions.kept = Some((doc_id, paper.clone(), session));
                }
                let text = Arc::new(std::mem::take(&mut laid.text));
                let cached = CachedLayout::from_laid(&laid, text.clone(), Some(snapshot.clone()));
                this.paper.layout_cache.insert(layout_key, cached);
                let layout = Layout {
                    doc: doc_id,
                    paper,
                    rev,
                    scale,
                    pages: laid.pages,
                    laid: Some(snapshot),
                    marks: laid.marks,
                    covers: laid.covers,
                    ghosts: laid.ghosts,
                    source: laid.source,
                    text,
                    margins: laid.margins,
                    error: laid.error,
                };
                this.paper_laid_out(layout, cx);
                this.cache_layout_images(scale_bits, cx);
            });
        });
        self.paper.pending = Pending {
            key: Some(key),
            landed: false,
            _task: Some(task),
            _wanted: Some(wanted),
        };
    }

    /// Keeps the current revision from being laid out, so a screenshot can catch the page before Typst's layout lands.
    #[cfg(feature = "perf")]
    pub(crate) fn paper_hold_layout(&mut self, window: &Window) {
        let scale = raster_scale(window.scale_factor(), self.paper.zoom);
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.active_paper.clone() else {
            return;
        };
        let key = (doc.id, paper, doc.rev, (scale * 100.0) as u32);
        self.paper.pending = Pending {
            key: Some(key),
            landed: false,
            _task: None,
            _wanted: None,
        };
    }

    /// Shows `cached`, a layout of the state revision `key` holds, at once when its visible page already has a
    /// picture, else once that page is drawn in the background.
    fn paper_show_cached(
        &mut self,
        key: (u64, ModelId, u64, u32),
        cached: CachedLayout,
        scale: f32,
        cx: &mut Context<Self>,
    ) {
        let (doc_id, paper, rev, scale_bits) = key.clone();
        let pages = cached.to_pages(&self.paper.image_cache, self.paper.layout.as_ref(), scale);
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
                laid: cached.laid,
                marks: cached.marks,
                covers: cached.covers,
                ghosts: cached.ghosts,
                source: cached.source,
                text: cached.text,
                margins: cached.margins,
                error: cached.error,
            };
            self.set_paper_layout(layout, false, cx);
            self.cache_layout_images(scale_bits, cx);
            return;
        }
        let source = cached.source.clone();
        let task = cx.spawn(async move |this, cx| {
            let drawn = cx
                .background_executor()
                .spawn(async move { rasterize(&source?.svg(current_page)?, scale) })
                .await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                this.paper.pending.landed = true;
                let mut pages =
                    cached.to_pages(&this.paper.image_cache, this.paper.layout.as_ref(), scale);
                if let (Some(slot), Some(image)) = (pages.get_mut(current_page), drawn) {
                    slot.image = Some(image);
                }
                let layout = Layout {
                    doc: doc_id,
                    paper,
                    rev,
                    scale,
                    pages,
                    laid: cached.laid,
                    marks: cached.marks,
                    covers: cached.covers,
                    ghosts: cached.ghosts,
                    source: cached.source,
                    text: cached.text,
                    margins: cached.margins,
                    error: cached.error,
                };
                this.paper_laid_out(layout, cx);
                this.cache_layout_images(scale_bits, cx);
            });
        });
        self.paper.pending = Pending {
            key: Some(key),
            landed: false,
            _task: Some(task),
            _wanted: None,
        };
    }

    /// Once the theme flips between light and dark, forgets the pages, the template covers and the thumbnails drawn
    /// in the other tone, so the open paper and every preview are drawn again in the new one.
    pub(crate) fn paper_follow_theme(&mut self, cx: &mut Context<Self>) {
        let dark = self.tokens().dark;
        if self.paper.dark == dark {
            return;
        }
        self.paper.dark = dark;
        self.paper.pending = Pending::default();
        self.paper.drawing = Drawing::default();
        self.paper.sessions = Sessions::default();
        self.paper.layout_cache.clear();
        // A fresh cache rather than a cleared one: a layout still running keeps the old one and cannot write
        // pictures of the old tone into the new.
        self.paper.diagram_svgs = DiagramSvgCache::default();
        let covers = std::mem::take(&mut self.paper.covers).take_all();
        free_textures(covers, cx);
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
        free_textures(images, cx);
        cx.notify();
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
        self.paper.sessions = Sessions::default();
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
        free_textures(images, cx);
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
                    free_textures([image], cx);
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
                free_textures([pushed_out], cx);
            }
        }
    }

    /// Frees the pictures of pages far from the view and starts drawing, in the background, the nearest page the
    /// view wants that has none yet.
    pub(crate) fn paper_draw_pages(&mut self, cx: &mut Context<Self>) {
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
                    free_textures([image], cx);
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
        let Some(source) = layout.source.clone() else {
            return;
        };
        let scale = layout.scale;
        let drawn = key.clone();
        let task = cx.spawn(async move |this, cx| {
            let image = cx
                .background_executor()
                .spawn(async move { rasterize(&source.svg(index)?, scale) })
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
        self.paper_follow_theme(cx);
        let dark = self.paper.dark;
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
                Some((
                    slug.to_string(),
                    super::markup_on_screen(&paper, &project, dark)?,
                ))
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

    /// Shows the first page of every bundled template in the content language on the cards of the start screen: the
    /// ones kept by an earlier run at once, then the others, drawn one after the other in the background and kept.
    // Each template's layout is forgotten once its page is drawn: keeping them all held 131 MB (see `paper_cover`).
    // The pages themselves take about 0.5 MB each at the cover scale.
    pub(crate) fn paper_thumbs(&mut self, cx: &mut Context<Self>) {
        self.paper_follow_theme(cx);
        let dark = self.paper.dark;
        let language = cardinal_i18n::language().to_string();
        if self.paper.covers.thumbs_language.as_ref() == Some(&language) {
            return;
        }
        self.paper.covers.thumbs_language = Some(language.clone());
        let old = self.paper.covers.thumbs.drain().map(|(_, image)| image);
        free_textures(old, cx);
        let dir = crate::store::cache_dir().map(|dir| dir.join("covers"));
        let task = cx.spawn(async move |this, cx| {
            let today = super::today();
            let (kept, missing) = cx
                .background_executor()
                .spawn({
                    let language = language.clone();
                    async move { kept_thumbs(&language, dark, dir.as_deref()) }
                })
                .await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                let kept = kept
                    .into_iter()
                    .map(|(slug, image)| ((language.clone(), slug), image));
                this.paper.covers.thumbs.extend(kept);
                cx.notify();
            });
            drop(entity);
            for thumb in missing {
                let key = (language.clone(), thumb.slug.clone());
                let drawn = cx
                    .background_executor()
                    .spawn(async move { thumb.draw(today) })
                    .await;
                let Some(image) = drawn else { continue };
                let Some(entity) = this.upgrade() else { return };
                entity.update(cx, |this, cx| {
                    this.paper.covers.thumbs.insert(key, image);
                    cx.notify();
                });
            }
        });
        self.paper.covers._thumbs_task = Some(task);
    }

    /// Draws the cover and the inner pages of bundled template `slug` in the content language, for its large preview
    /// on the start screen, unless they are drawn or being drawn. Only the last template drawn keeps its pictures.
    // Drawing every template when the start screen opened kept the idle heap at 131 MB instead of 19 MB, for previews
    // seen one at a time. One template takes 140-190 ms, inside the 600 ms between the hover and its preview.
    pub(crate) fn paper_cover(&mut self, slug: &str, cx: &mut Context<Self>) {
        self.paper_follow_theme(cx);
        let dark = self.paper.dark;
        if slug == super::BLANK_TEMPLATE {
            return;
        }
        let language = cardinal_i18n::language().to_string();
        let key = (language.clone(), slug.to_string());
        let covers = &self.paper.covers;
        if covers.images.contains_key(&key) || covers.drawing.as_ref() == Some(&key) {
            return;
        }
        let Some(template) = cardinal_paper::builtin_templates(&language)
            .into_iter()
            .filter_map(Result::ok)
            .find(|t| t.slug == slug)
        else {
            return;
        };
        let project = cardinal_core::project::Project::new(template.name.clone());
        let paper = template.paper(ModelId("m1".into()), template.name.clone());
        let Some(markup) = super::markup_on_screen(&paper, &project, dark) else {
            return;
        };
        self.paper.covers.drawing = Some(key.clone());
        let task = cx.spawn(async move |this, cx| {
            let today = super::today();
            let drawn = cx
                .background_executor()
                .spawn(async move {
                    let drawn = draw_cover(&paper, &markup, today);
                    cardinal_paper::forget_layouts();
                    drawn
                })
                .await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                let covers = &mut this.paper.covers;
                covers.drawing = None;
                let Some((image, preview)) = drawn else {
                    return;
                };
                free_textures(covers.take_preview(), cx);
                covers.previews.insert(key.clone(), preview);
                covers.images.insert(key, image);
                cx.notify();
            });
        });
        self.paper.covers._task = Some(task);
    }
}

/// A template card's picture still to be drawn, and where to keep it.
struct MissingThumb {
    slug: String,
    markup: Markup,
    file: Option<CoverFile>,
}

impl MissingThumb {
    fn draw(self, today: Date) -> Option<Arc<RenderImage>> {
        let pages = cardinal_paper::compile(&self.markup, today).ok();
        let image = pages.and_then(|pages| rasterize(&pages.svg(0)?, COVER_SCALE));
        cardinal_paper::forget_layouts();
        let image = image?;
        if let Some(file) = &self.file {
            file.write(&image);
        }
        Some(image)
    }
}

/// The pictures of the bundled templates in `language` kept in `dir`, by slug, and the ones that are not there.
fn kept_thumbs(
    language: &str,
    dark: bool,
    dir: Option<&Path>,
) -> (Vec<(String, Arc<RenderImage>)>, Vec<MissingThumb>) {
    let mut kept = Vec::new();
    let mut missing = Vec::new();
    let templates = cardinal_paper::builtin_templates(language)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|template| template.slug != super::BLANK_TEMPLATE);
    for template in templates {
        let project = Project::new(template.name.clone());
        let paper = template.paper(ModelId("m1".into()), template.name.clone());
        let Some(markup) = super::markup_on_screen(&paper, &project, dark) else {
            continue;
        };
        let slug = template.slug;
        let file =
            dir.map(|dir| CoverFile::new(dir, (language, &slug), dark, &markup, COVER_SCALE));
        match file.as_ref().and_then(CoverFile::read) {
            Some(image) => kept.push((slug, image)),
            None => missing.push(MissingThumb { slug, markup, file }),
        }
    }
    (kept, missing)
}

/// The cover of template `paper` laid out from `markup`, with what its large preview shows beside it.
fn draw_cover(
    paper: &cardinal_core::paper::Paper,
    markup: &Markup,
    today: Date,
) -> Option<(Arc<RenderImage>, Preview)> {
    let pages = cardinal_paper::compile(markup, today).ok()?;
    let marks = pages.block_marks();
    let inner = inner_page(paper, &marks, pages.len());
    let shown = [Some(1), inner]
        .into_iter()
        .flatten()
        .filter(|i| *i < pages.len())
        .filter_map(|i| Some((i, rasterize(&pages.svg(i)?, COVER_SCALE)?)))
        .collect();
    let preview = Preview {
        pages: shown,
        count: pages.len(),
        sections: cardinal_paper::sections(paper, &marks),
    };
    Some((rasterize(&pages.svg(0)?, COVER_SCALE)?, preview))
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
                | BlockKind::Callout { .. }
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
    use super::{keeps_picture, raster_scale, wanted_pages, ImageCache, MAX_SCALE};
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
    fn a_zoomed_page_is_drawn_finer_in_steps_up_to_the_cap() {
        let at_100 = raster_scale(1.0, 1.0);
        assert_eq!(raster_scale(1.0, 1.1), raster_scale(1.0, 1.5));
        assert!(raster_scale(1.0, 2.0) > at_100 * 1.9);
        assert!(raster_scale(1.0, 0.3) < at_100);
        assert_eq!(raster_scale(3.0, 4.0), MAX_SCALE);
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
