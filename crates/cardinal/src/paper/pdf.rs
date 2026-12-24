//! Exporting the open paper: the PDF dialog and the PDF written off the main thread, with a notice over the pages
//! while it runs, when it fails and when it is ready; and the Word, HTML and Markdown files.

use crate::theme::tokens::{inset, optical, space};
use crate::ui::Face as _;
use std::path::{Path, PathBuf};

use cardinal_core::paper::{BlockKind, Paper};
use cardinal_core::project::{ModelId, Project};
use cardinal_i18n::{tr, tr_n};
use gpui::{
    div, img, prelude::*, px, AnyElement, Context, FontWeight, ObjectFit, SharedString, Styled,
    Task, Window,
};
use gpui_component::checkbox::Checkbox;
use gpui_component::spinner::Spinner;
use gpui_component::Sizable;
use gpui_kit_assets::IconName;

use super::props::select;
use crate::shell::modal::Modal;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::motion::{self, Presence};
use crate::ui::{self, Kind};
use crate::workspace::{Tone, Workspace};

/// A PDF being written, one that could not be, or one that is ready.
pub(crate) struct PdfJob {
    pub doc: u64,
    pub paper: ModelId,
    pub path: PathBuf,
    pub markup: cardinal_paper::Markup,
    pub state: PdfState,
    /// The notice's arrival through the top edge and its departure through the same edge.
    presence: Presence,
}

pub(crate) enum PdfState {
    /// Dropping the task stops waiting for it: the file is not written.
    Running {
        _task: Task<()>,
    },
    Failed(String),
    Done {
        pages: usize,
        bytes: usize,
    },
}

/// The page sizes the PDF dialog offers, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PageSize {
    A4,
    Letter,
    A3,
}

impl PageSize {
    const ALL: [PageSize; 3] = [PageSize::A4, PageSize::Letter, PageSize::A3];

    /// The Typst name of the paper.
    fn typst(self) -> &'static str {
        match self {
            PageSize::A4 => "a4",
            PageSize::Letter => "us-letter",
            PageSize::A3 => "a3",
        }
    }

    fn label(self) -> &'static str {
        match self {
            PageSize::A4 => "A4",
            PageSize::Letter => tr!("paper.pdf.letter"),
            PageSize::A3 => "A3",
        }
    }
}

/// The choices of the open PDF dialog.
pub(crate) struct PdfDialog {
    pub page: PageSize,
    pub aesthetic: String,
    pub cover: bool,
    pub contents: bool,
    pub page_numbers: bool,
    pub folder: PathBuf,
}

/// The files a paper is exported to besides PDF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PaperFormat {
    Word,
    Html,
    Markdown,
}

impl PaperFormat {
    pub(crate) fn extension(self) -> &'static str {
        match self {
            PaperFormat::Word => "docx",
            PaperFormat::Html => "html",
            PaperFormat::Markdown => "md",
        }
    }

    fn title(self) -> &'static str {
        match self {
            PaperFormat::Word => tr!("paper.export.word_title"),
            PaperFormat::Html => tr!("paper.export.html_title"),
            PaperFormat::Markdown => tr!("paper.export.markdown_title"),
        }
    }

    fn filter(self) -> &'static str {
        match self {
            PaperFormat::Word => tr!("paper.export.word_filter"),
            PaperFormat::Html => tr!("paper.export.html_filter"),
            PaperFormat::Markdown => tr!("paper.export.markdown_filter"),
        }
    }
}

/// The bytes of `paper` of `project` written as `format`.
pub(crate) fn paper_bytes(
    project: &Project,
    paper: &Paper,
    format: PaperFormat,
) -> Option<Vec<u8>> {
    let labels = super::labels(paper);
    if format == PaperFormat::Markdown {
        let text = cardinal_paper::to_markdown(paper, project, &labels);
        return Some((text.lines.join("\n") + "\n").into_bytes());
    }
    let aesthetic = super::aesthetic_of(paper)?;
    if format == PaperFormat::Word {
        let png = |model: &ModelId, crop: &_| super::diagram_png(project, model, crop);
        return Some(cardinal_paper::to_docx(
            paper, project, &aesthetic, &labels, &png,
        ));
    }
    let svg = |model: &ModelId, crop: &_| super::diagram_svg(project, model, crop);
    Some(cardinal_paper::to_html(paper, project, &aesthetic, &labels, &svg).into_bytes())
}

/// "1.4 MB" or "230 KB".
fn size_label(bytes: usize) -> String {
    const KB: f64 = 1024.0;
    let bytes = bytes as f64;
    if bytes >= KB * KB {
        format!("{:.1} MB", bytes / (KB * KB))
    } else {
        format!("{:.0} KB", (bytes / KB).max(1.0))
    }
}

impl Workspace {
    /// Whether a PDF of the open paper is being written.
    pub(crate) fn paper_pdf_running(&self) -> bool {
        self.paper
            .pdf
            .as_ref()
            .is_some_and(|job| matches!(job.state, PdfState::Running { .. }))
    }

    /// Opens the PDF dialog on the open paper's own choices.
    pub(crate) fn export_paper_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.paper_commit(cx);
        if self.paper_pdf_running() {
            return;
        }
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.paper() else { return };
        let suggested = crate::io::suggested_path(doc);
        let folder = suggested
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let file = format!("{}.pdf", paper.name);
        let aesthetic = Some(paper.props.aesthetic.clone())
            .filter(|slug| !slug.is_empty())
            .unwrap_or_else(|| super::DEFAULT_AESTHETIC.to_string());
        self.paper.pdf_dialog = Some(PdfDialog {
            page: PageSize::A4,
            aesthetic,
            cover: super::has_cover(paper),
            contents: true,
            page_numbers: true,
            folder,
        });
        self.paper
            .file_input
            .update(cx, |state, cx| state.set_value(file, window, cx));
        self.open_modal(Modal::PaperPdf, window, cx);
        cx.notify();
    }

    /// Writes the PDF with the dialog's choices to its folder and file, and closes the dialog.
    pub(crate) fn save_paper_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.paper.pdf_dialog.as_ref() else {
            return;
        };
        let name = self.paper.file_input.read(cx).value().trim().to_string();
        let name = if name.to_lowercase().ends_with(".pdf") {
            name
        } else {
            format!("{name}.pdf")
        };
        let path = dialog.folder.join(name);
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.paper() else { return };
        let project = doc.project();
        let (doc_id, paper_id) = (doc.id, paper.id.clone());
        let Some(markup) = self.pdf_markup(paper, &project) else {
            self.fail(crate::workspace::said!(tr!("paper.no_aesthetic")), None);
            cx.notify();
            return;
        };
        self.dismiss_modal(Modal::PaperPdf, window, cx);
        self.write_paper_pdf(doc_id, paper_id, path, markup, cx);
    }

    /// The Typst markup of `paper` with the dialog's choices applied to a copy of it.
    fn pdf_markup(&self, paper: &Paper, project: &Project) -> Option<cardinal_paper::Markup> {
        let dialog = self.paper.pdf_dialog.as_ref()?;
        let mut paper = paper.clone();
        paper.props.aesthetic = dialog.aesthetic.clone();
        if !dialog.contents {
            paper.blocks.retain(|block| block.kind != BlockKind::Toc);
        }
        let mut aesthetic = super::aesthetic_of(&paper)?;
        aesthetic.page.paper = dialog.page.typst().to_string();
        aesthetic.running.footer &= dialog.page_numbers;
        let svg = |model: &ModelId, crop: &_| super::diagram_svg(project, model, crop);
        Some(cardinal_paper::to_typst_with_cover(
            &paper,
            project,
            &aesthetic,
            &super::labels(&paper),
            &svg,
            dialog.cover,
        ))
    }

    /// Puts the selected diagram of the open paper on the clipboard as an image, or else the page in view as it
    /// prints. The page is laid out off the main thread.
    pub(crate) fn copy_paper_image(&mut self, cx: &mut Context<Self>) {
        self.paper_commit(cx);
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.paper() else { return };
        let prefs = self.settings.export;
        let scale = f32::from(prefs.scale);
        if let Some(BlockKind::Diagram { model, crop, .. }) = self.selected_block().map(|b| &b.kind)
        {
            let svg = super::diagram_svg(doc.project_ref(), model, crop)
                .and_then(|bytes| String::from_utf8(bytes).ok());
            let Some(svg) = svg else {
                self.say(
                    crate::workspace::said!(tr!("paper.missing_diagram")),
                    Tone::Error,
                );
                cx.notify();
                return;
            };
            let drawn = crate::render::export::pixmap_of_svg(&svg, scale, prefs.transparent);
            self.put_image(drawn, Some(svg), cx);
            return;
        }
        let Some(markup) = super::markup(paper, doc.project_ref()) else {
            self.say(
                crate::workspace::said!(tr!("paper.no_aesthetic")),
                Tone::Error,
            );
            cx.notify();
            return;
        };
        let page = self.paper_current_page();
        cx.spawn(async move |this, cx| {
            let today = super::today();
            let drawn = cx
                .background_executor()
                .spawn(async move {
                    let pages = cardinal_paper::compile(&markup, today)?;
                    let svg = pages
                        .svg(page)
                        .ok_or_else(|| anyhow::anyhow!("{}", tr!("paper.page_gone")))?;
                    let pixmap = crate::render::export::pixmap_of_svg(&svg, scale, false)?;
                    anyhow::Ok((pixmap, svg))
                })
                .await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| match drawn {
                Ok((pixmap, svg)) => this.put_image(Ok(pixmap), Some(svg), cx),
                Err(error) => this.put_image(Err(error), None, cx),
            });
        })
        .detach();
    }

    /// Asks where to save, then writes the open paper as `format`.
    pub(crate) fn export_paper(&mut self, format: PaperFormat, cx: &mut Context<Self>) {
        self.paper_commit(cx);
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.paper() else { return };
        let suggested = crate::io::suggested_path(doc)
            .with_file_name(&paper.name)
            .with_extension(format.extension());
        self.ask_save_path(
            format.title(),
            format.filter(),
            &[format.extension()],
            suggested,
            cx,
            move |this, path, cx| this.write_paper_file(format, &path, cx),
        );
    }

    /// Writes the open paper to `path` as `format` and says where it went.
    pub(crate) fn write_paper_file(
        &mut self,
        format: PaperFormat,
        path: &Path,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.paper() else { return };
        let Some(bytes) = paper_bytes(&doc.project(), paper, format) else {
            self.fail(crate::workspace::said!(tr!("paper.no_aesthetic")), None);
            cx.notify();
            return;
        };
        match crate::io::write_file(path, &bytes) {
            Ok(()) => {
                let file = path.to_path_buf();
                let path = path.display().to_string();
                self.say_written(
                    file,
                    crate::workspace::said!(tr!("paper.export.done", path = path)),
                    Tone::Ok,
                )
            }
            Err(error) => self.fail(
                crate::workspace::said!(tr!(
                    "workspace.export_failed",
                    error = format!("{error:#}")
                )),
                Some(path.to_path_buf()),
            ),
        }
        cx.notify();
    }

    /// Lays out `markup` and writes it to `path` as a PDF, off the main thread.
    fn write_paper_pdf(
        &mut self,
        doc: u64,
        paper: ModelId,
        path: PathBuf,
        markup: cardinal_paper::Markup,
        cx: &mut Context<Self>,
    ) {
        let target = path.clone();
        let source = markup.clone();
        let task = cx.spawn(async move |this, cx| {
            let today = super::today();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let pages = cardinal_paper::compile(&source, today)?;
                    let bytes = pages.pdf()?;
                    crate::io::write_file(&target, &bytes)?;
                    anyhow::Ok((pages.len(), bytes.len()))
                })
                .await;
            let Some(entity) = this.upgrade() else { return };
            entity.update(cx, |this, cx| {
                let Some(job) = this.paper.pdf.as_mut() else {
                    return;
                };
                job.state = match result {
                    Ok((pages, bytes)) => PdfState::Done { pages, bytes },
                    Err(error) => PdfState::Failed(format!("{error:#}")),
                };
                cx.notify();
            });
        });
        self.paper.pdf = Some(PdfJob {
            doc,
            paper,
            path,
            markup,
            state: PdfState::Running { _task: task },
            presence: Presence::new(motion::now(cx)),
        });
        cx.notify();
    }

    /// Writes the failed PDF again to the same file, in the notice that is already showing.
    fn retry_paper_pdf(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.paper.pdf.take() else {
            return;
        };
        let presence = job.presence;
        self.write_paper_pdf(job.doc, job.paper, job.path, job.markup, cx);
        if let Some(job) = self.paper.pdf.as_mut() {
            job.presence = presence;
        }
    }

    /// Stops a PDF still being written and sends the notice out through the top edge, dropping it once it is gone.
    fn close_pdf_notice(&mut self, cx: &mut Context<Self>) {
        let motion = motion::tokens(cx);
        let now = motion::now(cx);
        let Some(job) = self
            .paper
            .pdf
            .as_mut()
            .filter(|job| !job.presence.closing())
        else {
            return;
        };
        if let PdfState::Running { _task: task } = &mut job.state {
            *task = Task::ready(());
        }
        job.presence.close(now, motion.normal, &motion);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(motion.fast).await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    if this
                        .paper
                        .pdf
                        .as_ref()
                        .is_some_and(|job| job.presence.closing())
                    {
                        this.paper.pdf = None;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        cx.notify();
    }

    /// Asks for the folder the PDF goes to.
    #[cfg(not(target_family = "wasm"))]
    fn pick_pdf_folder(&mut self, cx: &mut Context<Self>) {
        let dialog = rfd::AsyncFileDialog::new().set_title(tr!("paper.pdf.folder"));
        cx.spawn(async move |this, cx| {
            let Some(handle) = dialog.pick_folder().await else {
                return;
            };
            let folder = handle.path().to_path_buf();
            let Some(this) = this.upgrade() else { return };
            this.update(cx, |this, cx| {
                if let Some(dialog) = this.paper.pdf_dialog.as_mut() {
                    dialog.folder = folder;
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The body of the PDF dialog: the cover on the left, the choices on the right, the actions under them.
    pub(crate) fn paper_pdf_body(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let Some(dialog) = self.paper.pdf_dialog.as_ref() else {
            return div().into_any_element();
        };
        let cover = self
            .current_layout()
            .and_then(|layout| layout.pages.first())
            .and_then(|page| page.image.clone());
        let workspace = cx.entity().downgrade();
        let pick = |change: fn(&mut PdfDialog, usize)| {
            let workspace = workspace.clone();
            move |index: usize, _: &mut Window, cx: &mut gpui::App| {
                if let Some(workspace) = workspace.upgrade() {
                    workspace.update(cx, |this, cx| {
                        if let Some(dialog) = this.paper.pdf_dialog.as_mut() {
                            change(dialog, index);
                        }
                        cx.notify();
                    });
                }
            }
        };
        let sizes: Vec<&str> = PageSize::ALL.iter().map(|size| size.label()).collect();
        let page = ui::segmented(
            tokens,
            "paper-pdf-page",
            &sizes,
            PageSize::ALL
                .iter()
                .position(|size| *size == dialog.page)
                .unwrap_or(0),
            pick(|dialog, index| {
                dialog.page = PageSize::ALL.get(index).copied().unwrap_or(PageSize::A4)
            }),
        );
        let current = dialog.aesthetic.clone();
        let aesthetic_name = super::aesthetic_named(&current)
            .map(|a| a.name)
            .unwrap_or_default();
        let aesthetics = {
            let workspace = workspace.clone();
            select(tokens, "paper-pdf-aesthetic", aesthetic_name, move |menu| {
                cardinal_paper::Aesthetic::builtin_slugs().fold(menu, |menu, slug| {
                    let name = cardinal_paper::Aesthetic::builtin(slug)
                        .and_then(Result::ok)
                        .map_or_else(|| slug.to_string(), |a| a.name);
                    let workspace = workspace.clone();
                    menu.item(
                        gpui_component::menu::PopupMenuItem::new(name)
                            .checked(current == slug)
                            .on_click(move |_, _, cx| {
                                if let Some(workspace) = workspace.upgrade() {
                                    workspace.update(cx, |this, cx| {
                                        if let Some(dialog) = this.paper.pdf_dialog.as_mut() {
                                            dialog.aesthetic = slug.to_string();
                                        }
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                })
            })
        };
        let check =
            |id: &'static str, label: &'static str, on: bool, change: fn(&mut PdfDialog, bool)| {
                let workspace = workspace.clone();
                Checkbox::new(id)
                    .label(label)
                    .checked(on)
                    .on_click(move |on, _, cx| {
                        let on = *on;
                        if let Some(workspace) = workspace.upgrade() {
                            workspace.update(cx, |this, cx| {
                                if let Some(dialog) = this.paper.pdf_dialog.as_mut() {
                                    change(dialog, on);
                                }
                                cx.notify();
                            });
                        }
                    })
            };
        let includes = div()
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(check(
                "paper-pdf-cover",
                tr!("paper.pdf.cover"),
                dialog.cover,
                |dialog, on| dialog.cover = on,
            ))
            .child(check(
                "paper-pdf-contents",
                tr!("paper.pdf.contents"),
                dialog.contents,
                |dialog, on| dialog.contents = on,
            ))
            .child(check(
                "paper-pdf-numbers",
                tr!("paper.pdf.page_numbers"),
                dialog.page_numbers,
                |dialog, on| dialog.page_numbers = on,
            ));
        let folder = ui::icon_sized(IconName::Folder, tokens.text_muted, ui::Region::Field);
        let folder_field = div()
            .h(ui::height(ui::Control::Button))
            .px(px(inset::CONTROL))
            .flex()
            .items_center()
            .gap(px(space::INSIDE))
            .rounded(ui::radius(ui::Component::Control))
            .bg(tokens.chrome)
            .border_1()
            .border_color(tokens.hairline_strong)
            .font_family(MONO_FONT)
            .text_size(ui::text_size(ui::TextRole::Control))
            .overflow_hidden()
            .child(folder)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .child(SharedString::from(dialog.folder.display().to_string())),
            );
        #[cfg(not(target_family = "wasm"))]
        let folder_field = div()
            .flex()
            .gap(px(space::RELATED))
            .child(div().flex_1().min_w(px(0.0)).child(folder_field))
            .child(
                ui::button(
                    tokens,
                    "paper-pdf-folder",
                    tr!("paper.props.logo_pick"),
                    Kind::Quiet,
                )
                .h(ui::height(ui::Control::Button))
                .px(px(inset::BUTTON))
                .on_click(cx.listener(|this, _, _, cx| this.pick_pdf_folder(cx))),
            );
        // Drops a label beside a control so their first lines share a baseline.
        let label_drop =
            (ui::Control::Button.height() - ui::TextRole::Control.style().line_height) / 2.0;
        let label = |text: &'static str| {
            div()
                .w(px(72.0))
                .flex_none()
                .pt(px(label_drop))
                .text_color(tokens.text_muted)
                .child(text)
        };
        let row = |name: &'static str, control: AnyElement| {
            div()
                .flex()
                .items_start()
                .gap(px(space::ROWS))
                .child(label(name))
                .child(div().flex_1().min_w(px(0.0)).child(control))
        };
        let preview = div()
            .w(px(140.0))
            .h(px(198.0))
            .flex_none()
            .rounded(ui::radius(ui::Component::Chip))
            .bg(tokens.sheet)
            .border_1()
            .border_color(tokens.hairline)
            .overflow_hidden()
            .children(cover.map(|image| {
                img(gpui::ImageSource::Render(image))
                    .size_full()
                    .object_fit(ObjectFit::Fill)
            }));
        let choices = div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(space::ROWS))
            .child(row(tr!("paper.pdf.page"), page))
            .child(row(tr!("paper.props.aesthetic"), aesthetics))
            .child(row(tr!("paper.pdf.include"), includes.into_any_element()))
            .child(row(
                tr!("paper.pdf.file"),
                div()
                    .font_family(MONO_FONT)
                    .child(ui::input(&self.paper.file_input).aria_label(tr!("paper.pdf.file")))
                    .into_any_element(),
            ))
            .child(row(
                tr!("paper.pdf.folder"),
                folder_field.into_any_element(),
            ));
        ui::dialog::body()
            .child(
                div()
                    .flex()
                    .gap(px(space::GROUPS))
                    .child(preview)
                    .child(choices),
            )
            .into_any_element()
    }

    /// The page count and size on the left, then Cancel and Export.
    pub(crate) fn paper_pdf_footer(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<ui::dialog::Footer> {
        let dialog = self.paper.pdf_dialog.as_ref()?;
        let pages = self.current_layout().map_or(0, |layout| layout.pages.len());
        let summary = format!(
            "{} · {}",
            tr_n!("paper.pdf.pages", pages),
            dialog.page.label()
        );
        Some(
            ui::dialog::footer()
                .aside(
                    div()
                        .font_family(MONO_FONT)
                        .text_size(ui::text_size(ui::TextRole::Label))
                        .text_color(tokens.text_muted)
                        .child(SharedString::from(summary)),
                )
                .action(
                    ui::dialog::action(
                        tokens,
                        "paper-pdf-cancel",
                        tr!("paper.pdf.cancel"),
                        Kind::Quiet,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.dismiss_modal(Modal::PaperPdf, window, cx)
                    })),
                )
                .main(
                    ui::dialog::action(
                        tokens,
                        "paper-pdf-save",
                        tr!("paper.pdf.export"),
                        Kind::Primary,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.save_paper_pdf(window, cx))),
                ),
        )
    }

    /// The notice of the PDF being written, failed or ready, at the top right of the pages.
    pub(super) fn render_pdf_toast(
        &self,
        tokens: &Tokens,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let job = self.paper.pdf.as_ref()?;
        let motion = motion::tokens(cx);
        let frame = job.presence.sample(motion::now(cx), motion.normal, &motion);
        frame.request(window);
        let file = job
            .path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        let small = |id: &'static str, label: &'static str| {
            ui::control(id, ui::ButtonVariant::Ghost, ui::ButtonSize::Default).caption(label)
        };
        let outline = |id: &'static str, icon: IconName, label: &'static str| {
            ui::control(id, ui::ButtonVariant::Secondary, ui::ButtonSize::Default)
                .icon_caption(icon, label)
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
                    crate::ui::icon_sized(
                        IconName::CircleAlert,
                        tokens.danger,
                        crate::ui::Region::Dialog,
                    )
                    .into_any_element(),
                    tr!("paper.pdf.failed"),
                    reason.clone(),
                    Some(
                        div()
                            .flex()
                            .gap(px(space::RELATED))
                            .mt(px(space::ROWS))
                            .child(
                                ui::control(
                                    "paper-pdf-retry",
                                    ui::ButtonVariant::Secondary,
                                    ui::ButtonSize::Default,
                                )
                                .caption(tr!("paper.pdf.retry"))
                                .on_click(cx.listener(|this, _, _, cx| this.retry_paper_pdf(cx))),
                            )
                            .into_any_element(),
                    ),
                    true,
                ),
                PdfState::Done { pages, bytes } => {
                    let (folder, path) = (job.path.clone(), job.path.clone());
                    (
                        crate::ui::icon_sized(
                            IconName::CircleCheck,
                            tokens.text,
                            crate::ui::Region::Dialog,
                        )
                        .into_any_element(),
                        tr!("paper.pdf.done"),
                        format!(
                            "{file} · {} · {}",
                            tr_n!("paper.pdf.pages", *pages),
                            size_label(*bytes)
                        ),
                        Some(
                            div()
                                .flex()
                                .gap(px(space::RELATED))
                                .mt(px(space::ROWS))
                                .child(
                                    outline(
                                        "paper-pdf-folder-open",
                                        IconName::FolderOpen,
                                        tr!("paper.pdf.open_folder"),
                                    )
                                    .on_click(
                                        move |_, _, cx| {
                                            cx.reveal_path(&folder);
                                        },
                                    ),
                                )
                                .child(
                                    small("paper-pdf-file-open", tr!("paper.pdf.open_file"))
                                        .on_click(move |_, _, cx| cx.open_with_system(&path)),
                                )
                                .into_any_element(),
                        ),
                        true,
                    )
                }
            };
        let end = if closable {
            ui::small_icon_button("paper-pdf-close", IconName::X)
                .accessibility_label(tr!("paper.pdf.close"))
                .on_click(cx.listener(|this, _, _, cx| this.close_pdf_notice(cx)))
                .into_any_element()
        } else {
            small("paper-pdf-cancel-run", tr!("paper.pdf.cancel"))
                .on_click(cx.listener(|this, _, _, cx| this.close_pdf_notice(cx)))
                .into_any_element()
        };
        Some(
            div()
                .id("paper-pdf-toast")
                .absolute()
                .top(px(super::toolbar::TOOLBAR_H + inset::OVERLAY - frame.offset))
                .opacity(frame.shown)
                .right(px(inset::OVERLAY))
                .w(px(320.0))
                .p(px(inset::PANEL))
                .rounded(ui::radius(ui::Component::Menu))
                .bg(tokens.raised)
                .border_1()
                .border_color(tokens.hairline)
                .shadow(motion::fade_shadows(
                    ui::shadow(tokens, ui::Elevation::Floating),
                    frame.shown,
                ))
                .occlude()
                .flex()
                .items_start()
                .gap(px(space::RELATED))
                .child(div().mt(px(optical::ICON_ON_LINE)).flex_none().child(icon))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(SharedString::from(title)),
                        )
                        .child(
                            div()
                                .mt(px(space::LABEL))
                                .text_color(tokens.text_muted)
                                .child(SharedString::from(detail)),
                        )
                        .children(actions),
                )
                .child(
                    div()
                        .flex_none()
                        .mt(px(-optical::ICON_ON_LINE))
                        .mr(px(-inset::ICON))
                        .child(end),
                )
                .into_any_element(),
        )
    }
}
