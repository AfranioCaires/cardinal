//! Writing the open paper as PDF off the main thread, with a notice over the pages while it runs and when it fails.

use std::path::PathBuf;

use cardinal_core::project::ModelId;
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, SharedString, Styled, Task};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::spinner::Spinner;
use gpui_component::{Icon, Sizable};
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::workspace::{Tone, Workspace};

/// A PDF being written, or one that could not be.
pub(crate) struct PdfJob {
    pub doc: u64,
    pub paper: ModelId,
    pub path: PathBuf,
    pub state: PdfState,
}

pub(crate) enum PdfState {
    /// Dropping the task stops waiting for it: the file is not written.
    Running {
        _task: Task<()>,
    },
    Failed(String),
}

impl Workspace {
    /// Whether a PDF of the open paper is being written.
    pub(crate) fn paper_pdf_running(&self) -> bool {
        self.paper
            .pdf
            .as_ref()
            .is_some_and(|job| matches!(job.state, PdfState::Running { .. }))
    }

    /// Asks where to save, then writes the open paper as PDF.
    pub(crate) fn export_paper_pdf(&mut self, cx: &mut Context<Self>) {
        self.paper_commit(cx);
        if self.paper_pdf_running() {
            return;
        }
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.paper() else { return };
        let id = doc.id;
        let paper_id = paper.id.clone();
        let suggested = crate::io::suggested_path(doc)
            .with_file_name(&paper.name)
            .with_extension("pdf");
        self.ask_save_path(
            tr!("workspace.export_pdf"),
            tr!("workspace.pdf_document"),
            &["pdf"],
            suggested,
            cx,
            move |this, path, cx| this.write_paper_pdf(id, paper_id, path, cx),
        );
    }

    /// Asks where to save, then writes the open paper as Markdown, its images left out.
    pub(crate) fn export_paper_markdown(&mut self, cx: &mut Context<Self>) {
        self.paper_commit(cx);
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.paper() else { return };
        let text = cardinal_paper::to_markdown(paper, &doc.project(), &crate::paper::labels(paper))
            .lines
            .join(
                "
",
            )
            + "
";
        let suggested = crate::io::suggested_path(doc)
            .with_file_name(&paper.name)
            .with_extension("md");
        self.ask_save_path(
            tr!("paper.export.markdown_title"),
            tr!("paper.export.markdown_filter"),
            &["md"],
            suggested,
            cx,
            move |this, path, cx| {
                match crate::io::write_file(&path, text.as_bytes()) {
                    Ok(()) => this.say(
                        tr!("paper.export.markdown_done", path = path.display()),
                        Tone::Ok,
                    ),
                    Err(error) => this.say(format!("{error:#}"), Tone::Error),
                }
                cx.notify();
            },
        );
    }

    /// Lays out paper `paper` of document `doc` and writes it to `path`, off the main thread.
    fn write_paper_pdf(&mut self, doc: u64, paper: ModelId, path: PathBuf, cx: &mut Context<Self>) {
        let Some(document) = self.docs.iter().find(|d| d.id == doc) else {
            return;
        };
        let project = document.project();
        let Some(markup) = project
            .paper(&paper)
            .and_then(|p| super::markup(p, &project))
        else {
            self.paper.pdf = Some(PdfJob {
                doc,
                paper,
                path,
                state: PdfState::Failed(tr!("paper.no_aesthetic").to_string()),
            });
            cx.notify();
            return;
        };
        let target = path.clone();
        let task = cx.spawn(async move |this, cx| {
            let today = super::today();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let bytes = cardinal_paper::pdf(&markup, today)?;
                    crate::io::write_file(&target, &bytes)
                })
                .await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        let path = this.paper.pdf.take().map(|job| job.path);
                        if let Some(path) = path {
                            this.say(
                                tr!("workspace.pdf_exported", path = path.display()),
                                Tone::Ok,
                            );
                        }
                    }
                    Err(error) => {
                        if let Some(job) = this.paper.pdf.as_mut() {
                            job.state = PdfState::Failed(format!("{error:#}"));
                        }
                    }
                }
                cx.notify();
            });
        });
        self.paper.pdf = Some(PdfJob {
            doc,
            paper,
            path,
            state: PdfState::Running { _task: task },
        });
        cx.notify();
    }

    /// Writes the failed PDF again to the same file.
    fn retry_paper_pdf(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.paper.pdf.take() else {
            return;
        };
        self.write_paper_pdf(job.doc, job.paper, job.path, cx);
    }

    /// The notice of the PDF being written or failed, at the top right of the pages.
    pub(super) fn render_pdf_toast(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let job = self.paper.pdf.as_ref()?;
        let file = job
            .path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        let small = |id: &'static str, label: &'static str| {
            Button::new(id)
                .ghost()
                .small()
                .h(px(24.0))
                .px(px(8.0))
                .text_size(px(12.0))
                .label(label)
        };
        let (icon, title, detail, actions, closable): (AnyElement, _, _, Option<AnyElement>, _) =
            match &job.state {
                PdfState::Running { .. } => (
                    Spinner::new()
                        .small()
                        .color(tokens.text.into())
                        .into_any_element(),
                    tr!("paper.pdf.running"),
                    file,
                    None,
                    false,
                ),
                PdfState::Failed(reason) => (
                    crate::ui::icon(IconName::CircleAlert, tokens.danger, 16.0).into_any_element(),
                    tr!("paper.pdf.failed"),
                    reason.clone(),
                    Some(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .mt(px(10.0))
                            .child(
                                Button::new("paper-pdf-retry")
                                    .outline()
                                    .small()
                                    .h(px(24.0))
                                    .px(px(8.0))
                                    .text_size(px(12.0))
                                    .label(tr!("paper.pdf.retry"))
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.retry_paper_pdf(cx)),
                                    ),
                            )
                            .into_any_element(),
                    ),
                    true,
                ),
            };
        let end = if closable {
            Button::new("paper-pdf-close")
                .ghost()
                .small()
                .size(px(24.0))
                .icon(Icon::new(IconName::X))
                .accessibility_label(tr!("paper.pdf.close"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.paper.pdf = None;
                    cx.notify();
                }))
                .into_any_element()
        } else {
            small("paper-pdf-cancel", tr!("paper.pdf.cancel"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.paper.pdf = None;
                    cx.notify();
                }))
                .into_any_element()
        };
        Some(
            div()
                .id("paper-pdf-toast")
                .absolute()
                .top(px(56.0))
                .right(px(8.0))
                .w(px(320.0))
                .p(px(12.0))
                .pl(px(14.0))
                .rounded(px(12.0))
                .bg(tokens.raised)
                .border_1()
                .border_color(tokens.hairline)
                .shadow_md()
                .occlude()
                .flex()
                .items_start()
                .gap(px(10.0))
                .text_size(px(12.5))
                .child(div().mt(px(1.0)).flex_none().child(icon))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(SharedString::from(title)),
                        )
                        .child(
                            div()
                                .mt(px(2.0))
                                .text_size(px(12.0))
                                .text_color(tokens.text_muted)
                                .child(SharedString::from(detail)),
                        )
                        .children(actions),
                )
                .child(div().flex_none().mt(px(-2.0)).mr(px(-4.0)).child(end))
                .into_any_element(),
        )
    }
}
