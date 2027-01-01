//! How the app presents each diagram kind: one row per kind of names, help text, its place in the gallery and
//! its main action. What a kind *means* is in [`cardinal_core::kinds`].
use cardinal_core::shapes::Glyph;
use cardinal_core::{text::fold, DiagramKind, Point, Rect};
use cardinal_i18n::tr;

/// A group of diagram kinds and examples.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Data,
    Uml,
    Architecture,
    /// Screen sketches.
    Screens,
    /// Hierarchies and ideas: org charts, trees and mind maps.
    Structure,
    Process,
    Planning,
    Free,
}

impl Category {
    /// Every category, in the order the chips list them.
    pub const ALL: [Category; 8] = [
        Category::Data,
        Category::Uml,
        Category::Architecture,
        Category::Screens,
        Category::Structure,
        Category::Process,
        Category::Planning,
        Category::Free,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Data => tr!("start.category.data"),
            Category::Uml => tr!("start.category.uml"),
            Category::Architecture => tr!("start.category.architecture"),
            Category::Screens => tr!("start.category.screens"),
            Category::Structure => tr!("start.category.structure"),
            Category::Process => tr!("start.category.process"),
            Category::Planning => tr!("start.category.planning"),
            Category::Free => tr!("start.category.free"),
        }
    }
}

/// The main action of a kind, run by Ctrl+Enter and shown in the title bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Primary {
    /// Reviews the conversion of a conceptual model into a logical one.
    ToLogical,
    /// Shows or hides the SQL panel.
    Sql,
}

pub struct KindUi {
    /// Short tag on tabs and the model bar.
    pub chip: fn() -> &'static str,
    /// Line under the kind's name in the gallery telling what it is for.
    pub detail: fn() -> &'static str,
    pub category: Category,
    /// Title of the empty state shown while the diagram has no elements.
    pub empty_title: fn() -> &'static str,
    pub primary: Option<Primary>,
    pub services: Services,
}

/// How a kind uses the bundled service icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Services {
    /// Not offered.
    None,
    /// The icons drawer places bare icons.
    Icons,
    /// Icons place the shape that plays the service's role, and every service shape can be bound to a service.
    Shapes,
}

/// The [`KindUi`] of `kind`.
pub fn ui(kind: DiagramKind) -> KindUi {
    use Category as C;
    use DiagramKind as K;
    let row = |chip, detail, category, empty_title| KindUi {
        chip,
        detail,
        category,
        empty_title,
        primary: None,
        services: Services::None,
    };
    match kind {
        K::Conceptual => KindUi {
            primary: Some(Primary::ToLogical),
            ..row(
                || tr!("shell.chip.conceptual"),
                || tr!("start.detail.conceptual"),
                C::Data,
                || tr!("canvas.empty_title.conceptual"),
            )
        },
        K::Logical => KindUi {
            primary: Some(Primary::Sql),
            ..row(
                || tr!("shell.chip.logical"),
                || tr!("start.detail.logical"),
                C::Data,
                || tr!("canvas.empty_title.logical"),
            )
        },
        K::Document => row(
            || tr!("shell.chip.document"),
            || tr!("start.detail.document"),
            C::Data,
            || tr!("canvas.empty_title.document"),
        ),
        K::Flowchart => row(
            || tr!("shell.chip.flowchart"),
            || tr!("start.detail.flowchart"),
            C::Process,
            || tr!("canvas.empty_title.flowchart"),
        ),
        K::Activity => row(
            || tr!("shell.chip.activity"),
            || tr!("start.detail.activity"),
            C::Process,
            || tr!("canvas.empty_title.activity"),
        ),
        K::Wbs => row(
            || tr!("shell.chip.wbs"),
            || tr!("start.detail.wbs"),
            C::Planning,
            || tr!("canvas.empty_title.wbs"),
        ),
        K::Free => KindUi {
            services: Services::Icons,
            ..row(
                || tr!("shell.chip.free"),
                || tr!("start.detail.free"),
                C::Free,
                || tr!("canvas.empty_title.free"),
            )
        },
        K::Excalidraw => row(
            || tr!("shell.chip.excalidraw"),
            || tr!("start.detail.excalidraw"),
            C::Free,
            || tr!("canvas.empty_title.excalidraw"),
        ),
        K::SystemDesign => KindUi {
            services: Services::Shapes,
            ..row(
                || tr!("shell.chip.system_design"),
                || tr!("start.detail.system_design"),
                C::Architecture,
                || tr!("canvas.empty_title.system_design"),
            )
        },
        K::Wireframe => row(
            || tr!("shell.chip.wireframe"),
            || tr!("start.detail.wireframe"),
            C::Screens,
            || tr!("canvas.empty_title.wireframe"),
        ),
        K::OrgChart => row(
            || tr!("shell.chip.org_chart"),
            || tr!("start.detail.org_chart"),
            C::Structure,
            || tr!("canvas.empty_title.org_chart"),
        ),
        K::Tree => row(
            || tr!("shell.chip.tree"),
            || tr!("start.detail.tree"),
            C::Structure,
            || tr!("canvas.empty_title.tree"),
        ),
        K::MindMap => row(
            || tr!("shell.chip.mind_map"),
            || tr!("start.detail.mind_map"),
            C::Structure,
            || tr!("canvas.empty_title.mind_map"),
        ),
        K::Network => row(
            || tr!("shell.chip.network"),
            || tr!("start.detail.network"),
            C::Architecture,
            || tr!("canvas.empty_title.network"),
        ),
        K::C4 => row(
            || tr!("shell.chip.c4"),
            || tr!("start.detail.c4"),
            C::Architecture,
            || tr!("canvas.empty_title.c4"),
        ),
        K::Dfd => row(
            || tr!("shell.chip.dfd"),
            || tr!("start.detail.dfd"),
            C::Process,
            || tr!("canvas.empty_title.dfd"),
        ),
        K::EventStorming => row(
            || tr!("shell.chip.event_storming"),
            || tr!("start.detail.event_storming"),
            C::Process,
            || tr!("canvas.empty_title.event_storming"),
        ),
        K::Bpmn => row(
            || tr!("shell.chip.bpmn"),
            || tr!("start.detail.bpmn"),
            C::Process,
            || tr!("canvas.empty_title.bpmn"),
        ),
        K::Class => row(
            || tr!("shell.chip.class"),
            || tr!("start.detail.class"),
            C::Uml,
            || tr!("canvas.empty_title.class"),
        ),
        K::UseCase => row(
            || tr!("shell.chip.use_case"),
            || tr!("start.detail.use_case"),
            C::Uml,
            || tr!("canvas.empty_title.use_case"),
        ),
        K::Sequence => row(
            || tr!("shell.chip.sequence"),
            || tr!("start.detail.sequence"),
            C::Uml,
            || tr!("canvas.empty_title.sequence"),
        ),
        K::State => row(
            || tr!("shell.chip.state"),
            || tr!("start.detail.state"),
            C::Uml,
            || tr!("canvas.empty_title.state"),
        ),
    }
}

/// The short code of what the editor shows for `doc`, for its tab: the paper or presentation code, else the model
/// kind's.
pub fn open_chip(doc: &crate::doc::Document) -> &'static str {
    if doc.active_paper.is_some() {
        return tr!("shell.chip.paper");
    }
    if doc.active_presentation.is_some() {
        return tr!("shell.chip.presentation");
    }
    (ui(doc.diagram.kind).chip)()
}

impl Category {
    /// Number of blank kinds in the category.
    pub fn kind_count(self) -> usize {
        kinds(Some(self)).count()
    }

    /// Number of examples in the category.
    pub fn example_count(self) -> usize {
        examples(Some(self)).count()
    }
}

/// The diagram kinds shown for `filter`, in menu order; every kind when `filter` is `None`.
pub fn kinds(filter: Option<Category>) -> impl Iterator<Item = DiagramKind> {
    DiagramKind::ALL
        .into_iter()
        .filter(move |k| filter.is_none_or(|c| ui(*k).category == c))
}

/// The examples shown for `filter`, in start screen order; every example when `filter` is `None`.
pub fn examples(filter: Option<Category>) -> impl Iterator<Item = crate::templates::Template> {
    crate::templates::Template::ALL
        .into_iter()
        .filter(move |s| filter.is_none_or(|c| ui(s.kind).category == c))
}

/// Whether `query` appears in any of `haystacks`, ignoring case and accents. An empty query matches everything.
pub fn matches(query: &str, haystacks: &[&str]) -> bool {
    let query = fold(query.trim());
    query.is_empty() || haystacks.iter().any(|h| fold(h).contains(&query))
}

/// The kinds whose name or description match `query`, in menu order.
pub fn kinds_matching(query: &str) -> Vec<DiagramKind> {
    kinds(None)
        .filter(|k| matches(query, &[k.label(), (ui(*k).detail)()]))
        .collect()
}

/// The examples whose name, description or kind match `query`, in start screen order.
pub fn examples_matching(query: &str) -> Vec<crate::templates::Template> {
    examples(None)
        .filter(|t| matches(query, &[t.label(), t.detail(), t.kind.label()]))
        .collect()
}

/// The name of a document template's subject, as its frontmatter `category` gives it.
pub fn document_category(category: &str) -> Option<&'static str> {
    Some(match category {
        "architecture" => tr!("start.doc_category.architecture"),
        "database" => tr!("start.doc_category.database"),
        "decisions" => tr!("start.doc_category.decisions"),
        "operations" => tr!("start.doc_category.operations"),
        "presentations" => tr!("start.doc_category.presentations"),
        _ => return None,
    })
}

/// A small drawing of what a new diagram of each kind looks like, for the start screens.
/// Width and height of the box the sketches are drawn in, scaled to fit the card.
pub const SKETCH_W: f32 = 120.0;
pub const SKETCH_H: f32 = 70.0;

/// One stroke of a template sketch.
pub enum Mark {
    Shape(Glyph, Rect),
    Line(Vec<Point>),
    Dashed(Vec<Point>),
}

fn shape(glyph: Glyph, x: f32, y: f32, w: f32, h: f32) -> Mark {
    Mark::Shape(glyph, Rect::new(x, y, w, h))
}

fn line(pts: &[(f32, f32)]) -> Mark {
    Mark::Line(pts.iter().map(|&(x, y)| Point::new(x, y)).collect())
}

fn dashed(pts: &[(f32, f32)]) -> Mark {
    Mark::Dashed(pts.iter().map(|&(x, y)| Point::new(x, y)).collect())
}

/// A tiny drawing of what a new diagram of `kind` typically looks like.
pub fn sketch(kind: DiagramKind) -> Vec<Mark> {
    use Glyph::*;
    match kind {
        DiagramKind::Conceptual => vec![
            shape(Rect, 4.0, 24.0, 34.0, 22.0),
            shape(Diamond, 44.0, 20.0, 32.0, 30.0),
            shape(Rect, 82.0, 24.0, 34.0, 22.0),
            line(&[(38.0, 35.0), (44.0, 35.0)]),
            line(&[(76.0, 35.0), (82.0, 35.0)]),
            shape(Ellipse, 12.0, 4.0, 18.0, 10.0),
            line(&[(21.0, 14.0), (21.0, 24.0)]),
        ],
        DiagramKind::Logical => vec![
            shape(Rect, 8.0, 8.0, 40.0, 54.0),
            line(&[(8.0, 20.0), (48.0, 20.0)]),
            shape(Rect, 72.0, 8.0, 40.0, 40.0),
            line(&[(72.0, 20.0), (112.0, 20.0)]),
            line(&[(48.0, 32.0), (72.0, 32.0)]),
        ],
        DiagramKind::Document => vec![
            shape(Rect, 6.0, 6.0, 46.0, 58.0),
            line(&[(6.0, 16.0), (52.0, 16.0)]),
            line(&[(12.0, 26.0), (40.0, 26.0)]),
            line(&[(18.0, 36.0), (46.0, 36.0)]),
            line(&[(18.0, 46.0), (46.0, 46.0)]),
            line(&[(12.0, 36.0), (12.0, 52.0)]),
            shape(Rect, 74.0, 14.0, 40.0, 34.0),
            line(&[(74.0, 24.0), (114.0, 24.0)]),
            dashed(&[(52.0, 26.0), (74.0, 30.0)]),
        ],
        DiagramKind::Flowchart => vec![
            shape(Stadium, 44.0, 2.0, 32.0, 12.0),
            shape(Rect, 42.0, 22.0, 36.0, 14.0),
            shape(Diamond, 46.0, 42.0, 28.0, 22.0),
            shape(Rect, 92.0, 46.0, 24.0, 14.0),
            line(&[(60.0, 14.0), (60.0, 22.0)]),
            line(&[(60.0, 36.0), (60.0, 42.0)]),
            line(&[(74.0, 53.0), (92.0, 53.0)]),
        ],
        DiagramKind::Activity => vec![
            shape(Dot, 6.0, 30.0, 10.0, 10.0),
            shape(Rounded, 26.0, 24.0, 30.0, 22.0),
            shape(Bar, 64.0, 16.0, 4.0, 38.0),
            shape(Rounded, 78.0, 10.0, 28.0, 16.0),
            shape(Rounded, 78.0, 44.0, 28.0, 16.0),
            line(&[(16.0, 35.0), (26.0, 35.0)]),
            line(&[(56.0, 35.0), (64.0, 35.0)]),
            line(&[(68.0, 18.0), (78.0, 18.0)]),
            line(&[(68.0, 52.0), (78.0, 52.0)]),
        ],
        DiagramKind::Wbs => vec![
            shape(Rect, 44.0, 4.0, 32.0, 14.0),
            shape(Rect, 6.0, 48.0, 30.0, 14.0),
            shape(Rect, 45.0, 48.0, 30.0, 14.0),
            shape(Rect, 84.0, 48.0, 30.0, 14.0),
            line(&[(60.0, 18.0), (60.0, 48.0)]),
            line(&[(21.0, 48.0), (21.0, 33.0), (99.0, 33.0), (99.0, 48.0)]),
        ],
        DiagramKind::Free => vec![
            shape(Ellipse, 12.0, 14.0, 30.0, 30.0),
            shape(Rounded, 58.0, 12.0, 46.0, 28.0),
            shape(Note, 70.0, 46.0, 30.0, 20.0),
            line(&[(42.0, 29.0), (58.0, 26.0)]),
        ],
        DiagramKind::Excalidraw => vec![
            shape(Rounded, 6.0, 20.0, 32.0, 24.0),
            shape(Diamond, 46.0, 16.0, 30.0, 32.0),
            shape(Ellipse, 86.0, 20.0, 28.0, 24.0),
            line(&[(38.0, 32.0), (46.0, 32.0)]),
            line(&[(76.0, 32.0), (86.0, 32.0)]),
            line(&[(12.0, 56.0), (24.0, 50.0), (36.0, 58.0), (50.0, 52.0)]),
        ],
        DiagramKind::Bpmn => vec![
            shape(Rect, 2.0, 4.0, 116.0, 62.0),
            shape(Ellipse, 12.0, 26.0, 12.0, 12.0),
            shape(Rounded, 34.0, 22.0, 26.0, 20.0),
            shape(Rounded, 72.0, 22.0, 18.0, 20.0),
            shape(Ellipse, 100.0, 26.0, 12.0, 12.0),
            line(&[(24.0, 32.0), (34.0, 32.0)]),
            line(&[(60.0, 32.0), (72.0, 32.0)]),
            line(&[(90.0, 32.0), (100.0, 32.0)]),
        ],
        DiagramKind::EventStorming => vec![
            shape(Rect, 2.0, 2.0, 116.0, 32.0),
            shape(Rect, 2.0, 38.0, 116.0, 32.0),
            shape(Rect, 8.0, 10.0, 16.0, 16.0),
            shape(Rect, 30.0, 10.0, 16.0, 16.0),
            shape(Rect, 52.0, 10.0, 22.0, 16.0),
            shape(Rect, 80.0, 10.0, 16.0, 16.0),
            shape(Rect, 60.0, 46.0, 16.0, 16.0),
            shape(Rect, 82.0, 46.0, 22.0, 16.0),
        ],
        DiagramKind::Dfd => vec![
            shape(Rect, 4.0, 26.0, 24.0, 18.0),
            shape(Rounded, 44.0, 20.0, 30.0, 30.0),
            shape(Rect, 90.0, 8.0, 28.0, 12.0),
            shape(Rect, 90.0, 50.0, 28.0, 12.0),
            line(&[(28.0, 35.0), (44.0, 35.0)]),
            line(&[(74.0, 28.0), (90.0, 14.0)]),
            line(&[(74.0, 42.0), (90.0, 56.0)]),
        ],
        DiagramKind::C4 => vec![
            shape(Ellipse, 12.0, 6.0, 12.0, 12.0),
            shape(Rounded, 4.0, 16.0, 28.0, 18.0),
            shape(Rect, 42.0, 4.0, 52.0, 62.0),
            shape(Rounded, 48.0, 10.0, 40.0, 18.0),
            shape(Rounded, 48.0, 36.0, 40.0, 18.0),
            shape(Rounded, 100.0, 36.0, 18.0, 18.0),
            line(&[(32.0, 25.0), (48.0, 19.0)]),
            line(&[(68.0, 28.0), (68.0, 36.0)]),
            line(&[(88.0, 45.0), (100.0, 45.0)]),
        ],
        DiagramKind::Network => vec![
            shape(Cloud, 4.0, 4.0, 30.0, 20.0),
            shape(Rect, 46.0, 8.0, 24.0, 12.0),
            shape(Rect, 82.0, 10.0, 34.0, 8.0),
            shape(Rounded, 40.0, 32.0, 78.0, 34.0),
            shape(Rect, 50.0, 40.0, 14.0, 20.0),
            shape(Rect, 72.0, 40.0, 14.0, 20.0),
            shape(Rect, 94.0, 40.0, 14.0, 20.0),
            line(&[(34.0, 14.0), (46.0, 14.0)]),
            line(&[(70.0, 14.0), (82.0, 14.0)]),
            line(&[(99.0, 18.0), (99.0, 32.0)]),
        ],
        DiagramKind::MindMap => vec![
            shape(Ellipse, 42.0, 26.0, 36.0, 18.0),
            shape(Rounded, 92.0, 8.0, 26.0, 11.0),
            shape(Rounded, 92.0, 30.0, 26.0, 11.0),
            shape(Rounded, 92.0, 52.0, 26.0, 11.0),
            shape(Rounded, 2.0, 14.0, 26.0, 11.0),
            shape(Rounded, 2.0, 44.0, 26.0, 11.0),
            line(&[(78.0, 35.0), (85.0, 35.0), (85.0, 13.0), (92.0, 13.0)]),
            line(&[(78.0, 35.0), (92.0, 35.0)]),
            line(&[(78.0, 35.0), (85.0, 35.0), (85.0, 57.0), (92.0, 57.0)]),
            line(&[(42.0, 35.0), (35.0, 35.0), (35.0, 19.0), (28.0, 19.0)]),
            line(&[(42.0, 35.0), (35.0, 35.0), (35.0, 49.0), (28.0, 49.0)]),
        ],
        DiagramKind::Tree => vec![
            shape(Diamond, 4.0, 22.0, 34.0, 24.0),
            shape(Diamond, 52.0, 6.0, 30.0, 20.0),
            shape(Rounded, 52.0, 44.0, 30.0, 16.0),
            shape(Rounded, 94.0, 2.0, 24.0, 12.0),
            shape(Rounded, 94.0, 20.0, 24.0, 12.0),
            line(&[(38.0, 34.0), (52.0, 16.0)]),
            line(&[(38.0, 34.0), (52.0, 52.0)]),
            line(&[(82.0, 16.0), (94.0, 8.0)]),
            line(&[(82.0, 16.0), (94.0, 26.0)]),
        ],
        DiagramKind::OrgChart => vec![
            shape(Person, 4.0, 26.0, 34.0, 16.0),
            shape(Person, 52.0, 6.0, 34.0, 14.0),
            shape(Person, 52.0, 28.0, 34.0, 14.0),
            shape(Person, 52.0, 50.0, 34.0, 14.0),
            shape(Person, 94.0, 50.0, 24.0, 14.0),
            line(&[(38.0, 34.0), (45.0, 34.0), (45.0, 13.0), (52.0, 13.0)]),
            line(&[(45.0, 34.0), (52.0, 35.0)]),
            line(&[(45.0, 34.0), (45.0, 57.0), (52.0, 57.0)]),
            line(&[(86.0, 57.0), (94.0, 57.0)]),
        ],
        DiagramKind::Wireframe => vec![
            shape(Rounded, 4.0, 4.0, 70.0, 62.0),
            line(&[(4.0, 14.0), (74.0, 14.0)]),
            shape(Rounded, 12.0, 22.0, 54.0, 9.0),
            shape(Rounded, 12.0, 36.0, 54.0, 9.0),
            shape(Rounded, 40.0, 52.0, 26.0, 9.0),
            shape(Rounded, 84.0, 4.0, 32.0, 62.0),
            line(&[(84.0, 20.0), (116.0, 20.0)]),
            line(&[(84.0, 30.0), (116.0, 30.0)]),
            line(&[(84.0, 40.0), (116.0, 40.0)]),
            line(&[(100.0, 20.0), (100.0, 40.0)]),
        ],
        DiagramKind::SystemDesign => vec![
            shape(Rounded, 4.0, 24.0, 28.0, 22.0),
            shape(Rounded, 46.0, 24.0, 28.0, 22.0),
            shape(Cylinder, 90.0, 6.0, 24.0, 24.0),
            shape(Rounded, 88.0, 42.0, 28.0, 20.0),
            line(&[(32.0, 35.0), (46.0, 35.0)]),
            line(&[(74.0, 30.0), (90.0, 20.0)]),
            line(&[(74.0, 40.0), (88.0, 50.0)]),
        ],
        DiagramKind::Class => vec![
            shape(Rect, 40.0, 2.0, 40.0, 28.0),
            line(&[(40.0, 11.0), (80.0, 11.0)]),
            line(&[(40.0, 20.0), (80.0, 20.0)]),
            shape(Rect, 8.0, 46.0, 36.0, 22.0),
            shape(Rect, 76.0, 46.0, 36.0, 22.0),
            shape(Triangle, 55.0, 30.0, 10.0, 7.0),
            line(&[(60.0, 37.0), (60.0, 40.0)]),
            line(&[(26.0, 46.0), (26.0, 40.0), (94.0, 40.0), (94.0, 46.0)]),
        ],
        DiagramKind::UseCase => vec![
            shape(Actor, 4.0, 18.0, 16.0, 34.0),
            shape(Rect, 34.0, 4.0, 82.0, 62.0),
            shape(Ellipse, 48.0, 12.0, 52.0, 18.0),
            shape(Ellipse, 48.0, 40.0, 52.0, 18.0),
            line(&[(20.0, 30.0), (48.0, 21.0)]),
            dashed(&[(74.0, 30.0), (74.0, 40.0)]),
        ],
        DiagramKind::Sequence => vec![
            shape(Rect, 10.0, 4.0, 34.0, 12.0),
            shape(Rect, 76.0, 4.0, 34.0, 12.0),
            dashed(&[(27.0, 16.0), (27.0, 68.0)]),
            dashed(&[(93.0, 16.0), (93.0, 68.0)]),
            line(&[(27.0, 30.0), (93.0, 30.0)]),
            line(&[(88.0, 27.0), (93.0, 30.0), (88.0, 33.0)]),
            dashed(&[(27.0, 50.0), (93.0, 50.0)]),
            line(&[(32.0, 47.0), (27.0, 50.0), (32.0, 53.0)]),
        ],
        DiagramKind::State => vec![
            shape(Dot, 4.0, 30.0, 10.0, 10.0),
            shape(Rounded, 24.0, 24.0, 32.0, 22.0),
            shape(Rounded, 70.0, 24.0, 32.0, 22.0),
            shape(Bullseye, 108.0, 30.0, 10.0, 10.0),
            line(&[(14.0, 35.0), (24.0, 35.0)]),
            line(&[(56.0, 35.0), (70.0, 35.0)]),
            line(&[(102.0, 35.0), (108.0, 35.0)]),
            line(&[(40.0, 24.0), (40.0, 12.0), (86.0, 12.0), (86.0, 24.0)]),
        ],
    }
}

/// The box the strokes of `marks` cover; the whole sketch box when there are none.
pub fn sketch_extent(marks: &[Mark]) -> Rect {
    let mut corners = marks.iter().flat_map(|mark| match mark {
        Mark::Shape(_, rect) => vec![
            Point::new(rect.x, rect.y),
            Point::new(rect.right(), rect.bottom()),
        ],
        Mark::Line(points) | Mark::Dashed(points) => points.clone(),
    });
    let Some(first) = corners.next() else {
        return Rect::new(0.0, 0.0, SKETCH_W, SKETCH_H);
    };
    let (min, max) = corners.fold((first, first), |(min, max), at| {
        (
            Point::new(min.x.min(at.x), min.y.min(at.y)),
            Point::new(max.x.max(at.x), max.y.max(at.y)),
        )
    });
    Rect::new(min.x, min.y, max.x - min.x, max.y - min.y)
}

#[cfg(test)]
mod tests {
    use super::open_chip;
    use crate::doc::Document;
    use cardinal_core::paper::Paper;
    use cardinal_core::presentation::Presentation;
    use cardinal_core::project::ModelId;
    use cardinal_core::{Diagram, DiagramKind};
    use cardinal_i18n::tr;

    #[test]
    fn the_tab_code_follows_the_open_paper_or_presentation() {
        let mut doc = Document::new(1, Diagram::new(DiagramKind::Conceptual, "d"));
        assert_eq!(open_chip(&doc), tr!("shell.chip.conceptual"));
        doc.add_paper(Paper::new(ModelId::default(), "doc"));
        assert_eq!(open_chip(&doc), tr!("shell.chip.paper"));
        doc.add_presentation(Presentation::new(ModelId::default(), "p"));
        assert_eq!(open_chip(&doc), tr!("shell.chip.presentation"));
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    #[test]
    fn every_kind_and_example_is_in_exactly_one_category() {
        let kinds: usize = Category::ALL.iter().map(|c| c.kind_count()).sum();
        let examples: usize = Category::ALL.iter().map(|c| c.example_count()).sum();
        assert_eq!(kinds, DiagramKind::ALL.len());
        assert_eq!(examples, crate::templates::Template::ALL.len());
    }

    #[test]
    fn search_ignores_case_and_accents() {
        assert!(matches("  ÇÃo ", &["Ligação"]));
        assert!(matches("", &["anything"]));
        assert!(!matches("kafka", &["Flowchart", "Steps and paths"]));
    }

    #[test]
    fn searching_finds_kinds_and_examples_by_name() {
        assert!(kinds_matching(DiagramKind::Flowchart.label()).contains(&DiagramKind::Flowchart));
        assert!(kinds_matching("zzzz").is_empty());
        assert_eq!(
            examples_matching("").len(),
            crate::templates::Template::ALL.len()
        );
    }

    #[test]
    fn sketches_stay_inside_their_box() {
        for kind in DiagramKind::ALL {
            for mark in sketch(kind) {
                let pts = match mark {
                    Mark::Shape(_, rect) => {
                        vec![
                            Point::new(rect.x, rect.y),
                            Point::new(rect.right(), rect.bottom()),
                        ]
                    }
                    Mark::Line(points) | Mark::Dashed(points) => points,
                };
                for point in pts {
                    assert!(
                        point.x >= 0.0
                            && point.x <= SKETCH_W
                            && point.y >= 0.0
                            && point.y <= SKETCH_H,
                        "{kind:?} {point:?}"
                    );
                }
            }
        }
    }
}
