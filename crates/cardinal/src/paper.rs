//! The paper editor, drawn in place of the canvas when the open document shows a paper.
//!
//! Typst lays the paper out ([`layout`]); the pages are drawn from its SVG, rasterized off the main thread and kept
//! per page. The text is written right on the pages, as in a word processor ([`text`]): a click places the caret
//! from the glyphs Typst laid out, a drag selects across blocks and pages. The fixed toolbar, the Insert menu and
//! the "/" menu insert blocks ([`toolbar`], [`insert`], [`editor`]); the side panel shows the paper's properties
//! and comments ([`props`]). The middle button scrolls as on Windows ([`autoscroll`]).
//!
//! Typing and deleting at the caret join into one undo step per word (`Document::edit_paper_text`); every other
//! change is one step of `Document::edit_paper`.

mod ahead;
mod autoscroll;
mod clipboard;
pub(crate) mod comments;
mod cover;
mod cover_cache;
mod editor;
mod insert;
pub(crate) mod layout;
mod links;
mod orphan;
mod pdf;
pub(crate) use pdf::PaperFormat;
mod props;
#[cfg(test)]
mod tests;
pub(crate) mod text;
pub(crate) mod toolbar;

use crate::theme::tokens::{inset, space, FOCUS_RING};
use crate::ui;
use std::rc::Rc;

use cardinal_core::paper::{BlockId, BlockKind, Paper, Status};
use cardinal_core::presentation::DiagramCrop;
use cardinal_core::project::{ModelId, Project};
use cardinal_i18n::tr;
use cardinal_paper::{
    builtin_templates, Aesthetic, CalloutLabels, Date, Labels, LiveLabels, LookLabels,
};
use gpui::{
    canvas, div, img, prelude::*, px, AnyElement, Context, Entity, FocusHandle, MouseButton,
    ObjectFit, ScrollHandle, SharedString, Styled, Window,
};
use gpui_component::input::{InputEvent, InputState, TextareaState};

use crate::doc::Document;
use crate::theme::Tokens;
use crate::workspace::{Tone, Workspace};

use layout::Layout;

/// The aesthetic a paper without one is drawn in.
const DEFAULT_AESTHETIC: &str = "especime";
/// The template a paper added from the project starts from.
pub(crate) const BLANK_TEMPLATE: &str = "em-branco";
/// Screen pixels per Typst point at 100%: a point is 1/72 inch and a pixel 1/96.
const ZOOM: f32 = 96.0 / 72.0;
/// Gap between pages, and around them.
const PAGE_GAP: f32 = space::SECTIONS;
/// The zoom levels the status bar offers, as fractions of 100%.
pub(crate) const ZOOM_LEVELS: [f32; 7] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
/// Space kept above a block the view scrolls to.
const SCROLL_MARGIN: f32 = 80.0;
/// At this zoom and below the pages are laid out in rows, as thumbnails.
const GRID_ZOOM: f32 = 0.5;

/// Editor state of the paper view, kept on the workspace so it survives tab switches.
pub struct PaperState {
    /// Writing on the page that is not in the document: pending styles, the drag, the composition, the blink.
    pub(crate) text: text::TextState,
    /// The middle button's autoscroll, while it goes on.
    pub(crate) autoscroll: Option<autoscroll::Autoscroll>,
    /// The block the toolbar and the properties act on: the one the caret is in or the last one clicked.
    pub selected: Option<BlockId>,
    /// The "/" menu, while it is open.
    pub(crate) slash: Option<editor::Slash>,
    /// The Insert menu or the project's diagrams, while open.
    pub(crate) insert: Option<insert::InsertMenu>,
    /// When the Insert menu last closed, so the click on its button that closed it does not open it again.
    pub(crate) insert_closed: Option<web_time::Instant>,
    /// Where the Insert button was drawn, which the menu opens under.
    pub(crate) insert_button: Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>,
    /// The search box of the project's diagrams.
    pub(crate) picker_search: Entity<InputState>,
    /// The pages last laid out, and the work laying out the next ones.
    pub(crate) layout: Option<Layout>,
    /// The edit of the caret's line drawn over those pages until the next layout lands.
    pub(crate) ahead: Option<ahead::Ahead>,
    pub(crate) pending: layout::Pending,
    /// Compiled pages kept across template, aesthetic and undo switches while a paper is open.
    pub(crate) layout_cache: layout::LayoutCache,
    /// Recently rasterized page pictures, keyed by the hash of their page and the scale.
    pub(crate) image_cache: layout::ImageCache,
    /// Cached diagram SVGs used while building Typst markup.
    pub(crate) diagram_svgs: layout::DiagramSvgCache,
    /// The Typst world of the paper last laid out, so the next layout of it is incremental.
    pub(crate) sessions: layout::Sessions,
    /// The page being drawn in the background.
    pub(crate) drawing: layout::Drawing,
    /// Focus of the pages, which takes the keys and the platform's text input while writing.
    pub focus: FocusHandle,
    pub scroll: ScrollHandle,
    /// A page to bring into view on the next frame.
    pub(crate) scroll_to: Option<usize>,
    /// Zoom of the pages, as a fraction of 100%.
    pub(crate) zoom: f32,
    /// The point of a page to keep under the pointer on the next frame, after a zoom by the wheel.
    pub(crate) zoom_anchor: Option<ZoomAnchor>,
    /// Where each page was drawn in the last frame, for finding what a click hit.
    pub(crate) page_bounds: Rc<std::cell::RefCell<Vec<gpui::Bounds<gpui::Pixels>>>>,
    /// The boxes of the properties and the paper they were filled from.
    pub name_input: Entity<InputState>,
    /// The boxes of the selected diagram's cropped area (x, y, width, height) and what they were filled from.
    pub(crate) crop_inputs: [Entity<InputState>; 4],
    pub(crate) crop_of: Option<(u64, BlockId, u64)>,
    pub code_input: Entity<InputState>,
    pub version_input: Entity<InputState>,
    pub date_input: Entity<InputState>,
    pub highlight_input: Entity<InputState>,
    /// The box a cover text is typed in on the page, and which text it is.
    pub(crate) cover_input: Entity<TextareaState>,
    pub(crate) cover_edit: Option<cover::CoverEdit>,
    /// The page the pointer is on, whose cover shows the places of its empty texts.
    pub(crate) cover_hover: Option<usize>,
    /// Keyboard focus of the places the cover keeps for an empty code and an empty version.
    pub(crate) cover_focus: [(cardinal_paper::CoverKey, FocusHandle); 2],
    pub(crate) props_of: Option<(u64, ModelId, u64)>,
    /// The PDF being written or the reason the last one failed.
    /// The choice of a link's target, the card of a link that leads nowhere, and its search box.
    pub(crate) link: Option<links::LinkPicker>,
    pub(crate) broken: Option<links::BrokenCard>,
    pub(crate) link_search: Entity<InputState>,
    /// The block a followed link came from, the one it marked and since when, and the one to scroll to.
    pub(crate) back: Option<BlockId>,
    pub(crate) flash: Option<(BlockId, web_time::Instant)>,
    pub(crate) scroll_block: Option<BlockId>,
    pub(crate) pdf: Option<pdf::PdfJob>,
    /// The choices of the PDF dialog while it is open, and the box of its file name.
    pub(crate) pdf_dialog: Option<pdf::PdfDialog>,
    pub(crate) file_input: Entity<InputState>,
    /// Covers of the templates on the start screen, drawn once.
    pub(crate) covers: layout::Covers,
    /// Whether the pages and previews were drawn for the dark theme.
    pub(crate) dark: bool,
    _subs: Vec<gpui::Subscription>,
}

impl PaperState {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let field = |window: &mut Window, cx: &mut Context<Workspace>| {
            cx.new(|cx| InputState::new(window, cx))
        };
        let name_input = field(window, cx);
        let code_input = field(window, cx);
        let version_input = field(window, cx);
        let date_input = field(window, cx);
        let highlight_input = field(window, cx);
        let cover_input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .submit_on_enter(true)
        });
        let file_input = field(window, cx);
        let link_search =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr!("paper.link.search")));
        let crop_inputs = [(); 4].map(|_| field(window, cx));
        let mut subs = Vec::new();
        for input in &crop_inputs {
            subs.push(
                cx.subscribe(input, |this: &mut Workspace, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                        this.paper_crop_done(cx);
                    }
                }),
            );
        }
        for (input, which) in [
            (&name_input, props::Field::Name),
            (&code_input, props::Field::Code),
            (&version_input, props::Field::Version),
            (&date_input, props::Field::Date),
            (&highlight_input, props::Field::Highlight),
        ] {
            subs.push(cx.subscribe(
                input,
                move |this: &mut Workspace, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                        this.paper_field_done(which, cx);
                    }
                },
            ));
        }
        subs.push(cx.subscribe_in(
            &cover_input,
            window,
            |this: &mut Workspace, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => {
                    this.paper_cover_done(cx);
                    this.paper.focus.focus(window, cx);
                }
                InputEvent::Blur => this.paper_cover_done(cx),
                _ => {}
            },
        ));
        let picker_search = cx
            .new(|cx| InputState::new(window, cx).placeholder(tr!("paper.insert.search_project")));
        subs.push(
            cx.subscribe(&picker_search, |_, _, event: &InputEvent, cx| {
                if let InputEvent::Change = event {
                    cx.notify();
                }
            }),
        );
        Self {
            text: Default::default(),
            autoscroll: None,
            selected: None,
            slash: None,
            insert: None,
            insert_closed: None,
            insert_button: Default::default(),
            picker_search,
            layout: None,
            ahead: None,
            pending: Default::default(),
            layout_cache: Default::default(),
            image_cache: Default::default(),
            diagram_svgs: Default::default(),
            sessions: Default::default(),
            drawing: Default::default(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            scroll_to: None,
            zoom: 1.0,
            zoom_anchor: None,
            page_bounds: Default::default(),
            name_input,
            crop_inputs,
            crop_of: None,
            code_input,
            version_input,
            date_input,
            highlight_input,
            cover_input,
            cover_edit: None,
            cover_hover: None,
            cover_focus: [
                cardinal_paper::CoverKey::Code,
                cardinal_paper::CoverKey::Version,
            ]
            .map(|key| (key, cx.focus_handle())),
            props_of: None,
            link: None,
            broken: None,
            link_search,
            back: None,
            flash: None,
            scroll_block: None,
            pdf: None,
            pdf_dialog: None,
            file_input,
            covers: Default::default(),
            dark: false,
            _subs: subs,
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

/// Today's date as the cover's date label shows it when the paper gives none.
pub(crate) fn today_label() -> String {
    let date = today();
    format!("{:02}.{:02}.{}", date.day, date.month, date.year)
}

/// The aesthetic `paper` is drawn in, or the default one when it names none or one that is not bundled.
pub(crate) fn aesthetic_of(paper: &Paper) -> Option<Aesthetic> {
    aesthetic_named(&paper.props.aesthetic)
}

/// The bundled aesthetic `slug`, or the default one when `slug` is empty or names none that is bundled.
pub(crate) fn aesthetic_named(slug: &str) -> Option<Aesthetic> {
    let named = Some(slug).filter(|slug| !slug.is_empty());
    named
        .and_then(Aesthetic::builtin)
        .and_then(Result::ok)
        .or_else(|| Aesthetic::builtin(DEFAULT_AESTHETIC).and_then(Result::ok))
}

/// The kind of document template `slug` makes, in the content language, or nothing for the blank one and unknown
/// ones.
pub(crate) fn template_kind(slug: &str) -> String {
    if slug.is_empty() || slug == BLANK_TEMPLATE {
        return String::new();
    }
    find_template(slug).map(|t| t.kind).unwrap_or_default()
}

/// A paper's status in words.
pub(crate) fn status_label(status: Status) -> &'static str {
    match status {
        Status::Draft => tr!("paper.status.draft"),
        Status::Review => tr!("paper.status.review"),
        Status::Approved => tr!("paper.status.approved"),
    }
}

/// The word over a callout of each tone, in the content language.
pub(crate) fn callout_labels() -> CalloutLabels {
    CalloutLabels {
        note: tr!("paper.callout.note").into(),
        tip: tr!("paper.callout.tip").into(),
        warning: tr!("paper.callout.warning").into(),
        danger: tr!("paper.callout.danger").into(),
    }
}

/// The words the layout prints that are not in the paper, in the content language.
pub(crate) fn labels(paper: &Paper) -> Labels {
    labels_of_kind(template_kind(&paper.props.template), paper.props.status)
}

/// The words the layout prints that are not in the content, for a document of kind `kind` in status `status`.
pub(crate) fn labels_of_kind(kind: String, status: Status) -> Labels {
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
pub(crate) fn has_cover(paper: &Paper) -> bool {
    paper.props.template != BLANK_TEMPLATE
}

/// The Typst markup of `paper`, with its linked diagrams drawn as they are now in `project`, as it prints: on light
/// paper whatever the theme.
pub(crate) fn markup(paper: &Paper, project: &Project) -> Option<cardinal_paper::Markup> {
    markup_cached(paper, project, &layout::DiagramSvgCache::default(), false)
}

/// The markup of `paper` as the screen shows it: on a dark sheet with the diagrams in the dark palette when `dark`.
pub(crate) fn markup_on_screen(
    paper: &Paper,
    project: &Project,
    dark: bool,
) -> Option<cardinal_paper::Markup> {
    markup_cached(paper, project, &layout::DiagramSvgCache::default(), dark)
}

/// Like [`markup_on_screen`], reusing and updating cached diagram SVGs in `svgs`, which must all be of the same tone.
pub(crate) fn markup_cached(
    paper: &Paper,
    project: &Project,
    svgs: &layout::DiagramSvgCache,
    dark: bool,
) -> Option<cardinal_paper::Markup> {
    let aesthetic = aesthetic_of(paper)?;
    let aesthetic = if dark {
        aesthetic.on_dark(DARK_SHEET)
    } else {
        aesthetic
    };
    let labels = labels(paper);
    let cover = has_cover(paper);
    let svg = |model: &ModelId, crop: &DiagramCrop| -> Option<Vec<u8>> {
        let diagram = &project.model(model)?.diagram;
        if let Some(hit) = svgs.get(model, diagram, *crop) {
            return Some(hit);
        }
        let bytes = diagram_svg_in(project, model, crop, dark)?;
        svgs.insert(model.clone(), diagram.clone(), *crop, bytes.clone());
        Some(bytes)
    };
    Some(cardinal_paper::to_typst_with_cover(
        paper, project, &aesthetic, &labels, &svg, cover,
    ))
}

/// The color behind a page while its picture is drawn, and around a preview of one: the sheet the page itself is
/// drawn on, white or [`DARK_SHEET`].
pub(crate) fn sheet(tokens: &crate::theme::Tokens) -> gpui::Rgba {
    if tokens.dark {
        tokens.panel
    } else {
        gpui::white().into()
    }
}

/// The sheet a document is drawn on in the dark theme: the dark theme's panel, one step below the desk around it.
pub(crate) const DARK_SHEET: &str = "#111111";

/// The SVG of the part `crop` of model `model` of `project` as a printed paper draws it.
pub(crate) fn diagram_svg(
    project: &Project,
    model: &ModelId,
    crop: &DiagramCrop,
) -> Option<Vec<u8>> {
    diagram_svg_in(project, model, crop, false)
}

/// [`diagram_svg`], in the dark palette when `dark`.
pub(crate) fn diagram_svg_in(
    project: &Project,
    model: &ModelId,
    crop: &DiagramCrop,
    dark: bool,
) -> Option<Vec<u8>> {
    let diagram = &project.model(model)?.diagram;
    let area = match crop {
        DiagramCrop::Whole => None,
        DiagramCrop::Area(area) => Some(*area),
    };
    let tokens = if dark {
        crate::theme::Tokens::dark()
    } else {
        crate::theme::Tokens::light()
    };
    Some(crate::render::export::svg_area_in(diagram, area, &tokens).into_bytes())
}

/// The PNG of the part `crop` of model `model` of `project`, for formats that cannot embed SVG.
pub(crate) fn diagram_png(
    project: &Project,
    model: &ModelId,
    crop: &DiagramCrop,
) -> Option<Vec<u8>> {
    let diagram = &project.model(model)?.diagram;
    let area = match crop {
        DiagramCrop::Whole => None,
        DiagramCrop::Area(area) => Some(*area),
    };
    crate::render::export::png_area(diagram, area, 2.0).ok()
}

/// A point on page `page`, `x` and `y` points from its corner, that stays at window position `at` through a zoom.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ZoomAnchor {
    page: usize,
    x: f32,
    y: f32,
    at: gpui::Point<gpui::Pixels>,
}

impl Workspace {
    /// Whether the editor shows a paper instead of the canvas.
    pub(crate) fn paper_is_open(&self) -> bool {
        self.doc().is_some_and(|d| d.active_paper.is_some())
    }

    /// Screen pixels per Typst point at the current zoom.
    fn paper_scale(&self) -> f32 {
        ZOOM * self.paper.zoom
    }

    /// Whether the pages are drawn in rows, as thumbnails.
    pub(crate) fn paper_grid(&self) -> bool {
        self.paper.zoom <= GRID_ZOOM
    }

    /// Sets the zoom of the pages, keeping the current page in view.
    pub(crate) fn set_paper_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        let page = self.paper_current_page();
        self.paper.zoom = zoom.clamp(0.1, 4.0);
        if !self.paper_grid() {
            self.paper.scroll_to = Some(page);
        }
        cx.notify();
    }

    /// Zooms the pages keeping the point under `at`, a window position, where it is.
    pub(crate) fn zoom_paper_at(&mut self, zoom: f32, at: gpui::Point<gpui::Pixels>, cx: &mut Context<Self>) {
        let scale = self.paper_scale();
        let anchor = {
            let bounds = self.paper.page_bounds.borrow();
            bounds
                .iter()
                .enumerate()
                .filter(|(_, b)| b.size.height > px(0.0))
                .min_by(|(_, a), (_, b)| {
                    let gap = |r: &gpui::Bounds<gpui::Pixels>| {
                        f32::from((r.top() - at.y).max(at.y - r.bottom()).max(px(0.0)))
                    };
                    gap(a).total_cmp(&gap(b))
                })
                .map(|(page, b)| ZoomAnchor {
                    page,
                    x: f32::from(at.x - b.origin.x) / scale,
                    y: f32::from(at.y - b.origin.y) / scale,
                    at,
                })
        };
        if self.paper_grid() || anchor.is_none() {
            self.set_paper_zoom(zoom, cx);
            return;
        }
        self.paper.zoom = zoom.clamp(0.1, 4.0);
        self.paper.zoom_anchor = anchor;
        cx.notify();
    }

    /// Listens, over the whole editor, for the wheel held with Ctrl, which zooms the pages instead of scrolling them.
    /// It listens before the page area does, so the pages do not also scroll.
    fn paper_wheel_zoom(&self, cx: &mut Context<Self>) -> AnyElement {
        let workspace = cx.entity();
        gpui::canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                window.on_mouse_event(move |event: &gpui::ScrollEvent, phase, window, cx| {
                    if phase != gpui::DispatchPhase::Capture || !bounds.contains(&event.position) {
                        return;
                    }
                    let Some(factor) = crate::canvas::input::wheel_zoom(event) else {
                        return;
                    };
                    window.prevent_default();
                    cx.stop_propagation();
                    workspace.update(cx, |this, cx| {
                        let zoom = this.paper.zoom * factor;
                        this.zoom_paper_at(zoom, event.position, cx)
                    });
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }

    /// Opens paper `id` of the active document in the editor.
    pub fn open_paper(&mut self, id: &ModelId, cx: &mut Context<Self>) {
        self.finish_recorded_move();
        self.paper_commit(cx);
        if let Some(doc) = self.doc_mut() {
            if doc.open_paper(id) {
                self.paper.selected = None;
                self.paper.insert = None;
                self.after_switch(cx);
            }
        }
    }

    /// Adds a paper from the blank template to the active document's project and opens it.
    pub fn add_paper(&mut self, cx: &mut Context<Self>) {
        self.finish_recorded_move();
        let Some(template) = find_template(BLANK_TEMPLATE) else {
            return;
        };
        self.paper_commit(cx);
        let Some(doc) = self.doc_mut() else { return };
        doc.add_paper(template.paper(ModelId::default(), tr!("paper.untitled")));
        self.paper.selected = None;
        self.say(crate::workspace::said!(tr!("paper.added")), Tone::Info);
        self.after_switch(cx);
    }

    /// Opens a new document holding only a paper made from template `slug`.
    pub fn new_paper_doc(&mut self, slug: &str, cx: &mut Context<Self>) {
        let Some(template) = find_template(slug) else {
            return;
        };
        let name = if slug == BLANK_TEMPLATE {
            tr!("paper.untitled").to_string()
        } else {
            template.name.clone()
        };
        let mut project = Project::new(name.clone());
        project
            .papers
            .push(template.paper(ModelId("m1".into()), name));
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
            self.say(crate::workspace::said!(tr!("paper.last")), Tone::Info);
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
                this.say(
                    crate::workspace::said!(tr!("shell.model_removed", name = name)),
                    Tone::Ok,
                );
                this.after_switch(cx);
            },
        );
        self.ask(confirm, window, cx);
    }

    /// The page in the middle of the view, counted from 0: the one the status bar names.
    pub(crate) fn paper_current_page(&self) -> usize {
        let Some(layout) = self.current_layout() else {
            return 0;
        };
        if self.paper_grid() {
            return self
                .paper
                .selected
                .and_then(|b| layout.page_of(b))
                .unwrap_or(0);
        }
        let scale = self.paper_scale();
        let view = self.paper.scroll.bounds().size.height;
        let middle = -f32::from(self.paper.scroll.offset().y) + f32::from(view) / 2.0;
        let mut top = PAGE_GAP;
        let mut current = 0;
        for (index, page) in layout.pages.iter().enumerate() {
            if top > middle {
                break;
            }
            current = index;
            top += page.h * scale + PAGE_GAP;
        }
        current
    }

    /// The paper view: the fixed toolbar over the pages, with the PDF notice and the Insert menu over them.
    pub(crate) fn render_paper(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.paper_relayout(window, cx);
        self.paper_draw_pages(cx);
        self.paper_update_ahead(window);
        self.paper_autoscroll_frame(window);
        let toolbar = self.render_paper_toolbar(tokens, window, cx);
        // The pages scroll on their own element with the paper's handle, so the caret, the page count and the
        // autoscroll read and move the scroll the reader sees; a kit scroll area would scroll a wrapper instead.
        let pages = div()
            .relative()
            .flex_1()
            .min_h(px(0.0))
            .child(self.render_pages(tokens, window, cx))
            .child(gpui_component::scroll::Scrollbar::new(&self.paper.scroll));
        let toast = self.render_pdf_toast(tokens, window, cx);
        let menu = self.render_insert_menu(tokens, cx);
        let links = self.render_link_layers(tokens, cx);
        let anchor = self.render_autoscroll_anchor(tokens);
        let entity = cx.entity();
        let focus = self.paper.focus.clone();
        let input = canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                window.handle_input(
                    &focus,
                    gpui::ElementInputHandler::new(bounds, entity.clone()),
                    cx,
                );
                let moved = entity.clone();
                window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, _, cx| {
                    if phase != gpui::DispatchPhase::Bubble {
                        return;
                    }
                    moved.update(cx, |this, cx| {
                        if event.pressed_button == Some(MouseButton::Middle) {
                            this.paper_middle_held(event.position);
                        }
                        let left = event.pressed_button == Some(MouseButton::Left);
                        this.paper_pointer_moved(event.position, left, cx)
                    });
                });
                let released = entity.clone();
                window.on_mouse_event(move |event: &gpui::MouseUpEvent, phase, _, cx| {
                    if phase != gpui::DispatchPhase::Bubble {
                        return;
                    }
                    released.update(cx, |this, cx| match event.button {
                        MouseButton::Left => this.paper_mouse_up(),
                        MouseButton::Middle => this.paper_middle_up(cx),
                        _ => {}
                    });
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        div()
            .id("paper")
            .key_context("Paper")
            .track_focus(&self.paper.focus)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                this.paper_key(event, window, cx)
            }))
            .relative()
            .flex_1()
            .min_w(px(0.0))
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .child(input)
            .child(toolbar)
            .child(pages)
            .child(self.paper_wheel_zoom(cx))
            .children(toast)
            .children(menu)
            .children(links)
            .children(anchor)
            .into_any_element()
    }

    /// The pages on the desk: one under the other, or in rows when zoomed far out, with the selection, the caret
    /// and the comment pins drawn over them.
    fn render_pages(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let desk = tokens.recessed;
        let grid = self.paper_grid();
        let area = div()
            .id("paper-pages")
            .size_full()
            .bg(desk)
            .track_scroll(&self.paper.scroll)
            .on_scroll(cx.listener(|_, _, _, cx| cx.notify()))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                    this.paper_middle_down(event.position, cx)
                }),
            )
            .when(self.paper.autoscroll.is_some(), |area| {
                area.cursor(gpui::CursorStyle::ResizeUpDown)
            })
            .overflow_scroll();
        let scroll_to = self.paper.scroll_to.take();
        let scroll_block = self.paper.scroll_block.take();
        let anchor = self.paper.zoom_anchor.take().filter(|_| !grid);
        if self.current_layout().is_none() {
            self.paper.scroll_to = scroll_to;
            self.paper.scroll_block = scroll_block;
        }
        let Some(layout) = self.current_layout() else {
            let message = match self.paper.layout.as_ref().and_then(|l| l.error.clone()) {
                Some(error) => tr!("paper.layout_failed", error = error),
                None => String::new(),
            };
            return area
                .flex()
                .items_center()
                .justify_center()
                .text_color(tokens.text_muted)
                .child(SharedString::from(message))
                .into_any_element();
        };
        let scale = self.paper_scale();
        if let Some(rect) = scroll_block.and_then(|block| layout.block_rect(block)) {
            let above: f32 = layout
                .pages
                .iter()
                .take(rect.page)
                .map(|p| p.h * scale + PAGE_GAP)
                .sum();
            let top = above + rect.y * scale - SCROLL_MARGIN;
            self.paper
                .scroll
                .set_offset(gpui::point(px(0.0), px(-top.max(0.0))));
        }
        let view = self.paper.scroll.bounds();
        let widest = layout.pages.iter().map(|p| p.w * scale).fold(0.0, f32::max);
        let column = f32::from(view.size.width).max(widest + 2.0 * PAGE_GAP);
        let page_top = |page: usize| -> f32 {
            PAGE_GAP
                + layout
                    .pages
                    .iter()
                    .take(page)
                    .map(|p| p.h * scale + PAGE_GAP)
                    .sum::<f32>()
        };
        if let Some(page) = scroll_to {
            let left = (column - f32::from(view.size.width)) / 2.0;
            let top = page_top(page) - PAGE_GAP;
            self.paper
                .scroll
                .set_offset(gpui::point(px(-left), px(-top)));
        }
        if let Some((anchor, page)) = anchor.and_then(|a| Some((a, layout.pages.get(a.page)?))) {
            let left = (column - page.w * scale) / 2.0 + anchor.x * scale;
            let top = page_top(anchor.page) + anchor.y * scale;
            let x = left - f32::from(anchor.at.x - view.origin.x);
            let y = top - f32::from(anchor.at.y - view.origin.y);
            self.paper
                .scroll
                .set_offset(gpui::point(px(-x.max(0.0)), px(-y.max(0.0))));
        }
        let bounds = self.paper.page_bounds.clone();
        bounds
            .borrow_mut()
            .resize(layout.pages.len(), Default::default());
        let selected = self.paper.selected;
        let caret = self.paper_caret();
        let focused = self.paper.focus.is_focused(window);
        let ahead = self.paper_ahead().is_some();
        let map = self
            .paper_ahead()
            .map_or_else(|| layout.text.clone(), |ahead| ahead.map.clone());
        let marks = self.paper_text_marks(
            &map,
            caret,
            focused,
            focused && self.paper.text.caret_on,
            tokens,
        );
        let slash_at = self
            .paper
            .slash
            .is_some()
            .then(|| caret.and_then(|c| map.caret(&c.focus)))
            .flatten();
        let current = self.paper_current_page();
        let laying_out = self.paper_laying_out();
        let dim_after = (laying_out && !ahead)
            .then(|| selected.and_then(|b| layout.page_of(b)))
            .flatten();
        let pins = self.paper_pins();
        let orphans = self.orphan_blocks();
        let flash = self.paper.flash;
        let diagram_selected = self
            .selected_block()
            .is_some_and(|b| matches!(b.kind, cardinal_core::paper::BlockKind::Diagram { .. }));
        let mut pages: Vec<AnyElement> = Vec::with_capacity(layout.pages.len());
        for (index, page) in layout.pages.iter().enumerate() {
            let cell = bounds.clone();
            let mut sheet = div()
                .id(("paper-page", index))
                .relative()
                .flex_none()
                .w(px(page.w * scale))
                .h(px(page.h * scale))
                .bg(sheet(tokens))
                .shadow(vec![ring(tokens.hairline_strong, 0.67)])
                .when(dim_after.is_some_and(|after| index > after), |sheet| {
                    sheet.opacity(0.35)
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                        this.paper_mouse_down(index, event, window, cx)
                    }),
                )
                .children(page.image.clone().map(|image| {
                    img(gpui::ImageSource::Render(image))
                        .size_full()
                        .object_fit(ObjectFit::Fill)
                }))
                .children(self.render_ahead(index, scale))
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
                    .top_0()
                    .left_0()
                    .size_full(),
                );
            if grid {
                let label_color = if index == current {
                    tokens.text
                } else {
                    tokens.text_muted
                };
                let thumbnail = div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(space::RELATED))
                    .child(
                        div()
                            .relative()
                            .child(sheet)
                            .when(index == current, |frame| {
                                frame.child(
                                    div()
                                        .absolute()
                                        .top(px(-4.0))
                                        .left(px(-4.0))
                                        .w(px(page.w * scale + 8.0))
                                        .h(px(page.h * scale + 8.0))
                                        .rounded(ui::radius(ui::Component::Chip))
                                        .border(px(FOCUS_RING))
                                        .border_color(tokens.accent),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(ui::text_size(ui::TextRole::Label))
                            .text_color(label_color)
                            .child(SharedString::from((index + 1).to_string())),
                    );
                pages.push(thumbnail.into_any_element());
                continue;
            }
            if let Some(block) = selected.filter(|_| caret.is_none()) {
                if let Some(rect) = layout.block_rect(block).filter(|r| r.page == index) {
                    let (left, top) = (rect.x * scale - 6.0, rect.y * scale - 6.0);
                    let (w, h) = (rect.w * scale + 12.0, rect.h * scale + 12.0);
                    sheet = sheet.child(
                        div()
                            .absolute()
                            .left(px(left))
                            .top(px(top))
                            .w(px(w))
                            .h(px(h))
                            .rounded(ui::radius(ui::Component::Chip))
                            .border(px(FOCUS_RING))
                            .border_color(tokens.accent),
                    );
                    if diagram_selected {
                        let middle = top + h / 2.0 - 4.0;
                        for x in [left - 4.0, left + w - 4.0] {
                            sheet = sheet.child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px(middle))
                                    .size(px(8.0))
                                    .rounded(ui::radius(ui::Component::Chip))
                                    .bg(gpui::white())
                                    .border(px(FOCUS_RING))
                                    .border_color(tokens.accent),
                            );
                        }
                    }
                }
            }
            if let Some((block, _)) = flash {
                if let Some(rect) = layout.block_rect(block).filter(|r| r.page == index) {
                    sheet = sheet.child(
                        div()
                            .absolute()
                            .left(px(rect.x * scale - 8.0))
                            .top(px(rect.y * scale - 8.0))
                            .w(px(rect.w * scale + 16.0))
                            .h(px(rect.h * scale + 16.0))
                            .rounded(ui::radius(ui::Component::Chip))
                            .bg(gpui::Rgba {
                                a: 0.12,
                                ..tokens.danger
                            })
                            .border(px(FOCUS_RING))
                            .border_color(tokens.danger),
                    );
                }
            }
            sheet = sheet.children(self.render_cover_fields(index, page.w, scale, tokens, cx));
            if layout.ghosts.iter().any(|ghost| ghost.field.page == index) {
                sheet = sheet
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        this.paper_cover_hover(index, *over, cx)
                    }))
                    .children(self.render_cover_ghosts(index, page.w, scale, tokens, window, cx));
            }
            for mark in marks.iter().filter(|m| m.page == index) {
                let caret = mark.w == 0.0;
                let w = if caret { 1.5 } else { mark.w * scale };
                let left = mark.x * scale - if caret { 0.75 } else { 0.0 };
                sheet = sheet.child(
                    div()
                        .absolute()
                        .left(px(left))
                        .top(px(mark.y * scale))
                        .w(px(w))
                        .h(px(mark.h * scale))
                        .bg(mark.color),
                );
            }
            if let Some(rect) = slash_at.filter(|r| r.page == index) {
                let top = (rect.y + rect.h) * scale + 6.0;
                sheet = sheet.children(self.render_slash_menu(rect.x * scale, top, tokens, cx));
            }
            for (block, removed) in &orphans {
                if let Some(rect) = layout.block_rect(*block).filter(|r| r.page == index) {
                    sheet = sheet.child(self.render_orphan_card(
                        *block,
                        removed.as_ref(),
                        &rect,
                        scale,
                        tokens,
                        cx,
                    ));
                }
            }
            for (number, block) in pins.iter() {
                let Some(rect) = layout.block_rect(*block).filter(|r| r.page == index) else {
                    continue;
                };
                let block = *block;
                sheet = sheet.child(
                    div()
                        .id(SharedString::from(format!("paper-pin-{number}")))
                        .absolute()
                        .left(px(page.w * scale + 14.0 * scale))
                        .top(px(rect.y * scale))
                        .size(px(20.0))
                        .rounded_tl(ui::radius(ui::Component::Control))
                        .rounded_tr(ui::radius(ui::Component::Control))
                        .rounded_br(ui::radius(ui::Component::Control))
                        .rounded_bl(ui::radius(ui::Component::Chip))
                        .bg(tokens.text)
                        .text_color(tokens.on_primary)
                        .text_size(ui::text_size(ui::TextRole::Chip))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.paper_commit(cx);
                            this.paper.selected = Some(block);
                            this.side = crate::panels::side::Side::Comments;
                            this.settings.side_hidden = false;
                            cx.notify();
                        }))
                        .child(SharedString::from(number.to_string())),
                );
            }
            pages.push(sheet.into_any_element());
        }
        let area = if grid {
            area.flex()
                .flex_row()
                .flex_wrap()
                .justify_center()
                .content_start()
                .gap_x(px(space::SECTIONS))
                .gap_y(px(space::REGION))
                .p(px(inset::PAGE))
        } else {
            // The column is as wide as the view or the widest page, so a zoomed page scrolls sideways from its edge.
            return area
                .flex()
                .items_start()
                .child(
                    div()
                        .flex_none()
                        .min_w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(PAGE_GAP))
                        .p(px(PAGE_GAP))
                        .children(pages),
                )
                .into_any_element();
        };
        area.children(pages).into_any_element()
    }

    /// Whether the open paper changed since its pages were last laid out.
    pub(crate) fn paper_laying_out(&self) -> bool {
        let Some(doc) = self.doc() else { return false };
        self.current_layout().is_some_and(|l| l.rev != doc.rev) || self.current_layout().is_none()
    }

    /// The revision of the open paper whose text the pages show.
    #[cfg(feature = "perf")]
    pub(crate) fn paper_shown_rev(&self) -> u64 {
        match (self.paper_ahead(), self.current_layout()) {
            (Some(ahead), _) => ahead.rev,
            (None, Some(layout)) => layout.rev,
            (None, None) => 0,
        }
    }

    /// The open comment threads pinned to blocks of the open paper, numbered in reading order.
    fn paper_pins(&self) -> Vec<(usize, BlockId)> {
        let Some(doc) = self.doc() else {
            return Vec::new();
        };
        let Some(paper) = doc.paper() else {
            return Vec::new();
        };
        let comments = &doc.project_ref().comments;
        let mut blocks: Vec<BlockId> = comments
            .iter()
            .filter(|c| c.model == paper.id && c.reply_to.is_none() && !c.resolved)
            .filter_map(|c| c.block)
            .collect();
        blocks.sort_by_key(|b| paper.index_of(*b));
        blocks.dedup();
        blocks
            .into_iter()
            .enumerate()
            .map(|(i, b)| (i + 1, b))
            .collect()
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

    /// The keys of writing while the caret is on the page; without a caret, Delete removes the selected block and
    /// Enter starts a paragraph after it.
    fn paper_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.keystroke.key == "escape" && self.paper.cover_edit.is_some() {
            self.paper_cover_cancel(window, cx);
            cx.stop_propagation();
            return;
        }
        if event.keystroke.key == "escape" && self.paper.insert.take().is_some() {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if !self.paper.focus.is_focused(window) {
            return;
        }
        if self.paper_text_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        if self.paper_caret().is_some() {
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
                let next = self.paper_step(tr!("paper.edit.insert"), |paper| {
                    cardinal_core::paper::edit::insert_block(
                        paper,
                        Some(block),
                        BlockKind::paragraph(""),
                    )
                });
                if let Some(next) = next {
                    self.paper_edit_block(next, Some(0), window, cx);
                }
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

/// A ring drawn around an element, `width` pixels wide, like a CSS `box-shadow` with no blur.
pub(crate) fn ring(color: gpui::Rgba, width: f32) -> gpui::BoxShadow {
    gpui::BoxShadow {
        color: color.into(),
        offset: gpui::point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(width),
        inset: false,
    }
}

/// The bundled template `slug` in the content language.
pub(crate) fn find_template(slug: &str) -> Option<cardinal_paper::Template> {
    builtin_templates(cardinal_i18n::language())
        .into_iter()
        .filter_map(Result::ok)
        .find(|t| t.slug == slug)
}
