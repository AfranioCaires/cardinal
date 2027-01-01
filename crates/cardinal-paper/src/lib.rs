//! Documents laid out by Typst: [`to_typst`] turns a [`Paper`](cardinal_core::paper::Paper) and an [`Aesthetic`]
//! into Typst markup, and [`compile`] lays it out into pages for the screen ([`Pages::svg`]) and the PDF
//! ([`Pages::pdf`]), so both show the same pages.
//!
//! The Typst world is fully in memory (the bundled fonts, the markup and its images), so it works on wasm. It has
//! no clock: the caller passes today's date.

mod aesthetic;
mod dither;
mod docx;
mod hit;
mod html;
pub mod labels;
mod links;
mod live;
mod markdown_out;
mod markup;
mod raster;
pub mod slides;
mod template;

pub use aesthetic::{Aesthetic, Look};
pub use docx::to_docx;
pub use hit::{Ink, LineEdit, PageRect, TextLine, TextMap};
pub use html::to_html;
pub use links::{
    broken_links, destination_of, link_targets, links_of, BrokenLink, Destination, DocumentTarget,
    FigureTarget, LinkTargets, SectionTarget, TextLink,
};
pub use live::{LiveLabels, DISABLED_RULES_SETTING, SQL_TARGET_SETTING};
pub use markdown_out::{to_markdown, MarkdownText};
pub use markup::{
    to_typst, to_typst_with_cover, CalloutLabels, Labels, LookLabels, Markup, SourceMap,
};
pub use slides::{slides_pptx, slides_typst, DiagramArt};

/// The alternative text of the diagram of `model`, empty when the project no longer has it.
fn alt_of(
    project: &cardinal_core::project::Project,
    model: &cardinal_core::project::ModelId,
) -> String {
    project.model(model).map_or_else(String::new, |found| {
        cardinal_core::describe::alt_text(&found.diagram)
    })
}
pub use template::{
    builtin_template_titles, builtin_templates, builtin_templates_shared, Template,
};

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use cardinal_core::paper::BlockId;
use cardinal_core::Color;
use typst::diag::{FileError, FileResult, SourceDiagnostic};
use typst::foundations::{Bytes, Datetime, Dict, Duration, Label, Selector, Value};
use typst::introspection::{Introspector, MetadataElem};
use typst::layout::{Frame, FrameItem};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook, FontWeight};
use typst::utils::{LazyHash, PicoStr};
use typst::{Library, LibraryExt, World};
use typst_layout::PagedDocument;
use typst_pdf::PdfOptions;
use typst_svg::SvgOptions;

const MAIN_PATH: &str = "/main.typ";

/// The label of the markers [`to_typst`] puts at the start of every block.
pub(crate) const BLOCK_LABEL: &str = "cardinal-block";

/// The labels of the markers the looks put at the two corners of every cover text that can be changed in place:
/// the top left one, carrying the text's [`CoverKey::slug`] and the size of its type, and the bottom right one,
/// carrying the slug.
const FIELD_START_LABEL: &str = "cardinal-field-start";
const FIELD_END_LABEL: &str = "cardinal-field-end";
/// The same two corners of the room kept for a text the paper leaves empty, and of the outline around it, the first
/// marker carrying how the editor draws it.
const GHOST_START_LABEL: &str = "cardinal-ghost-start";
const GHOST_END_LABEL: &str = "cardinal-ghost-end";
const FRAME_START_LABEL: &str = "cardinal-frame-start";
const FRAME_END_LABEL: &str = "cardinal-frame-end";

/// A text of the cover that the reader can change in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CoverKey {
    /// The paper's name.
    Title,
    Code,
    Version,
    Date,
    Status,
    /// The figure the cover leads with.
    Highlight,
}

impl CoverKey {
    pub const ALL: [CoverKey; 6] = [
        CoverKey::Title,
        CoverKey::Code,
        CoverKey::Version,
        CoverKey::Date,
        CoverKey::Status,
        CoverKey::Highlight,
    ];

    /// The name the looks mark the text with.
    pub fn slug(self) -> &'static str {
        match self {
            CoverKey::Title => "title",
            CoverKey::Code => "code",
            CoverKey::Version => "version",
            CoverKey::Date => "date",
            CoverKey::Status => "status",
            CoverKey::Highlight => "highlight",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|key| key.slug() == slug)
    }
}

/// Where a cover text that can be changed in place is drawn: its box in points from the page's top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverField {
    pub key: CoverKey,
    /// The page, counted from 0.
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// The size of the text's type, in points.
    pub size: f32,
}

/// A piece of what the editor draws over the cover where a text the paper leaves empty would go. The page itself, and
/// so the PDF, has nothing there. A text can have several pieces: its place, a name beside it, an outline around both.
#[derive(Clone, Debug, PartialEq)]
pub struct CoverGhost {
    /// The place, in points; a text's baseline is its bottom edge.
    pub field: CoverField,
    pub shape: GhostShape,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GhostShape {
    Text {
        text: String,
        /// The font's typographic family, such as `Ancolia Mono`.
        family: String,
        /// The font's weight, 100 to 900.
        weight: u16,
        /// Extra room after each letter, in points.
        tracking: f32,
        /// The color it is read on.
        ground: Color,
        /// Whether the text goes here, rather than being only named here.
        value: bool,
    },
    Frame {
        color: Color,
        width: f32,
        radius: f32,
    },
}

/// Where a block starts on the laid-out pages, in points from the page's top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockMark {
    pub block: BlockId,
    /// The page, counted from 0.
    pub page: usize,
    pub x: f32,
    pub y: f32,
}

/// The top-level headings of `paper` with the page each starts on, counted from 1, as a table of contents lists
/// them. Headings `marks` does not place are left out.
pub fn sections(paper: &cardinal_core::paper::Paper, marks: &[BlockMark]) -> Vec<(String, usize)> {
    paper
        .blocks
        .iter()
        .filter_map(|block| match &block.kind {
            cardinal_core::paper::BlockKind::Heading { level: 1, text }
                if !text.text.trim().is_empty() =>
            {
                let mark = marks.iter().find(|m| m.block == block.id)?;
                Some((text.without_notes().trim().to_string(), mark.page + 1))
            }
            _ => None,
        })
        .collect()
}

const GEIST_LIGHT: &[u8] = include_bytes!("../fonts/Geist-Light.ttf");
const SERIF: &[u8] = include_bytes!("../fonts/SourceSerif4-Regular.ttf");
const SERIF_ITALIC: &[u8] = include_bytes!("../fonts/SourceSerif4-It.ttf");
const SERIF_SEMIBOLD: &[u8] = include_bytes!("../fonts/SourceSerif4-Semibold.ttf");

/// The fonts documents use that the app's interface does not ship, for drawing typed text in the page's own font
/// before Typst lays it out.
pub const PAGE_ONLY_FONTS: [&[u8]; 4] = [GEIST_LIGHT, SERIF, SERIF_ITALIC, SERIF_SEMIBOLD];

/// The fonts every document can use, by the family names the aesthetics give.
const FONTS: &[&[u8]] = &[
    include_bytes!("../../cardinal/assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../cardinal/assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../../cardinal/assets/fonts/Inter-SemiBold.ttf"),
    GEIST_LIGHT,
    include_bytes!("../fonts/Geist-Regular.ttf"),
    include_bytes!("../fonts/Geist-SemiBold.ttf"),
    include_bytes!("../fonts/AncoliaMono-Regular.ttf"),
    SERIF,
    SERIF_ITALIC,
    SERIF_SEMIBOLD,
];

#[derive(Debug, thiserror::Error)]
pub enum PaperError {
    #[error("invalid file name: {0}")]
    InvalidPath(String),
    #[error("typst: {}", .0.join("; "))]
    Compile(Vec<String>),
    #[error("invalid aesthetic: {0}")]
    Aesthetic(String),
    #[error("invalid template: {0}")]
    Template(String),
}

/// A calendar day, what Typst's `datetime.today()` returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

struct Shared {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}

/// The library and the parsed fonts, built once: parsing the fonts is most of a small document's compile time.
fn shared() -> &'static Shared {
    static SHARED: OnceLock<Shared> = OnceLock::new();
    SHARED.get_or_init(|| {
        let fonts: Vec<Font> = FONTS
            .iter()
            .flat_map(|data| Font::iter(Bytes::new(*data)))
            .collect();
        Shared {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
        }
    })
}

struct MemoryWorld {
    shared: &'static Shared,
    main: FileId,
    source: Source,
    files: HashMap<FileId, Bytes>,
    today: Option<Datetime>,
}

impl MemoryWorld {
    fn new(markup: &Markup, today: Date) -> Result<Self, PaperError> {
        let main = file_id(MAIN_PATH)?;
        let mut files = HashMap::new();
        for (name, data) in &markup.files {
            files.insert(file_id(name)?, Bytes::new(data.clone()));
        }
        Ok(Self {
            shared: shared(),
            main,
            source: Source::new(main, markup.source.clone()),
            files,
            today: Datetime::from_ymd(today.year, today.month, today.day),
        })
    }
}

fn file_id(path: &str) -> Result<FileId, PaperError> {
    let path = format!("/{}", path.trim_start_matches('/'));
    let virtual_path =
        VirtualPath::new(&path).map_err(|_| PaperError::InvalidPath(path.clone()))?;
    Ok(RootedPath::new(VirtualRoot::Project, virtual_path).intern())
}

impl World for MemoryWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.shared.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.shared.book
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main {
            return Ok(self.source.clone());
        }
        Err(FileError::NotFound(id.vpath().get_with_slash().into()))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files
            .get(&id)
            .cloned()
            .ok_or_else(|| FileError::NotFound(id.vpath().get_with_slash().into()))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.shared.fonts.get(index).cloned()
    }

    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        self.today
    }
}

fn messages(errors: impl IntoIterator<Item = SourceDiagnostic>) -> PaperError {
    PaperError::Compile(errors.into_iter().map(|e| e.message.to_string()).collect())
}

/// A laid-out document.
pub struct Pages {
    document: PagedDocument,
    /// The source it was laid out from and where the paper's text sits in it, to trace glyphs back to the text.
    source: Source,
    map: SourceMap,
}

impl Pages {
    /// Where the paper's text lies on the pages, for placing the caret and drawing selections.
    pub fn text_map(&self) -> TextMap {
        TextMap::new(
            self.document.pages().iter().map(|page| &page.frame),
            &self.source,
            &self.map,
        )
    }

    pub fn len(&self) -> usize {
        self.document.pages().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The whole document as PDF bytes.
    pub fn pdf(&self) -> Result<Vec<u8>, PaperError> {
        typst_pdf::pdf(&self.document, &PdfOptions::default()).map_err(messages)
    }

    /// The text of every page in drawing order, one space between runs, for searching the laid-out document.
    pub fn text(&self) -> String {
        fn walk(frame: &Frame, out: &mut String) {
            for (_, item) in frame.items() {
                match item {
                    FrameItem::Text(text) => {
                        out.push_str(&text.text);
                        out.push(' ');
                    }
                    FrameItem::Group(group) => walk(&group.frame, out),
                    _ => {}
                }
            }
        }
        let mut out = String::new();
        for page in self.document.pages() {
            walk(&page.frame, &mut out);
        }
        out
    }

    /// Width and height of page `index`, in points.
    pub fn page_size(&self, index: usize) -> Option<(f32, f32)> {
        let size = self.document.pages().get(index)?.frame.size();
        Some((size.x.to_pt() as f32, size.y.to_pt() as f32))
    }

    /// Where each block starts, in reading order. A block that lays out nothing, such as an empty table, may be
    /// missing.
    pub fn block_marks(&self) -> Vec<BlockMark> {
        let Some(label) = Label::new(PicoStr::intern(BLOCK_LABEL)) else {
            return Vec::new();
        };
        let introspector = self.document.introspector();
        let mut marks: Vec<BlockMark> = introspector
            .query(&Selector::Label(label))
            .iter()
            .filter_map(|content| {
                let Value::Int(id) = content.to_packed::<MetadataElem>()?.value else {
                    return None;
                };
                let position = introspector.position(content.location()?)?;
                Some(BlockMark {
                    block: BlockId(u32::try_from(id).ok()?),
                    page: position.page.get() - 1,
                    x: position.point.x.to_pt() as f32,
                    y: position.point.y.to_pt() as f32,
                })
            })
            .collect();
        marks.sort_by(|a, b| a.page.cmp(&b.page).then(a.y.total_cmp(&b.y)));
        marks
    }

    /// The cover texts that can be changed in place, in reading order, each with the box it is drawn in. A text the
    /// cover shows twice, such as the status of some looks, has a field for each.
    pub fn cover_fields(&self) -> Vec<CoverField> {
        self.marked(FIELD_START_LABEL, FIELD_END_LABEL)
            .into_iter()
            .map(|(field, _)| field)
            .collect()
    }

    /// What the editor draws over the cover where the texts the paper leaves empty would go, outlines first.
    pub fn cover_ghosts(&self) -> Vec<CoverGhost> {
        let frames = self.marked(FRAME_START_LABEL, FRAME_END_LABEL);
        let texts = self.marked(GHOST_START_LABEL, GHOST_END_LABEL);
        let frames = frames
            .into_iter()
            .filter_map(|(field, fields)| Some((field, ghost_frame(&fields)?)));
        let texts = texts
            .into_iter()
            .filter_map(|(field, fields)| Some((field, ghost_text(&fields)?)));
        frames
            .chain(texts)
            .map(|(field, shape)| CoverGhost { field, shape })
            .collect()
    }

    /// The boxes from each marker labelled `start` to the one labelled `end` that follows it, with the values the
    /// first carries.
    fn marked(&self, start: &str, end: &str) -> Vec<(CoverField, Dict)> {
        let introspector = self.document.introspector();
        let corners = |name: &str| {
            let Some(label) = Label::new(PicoStr::intern(name)) else {
                return Vec::new();
            };
            introspector
                .query(&Selector::Label(label))
                .iter()
                .filter_map(|content| {
                    let (slug, fields) = match &content.to_packed::<MetadataElem>()?.value {
                        Value::Str(slug) => (slug.clone(), Dict::new()),
                        Value::Dict(fields) => match fields.get("key") {
                            Ok(Value::Str(slug)) => (slug.clone(), fields.clone()),
                            _ => return None,
                        },
                        _ => return None,
                    };
                    let key = CoverKey::from_slug(slug.as_str())?;
                    let position = introspector.position(content.location()?)?;
                    Some((
                        key,
                        position.page.get() - 1,
                        position.point.x.to_pt() as f32,
                        position.point.y.to_pt() as f32,
                        fields,
                    ))
                })
                .collect::<Vec<_>>()
        };
        corners(start)
            .into_iter()
            .zip(corners(end))
            .filter(|(start, end)| start.0 == end.0 && start.1 == end.1)
            .map(|((key, page, x, y, fields), (_, _, right, bottom, _))| {
                let field = CoverField {
                    key,
                    page,
                    x: x.min(right),
                    y: y.min(bottom),
                    w: (right - x).abs(),
                    h: (bottom - y).abs(),
                    size: float(&fields, "size").unwrap_or_default(),
                };
                (field, fields)
            })
            .collect()
    }

    /// A hash of what page `index` shows, taken from its laid-out frame without drawing it: pages with the same
    /// hash draw the same. Typst keeps the hash of each frame's items, so this costs next to nothing.
    pub fn page_hash(&self, index: usize) -> Option<u64> {
        use std::hash::{Hash, Hasher};
        let page = self.document.pages().get(index)?;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        page.frame.hash(&mut hasher);
        Some(hasher.finish())
    }

    /// Page `index` as an SVG document.
    pub fn svg(&self, index: usize) -> Option<String> {
        let page = self.document.pages().get(index)?;
        Some(typst_svg::svg(page, &SvgOptions::default()))
    }
}

fn float(fields: &Dict, name: &str) -> Option<f32> {
    match fields.get(name) {
        Ok(Value::Float(value)) => Some(*value as f32),
        _ => None,
    }
}

fn color(fields: &Dict, name: &str) -> Option<Color> {
    let Ok(Value::Str(text)) = fields.get(name) else {
        return None;
    };
    let (r, g, b) = aesthetic::hex(text.as_str())?;
    Some(Color(r, g, b, 255))
}

fn ghost_frame(fields: &Dict) -> Option<GhostShape> {
    Some(GhostShape::Frame {
        color: color(fields, "paint")?,
        width: float(fields, "width")?,
        radius: float(fields, "radius")?,
    })
}

fn ghost_text(fields: &Dict) -> Option<GhostShape> {
    let string = |name: &str| match fields.get(name) {
        Ok(Value::Str(text)) => Some(text.to_string()),
        _ => None,
    };
    // Typst gives the family back in lowercase, and the editor asks its text system for the name the font declares.
    let book = &shared().book;
    let family = string("font")?.to_lowercase();
    let family = book
        .select_family(&family)
        .next()
        .and_then(|index| book.info(index))
        .map(|info| info.family.clone())?;
    let weight = fields.get("weight").ok()?.clone().cast::<FontWeight>();
    Some(GhostShape::Text {
        text: string("text")?,
        family,
        weight: weight.ok()?.to_number(),
        tracking: float(fields, "tracking")?,
        ground: color(fields, "ground")?,
        value: matches!(fields.get("value"), Ok(Value::Bool(true))),
    })
}

/// Compilations a memoized Typst result may go unused before it is freed: only what the last compilation used is kept,
/// so typing into a paper stays incremental while other papers' results are freed.
// The memoized results of one 49-page QA paper with twelve diagrams take about 106 MB, and the cache's tables keep the
// capacity of their peak: keeping ten compilations held all five QA papers, 503 MB, and 187 MB after a full eviction.
const EVICT_AFTER: usize = 1;

/// Held while Typst compiles, so compilations run one at a time and the cache peaks at one document's results.
static COMPILING: Mutex<()> = Mutex::new(());

fn compiling() -> MutexGuard<'static, ()> {
    COMPILING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Lays out `markup`, with `today` as the date Typst sees.
pub fn compile(markup: &Markup, today: Date) -> Result<Pages, PaperError> {
    let _compiling = compiling();
    compile_alone(markup, today)
}

/// Lays out `markup` like [`compile`], unless `wanted` says no once the compilations before it are done; `None` then.
pub fn compile_if(
    markup: &Markup,
    today: Date,
    wanted: impl Fn() -> bool,
) -> Option<Result<Pages, PaperError>> {
    let _compiling = compiling();
    wanted().then(|| compile_alone(markup, today))
}

/// Compiles while [`COMPILING`] is held.
fn compile_alone(markup: &Markup, today: Date) -> Result<Pages, PaperError> {
    lay_out(&MemoryWorld::new(markup, today)?, &markup.map)
}

fn lay_out(world: &MemoryWorld, map: &SourceMap) -> Result<Pages, PaperError> {
    let document = typst::compile::<PagedDocument>(world).output;
    typst::comemo::evict(EVICT_AFTER);
    Ok(Pages {
        document: document.map_err(messages)?,
        source: world.source.clone(),
        map: map.clone(),
    })
}

/// A paper being edited, compiled again after every change. It keeps the Typst world between compilations: an edit
/// re-parses only the markup that changed, so the rest keeps its spans and Typst reuses its layout, and files that
/// did not change keep their hash.
pub struct Session {
    world: MemoryWorld,
}

impl Session {
    pub fn new(markup: &Markup, today: Date) -> Result<Self, PaperError> {
        Ok(Self {
            world: MemoryWorld::new(markup, today)?,
        })
    }

    /// Lays out `markup`, a later version of the markup this session started from.
    pub fn compile(&mut self, markup: &Markup) -> Result<Pages, PaperError> {
        let _compiling = compiling();
        self.compile_alone(markup)
    }

    /// Lays out `markup` like [`Session::compile`], unless `wanted` says no once the compilations before it are done;
    /// `None` then.
    pub fn compile_if(
        &mut self,
        markup: &Markup,
        wanted: impl Fn() -> bool,
    ) -> Option<Result<Pages, PaperError>> {
        let _compiling = compiling();
        wanted().then(|| self.compile_alone(markup))
    }

    /// Compiles while [`COMPILING`] is held.
    fn compile_alone(&mut self, markup: &Markup) -> Result<Pages, PaperError> {
        if self.world.source.text() != markup.source {
            self.world.source.replace(&markup.source);
        }
        let mut files = HashMap::with_capacity(markup.files.len());
        for (name, data) in &markup.files {
            let id = file_id(name)?;
            let bytes = match self.world.files.remove(&id) {
                Some(old) if old.as_slice() == data.as_slice() => old,
                _ => Bytes::new(data.clone()),
            };
            files.insert(id, bytes);
        }
        self.world.files = files;
        lay_out(&self.world, &markup.map)
    }
}

/// Frees every memoized Typst result, for when no paper is shown. Waits for a compilation that is running.
pub fn forget_layouts() {
    let _compiling = compiling();
    typst::comemo::evict(0);
}

/// Compiles `markup` to PDF bytes.
pub fn pdf(markup: &Markup, today: Date) -> Result<Vec<u8>, PaperError> {
    compile(markup, today)?.pdf()
}

/// Compiles `markup` and returns one SVG document per page.
pub fn pages(markup: &Markup, today: Date) -> Result<Vec<String>, PaperError> {
    let pages = compile(markup, today)?;
    Ok((0..pages.len()).filter_map(|i| pages.svg(i)).collect())
}
