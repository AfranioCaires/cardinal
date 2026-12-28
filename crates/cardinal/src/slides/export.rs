//! Writing the open presentation as PDF (one page per slide) or as a PowerPoint file, off the main thread. Both
//! draw each slide's diagram as it is now, cut to the slide's crop, with every reveal step shown.

use std::path::PathBuf;

use cardinal_core::presentation::{DiagramCrop, Presentation, Transition};
use cardinal_core::project::{ModelId, Project};
use cardinal_i18n::tr;
use gpui::{Context, Task};

use crate::workspace::{Tone, Workspace};

/// Pixels per diagram unit of the pictures of diagrams in a PowerPoint file.
const PICTURE_SCALE: f32 = 2.0;

/// A file format a presentation is exported to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SlidesFormat {
    Pdf,
    PowerPoint,
}

impl SlidesFormat {
    fn extension(self) -> &'static str {
        match self {
            SlidesFormat::Pdf => "pdf",
            SlidesFormat::PowerPoint => crate::io::POWERPOINT_EXTENSION,
        }
    }

    fn filter(self) -> &'static str {
        match self {
            SlidesFormat::Pdf => tr!("workspace.pdf_document"),
            SlidesFormat::PowerPoint => "PowerPoint",
        }
    }
}

/// An export being written. Dropping it stops waiting for it.
pub(crate) struct ExportJob {
    _task: Task<()>,
}

/// The area of the diagram a crop shows, or `None` for all of it.
fn area(crop: &DiagramCrop) -> Option<cardinal_core::Rect> {
    match crop {
        DiagramCrop::Area(area) => Some(*area),
        DiagramCrop::Whole => None,
    }
}

/// The aesthetic a presentation is drawn in, with the words its layout prints.
fn look(
    presentation: &Presentation,
) -> anyhow::Result<(cardinal_paper::Aesthetic, cardinal_paper::Labels)> {
    let aesthetic = crate::paper::aesthetic_named(&presentation.props.aesthetic)
        .ok_or_else(|| anyhow::anyhow!("{}", tr!("paper.no_aesthetic")))?;
    let labels = crate::paper::labels_of_kind(String::new(), cardinal_core::paper::Status::Draft);
    Ok((aesthetic, labels))
}

/// The Typst source of `presentation` of `project`, one page per slide.
pub(crate) fn slides_markup(
    project: &Project,
    presentation: &Presentation,
) -> anyhow::Result<cardinal_paper::Markup> {
    let (aesthetic, labels) = look(presentation)?;
    let svg = |model: &ModelId, crop: &DiagramCrop| {
        let diagram = &project.model(model)?.diagram;
        Some(crate::render::export::svg_area(diagram, area(crop)).into_bytes())
    };
    let block =
        |model: &ModelId, crop: &DiagramCrop| crate::paper::diagram_svg(project, model, crop);
    Ok(cardinal_paper::slides_typst(
        presentation,
        project,
        &aesthetic,
        &labels,
        &crate::paper::today_label(),
        &svg,
        &block,
    ))
}

/// The sheet a slide is shown on in the dark theme: the dark theme's chrome, a step above the black around it.
const DARK_SLIDE: &str = "#0A0A0A";

/// [`slides_markup`] for a screen in the dark theme when `dark`: the slides and their diagrams on a dark sheet.
pub(crate) fn slides_markup_on_screen(
    project: &Project,
    presentation: &Presentation,
    dark: bool,
) -> anyhow::Result<cardinal_paper::Markup> {
    if !dark {
        return slides_markup(project, presentation);
    }
    let (aesthetic, labels) = look(presentation)?;
    let aesthetic = aesthetic.on_dark(DARK_SLIDE);
    let svg = |model: &ModelId, crop: &DiagramCrop| {
        crate::paper::diagram_svg_in(project, model, crop, true)
    };
    Ok(cardinal_paper::slides_typst(
        presentation,
        project,
        &aesthetic,
        &labels,
        &crate::paper::today_label(),
        &svg,
        &svg,
    ))
}

/// The bytes of `presentation` of `project` written as `format`.
pub(crate) fn slides_bytes(
    project: &Project,
    presentation: &Presentation,
    format: SlidesFormat,
    transition: Transition,
) -> anyhow::Result<Vec<u8>> {
    if format == SlidesFormat::Pdf {
        let markup = slides_markup(project, presentation)?;
        return Ok(cardinal_paper::pdf(&markup, crate::paper::today())?);
    }
    let (aesthetic, labels) = look(presentation)?;
    let png = |model: &ModelId, crop: &DiagramCrop| {
        let diagram = &project.model(model)?.diagram;
        crate::render::export::png_area(diagram, area(crop), PICTURE_SCALE).ok()
    };
    Ok(cardinal_paper::slides_pptx(
        presentation,
        project,
        &aesthetic,
        &labels,
        &crate::paper::today_label(),
        transition,
        &png,
    ))
}

impl Workspace {
    /// Whether an export of a presentation is being written.
    pub(crate) fn slides_exporting(&self) -> bool {
        self.slides.export.is_some()
    }

    /// Asks where to save, then writes the open presentation as `format`.
    pub(crate) fn export_slides(&mut self, format: SlidesFormat, cx: &mut Context<Self>) {
        self.slides_commit(cx);
        if self.slides_exporting() {
            return;
        }
        let Some(doc) = self.doc() else { return };
        let Some(presentation) = doc.presentation() else {
            return;
        };
        let (id, presentation_id) = (doc.id, presentation.id.clone());
        let suggested = crate::io::suggested_path(doc)
            .with_file_name(&presentation.name)
            .with_extension(format.extension());
        self.ask_save_path(
            tr!("slides.export.title"),
            format.filter(),
            &[format.extension()],
            suggested,
            cx,
            move |this, path, cx| this.write_slides(id, &presentation_id, path, format, cx),
        );
    }

    /// Writes presentation `presentation` of document `doc` to `path` as `format`, off the main thread.
    pub(crate) fn write_slides(
        &mut self,
        doc: u64,
        presentation: &ModelId,
        path: PathBuf,
        format: SlidesFormat,
        cx: &mut Context<Self>,
    ) {
        let Some(document) = self.docs.iter().find(|d| d.id == doc) else {
            return;
        };
        let project = document.project();
        let Some(presentation) = project.presentation(presentation).cloned() else {
            return;
        };
        let transition = self.settings.presenter.camera.transition();
        let task = cx.spawn(async move |this, cx| {
            let target = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let bytes = slides_bytes(&project, &presentation, format, transition)?;
                    crate::io::write_file(&target, &bytes)
                })
                .await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                this.slides.export = None;
                match result {
                    Ok(()) => this.say_written(
                        path.clone(),
                        crate::workspace::said!(tr!("slides.export.done", path = path.display())),
                        Tone::Ok,
                    ),
                    Err(error) => this.fail(
                        crate::workspace::said!(tr!(
                            "workspace.export_failed",
                            error = format!("{error:#}")
                        )),
                        Some(path.clone()),
                    ),
                }
                cx.notify();
            });
        });
        self.slides.export = Some(ExportJob { _task: task });
        cx.notify();
    }
}
