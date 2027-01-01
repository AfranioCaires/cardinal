//! The words and choices a paper is laid out with that are not in the paper itself: its look, the labels the layout
//! prints in the content language, and the markup the screen and the printed copy are made from.

use cardinal_core::paper::{Paper, Status};
use cardinal_core::project::Project;
use cardinal_i18n::tr;

use crate::{
    builtin_templates, to_typst_with_cover, Aesthetic, CalloutLabels, DiagramArt, Labels,
    LiveLabels, LookLabels, Markup, Template,
};

/// The look a paper takes when it names none.
pub const DEFAULT_AESTHETIC: &str = "especime";
/// The template a paper added from the project starts from.
pub const BLANK_TEMPLATE: &str = "em-branco";
/// The sheet a document is drawn on in the dark theme: the dark theme's panel, one step below the desk around it.
pub const DARK_SHEET: &str = "#111111";

/// The aesthetic `paper` is drawn in, or the default one when it names none or one that is not bundled.
pub fn aesthetic_of(paper: &Paper) -> Option<Aesthetic> {
    aesthetic_named(&paper.props.aesthetic)
}

/// The bundled aesthetic `slug`, or the default one when `slug` is empty or names none that is bundled.
pub fn aesthetic_named(slug: &str) -> Option<Aesthetic> {
    let named = Some(slug).filter(|slug| !slug.is_empty());
    named
        .and_then(Aesthetic::builtin)
        .and_then(Result::ok)
        .or_else(|| Aesthetic::builtin(DEFAULT_AESTHETIC).and_then(Result::ok))
}

/// The kind of document template `slug` makes, in the content language, or nothing for the blank one and unknown
/// ones.
pub fn template_kind(slug: &str) -> String {
    if slug.is_empty() || slug == BLANK_TEMPLATE {
        return String::new();
    }
    find_template(slug).map(|t| t.kind).unwrap_or_default()
}

/// A paper's status in words.
pub fn status_label(status: Status) -> &'static str {
    match status {
        Status::Draft => tr!("paper.status.draft"),
        Status::Review => tr!("paper.status.review"),
        Status::Approved => tr!("paper.status.approved"),
    }
}

/// The word over a callout of each tone, in the content language.
pub fn callout_labels() -> CalloutLabels {
    CalloutLabels {
        note: tr!("paper.callout.note").into(),
        tip: tr!("paper.callout.tip").into(),
        warning: tr!("paper.callout.warning").into(),
        danger: tr!("paper.callout.danger").into(),
    }
}

/// The words the layout prints that are not in the paper, in the content language.
pub fn labels(paper: &Paper) -> Labels {
    labels_of_kind(template_kind(&paper.props.template), paper.props.status)
}

/// The words the layout prints that are not in the content, for a document of kind `kind` in status `status`.
pub fn labels_of_kind(kind: String, status: Status) -> Labels {
    Labels {
        diagram: tr!("paper.diagram").into(),
        missing_diagram: tr!("paper.missing_diagram").into(),
        empty_diagram: tr!("paper.empty_diagram").into(),
        contents: tr!("paper.contents").into(),
        kind,
        date_pattern: tr!("paper.date_pattern").into(),
        version: tr!("paper.version").into(),
        status: status_label(status).into(),
        callout: callout_labels(),
        look: LookLabels {
            from: tr!("paper.look.from").into(),
            to: tr!("paper.look.to").into(),
            subject: tr!("paper.look.subject").into(),
            date: tr!("paper.look.date").into(),
            code: tr!("paper.look.code").into(),
            author: tr!("paper.look.author").into(),
            control: tr!("paper.look.control").into(),
            state: tr!("paper.look.state").into(),
            summary: tr!("paper.look.summary").into(),
            logo: tr!("paper.look.logo").into(),
            page: tr!("paper.look.page").into(),
            of: tr!("paper.look.of").into(),
        },
        live: LiveLabels {
            dictionary: tr!("paper.live.dictionary").into(),
            ddl: tr!("paper.live.ddl").into(),
            check: tr!("paper.live.check").into(),
            entities: tr!("paper.live.entities").into(),
            decisions: tr!("paper.live.decisions").into(),
            missing_model: tr!("paper.live.missing_model").into(),
            wrong_model: tr!("paper.live.wrong_model").into(),
            no_issues: tr!("paper.live.no_issues").into(),
            column: tr!("paper.live.column").into(),
            data_type: tr!("paper.live.data_type").into(),
            nullability: tr!("paper.live.nullability").into(),
            key: tr!("paper.live.key").into(),
            default: tr!("paper.live.default").into(),
            comment: tr!("paper.live.comment").into(),
            entity: tr!("paper.live.entity").into(),
            description: tr!("paper.live.description").into(),
            columns: tr!("paper.live.columns").into(),
            attributes: tr!("paper.live.attributes").into(),
            severity: tr!("paper.live.severity").into(),
            element: tr!("paper.live.element").into(),
            issue: tr!("paper.live.issue").into(),
            decision: tr!("paper.live.decision").into(),
            summary: tr!("paper.live.summary").into(),
        },
    }
}

/// Whether `paper` opens with a cover page: every paper but one made from the blank template.
pub fn has_cover(paper: &Paper) -> bool {
    paper.props.template != BLANK_TEMPLATE
}

/// The bundled template `slug` in the content language.
pub fn find_template(slug: &str) -> Option<Template> {
    builtin_templates(cardinal_i18n::language())
        .into_iter()
        .filter_map(Result::ok)
        .find(|t| t.slug == slug)
}

/// The Typst markup of `paper` in `project`, with each linked diagram drawn by `svg`: on the dark sheet colour
/// `dark_sheet` when given, on white paper otherwise.
pub fn markup_with(
    paper: &Paper,
    project: &Project,
    dark_sheet: Option<&str>,
    svg: DiagramArt<'_>,
) -> Option<Markup> {
    let aesthetic = aesthetic_of(paper)?;
    let aesthetic = match dark_sheet {
        Some(sheet) => aesthetic.on_dark(sheet),
        None => aesthetic,
    };
    Some(to_typst_with_cover(
        paper,
        project,
        &aesthetic,
        &labels(paper),
        svg,
        has_cover(paper),
    ))
}
