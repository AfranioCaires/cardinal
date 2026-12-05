//! The paper editor, drawn in place of the canvas when the open document shows a paper.
//!
//! Typst lays the paper out ([`layout`]); the pages are drawn from its SVG, rasterized off the main thread and kept
//! per page. A click finds the block under the pointer from the markers Typst reports, and a text box opens over a
//! text block ([`editor`]). The fixed toolbar and the "/" menu insert blocks ([`toolbar`]); the side panel shows the
//! paper's properties ([`props`]).
//!
//! Typing changes the paper through `Document::paper_live` and becomes one undo step when the block is left; every
//! other change is one step of `Document::edit_paper`.

mod editor;
pub(crate) mod layout;
mod props;
#[cfg(test)]
mod tests;
mod toolbar;

use std::rc::Rc;

use cardinal_core::paper::{BlockId, Paper};
use cardinal_core::project::{ModelId, Project};
use cardinal_i18n::tr;
use cardinal_paper::{builtin_templates, Aesthetic, Date, Labels};
use gpui::{
    canvas, div, img, prelude::*, px, AnyElement, Context, Entity, FocusHandle, MouseButton,
    ObjectFit, ScrollHandle, SharedString, Styled, Window,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use gpui_component::scroll::ScrollableElement as _;

use crate::doc::Document;
use crate::theme::Tokens;
use crate::workspace::{Tone, Workspace};

use layout::Layout;

/// The aesthetic a paper without one is drawn in.
const DEFAULT_AESTHETIC: &str = "especime";
/// The template a paper added from the model bar starts from.
const BLANK_TEMPLATE: &str = "em-branco";
/// Screen pixels per Typst point: 100%, a point being 1/72 inch and a pixel 1/96.
const ZOOM: f32 = 96.0 / 72.0;
/// Gap between pages, and around them.
const PAGE_GAP: f32 = 24.0;

/// Editor state of the paper view, kept on the workspace so it survives tab switches.
pub struct PaperState {
    /// The text box over the block being written.
    pub input: Entity<TextareaState>,
    /// The block being written, while the text box is open.
    pub(crate) editing: Option<editor::Editing>,
    /// The block the toolbar and the properties act on: the one being written or the last one clicked.
    pub selected: Option<BlockId>,
    /// The "/" menu, while it is open.
    pub(crate) slash: Option<editor::Slash>,
    /// The pages last laid out, and the work laying out the next ones.
    pub(crate) layout: Option<Layout>,
    pub(crate) pending: layout::Pending,
    /// Focus of the pages when no block is being written, so undo and Delete reach the paper.
    pub focus: FocusHandle,
    pub scroll: ScrollHandle,
    /// Where each page was drawn in the last frame, for finding what a click hit.
    pub(crate) page_bounds: Rc<std::cell::RefCell<Vec<gpui::Bounds<gpui::Pixels>>>>,
    /// The name box of the properties and the paper it was filled from.
    pub name_input: Entity<InputState>,
    pub(crate) name_of: Option<(u64, ModelId)>,
    /// The markup shown in the Text panel and the revision it was written from.
    pub markup_view: Entity<TextareaState>,
    pub(crate) markup_of: Option<(u64, u64)>,
    /// Covers of the templates on the start screen, drawn once.
    pub(crate) covers: layout::Covers,
    _subs: Vec<gpui::Subscription>,
}

impl PaperState {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 60));
        let input_sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Workspace, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.paper_text_changed(window, cx),
                InputEvent::Blur => this.paper_commit(cx),
                _ => {}
            },
        );
        let name_input = cx.new(|cx| InputState::new(window, cx));
        let name_sub = cx.subscribe(
            &name_input,
            |this: &mut Workspace, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.rename_paper(cx);
                }
            },
        );
        let markup_view = cx.new(|cx| TextareaState::new(window, cx));
        Self {
            input,
            editing: None,
            selected: None,
            slash: None,
            layout: None,
            pending: Default::default(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            page_bounds: Default::default(),
            name_input,
            name_of: None,
            markup_view,
            markup_of: None,
            covers: Default::default(),
            _subs: vec![input_sub, name_sub],
        }
    }
}

/// Today's date, as Typst prints it on covers.
pub(crate) fn today() -> Date {
    use chrono::Datelike;
    let now = chrono::Local::now().date_naive();
    Date {
        year: now.year(),
        month: u8::try_from(now.month()).unwrap_or(1),
        day: u8::try_from(now.day()).unwrap_or(1),
    }
}

/// The aesthetic `paper` is drawn in, or the default one when it names none or one that is not bundled.
pub(crate) fn aesthetic_of(paper: &Paper) -> Option<Aesthetic> {
    let named = Some(paper.props.aesthetic.as_str()).filter(|slug| !slug.is_empty());
    named
        .and_then(Aesthetic::builtin)
        .and_then(Result::ok)
        .or_else(|| Aesthetic::builtin(DEFAULT_AESTHETIC).and_then(Result::ok))
}

/// The title of template `slug` in the content language, or nothing for the blank one and unknown ones.
pub(crate) fn template_title(slug: &str) -> String {
    if slug.is_empty() || slug == BLANK_TEMPLATE {
        return String::new();
    }
    builtin_templates(cardinal_i18n::language())
        .into_iter()
        .filter_map(Result::ok)
        .find(|t| t.slug == slug)
        .map(|t| t.title)
        .unwrap_or_default()
}

/// The words the layout prints that are not in the paper, in the content language.
pub(crate) fn labels(paper: &Paper) -> Labels {
    Labels {
        diagram: tr!("paper.diagram").into(),
        missing_diagram: tr!("paper.missing_diagram").into(),
        empty_diagram: tr!("paper.empty_diagram").into(),
        contents: tr!("paper.contents").into(),
        kind: template_title(&paper.props.template),
        date_pattern: tr!("paper.date_pattern").into(),
    }
}

/// The Typst markup of `paper`, with its linked diagrams drawn as they are now in `project`.
pub(crate) fn markup(paper: &Paper, project: &Project) -> Option<cardinal_paper::Markup> {
    let aesthetic = aesthetic_of(paper)?;
    let options = crate::render::export::ImageOptions {
        only: Vec::new(),
        transparent: true,
        embed: false,
    };
    let svg = |model: &ModelId| {
        let diagram = &project.model(model)?.diagram;
        Some(crate::render::export::svg_with(diagram, &options).into_bytes())
    };
    Some(cardinal_paper::to_typst(
        paper,
        project,
        &aesthetic,
        &labels(paper),
        &svg,
    ))
}

impl Workspace {
    /// Whether the editor shows a paper instead of the canvas.
    pub(crate) fn paper_is_open(&self) -> bool {
        self.doc().is_some_and(|d| d.active_paper.is_some())
    }

    /// Opens paper `id` of the active document in the editor.
    pub fn open_paper(&mut self, id: &ModelId, cx: &mut Context<Self>) {
        self.paper_commit(cx);
        if let Some(doc) = self.doc_mut() {
            if doc.open_paper(id) {
                self.paper.selected = None;
                self.after_switch(cx);
            }
        }
    }

    /// Adds a paper from the blank template to the active document's project and opens it.
    pub fn add_paper(&mut self, cx: &mut Context<Self>) {
        let Some(template) = find_template(BLANK_TEMPLATE) else {
            return;
        };
        self.paper_commit(cx);
        let Some(doc) = self.doc_mut() else { return };
        let number = doc.papers().len() + 1;
        let name = format!("{}_{number}", tr!("paper.kind"));
        doc.add_paper(template.paper(ModelId::default(), name));
        self.paper.selected = None;
        self.say(tr!("paper.added"), Tone::Info);
        self.after_switch(cx);
    }

    /// Opens a new document holding only a paper made from template `slug`.
    pub fn new_paper_doc(&mut self, slug: &str, cx: &mut Context<Self>) {
        let Some(template) = find_template(slug) else {
            return;
        };
        let mut project = Project::new(template.title.clone());
        project
            .papers
            .push(template.paper(ModelId("m1".into()), template.title.clone()));
        let mut doc = Document::from_project(self.new_doc_id(), project);
        self.seed_defaults(&mut doc);
        self.paper.selected = None;
        self.add_doc(doc, cx);
    }

    /// Asks for confirmation, then removes the open paper; the last thing in a project stays.
    pub(crate) fn remove_open_paper(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.paper() else { return };
        let project = doc.project_ref();
        if project.models.len() + project.papers.len() < 2 {
            self.say(tr!("paper.last"), Tone::Info);
            cx.notify();
            return;
        }
        let (id, name) = (paper.id.clone(), paper.name.clone());
        let confirm = crate::panels::confirm::Confirm::new(
            tr!("shell.model_remove_title", name = name),
            tr!("paper.remove_detail").to_string(),
            vec![
                (tr!("shell.remove"), crate::ui::Kind::Danger),
                (tr!("shell.cancel"), crate::ui::Kind::Quiet),
            ],
            1,
            move |this, choice, _, cx| {
                if choice != 0 {
                    return;
                }
                this.paper_commit(cx);
                if let Some(doc) = this.doc_mut() {
                    doc.remove_paper(&id);
                }
                this.paper.selected = None;
                this.say(tr!("shell.model_removed", name = name), Tone::Ok);
                this.after_switch(cx);
            },
        );
        self.ask(confirm, window, cx);
    }

    /// Asks where to save, then writes the open paper as PDF.
    pub(crate) fn export_paper_pdf(&mut self, cx: &mut Context<Self>) {
        self.paper_commit(cx);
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
            move |this, path, cx| {
                let Some(doc) = this.docs.iter().find(|d| d.id == id) else {
                    return;
                };
                let project = doc.project();
                let result = project
                    .paper(&paper_id)
                    .and_then(|paper| markup(paper, &project))
                    .ok_or_else(|| anyhow::anyhow!("{}", tr!("paper.no_aesthetic")))
                    .and_then(|markup| Ok(cardinal_paper::pdf(&markup, today())?))
                    .and_then(|bytes| crate::io::write_file(&path, &bytes));
                match result {
                    Ok(()) => this.say(
                        tr!("workspace.pdf_exported", path = path.display()),
                        Tone::Ok,
                    ),
                    Err(error) => this.say(
                        tr!("workspace.export_failed", error = format!("{error:#}")),
                        Tone::Error,
                    ),
                }
                cx.notify();
            },
        );
    }

    /// The paper view: the fixed toolbar over the pages.
    pub(crate) fn render_paper(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.paper_relayout(window, cx);
        let toolbar = self.render_paper_toolbar(tokens, cx);
        let pages = self.render_pages(tokens, cx);
        div()
            .id("paper")
            .key_context("Paper")
            .track_focus(&self.paper.focus)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                this.paper_key(event, window, cx)
            }))
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(toolbar)
            .child(pages)
            .into_any_element()
    }

    /// The pages, one under the other, with the text box and the selection drawn over theirs.
    fn render_pages(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let area = div()
            .id("paper-pages")
            .flex_1()
            .min_h(px(0.0))
            .bg(tokens.chrome)
            .track_scroll(&self.paper.scroll)
            .overflow_y_scrollbar();
        let Some(layout) = self.current_layout() else {
            let message = match self.paper.layout.as_ref().and_then(|l| l.error.clone()) {
                Some(error) => tr!("paper.layout_failed", error = error),
                None => tr!("paper.laying_out").to_string(),
            };
            return area
                .flex()
                .items_center()
                .justify_center()
                .text_color(tokens.text_muted)
                .child(SharedString::from(message))
                .into_any_element();
        };
        let bounds = self.paper.page_bounds.clone();
        bounds
            .borrow_mut()
            .resize(layout.pages.len(), Default::default());
        let selected = self.paper.selected;
        let editing = self.paper.editing.as_ref().map(|e| e.block);
        let zoom = ZOOM;
        let pages: Vec<AnyElement> = layout
            .pages
            .iter()
            .enumerate()
            .map(|(index, page)| {
                let cell = bounds.clone();
                let mut sheet = div()
                    .id(("paper-page", index))
                    .relative()
                    .flex_none()
                    .w(px(page.w * zoom))
                    .h(px(page.h * zoom))
                    .bg(gpui::white())
                    .shadow(vec![gpui::BoxShadow {
                        color: tokens.shadow,
                        offset: gpui::point(px(0.0), px(1.0)),
                        blur_radius: px(4.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                            this.paper_click(index, event.position, window, cx)
                        }),
                    )
                    .children(page.image.clone().map(|image| {
                        img(gpui::ImageSource::Render(image))
                            .size_full()
                            .object_fit(ObjectFit::Fill)
                    }))
                    .child(
                        canvas(
                            move |area, _, _| {
                                if let Some(slot) = cell.borrow_mut().get_mut(index) {
                                    *slot = area;
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    );
                if let Some(block) = selected.filter(|b| Some(*b) != editing) {
                    if let Some(rect) = layout.block_rect(block).filter(|r| r.page == index) {
                        sheet = sheet.child(
                            div()
                                .absolute()
                                .left(px(rect.x * zoom - 6.0))
                                .top(px(rect.y * zoom - 6.0))
                                .w(px(rect.w * zoom + 12.0))
                                .h(px(rect.h * zoom + 12.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(tokens.accent),
                        );
                    }
                }
                if let Some(block) = editing {
                    if let Some(rect) = layout.block_rect(block).filter(|r| r.page == index) {
                        sheet = sheet.children(self.render_block_editor(&rect, tokens, cx));
                    }
                }
                sheet.into_any_element()
            })
            .collect();
        area.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(PAGE_GAP))
                .py(px(PAGE_GAP))
                .children(pages),
        )
        .into_any_element()
    }

    /// The layout of the open paper, when its pages are drawn; an older layout of the same paper stands in while the
    /// next one is made.
    pub(crate) fn current_layout(&self) -> Option<&Layout> {
        let doc = self.doc()?;
        let paper = doc.active_paper.as_ref()?;
        self.paper
            .layout
            .as_ref()
            .filter(|l| l.doc == doc.id && &l.paper == paper && !l.pages.is_empty())
    }

    /// The block of the open paper that is selected or being written.
    pub(crate) fn selected_block(&self) -> Option<&cardinal_core::paper::Block> {
        let block = self.paper.selected?;
        self.doc()?.paper()?.block(block)
    }

    /// Delete removes the selected block that is not being written, and Enter starts writing it.
    fn paper_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.paper.editing.is_some() {
            return;
        }
        let Some(block) = self.paper.selected else {
            return;
        };
        match event.keystroke.key.as_str() {
            "delete" | "backspace" => {
                if let Some(doc) = self.doc_mut() {
                    doc.edit_paper(tr!("paper.edit.remove"), |paper| {
                        cardinal_core::paper::edit::remove_block(paper, block)
                    });
                }
                self.paper.selected = None;
                cx.stop_propagation();
                cx.notify();
            }
            "enter" => {
                self.paper_edit_block(block, None, window, cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

/// The bundled template `slug` in the content language.
fn find_template(slug: &str) -> Option<cardinal_paper::Template> {
    builtin_templates(cardinal_i18n::language())
        .into_iter()
        .filter_map(Result::ok)
        .find(|t| t.slug == slug)
}

/// The zoom of the pages as the status bar shows it.
pub(crate) const ZOOM_PERCENT: f32 = 100.0;
