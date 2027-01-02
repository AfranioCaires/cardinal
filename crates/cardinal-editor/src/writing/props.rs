//! The paper's properties as both apps change them: the cover's texts typed where the page draws them, the fields
//! of the Properties panel, the part of a diagram a block shows, what a block is called, and where a link leads.

use std::ops::Range;

use cardinal_core::palette::contrast_ratio;
use cardinal_core::paper::{BlockId, BlockKind, Paper};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_core::{Color, Rect};
use cardinal_i18n::tr;
use cardinal_paper::labels::status_label;
use cardinal_paper::{CoverField, CoverKey, Date, Destination};

/// A property of the paper that is typed, in the Properties panel or over the cover.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Name,
    Code,
    Version,
    Date,
    Highlight,
}

impl Field {
    pub const ALL: [Field; 5] = [
        Field::Name,
        Field::Code,
        Field::Version,
        Field::Date,
        Field::Highlight,
    ];

    /// The field cover text `key` is, or `None` for the status, which is picked rather than typed.
    pub fn of_cover(key: CoverKey) -> Option<Field> {
        match key {
            CoverKey::Title => Some(Field::Name),
            CoverKey::Code => Some(Field::Code),
            CoverKey::Version => Some(Field::Version),
            CoverKey::Date => Some(Field::Date),
            CoverKey::Highlight => Some(Field::Highlight),
            CoverKey::Status => None,
        }
    }

    /// What `paper` holds for the field.
    pub fn value(self, paper: &Paper) -> &str {
        let props = &paper.props;
        match self {
            Field::Name => &paper.name,
            Field::Code => &props.code,
            Field::Version => &props.version,
            Field::Date => &props.date,
            Field::Highlight => &props.highlight,
        }
    }

    /// Whether `value` would change `paper`: a paper keeps its name when the new one is empty.
    pub fn changes(self, paper: &Paper, value: &str) -> bool {
        !(self == Field::Name && value.is_empty()) && self.value(paper) != value
    }

    /// Puts `value` in `paper`.
    pub fn set(self, paper: &mut Paper, value: String) {
        let props = &mut paper.props;
        match self {
            Field::Name => paper.name = value,
            Field::Code => props.code = value,
            Field::Version => props.version = value,
            Field::Date => props.date = value,
            Field::Highlight => props.highlight = value,
        }
    }
}

/// What cover text `key` of `paper` shows: the paper's own value, or what the cover prints in its place when it has
/// none (`today` for an empty date).
pub fn cover_text(paper: &Paper, key: CoverKey, today: &str) -> String {
    let props = &paper.props;
    match key {
        CoverKey::Title => paper.name.clone(),
        CoverKey::Code => props.code.clone(),
        CoverKey::Version => props.version.clone(),
        CoverKey::Date if props.date.is_empty() => today.to_string(),
        CoverKey::Date => props.date.clone(),
        CoverKey::Highlight => [&props.highlight, &props.code, &paper.name]
            .iter()
            .map(|text| text.trim())
            .find(|text| !text.is_empty())
            .unwrap_or_default()
            .to_string(),
        CoverKey::Status => status_label(props.status).to_string(),
    }
}

/// What was typed over cover text `key`, as the field keeps it: its words joined by single spaces. `None` when it is
/// what the cover shows already, or when `key` is not typed.
pub fn typed_over(
    paper: &Paper,
    key: CoverKey,
    typed: &str,
    today: &str,
) -> Option<(Field, String)> {
    let field = Field::of_cover(key)?;
    let value = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    (value != cover_text(paper, key, today)).then_some((field, value))
}

/// The stretch of its line, in points, that takes a click on the title: the whole text column (`column`, left and
/// right), short of the cover texts beside it, so a click anywhere on the title's line edits it.
pub fn title_span(title: &CoverField, others: &[CoverField], column: (f32, f32)) -> (f32, f32) {
    let (mut from, mut to) = (column.0.min(title.x), column.1.max(title.x + title.w));
    let beside = others.iter().filter(|other| {
        other.key != CoverKey::Title && other.y < title.y + title.h && title.y < other.y + other.h
    });
    for other in beside {
        if other.x >= title.x + title.w {
            to = to.min(other.x);
        } else if other.x + other.w <= title.x {
            from = from.max(other.x + other.w);
        }
    }
    (from, to)
}

/// The widths the diagram block's Width choices set, in their order.
pub const WIDTHS: [f32; 3] = [0.5, 0.75, 1.0];

/// Which of [`WIDTHS`] `width` is; the whole width for any other.
pub fn width_choice(width: f32) -> usize {
    WIDTHS
        .iter()
        .position(|choice| (choice - width).abs() < 0.01)
        .unwrap_or(WIDTHS.len() - 1)
}

/// The width of [`WIDTHS`] nearest to `fraction` of the text column, as a handle dragged to it leaves the diagram.
pub fn nearest_width(fraction: f32) -> f32 {
    WIDTHS
        .iter()
        .copied()
        .min_by(|a, b| (a - fraction).abs().total_cmp(&(b - fraction).abs()))
        .unwrap_or(1.0)
}

/// Where following a link leads.
#[derive(Clone, Debug, PartialEq)]
pub enum Follow {
    /// A heading or figure of the same paper.
    Block(BlockId),
    /// Another paper of the project.
    Document(ModelId),
    /// Nowhere: the link's byte range in its text, its label and its target as written.
    Broken {
        full: Range<usize>,
        label: String,
        target: String,
    },
}

/// Where the link of block `block` under byte `caret` leads, else the block's first link. `None` when the block has
/// no link.
pub fn follow(
    paper: &Paper,
    project: &Project,
    block: BlockId,
    caret: Option<usize>,
) -> Option<Follow> {
    let text = paper.block(block)?.kind.text()?;
    let links = cardinal_paper::links_of(text);
    let link = links
        .iter()
        .find(|link| caret.is_some_and(|at| link.full.contains(&at)))
        .or(links.first())?;
    Some(
        match cardinal_paper::destination_of(paper, project, &link.target) {
            Some(Destination::Block(target)) => Follow::Block(target),
            Some(Destination::Document(id)) => Follow::Document(id),
            None => Follow::Broken {
                full: link.full.clone(),
                label: text.get(link.label.clone()).unwrap_or_default().to_string(),
                target: link.target.clone(),
            },
        },
    )
}

/// Fewest diagram units a side of a cropped area can have.
const SMALLEST_AREA: f32 = 8.0;
/// The share of the diagram's size an area starts at when the crop is turned to Area.
const STARTING_AREA: f32 = 0.6;

/// The area diagram block `block` starts showing when its crop is turned to Area: the middle of the diagram.
pub fn starting_area(paper: &Paper, project: &Project, block: BlockId) -> DiagramCrop {
    let extent = match paper.block(block).map(|b| &b.kind) {
        Some(BlockKind::Diagram { model, .. }) => project
            .model(model)
            .and_then(|found| found.diagram.extent()),
        _ => None,
    }
    .unwrap_or(Rect::new(0.0, 0.0, 400.0, 300.0));
    let (w, h) = (extent.w * STARTING_AREA, extent.h * STARTING_AREA);
    DiagramCrop::Area(Rect::new(
        extent.x + (extent.w - w) / 2.0,
        extent.y + (extent.h - h) / 2.0,
        w,
        h,
    ))
}

/// The area typed into the crop's x, y, width and height boxes, no side smaller than the least; `None` while a box
/// holds no number.
pub fn typed_area(typed: [&str; 4]) -> Option<Rect> {
    let [x, y, w, h] = typed.map(|text| text.trim().parse::<f32>().ok().filter(|n| n.is_finite()));
    Some(Rect::new(
        x?,
        y?,
        w?.max(SMALLEST_AREA),
        h?.max(SMALLEST_AREA),
    ))
}

/// Longest a block's name gets before it is cut.
const LABEL_CHARS: usize = 48;

/// What block `block` of `paper` is called where comments name it: its first line, a table's first row, a diagram's
/// caption.
pub fn block_label(paper: &Paper, project: &Project, block: BlockId) -> String {
    let cut = |text: &str| -> String {
        let line = text.lines().next().unwrap_or("").trim();
        if line.chars().count() > LABEL_CHARS {
            format!("{}…", line.chars().take(LABEL_CHARS).collect::<String>())
        } else {
            line.to_string()
        }
    };
    let Some(found) = paper.block(block) else {
        return String::new();
    };
    match &found.kind {
        BlockKind::Heading { text, .. } => cut(&text.text),
        BlockKind::Diagram { .. } => paper
            .diagram_caption(project, block)
            .map(|(n, name)| format!("{} {n} — {name}", tr!("paper.diagram")))
            .unwrap_or_else(|| tr!("paper.diagram").to_string()),
        BlockKind::Table { rows } => {
            let first: Vec<&str> = rows
                .first()
                .map(|row| {
                    row.iter()
                        .map(|c| c.text.as_str())
                        .filter(|t| !t.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            cut(&first.join(" · "))
        }
        BlockKind::Image { caption, .. } if caption.is_empty() => tr!("paper.image").to_string(),
        BlockKind::Image { caption, .. } => cut(caption),
        BlockKind::Code { text, .. } => cut(text),
        kind => kind.text().map(cut).unwrap_or_default(),
    }
}

/// The greys the place of an empty cover text is drawn in, the first that reads on the cover's ground being taken:
/// the app's faintest text on light and on dark, and a darker one for a light grey ground.
const GHOST_INKS: [Color; 3] = [
    Color(0x76, 0x76, 0x76, 255),
    Color(0x8A, 0x8A, 0x8A, 255),
    Color(0x5C, 0x5C, 0x5C, 255),
];
/// The inks a place takes with the pointer on it, one for each kind of ground.
const GHOST_INKS_OVER: [Color; 2] = [Color(0x0A, 0x0A, 0x0A, 255), Color(0xED, 0xED, 0xED, 255)];
/// The least contrast a place is drawn with (WCAG AA for text).
const GHOST_CONTRAST: f32 = 4.5;

/// The grey the place of an empty cover text is drawn in on `ground`, and its ink with the pointer on it.
pub fn ghost_inks(ground: Color) -> (Color, Color) {
    let [first, ..] = GHOST_INKS;
    let rest = GHOST_INKS
        .into_iter()
        .find(|ink| contrast_ratio(*ink, ground) >= GHOST_CONTRAST)
        .unwrap_or(first);
    let [dark, light] = GHOST_INKS_OVER;
    let over = if contrast_ratio(dark, ground) >= contrast_ratio(light, ground) {
        dark
    } else {
        light
    };
    (rest, over)
}

/// `date` as the cover's date label shows it when the paper gives none.
pub fn date_label(date: Date) -> String {
    format!("{:02}.{:02}.{}", date.day, date.month, date.year)
}

/// How many of a paper's first text blocks the aesthetic cards draw.
const SAMPLE_BLOCKS: usize = 12;

/// The start of `paper` as every aesthetic draws it in the properties: its cover labels and the first text blocks,
/// without the blocks that read a model.
pub fn aesthetic_sample(paper: &Paper) -> Paper {
    let mut sample = Paper::new(paper.id.clone(), paper.name.clone());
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

/// The name of the built-in aesthetic `slug` in the interface language; the file's own name for any other.
pub fn aesthetic_label<'a>(slug: &str, name: &'a str) -> &'a str {
    match slug {
        "academico" => tr!("paper.aesthetic_name.academico"),
        "caderno-tecnico" => tr!("paper.aesthetic_name.caderno_tecnico"),
        "corporativo" => tr!("paper.aesthetic_name.corporativo"),
        "despojado" => tr!("paper.aesthetic_name.despojado"),
        "dither" => tr!("paper.aesthetic_name.dither"),
        "especime" => tr!("paper.aesthetic_name.especime"),
        "grade-suica" => tr!("paper.aesthetic_name.grade_suica"),
        "memorando" => tr!("paper.aesthetic_name.memorando"),
        _ => name,
    }
}

/// `text` with its link spanning bytes `full` turned back into its words, `label`.
pub fn unlinked(text: &str, full: &Range<usize>, label: &str) -> Option<String> {
    let (before, after) = (text.get(..full.start)?, text.get(full.end..)?);
    Some(format!("{before}{label}{after}"))
}

/// What the choice of a link's target lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkTab {
    Figure,
    Section,
    Document,
}

impl LinkTab {
    pub const ALL: [LinkTab; 3] = [LinkTab::Figure, LinkTab::Section, LinkTab::Document];

    pub fn label(self) -> &'static str {
        match self {
            LinkTab::Figure => tr!("paper.link.figure"),
            LinkTab::Section => tr!("paper.link.section"),
            LinkTab::Document => tr!("paper.link.document"),
        }
    }
}

/// One row of the choice of a link's target.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkOption {
    /// The target as the link writes it, such as `#fig:Vendas`.
    pub target: String,
    pub name: String,
    /// What the row shows after the name: the figure's number, the heading's level, the document's code.
    pub hint: String,
    /// The chip before a figure's row.
    pub tag: Option<&'static str>,
}

/// The targets of tab `tab` that `paper` can link to, whose name holds `query` ignoring case.
pub fn link_options(
    paper: &Paper,
    project: &Project,
    tab: LinkTab,
    query: &str,
) -> Vec<LinkOption> {
    let targets = cardinal_paper::link_targets(paper, project);
    let query = query.trim().to_lowercase();
    let options: Vec<LinkOption> = match tab {
        LinkTab::Figure => targets
            .figures
            .into_iter()
            .map(|figure| LinkOption {
                target: figure.target,
                name: figure.name,
                hint: tr!("paper.props.diagram_n", n = figure.number),
                tag: Some("D"),
            })
            .collect(),
        LinkTab::Section => targets
            .sections
            .into_iter()
            .map(|section| LinkOption {
                target: section.target,
                name: section.title,
                hint: format!("H{}", section.level),
                tag: None,
            })
            .collect(),
        LinkTab::Document => targets
            .documents
            .into_iter()
            .map(|document| LinkOption {
                target: document.target,
                name: document.name,
                hint: document.code,
                tag: None,
            })
            .collect(),
    };
    options
        .into_iter()
        .filter(|option| query.is_empty() || option.name.to_lowercase().contains(&query))
        .collect()
}

/// `text` with bytes `range` replaced by a link to `target` showing `label`.
pub fn linked(text: &str, range: &Range<usize>, label: &str, target: &str) -> Option<String> {
    let (before, after) = (text.get(..range.start)?, text.get(range.end..)?);
    Some(format!("{before}[{label}]({target}){after}"))
}
