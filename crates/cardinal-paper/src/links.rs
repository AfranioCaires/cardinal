//! Links inside a paper's text, written as Markdown inline links in the text itself so that the Markdown export keeps
//! them as written:
//!
//! - `[text](#fig:Name)` jumps to the figure of the diagram called `Name`;
//! - `[text](#slug)` jumps to the heading whose slug (as GitHub makes it) is `slug`;
//! - `[text](doc:Name)` names another document of the project.
//!
//! An empty label (`[](#fig:Name)`) reads "Diagram 2" for a figure and the title for a document. A link whose target
//! does not exist is drawn as its label with no link, and [`broken_links`] lists it.

use std::ops::Range;

use cardinal_core::model::RichText;
use cardinal_core::paper::{Block, BlockId, BlockKind, Paper};
use cardinal_core::project::{ModelId, Project};

use crate::Labels;

/// Where a link points, as written.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    Figure(String),
    Heading(String),
    Document(String),
}

/// A link found in a text; the ranges are byte offsets into it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Link {
    pub full: Range<usize>,
    pub label: Range<usize>,
    pub target: Target,
    pub raw: String,
}

/// A link of a paper that points at nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct BrokenLink {
    pub block: BlockId,
    pub label: String,
    /// The target as written, such as `#fig:Vendas`.
    pub target: String,
}

impl Target {
    fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim().replace("%20", " ");
        if let Some(name) = raw.strip_prefix("#fig:") {
            return Some(Self::Figure(name.trim().to_string()));
        }
        if let Some(name) = raw.strip_prefix("doc:") {
            return Some(Self::Document(name.trim().to_string()));
        }
        raw.strip_prefix('#')
            .map(|slug| Self::Heading(slug.to_string()))
    }
}

/// The links of `text`, in order.
pub(crate) fn find(text: &str) -> Vec<Link> {
    let mut links = Vec::new();
    let mut at = 0;
    while let Some(open) = text
        .get(at..)
        .and_then(|rest| rest.find('['))
        .map(|i| at + i)
    {
        at = open + 1;
        let Some(link) = parse(text, open) else {
            continue;
        };
        at = link.full.end;
        links.push(link);
    }
    links
}

fn parse(text: &str, open: usize) -> Option<Link> {
    let rest = text.get(open + 1..)?;
    let close = rest.find(']')?;
    if rest.get(..close)?.contains(['[', '\n']) {
        return None;
    }
    let after = rest.get(close + 1..)?.strip_prefix('(')?;
    let length = after.find(')')?;
    let raw = after.get(..length)?;
    let label_end = open + 1 + close;
    Some(Link {
        full: open..label_end + 2 + length + 1,
        label: open + 1..label_end,
        target: Target::parse(raw)?,
        raw: raw.to_string(),
    })
}

/// `text` with each link replaced by its label.
pub(crate) fn plain_text(text: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for link in find(text) {
        out.push_str(text.get(at..link.full.start).unwrap_or_default());
        out.push_str(text.get(link.label.clone()).unwrap_or_default());
        at = link.full.end;
    }
    out.push_str(text.get(at..).unwrap_or_default());
    out
}

/// The anchor GitHub gives a heading: lower case, spaces as hyphens, other punctuation dropped.
pub(crate) fn slug(text: &str) -> String {
    plain_text(text)
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            c if c.is_whitespace() => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// What a link resolves to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Resolved<'a> {
    Heading { block: BlockId, slug: &'a str },
    Figure { block: BlockId, number: usize },
    Document { name: &'a str },
}

/// The headings, figures and documents a paper's links can name.
pub(crate) struct Index<'a> {
    pub headings: Vec<(BlockId, String)>,
    figures: Vec<(BlockId, usize, &'a str)>,
    papers: &'a [Paper],
}

impl<'a> Index<'a> {
    pub fn new(paper: &Paper, project: &'a Project) -> Self {
        let mut headings: Vec<(BlockId, String)> = Vec::new();
        for block in &paper.blocks {
            let BlockKind::Heading { text, .. } = &block.kind else {
                continue;
            };
            let base = slug(&text.without_notes());
            if base.is_empty() {
                continue;
            }
            let repeats = headings
                .iter()
                .filter(|(_, taken)| same_base(taken, &base))
                .count();
            let unique = match repeats {
                0 => base,
                n => format!("{base}-{n}"),
            };
            headings.push((block.id, unique));
        }
        let figures = paper
            .blocks
            .iter()
            .filter_map(|block| {
                let (number, name) = paper.diagram_caption(project, block.id)?;
                Some((block.id, number, name))
            })
            .collect();
        Self {
            headings,
            figures,
            papers: &project.papers,
        }
    }

    pub fn resolve(&self, target: &Target) -> Option<Resolved<'_>> {
        match target {
            Target::Heading(wanted) => {
                self.headings
                    .iter()
                    .find(|(_, slug)| slug == wanted)
                    .map(|(block, slug)| Resolved::Heading {
                        block: *block,
                        slug,
                    })
            }
            Target::Figure(wanted) => {
                let (block, number, _) = self
                    .figures
                    .iter()
                    .find(|(_, _, name)| same_name(name, wanted))?;
                Some(Resolved::Figure {
                    block: *block,
                    number: *number,
                })
            }
            Target::Document(wanted) => self
                .papers
                .iter()
                .find(|paper| same_name(&paper.name, wanted))
                .map(|paper| Resolved::Document { name: &paper.name }),
        }
    }

    /// The text `piece` shows and what its link resolves to, or `None` for an empty label that stands for nothing.
    pub fn display(
        &self,
        piece: Piece<'_>,
        labels: &Labels,
    ) -> Option<(String, Option<Resolved<'_>>)> {
        match piece {
            Piece::Text(plain) => Some((plain.to_string(), None)),
            Piece::Label(label, link) => Some((label.to_string(), self.resolve(&link.target))),
            Piece::Generated(link) => {
                let resolved = self.resolve(&link.target)?;
                Some((resolved.default_label(labels), Some(resolved)))
            }
        }
    }

    /// The slug of heading `block`.
    pub fn slug_of(&self, block: BlockId) -> Option<&str> {
        self.headings
            .iter()
            .find(|(id, _)| *id == block)
            .map(|(_, slug)| slug.as_str())
    }
}

/// Whether `taken` is `base` or `base` followed by a repeat number.
fn same_base(taken: &str, base: &str) -> bool {
    let Some(rest) = taken.strip_prefix(base) else {
        return false;
    };
    rest.is_empty()
        || rest
            .strip_prefix('-')
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

fn same_name(left: &str, right: &str) -> bool {
    left.trim().to_lowercase() == right.trim().to_lowercase()
}

impl Resolved<'_> {
    /// What an empty label reads.
    pub fn default_label(&self, labels: &Labels) -> String {
        match self {
            Resolved::Heading { slug, .. } => (*slug).to_string(),
            Resolved::Figure { number, .. } => format!("{} {number}", labels.diagram),
            Resolved::Document { name } => (*name).to_string(),
        }
    }
}

/// A stretch of a run: plain text, a link's label, or the text an empty label stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Piece<'t> {
    Text(&'t str),
    Label(&'t str, &'t Link),
    Generated(&'t Link),
}

/// Cuts the run `run`, which starts at byte `start` of the text, at the edges of `links`: the syntax around a
/// label is dropped.
pub(crate) fn pieces<'t>(start: usize, run: &'t str, links: &'t [Link]) -> Vec<Piece<'t>> {
    pieces_at(start, run, links)
        .into_iter()
        .map(|(_, piece)| piece)
        .collect()
}

/// [`pieces`], each with the byte of the text it starts at.
pub(crate) fn pieces_at<'t>(
    start: usize,
    run: &'t str,
    links: &'t [Link],
) -> Vec<(usize, Piece<'t>)> {
    let end = start + run.len();
    let slice = |from: usize, to: usize| {
        run.get(from.checked_sub(start)?..to.checked_sub(start)?)
            .filter(|text| !text.is_empty())
    };
    let mut out = Vec::new();
    let mut cursor = start;
    for link in links
        .iter()
        .filter(|l| l.full.start < end && l.full.end > start)
    {
        if let Some(plain) = slice(cursor, link.full.start.max(cursor)) {
            out.push((cursor, Piece::Text(plain)));
        }
        if link.label.is_empty() && link.full.start >= start {
            out.push((link.full.start, Piece::Generated(link)));
        }
        let (from, to) = (link.label.start.max(start), link.label.end.min(end));
        if let Some(label) = slice(from, to.max(from)) {
            out.push((from, Piece::Label(label, link)));
        }
        cursor = cursor.max(link.full.end.min(end));
    }
    if let Some(rest) = slice(cursor, end) {
        out.push((cursor, Piece::Text(rest)));
    }
    out
}

/// Every styled text of `block`, table cells included.
fn texts(block: &Block) -> Vec<&RichText> {
    match &block.kind {
        BlockKind::Table { rows } => rows.iter().flatten().collect(),
        kind => kind.rich().into_iter().collect(),
    }
}

/// What a link of a paper leads to.
#[derive(Clone, Debug, PartialEq)]
pub enum Destination {
    /// A heading or figure of the same paper.
    Block(BlockId),
    /// Another paper of the project.
    Document(ModelId),
}

/// A link written in a text, by byte ranges of it.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLink {
    pub full: Range<usize>,
    pub label: Range<usize>,
    /// The target as written, such as `#fig:Vendas`.
    pub target: String,
}

/// The links written in `text`, in order.
pub fn links_of(text: &str) -> Vec<TextLink> {
    find(text)
        .into_iter()
        .map(|link| TextLink {
            full: link.full,
            label: link.label,
            target: link.raw,
        })
        .collect()
}

/// Where the link `target` of `paper` leads, or `None` when nothing in the paper or the project answers to it.
pub fn destination_of(paper: &Paper, project: &Project, target: &str) -> Option<Destination> {
    let index = Index::new(paper, project);
    match index.resolve(&Target::parse(target)?)? {
        Resolved::Heading { block, .. } | Resolved::Figure { block, .. } => {
            Some(Destination::Block(block))
        }
        Resolved::Document { name } => project
            .papers
            .iter()
            .find(|other| other.name == name)
            .map(|other| Destination::Document(other.id.clone())),
    }
}

/// What a link of `paper` can point at.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LinkTargets {
    pub figures: Vec<FigureTarget>,
    pub sections: Vec<SectionTarget>,
    pub documents: Vec<DocumentTarget>,
}

/// A diagram of the paper, as its link names it.
#[derive(Clone, Debug, PartialEq)]
pub struct FigureTarget {
    pub name: String,
    pub number: usize,
    /// The link to write: `#fig:` and the name.
    pub target: String,
}

/// A heading of the paper.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionTarget {
    pub title: String,
    pub level: u8,
    /// The link to write: `#` and the heading's slug.
    pub target: String,
}

/// Another paper of the project.
#[derive(Clone, Debug, PartialEq)]
pub struct DocumentTarget {
    pub name: String,
    /// The paper's code, when it has one.
    pub code: String,
    /// The link to write: `doc:` and the name.
    pub target: String,
}

/// The figures, headings and other papers `paper` can link to, in reading order.
pub fn link_targets(paper: &Paper, project: &Project) -> LinkTargets {
    let index = Index::new(paper, project);
    let figures = index
        .figures
        .iter()
        .map(|(_, number, name)| FigureTarget {
            name: (*name).to_string(),
            number: *number,
            target: format!("#fig:{name}"),
        })
        .collect();
    let sections = index
        .headings
        .iter()
        .filter_map(|(id, slug)| {
            let BlockKind::Heading { level, text } = &paper.block(*id)?.kind else {
                return None;
            };
            Some(SectionTarget {
                title: plain_text(&text.without_notes()),
                level: *level,
                target: format!("#{slug}"),
            })
        })
        .collect();
    let documents = project
        .papers
        .iter()
        .filter(|other| other.id != paper.id)
        .map(|other| DocumentTarget {
            name: other.name.clone(),
            code: other.props.code.clone(),
            target: format!("doc:{}", other.name),
        })
        .collect();
    LinkTargets {
        figures,
        sections,
        documents,
    }
}

/// The links of `paper` whose target is not in `project` or in the paper, in reading order.
pub fn broken_links(paper: &Paper, project: &Project) -> Vec<BrokenLink> {
    let index = Index::new(paper, project);
    let mut broken = Vec::new();
    for block in &paper.blocks {
        for text in texts(block) {
            for link in find(&text.text) {
                if index.resolve(&link.target).is_some() {
                    continue;
                }
                broken.push(BrokenLink {
                    block: block.id,
                    label: text.text.get(link.label.clone()).unwrap_or_default().into(),
                    target: link.raw,
                });
            }
        }
    }
    broken
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_found_by_their_target_scheme() {
        let text =
            "a [fig](#fig:Vendas) b [sec](#visao-geral) c [doc](doc:Plano) d [web](https://x.dev)";
        let targets: Vec<Target> = find(text).into_iter().map(|l| l.target).collect();
        assert_eq!(
            targets,
            vec![
                Target::Figure("Vendas".into()),
                Target::Heading("visao-geral".into()),
                Target::Document("Plano".into()),
            ]
        );
    }

    #[test]
    fn a_slug_follows_github() {
        assert_eq!(slug("  Visão Geral: v2.0! "), "visão-geral-v20");
    }

    #[test]
    fn repeated_headings_get_numbered_slugs() {
        let project = Project::new("p");
        let mut paper = Paper::new(cardinal_core::project::ModelId("m1".into()), "doc");
        paper.push(BlockKind::heading(1, "Escopo"));
        paper.push(BlockKind::heading(1, "Escopo"));
        let index = Index::new(&paper, &project);
        let slugs: Vec<&str> = index.headings.iter().map(|(_, s)| s.as_str()).collect();
        assert_eq!(slugs, vec!["escopo", "escopo-1"]);
    }

    #[test]
    fn pieces_drop_the_syntax_around_a_label() {
        let text = "ver [o fluxo](#fluxo) agora";
        let links = find(text);
        assert_eq!(
            pieces(0, text, &links),
            vec![
                Piece::Text("ver "),
                Piece::Label("o fluxo", &links[0]),
                Piece::Text(" agora"),
            ]
        );
    }
}
