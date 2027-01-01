//! The screenshots of `CARDINAL_SHOT`: the app opens each named screen through its own code, waits for it to paint,
//! saves a picture of its own window, and quits after the last one.
//!
//! Every screen is taken in the light theme and in the dark one, as `<out>/<screen>-light.png` and
//! `<out>/<screen>-dark.png`. Only the window's own pixels are read; no operating system input is sent.

use std::path::{Path, PathBuf};
use std::time::Duration;

use cardinal_core::{DiagramKind, ElementKind};
use cardinal_perf::generate;
use gpui::{point, px, App, AppContext, AsyncApp, Context, Entity, Window};

use crate::commands::Cmd;
use crate::panels::drawer::Drawer;
use crate::panels::settings::Page;
use crate::panels::side::Side;
use crate::shell::start::StartTab;
use crate::templates::Template;
use crate::workspace::{Tone, Workspace};

/// How long a screen gets to lay out and paint before it is captured.
const SETTLE: Duration = Duration::from_millis(1400);

/// What a screen does to the workspace before it is captured.
type Setup = Box<dyn Fn(&mut Workspace, &mut Window, &mut Context<Workspace>)>;

/// What happens once the screen has painted, through the window's own event dispatch, before it is captured. It is
/// called with the numbers 0 to [`AFTER_STEPS`], a frame apart.
type After = Box<dyn Fn(usize, &mut Window, &mut App)>;

/// How many times an [`After`] runs.
const AFTER_STEPS: usize = 90;

struct Shot {
    name: String,
    setup: Setup,
    after: Option<After>,
    /// Changes to the workspace made once the screen has painted, each at its step of [`AFTER_STEPS`].
    later: Vec<(usize, Setup)>,
    /// How many steps the [`After`] and the later changes run over; [`AFTER_STEPS`] unless set.
    steps: usize,
}

impl Shot {
    fn then(mut self, after: impl Fn(usize, &mut Window, &mut App) + 'static) -> Shot {
        self.after = Some(Box::new(after));
        self
    }

    fn at(
        mut self,
        step: usize,
        change: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
    ) -> Shot {
        self.later.push((step, Box::new(change)));
        self
    }

    fn steps(mut self, steps: usize) -> Shot {
        self.steps = steps;
        self
    }
}

fn shot(
    name: impl Into<String>,
    setup: impl Fn(&mut Workspace, &mut Window, &mut Context<Workspace>) + 'static,
) -> Shot {
    Shot {
        name: name.into(),
        setup: Box::new(setup),
        after: None,
        later: Vec::new(),
        steps: AFTER_STEPS,
    }
}

/// Turns the mouse wheel by `dy` pixels at `at`, as the platform delivers it to the window.
fn wheel(window: &mut Window, cx: &mut App, at: gpui::Point<gpui::Pixels>, dy: f32) {
    let event = gpui::ScrollEvent {
        position: at,
        delta: gpui::ScrollDelta::Pixels(point(px(0.0), px(dy))),
        modifiers: gpui::Modifiers::default(),
        touch_phase: gpui::TouchPhase::Moved,
        source: gpui::ScrollSource::Pointer,
    };
    window.dispatch_event(gpui::PlatformInput::Scroll(event), cx);
}

/// Moves the pointer to `at`, as the platform delivers it to the window.
fn hover(window: &mut Window, cx: &mut App, at: gpui::Point<gpui::Pixels>) {
    let moved = gpui::MouseMoveEvent {
        position: at,
        pressed_button: None,
        modifiers: gpui::Modifiers::default(),
    };
    window.dispatch_event(gpui::PlatformInput::MouseMove(moved), cx);
}

/// Presses the left mouse button at `at`.
fn press(window: &mut Window, cx: &mut App, at: gpui::Point<gpui::Pixels>) {
    press_count(window, cx, at, 1);
}

/// Presses the left mouse button at `at` as the `click_count`th click in a row.
fn press_count(
    window: &mut Window,
    cx: &mut App,
    at: gpui::Point<gpui::Pixels>,
    click_count: usize,
) {
    let down = gpui::MouseDownEvent {
        button: gpui::MouseButton::Left,
        position: at,
        modifiers: gpui::Modifiers::default(),
        click_count,
        first_mouse: false,
    };
    window.dispatch_event(gpui::PlatformInput::MouseDown(down), cx);
}

/// Double-clicks the empty title bar, then hovers the close button, as `step` of a shot's steps.
fn caption_step(step: usize, window: &mut Window, cx: &mut App) {
    let empty = point(px(640.0), px(17.0));
    match step {
        0 => {
            hover(window, cx, empty);
            press_count(window, cx, empty, 1);
            release(window, cx, empty);
        }
        1 => {
            press_count(window, cx, empty, 2);
            release(window, cx, empty);
        }
        40.. => {
            let width = window.viewport_size().width;
            hover(window, cx, point(width - px(23.0), px(17.0)));
        }
        _ => {}
    }
}

/// Releases the left mouse button at `at`.
fn release(window: &mut Window, cx: &mut App, at: gpui::Point<gpui::Pixels>) {
    let up = gpui::MouseUpEvent {
        button: gpui::MouseButton::Left,
        position: at,
        modifiers: gpui::Modifiers::default(),
        click_count: 1,
    };
    window.dispatch_event(gpui::PlatformInput::MouseUp(up), cx);
}

/// The names `CARDINAL_SHOT` takes; `all` is every one of them.
pub const NAMES: [&str; 106] = [
    "start",
    "interface-zoom",
    "onboarding",
    "crash",
    "drop-hint",
    "open-forwarded",
    "home-tab",
    "documents",
    "discard",
    "primary",
    "app-menu",
    "mine",
    "recent",
    "peek",
    "delivery",
    "rail",
    "rail-wide",
    "floating",
    "frame-meter",
    "sides",
    "lists",
    "drawers",
    "inspector",
    "inspectors",
    "color-picker",
    "settings",
    "modal",
    "sql-bar",
    "sql-scroll",
    "layers",
    "storm",
    "move",
    "lod",
    "slides",
    "slides-tour",
    "doc-callout",
    "doc-footnote",
    "paper",
    "paper-start",
    "templates",
    "color-picker-scroll",
    "color-pick",
    "element-colors",
    "selection-bar",
    "tabs-menu",
    "tabs-1",
    "tabs-8",
    "about",
    "palette",
    "rail-overflow",
    "caption-maximize",
    "caption-restore",
    "export",
    "connect",
    "unsupported",
    "space-name",
    "space-search",
    "app-menu-hover",
    "tooltip",
    "palette-hover",
    "doc-caret",
    "doc-selection",
    "doc-table",
    "doc-autoscroll",
    "doc-aesthetic",
    "doc-cover-edit",
    "doc-template",
    "doc-typing",
    "doc-list-indent",
    "doc-table-tab",
    "doc-open-top",
    "empty",
    "menus",
    "canvas-ui",
    "dialogs",
    "status",
    "wide-names",
    "languages",
    "film-home",
    "film-menu",
    "film-palette",
    "film-settings",
    "film-start-all",
    "film-settings-look",
    "film-tooltips",
    "film-peek",
    "doc-spec",
    "peek-paper",
    "doc-print",
    "copy-image",
    "paste-plantuml",
    "paste-brmodelo",
    "paste-sql",
    "paste-mermaid",
    "notes",
    "film-notes",
    "film-buttons",
    "doc-cover-empty",
    "film-cover-empty",
    "legend-anchors",
    "flow-shapes",
    "organize",
    "version-history",
    "custom-icons",
    "status-failure",
    "where-used",
];

const ICON_CIRCLE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><circle cx=\"12\" cy=\"12\" r=\"10\" fill=\"#e5484d\"/></svg>";
const ICON_HEXAGON: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><polygon points=\"12,1 22,6.5 22,17.5 12,23 2,17.5 2,6.5\" fill=\"#0090ff\"/></svg>";

const PASTE_PLANTUML: &str = "@startuml\nclass Pedido {\n  +id: int\n  +feito_em: date\n}\nclass Cliente {\n  +nome: string\n}\nclass Item\nCliente \"1\" --> \"*\" Pedido\nPedido *-- Item\n@enduml\n";
const PASTE_SQL: &str = "CREATE TABLE cliente (id INT PRIMARY KEY, nome VARCHAR(80));\nCREATE TABLE pedido (id INT PRIMARY KEY, cliente_id INT REFERENCES cliente(id), feito_em DATE);\n";
const PASTE_MERMAID: &str = "flowchart TD\n  A[Pedido recebido] --> B{Pago?}\n  B -->|sim| C[Separar]\n  B -->|nao| D[Cancelar]\n";

/// Writes what "copy as image" left on the clipboard to `CARDINAL_SHOT_OUT`: the PNG as `name-clipboard-theme.png`
/// and the SVG, if the platform reads one back, beside it.
fn save_clipboard(workspace: &Workspace, cx: &mut Context<Workspace>, name: &str) {
    let Some(out) = std::env::var_os("CARDINAL_SHOT_OUT").map(PathBuf::from) else {
        return;
    };
    let theme = if workspace.tokens().dark {
        "dark"
    } else {
        "light"
    };
    let Some(item) = cx.read_from_clipboard() else {
        eprintln!("shot: {name}: the clipboard is empty");
        return;
    };
    let formats: Vec<String> = item
        .entries()
        .iter()
        .map(|entry| match entry {
            gpui::ClipboardEntry::Image(image) => format!("{:?}", image.format),
            gpui::ClipboardEntry::String(_) => "text".into(),
            gpui::ClipboardEntry::ExternalPaths(_) => "paths".into(),
        })
        .collect();
    let said = workspace.status_shown().map(|(text, _)| text);
    eprintln!("shot: {name}: clipboard holds {formats:?}, status {said:?}");
    for entry in item.entries() {
        let gpui::ClipboardEntry::Image(image) = entry else {
            continue;
        };
        let ext = match image.format {
            gpui::ImageFormat::Png => "png",
            gpui::ImageFormat::Svg => "svg",
            _ => continue,
        };
        let path = out.join(format!("{name}-clipboard-{theme}.{ext}"));
        if let Err(error) = std::fs::write(&path, image.bytes()) {
            eprintln!("shot: {name}: {error}");
        }
    }
}

/// Makes the first diagram block of the open paper the selected block.
fn select_first_diagram(workspace: &mut Workspace) {
    let block = workspace
        .doc()
        .and_then(|doc| doc.paper())
        .and_then(|paper| {
            paper
                .blocks
                .iter()
                .find(|b| matches!(b.kind, cardinal_core::paper::BlockKind::Diagram { .. }))
                .map(|b| b.id)
        });
    workspace.paper.selected = block;
}

/// Gives the open project two icons of its own and shows the first on the first shape that can stand for a service,
/// which it selects.
fn add_custom_icons(workspace: &mut Workspace) {
    let Some(doc) = workspace.doc_mut() else {
        return;
    };
    let mut circle = String::new();
    doc.edit_project(|project| {
        circle = project.add_icon("Circle", ICON_CIRCLE.into());
        project.add_icon("Hexagon", ICON_HEXAGON.into());
    });
    let Some(id) = doc
        .diagram
        .elements
        .iter()
        .find(|e| cardinal_editor::services::service_shape(e).is_some())
        .map(|e| e.id)
    else {
        return;
    };
    doc.edit(cardinal_i18n::tr!("side.edit.bind_service"), |diagram| {
        if let Some(element) = diagram.get_mut(id) {
            element.extra.insert(
                cardinal_core::extra::ICON.into(),
                cardinal_core::extra::custom_icon_id(&circle),
            );
        }
    });
    doc.select(vec![id]);
    workspace.inspector.invalidate();
}

/// The template with stable name `id`.
fn template(id: &str) -> Option<Template> {
    Template::ALL
        .into_iter()
        .find(|template| format!("{template:?}") == id)
}

/// Closes what an earlier screen left open and goes back to the editor of the active tab.
fn reset(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    workspace.paper_stop_autoscroll(cx);
    workspace.close_app_menu(window, cx);
    let open: Vec<_> = workspace.modals.iter().map(|(modal, _)| *modal).collect();
    for modal in open {
        workspace.dismiss_modal(modal, window, cx);
    }
    workspace.drawer = None;
    workspace.hover = None;
    workspace.settings.tool_rail = crate::settings::RailMode::Compact;
    workspace.settings.side_hidden = true;
    workspace.side = Side::Inspector;
    workspace.home = None;
    workspace.homes.clear();
    workspace.find = None;
    workspace.settings.project_panel = crate::settings::ProjectPanel::Closed;
    workspace.onboarding = None;
    workspace.close_peek(cx);
    workspace.status = None;
    workspace.failure = None;
    workspace.failure_open = false;
    cx.notify();
}

/// Closes every tab, without asking about unsaved changes.
fn close_all(workspace: &mut Workspace, cx: &mut Context<Workspace>) {
    while !workspace.docs.is_empty() {
        workspace.force_close(0, cx);
    }
}

/// Opens `id` as the only tab.
/// Puts the release notes notice in the status bar, as the first launch after an update does.
fn offer_notes(workspace: &mut Workspace) {
    workspace.settings.notes_seen = Some(crate::settings::Seen {
        version: crate::panels::about::VERSION.to_string(),
        since: crate::panels::about::notes::unix_now(),
        opened: false,
    });
}

/// Gives the open template a file in the data folder and two earlier versions of it, from yesterday and from an hour
/// ago, each with the first element's name changed after it.
fn keep_versions(workspace: &mut Workspace) {
    let Some(root) = crate::io::versions_dir() else {
        return;
    };
    let path = crate::store::data_dir()
        .join("shots")
        .join("Delivery.cardinal");
    let folder = cardinal_core::versions::folder(&root, &path);
    // Versions left by an earlier run would crowd the menu; a folder that is not there is already clean.
    std::fs::remove_dir_all(&folder).ok();
    let Some(doc) = workspace.doc_mut() else {
        return;
    };
    let mut texts = Vec::new();
    for mark in [" 2", " 3"] {
        texts.push(cardinal_core::format::write(&doc.project()));
        doc.edit("rename", |diagram| {
            if let Some(element) = diagram.elements.first_mut() {
                element.text.push_str(mark);
            }
        });
    }
    let now = crate::panels::about::notes::unix_now();
    let saved = [now.saturating_sub(86_400 + 3600), now.saturating_sub(3600)];
    for (text, saved) in texts.into_iter().zip(saved) {
        let kept = text.map_err(|e| e.to_string()).and_then(|text| {
            cardinal_core::versions::keep(
                &folder,
                text.as_bytes(),
                "cardinal",
                saved,
                true,
                cardinal_core::versions::KEEP,
            )
            .map_err(|e| e.to_string())
        });
        if let Err(error) = kept {
            eprintln!("shot: version-history: {error}");
        }
    }
    let current = cardinal_core::format::write(&doc.project()).map_err(|e| e.to_string());
    let written = current.and_then(|text| {
        std::fs::create_dir_all(path.parent().unwrap_or(&root)).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| e.to_string())
    });
    if let Err(error) = written {
        eprintln!("shot: version-history: {error}");
    }
    doc.path = Some(path);
}

fn open(workspace: &mut Workspace, id: &str, cx: &mut Context<Workspace>) {
    close_all(workspace, cx);
    if let Some(template) = template(id) {
        workspace.open_template(template, cx);
        workspace.zoom_fit(cx);
    }
}

/// Opens `made`, a project of the performance QA, as the only tab, fitted to the canvas or at `zoom` around its
/// center.
fn open_generated(
    workspace: &mut Workspace,
    made: Result<cardinal_core::Diagram, String>,
    zoom: Option<f32>,
    cx: &mut Context<Workspace>,
) {
    close_all(workspace, cx);
    let Ok(diagram) = made else {
        return;
    };
    let id = workspace.new_doc_id();
    workspace.add_doc(crate::doc::Document::new(id, diagram), cx);
    workspace.zoom_fit(cx);
    let bounds = workspace.canvas_bounds.get();
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    if let (Some(zoom), Some(doc)) = (zoom, workspace.doc_mut()) {
        let center = ((w / 2.0 - doc.ox) / doc.zoom, (h / 2.0 - doc.oy) / doc.zoom);
        doc.zoom = zoom;
        doc.ox = w / 2.0 - center.0 * zoom;
        doc.oy = h / 2.0 - center.1 * zoom;
    }
    cx.notify();
}

/// Selects everything and moves it halfway, 20 by 15 pixels, through the canvas's pointer handlers, from the
/// canvas's center. Snapping is off, as with Alt held, so the held and the dropped move end at the same place.
fn begin_move(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    workspace.select_all(cx);
    begin_move_selected(workspace, window, cx);
}

/// Starts moving the current selection from the middle of the canvas, as [`begin_move`] does.
fn begin_move_selected(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let from = workspace.canvas_bounds.get().center();
    workspace.drag = crate::workspace::Drag::Move {
        start: workspace.to_diagram(from),
        moved: cardinal_core::Point::default(),
        recorded: false,
        then_pick: None,
    };
    pointer_to(workspace, from + point(px(20.0), px(15.0)), window, cx);
}

/// Takes the move of [`begin_move`] the rest of the way, 40 by 30 pixels from where it began, so that the frame
/// paints what was painted halfway shifted. Releases the button when `drop`, or keeps it held.
fn move_all(
    workspace: &mut Workspace,
    drop: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let to = workspace.canvas_bounds.get().center() + point(px(40.0), px(30.0));
    pointer_to(workspace, to, window, cx);
    if drop {
        let release = gpui::MouseUpEvent {
            button: gpui::MouseButton::Left,
            position: to,
            modifiers: gpui::Modifiers::alt(),
            click_count: 1,
        };
        workspace.mouse_up(&release, window, cx);
    }
    cx.notify();
}

fn pointer_to(
    workspace: &mut Workspace,
    to: gpui::Point<gpui::Pixels>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let step = gpui::MouseMoveEvent {
        position: to,
        pressed_button: Some(gpui::MouseButton::Left),
        modifiers: gpui::Modifiers::alt(),
    };
    workspace.mouse_move(&step, window, cx);
    cx.notify();
}

/// Selects the first element of the active diagram that is not a line.
fn select_first(workspace: &mut Workspace) {
    let Some(doc) = workspace.doc_mut() else {
        return;
    };
    let first = doc
        .diagram
        .elements
        .iter()
        .find(|element| element.line().is_none())
        .map(|element| element.id);
    doc.select(first.into_iter().collect());
    workspace.inspector.invalidate();
}

/// The element kinds whose inspector the `inspectors` shots show, each with the templates to look for one in.
const INSPECTED: [(&str, &[&str], fn(&cardinal_core::Element) -> bool); 8] = [
    ("entity", &["Conceptual"], |e| e.kind == ElementKind::Entity),
    ("attribute", &["Conceptual"], |e| {
        matches!(e.kind, ElementKind::Attribute(_))
    }),
    ("table", &["Logical"], |e| {
        matches!(e.kind, ElementKind::Table(_))
    }),
    ("class", &["Class"], |e| shape_is(e, |s| s == "uml_class")),
    ("flow", &["Flowchart"], |e| {
        shape_is(e, |s| s.starts_with("flow_") && s != "flow_note")
    }),
    (
        "note",
        &["Flowchart", "Class", "Retro", "Kanban", "Architecture"],
        |e| shape_is(e, |s| s.ends_with("_note")),
    ),
    ("region", &["Delivery"], |e| e.line().is_none()),
    ("line", &["Conceptual"], |e| e.line().is_some()),
];

fn shape_is(element: &cardinal_core::Element, test: fn(&str) -> bool) -> bool {
    matches!(&element.kind, ElementKind::Shape { shape } if test(shape))
}

/// Selects the first element of the active diagram that passes `wanted`, and says whether there was one.
fn select_where(workspace: &mut Workspace, wanted: fn(&cardinal_core::Element) -> bool) -> bool {
    let Some(doc) = workspace.doc_mut() else {
        return false;
    };
    let Some(id) = doc
        .diagram
        .elements
        .iter()
        .find(|e| wanted(e))
        .map(|e| e.id)
    else {
        return false;
    };
    doc.select(vec![id]);
    workspace.inspector.invalidate();
    true
}

fn show_side(workspace: &mut Workspace, side: Side, cx: &mut Context<Workspace>) {
    workspace.settings.side_hidden = false;
    workspace.side = side;
    cx.notify();
}

fn start(
    tab: StartTab,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.show_home(cx);
    workspace.set_start_tab(tab, window, cx);
}

/// The aesthetic the `doc-aesthetic` screens switch a document to.
const SWITCHED_AESTHETIC: &str = "corporativo";

/// The slug of bundled document template `index` in the content language.
fn paper_template(index: usize) -> Option<String> {
    cardinal_paper::builtin_templates(cardinal_i18n::language())
        .into_iter()
        .filter_map(Result::ok)
        .map(|template| template.slug)
        .filter(|slug| slug != crate::paper::BLANK_TEMPLATE)
        .nth(index)
}

/// Opens, as the only tab, a new document from bundled template `index`.
fn new_paper(workspace: &mut Workspace, index: usize, cx: &mut Context<Workspace>) {
    close_all(workspace, cx);
    if let Some(slug) = paper_template(index) {
        workspace.new_paper_doc(&slug, cx);
    }
}

/// Opens the bundled database specification with its diagram block showing the logical example, the document with a
/// linked diagram that the dark sheet has to carry. The template is matched by its having a diagram block and, where
/// the language has one, the database specification's slug.
fn open_spec_with_diagram(workspace: &mut Workspace, cx: &mut Context<Workspace>) {
    use cardinal_core::paper::BlockKind;
    use cardinal_core::project::{ModelId, Project};
    close_all(workspace, cx);
    let language = cardinal_i18n::language();
    let templates: Vec<_> = cardinal_paper::builtin_templates(language)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|t| {
            t.paper(ModelId("d1".into()), String::new())
                .blocks
                .iter()
                .any(|b| matches!(b.kind, BlockKind::Diagram { .. }))
        })
        .collect();
    let Some(spec) = templates
        .iter()
        .find(|t| t.slug.contains("banco"))
        .or_else(|| templates.first())
    else {
        return;
    };
    let mut project = Project::new(spec.name.clone());
    let model = template("Logical").map(|logical| project.add_model(logical.build()));
    let paper_id = ModelId("doc-spec".into());
    let mut paper = spec.paper(paper_id.clone(), spec.name.clone());
    if let Some(model) = model {
        let linked = paper
            .blocks
            .iter_mut()
            .find_map(|block| match &mut block.kind {
                BlockKind::Diagram { model, .. } if model.0.is_empty() => Some(model),
                _ => None,
            });
        if let Some(slot) = linked {
            *slot = model;
        }
    }
    project.papers.push(paper);
    let mut doc = crate::doc::Document::from_project(workspace.new_doc_id(), project);
    workspace.seed_defaults(&mut doc);
    doc.active_paper = Some(paper_id);
    workspace.add_doc(doc, cx);
}

/// Writes the first page of the open document as the PDF draws it, light whatever the theme, beside the shots as
/// `doc-print-page-<theme>.png`.
fn write_printed_page(workspace: &Workspace, dark: bool) {
    let Some(out) = std::env::var_os("CARDINAL_SHOT_OUT").map(PathBuf::from) else {
        return;
    };
    let Some(doc) = workspace.doc() else { return };
    let Some(paper) = doc.paper() else { return };
    let project = doc.project();
    let printed = crate::paper::markup_cached(
        paper,
        &project,
        &crate::paper::layout::DiagramSvgCache::default(),
        false,
    );
    let svg = printed
        .and_then(|markup| cardinal_paper::compile(&markup, crate::paper::today()).ok())
        .and_then(|pages| pages.svg(0));
    let Some(svg) = svg else { return };
    let theme = if dark { "dark" } else { "light" };
    match crate::render::export::svg_png(&svg, 1.5) {
        Ok(png) => {
            if let Err(error) = std::fs::write(out.join(format!("doc-print-page-{theme}.png")), png)
            {
                eprintln!("shot: doc-print: {error}");
            }
        }
        Err(error) => eprintln!("shot: doc-print: {error}"),
    }
}

/// The looks a cover is drawn in.
const LOOKS: [&str; 8] = [
    "academico",
    "caderno-tecnico",
    "corporativo",
    "despojado",
    "dither",
    "especime",
    "grade-suica",
    "memorando",
];

/// Opens a document in look `slug` with `figure` on its cover and neither a code nor a version.
fn open_unnumbered(
    workspace: &mut Workspace,
    slug: &str,
    figure: &str,
    cx: &mut Context<Workspace>,
) {
    new_paper(workspace, 0, cx);
    workspace.set_paper_aesthetic(slug, cx);
    workspace.paper_step("shot", |paper| {
        paper.name = "Migração do faturamento para o PostgreSQL".into();
        paper.props.code.clear();
        paper.props.version.clear();
        paper.props.highlight = figure.into();
    });
    cx.notify();
}

/// Makes bundled template `index` the template of the open document, as one undo step.
fn switch_template(workspace: &mut Workspace, index: usize, cx: &mut Context<Workspace>) {
    let Some(slug) = paper_template(index) else {
        return;
    };
    workspace.paper_step("template", |paper| paper.props.template = slug);
    cx.notify();
}

/// The letters the `doc-typing` screens type, one a frame, from step [`TYPING_FROM`].
const TYPED: [&str; 6] = ["n", "o", "v", "o", "space", "x"];

/// The step at which the `doc-typing` screens start typing.
const TYPING_FROM: usize = 20;

/// Puts the caret in the middle of the first long line of a paragraph, in view and focused.
fn caret_mid_line(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    use cardinal_core::paper::selection::{self, Position, Selection, Target};
    use cardinal_core::paper::BlockKind;
    let Some(layout) = workspace.current_layout() else {
        return;
    };
    let paper = workspace.doc().and_then(|doc| doc.paper());
    let line = layout.text.lines().iter().find(|line| {
        let Target::Block(block) = line.target else {
            return false;
        };
        let paragraph = paper
            .and_then(|p| p.block(block))
            .is_some_and(|b| matches!(b.kind, BlockKind::Paragraph { .. }));
        paragraph && line.end() - line.start() > 40
    });
    let Some(line) = line.cloned() else { return };
    let text = paper
        .and_then(|p| selection::text(p, line.target))
        .unwrap_or_default();
    let mut offset = line.start() + (line.end() - line.start()) / 2;
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    workspace.paper.scroll_to = Some(line.page);
    workspace.paper.focus.focus(window, cx);
    workspace.paper_select(
        Some(Selection::caret(Position::new(line.target, offset))),
        cx,
    );
}

/// Presses Tab `times` as the platform delivers a key press, so the window reads the input as the keyboard's.
fn tab(window: &mut Window, cx: &mut App, times: usize) {
    strike(window, cx, "tab", times);
}

/// Presses and releases `key` as the platform delivers it, `times` in a row; a focused button answers the release.
fn strike(window: &mut Window, cx: &mut App, key: &'static str, times: usize) {
    let Ok(keystroke) = gpui::Keystroke::parse(key) else {
        return;
    };
    for _ in 0..times {
        let down = gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        };
        window.dispatch_event(gpui::PlatformInput::KeyDown(down), cx);
        let up = gpui::KeyUpEvent {
            keystroke: keystroke.clone(),
        };
        window.dispatch_event(gpui::PlatformInput::KeyUp(up), cx);
    }
}

/// A point `x,y` in window pixels read from the environment variable `name`.
fn point_from_env(name: &str) -> Option<gpui::Point<gpui::Pixels>> {
    let text = std::env::var(name).ok()?;
    let (x, y) = text.split_once(',')?;
    Some(point(
        px(x.trim().parse().ok()?),
        px(y.trim().parse().ok()?),
    ))
}

/// Where the pointer is at `step` on a path through `points`, `per` steps from one point to the next, as a hand moves it:
/// one move a frame. Before `from` and after the last point there is no move.
fn along(
    points: &[(f32, f32)],
    per: usize,
    from: usize,
    step: usize,
) -> Option<gpui::Point<gpui::Pixels>> {
    let step = step.checked_sub(from)?;
    let segment = step / per.max(1);
    let (&(x1, y1), &(x2, y2)) = (points.get(segment)?, points.get(segment + 1)?);
    let t = (step % per.max(1)) as f32 / per.max(1) as f32;
    Some(point(px(x1 + (x2 - x1) * t), px(y1 + (y2 - y1) * t)))
}

/// Presses `key` as the platform delivers it to the focused view.
fn key(window: &mut Window, cx: &mut App, key: &'static str) {
    if let Ok(keystroke) = gpui::Keystroke::parse(key) {
        window.dispatch_keystroke(keystroke, cx);
    }
}

/// Types [`TYPED`] mid-line in a template document; with `hold`, Typst's layout of the typing never lands.
fn typing(name: &str, hold: bool) -> Shot {
    let mut typed = shot(name, |ws, _, cx| new_paper(ws, 0, cx))
        .at(0, caret_mid_line)
        .then(|step, window, cx| {
            if let Some(typed) = step.checked_sub(TYPING_FROM).and_then(|i| TYPED.get(i)) {
                key(window, cx, typed);
            }
        });
    if hold {
        for step in TYPING_FROM..TYPING_FROM + TYPED.len() {
            typed = typed.at(step, |ws, window, _| ws.paper_hold_layout(window));
        }
    }
    typed
}

/// Opens, as the only tab, a document of `blocks` and puts the selection `select` gives on its page, focused.
fn open_blocks(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
    blocks: Vec<cardinal_core::paper::BlockKind>,
    selection: Option<cardinal_core::paper::selection::Selection>,
) {
    use cardinal_core::paper::Paper;
    use cardinal_core::project::{ModelId, Project};
    close_all(workspace, cx);
    let mut paper = Paper::new(ModelId("m1".into()), "Relatório");
    paper.props.template = crate::paper::BLANK_TEMPLATE.into();
    for block in blocks {
        paper.push(block);
    }
    let mut project = Project::new("Relatório");
    project.papers.push(paper);
    let doc = crate::doc::Document::from_project(workspace.new_doc_id(), project);
    workspace.add_doc(doc, cx);
    workspace.open_paper(&ModelId("m1".into()), cx);
    cx.set_reduce_motion(true);
    workspace.paper.focus.focus(window, cx);
    workspace.paper_select(selection, cx);
}

/// Opens, as the only tab, a document of a heading, three paragraphs and a table, and puts the caret or the
/// selection `select` gives on its page, focused and steady.
fn open_document(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
    select: impl Fn(&cardinal_core::paper::Paper) -> Option<cardinal_core::paper::selection::Selection>,
) {
    use cardinal_core::model::RichText;
    use cardinal_core::paper::BlockKind;
    let cell = |text: &str| RichText::new(text);
    let blocks = vec![
        BlockKind::heading(1, "Relatório de entregas"),
        BlockKind::paragraph(
            "O aplicativo de entregas atende três cidades e registra cada pedido, do carrinho à porta do cliente.",
        ),
        BlockKind::paragraph(
            "A equipe revisou o fluxo de pagamento e a confirmação por SMS, que agora chega em menos de dois segundos.",
        ),
        BlockKind::paragraph(
            "Os próximos passos são a avaliação do entregador e o histórico de pedidos.",
        ),
        BlockKind::Table {
            rows: vec![
                vec![cell("Cidade"), cell("Pedidos"), cell("Prazo médio")],
                vec![cell("Recife"), cell("1.204"), cell("32 min")],
                vec![cell("Natal"), cell("860"), cell("27 min")],
            ],
        },
    ];
    let mut paper = cardinal_core::paper::Paper::new(Default::default(), "");
    for block in &blocks {
        paper.push(block.clone());
    }
    let selection = select(&paper);
    open_blocks(workspace, window, cx, blocks, selection);
}

/// A small Mermaid flowchart in the temp folder, as a second launch or a drop would hand it over.
fn forwarded_file() -> std::path::PathBuf {
    let path = std::env::temp_dir().join("Pedidos e entregas.mmd");
    if let Err(error) = std::fs::write(
        &path,
        "flowchart LR\n  A[Pedido recebido] --> B{Pago?}\n  B -->|sim| C[Separar]\n  B -->|não| D[Cobrar]\n  C --> E[Entregar]\n",
    ) {
        eprintln!("Cardinal: {error}");
    }
    path
}

/// The shots `name` stands for.
fn shots(name: &str) -> Vec<Shot> {
    use cardinal_core::paper::selection::{Position, Selection, Target};
    use cardinal_core::paper::BlockId;
    let block = |id: u32, offset: usize| Position::new(Target::Block(BlockId(id)), offset);
    match name {
        "start" => vec![shot("start", |ws, window, cx| {
            close_all(ws, cx);
            start(StartTab::All, ws, window, cx);
        })],
        "documents" => vec![shot("documents", |ws, window, cx| {
            close_all(ws, cx);
            start(StartTab::Documents, ws, window, cx);
        })],
        "drop-hint" => vec![shot("drop-hint", |ws, window, cx| {
            close_all(ws, cx);
            start(StartTab::All, ws, window, cx);
        })
        .then(|step, window, cx| {
            let position = point(px(640.0), px(420.0));
            let event = if step == 0 {
                gpui::FileDropEvent::Entered {
                    position,
                    paths: gpui::ExternalPaths(vec![forwarded_file()].into()),
                }
            } else {
                gpui::FileDropEvent::Pending { position }
            };
            window.dispatch_event(gpui::PlatformInput::FileDrop(event), cx);
        })],
        "open-forwarded" => vec![shot("open-forwarded", |ws, window, cx| {
            close_all(ws, cx);
            start(StartTab::All, ws, window, cx);
        })
        .then(|step, _, cx| {
            if step == 0 {
                // The hand-off updates the window itself, so it runs once this step's update is over.
                cx.defer(|cx| crate::open_forwarded(vec![forwarded_file()], cx));
            }
        })],
        "discard" => vec![shot("discard", |ws, window, cx| {
            close_all(ws, cx);
            start(StartTab::All, ws, window, cx);
            ws.recovered = ws.recovered.max(29);
            ws.start.discard_open = true;
        })],
        "paste-plantuml" | "paste-brmodelo" | "paste-sql" | "paste-mermaid" => {
            let text = match name {
                "paste-plantuml" => PASTE_PLANTUML,
                "paste-brmodelo" => {
                    include_str!("../../../cardinal-brmodelo/fixtures/rich.xml")
                }
                "paste-sql" => PASTE_SQL,
                _ => PASTE_MERMAID,
            };
            vec![shot(name, move |ws, _, cx| {
                close_all(ws, cx);
                ws.open_blank(cardinal_core::DiagramKind::Flowchart, cx);
                ws.paste_text(text.to_string(), 0.0, cx);
            })]
        }
        "primary" => vec![shot("primary", |ws, _, cx| open(ws, "Conceptual", cx))],
        "onboarding" => vec![
            shot("onboarding-welcome", |ws, window, cx| {
                ws.settings.onboarded = false;
                ws.crash = None;
                ws.open_onboarding(window, cx);
            }),
            shot("onboarding-look", |ws, window, cx| {
                ws.settings.onboarded = false;
                ws.crash = None;
                ws.open_onboarding(window, cx);
                ws.onboarding_go(crate::shell::onboarding::Step::Look, window, cx);
            }),
            shot("onboarding-start", |ws, window, cx| {
                ws.settings.onboarded = false;
                ws.crash = None;
                ws.open_onboarding(window, cx);
                ws.onboarding_go(crate::shell::onboarding::Step::Start, window, cx);
            }),
        ],
        "crash" => vec![shot("crash", |ws, window, cx| {
            close_all(ws, cx);
            start(StartTab::All, ws, window, cx);
            let text = crate::crash::report_text(
                "called `Option::unwrap()` on a `None` value",
                Some("crates/cardinal/src/canvas/input.rs:412:38"),
                "main",
                "   0: std::backtrace::Backtrace::force_capture",
            );
            ws.crash = Some(crate::crash::Report {
                path: std::path::PathBuf::from("crash-0.txt"),
                summary: text.split("\n\n").next().unwrap_or_default().to_string(),
                details: text,
            });
        })],
        "home-tab" => vec![
            shot("home-tab", |ws, window, cx| {
                open(ws, "Delivery", cx);
                start(StartTab::All, ws, window, cx);
            }),
            shot("home-tab-between", |ws, window, cx| {
                open(ws, "Delivery", cx);
                open(ws, "Flowchart", cx);
                ws.activate(Some(0), cx);
                start(StartTab::All, ws, window, cx);
                ws.activate(Some(0), cx);
            }),
        ],
        "app-menu" => vec![shot("app-menu", |ws, window, cx| {
            ws.toggle_app_menu(window, cx);
        })],
        "mine" => vec![
            shot("mine", |ws, window, cx| {
                start(StartTab::Mine, ws, window, cx)
            }),
            shot("mine-cards", |ws, window, cx| {
                if ws.my_templates.is_empty() {
                    ws.my_templates = [
                        "Delivery",
                        "Logical",
                        "Flowchart",
                        "Architecture",
                        "MindMap",
                    ]
                    .into_iter()
                    .filter_map(template)
                    .map(|template| crate::templates::mine::Mine {
                        name: format!("{template:?}"),
                        diagram: template.build(),
                    })
                    .collect();
                }
                start(StartTab::Mine, ws, window, cx);
            }),
        ],
        "recent" => vec![
            shot("recent", |ws, window, cx| {
                start(StartTab::Recent, ws, window, cx)
            }),
            shot("recent-list", |ws, window, cx| {
                start(StartTab::Recent, ws, window, cx);
                ws.start.recent_list = true;
            }),
        ],
        "peek" => vec![shot("peek", |ws, window, cx| {
            start(StartTab::Examples, ws, window, cx);
            if let Some(template) = template("Delivery") {
                ws.open_peek(
                    crate::shell::start::peek::PeekKey::Example(template),
                    point(px(400.0), px(300.0)),
                    cx,
                );
            }
        })],
        "delivery" => vec![shot("delivery", |ws, _, cx| open(ws, "Delivery", cx))],
        "rail" => vec![shot("rail", |ws, _, cx| {
            ws.settings.floating_tools = false;
            open(ws, "Architecture", cx);
        })],
        "rail-wide" => vec![
            shot("rail-wide", |ws, _, cx| {
                ws.settings.floating_tools = false;
                ws.settings.tool_rail = crate::settings::RailMode::Wide;
                open(ws, "Architecture", cx);
            }),
            shot("rail-wide-appearance", |ws, _, cx| {
                ws.settings.floating_tools = false;
                ws.settings.tool_rail = crate::settings::RailMode::Wide;
                open(ws, "Flowchart", cx);
                ws.appearance_open = true;
                ws.rail_scroll.set_offset(point(px(0.0), px(-10_000.0)));
            }),
        ],
        "frame-meter" => vec![
            shot("frame-meter", |ws, _, cx| {
                ws.settings.frame_meter = true;
                open(ws, "Architecture", cx);
            }),
            shot("frame-meter-no-minimap", |ws, _, cx| {
                ws.settings.frame_meter = true;
                ws.settings.hide_minimap = true;
                open(ws, "Architecture", cx);
            }),
        ],
        "floating" => vec![
            shot("floating", |ws, _, cx| {
                ws.settings.floating_tools = true;
                open(ws, "Architecture", cx);
            }),
            shot("floating-appearance", |ws, _, cx| {
                ws.settings.floating_tools = true;
                open(ws, "Architecture", cx);
                ws.appearance_open = true;
            }),
        ],
        "sides" => [
            Side::Inspector,
            Side::Layers,
            Side::Comments,
            Side::Sql,
            Side::Check,
            Side::Text,
        ]
        .into_iter()
        .map(|side| {
            shot(format!("side-{side:?}").to_lowercase(), move |ws, _, cx| {
                open(ws, "Logical", cx);
                show_side(ws, side, cx);
            })
        })
        .collect(),
        "lists" => [Side::Layers, Side::Comments, Side::Sql, Side::Check]
            .into_iter()
            .flat_map(|side| {
                let name = format!("lists-{side:?}").to_lowercase();
                let top = shot(name.clone(), move |ws, _, cx| show_side(ws, side, cx));
                let scrolled = shot(format!("{name}-scrolled"), move |ws, _, cx| {
                    show_side(ws, side, cx)
                })
                .then(|step, window, cx| {
                    if (5..15).contains(&step) {
                        let at = point(window.viewport_size().width - px(150.0), px(420.0));
                        hover(window, cx, at);
                        wheel(window, cx, at, -240.0);
                    }
                });
                [top, scrolled]
            })
            .collect(),
        "drawers" => Drawer::ALL
            .into_iter()
            .map(|drawer| {
                shot(
                    format!("drawer-{drawer:?}").to_lowercase(),
                    move |ws, _, cx| {
                        open(ws, "Architecture", cx);
                        ws.toggle_drawer(drawer, cx);
                    },
                )
            })
            .collect(),
        "inspector" => vec![shot("inspector", |ws, _, cx| {
            open(ws, "Delivery", cx);
            select_first(ws);
            show_side(ws, Side::Inspector, cx);
        })],
        "inspectors" => INSPECTED
            .into_iter()
            .map(|(name, templates, wanted)| {
                shot(format!("inspector-{name}"), move |ws, _, cx| {
                    for id in templates {
                        open(ws, id, cx);
                        if select_where(ws, wanted) {
                            break;
                        }
                    }
                    show_side(ws, Side::Inspector, cx);
                })
            })
            .collect(),
        "color-picker" => vec![shot("color-picker", |ws, _, cx| {
            open(ws, "Delivery", cx);
            select_first(ws);
            show_side(ws, Side::Inspector, cx);
            ws.inspector.open_color_picker(cx);
        })],
        "color-picker-scroll" => vec![shot("color-picker-scroll", |ws, _, cx| {
            open(ws, "Delivery", cx);
            select_first(ws);
            show_side(ws, Side::Inspector, cx);
            ws.inspector.open_color_picker(cx);
        })
        .then(|step, window, cx| {
            let at = point(
                px(1040.0 + step as f32 % 7.0),
                px(700.0 + step as f32 % 5.0),
            );
            hover(window, cx, at);
            wheel(window, cx, at, if step < 45 { -40.0 } else { 40.0 });
        })],
        "color-pick" => vec![shot("color-pick", |ws, _, cx| {
            open(ws, "Delivery", cx);
            select_first(ws);
            show_side(ws, Side::Inspector, cx);
            ws.inspector.open_color_picker(cx);
        })
        .then(|step, window, cx| {
            let at = match std::env::var("CARDINAL_SHOT_AT").ok().and_then(|text| {
                let (x, y) = text.split_once(',')?;
                Some(point(
                    px(x.trim().parse().ok()?),
                    px(y.trim().parse().ok()?),
                ))
            }) {
                Some(at) => at,
                None => point(px(1043.0), px(702.0)),
            };
            match step {
                0..10 => hover(window, cx, at),
                10 => {
                    hover(window, cx, at);
                    press(window, cx, at);
                    release(window, cx, at);
                }
                _ => {}
            }
        })],
        "element-colors" => vec![shot("element-colors", |ws, _, cx| {
            use crate::inspector::colors::Slot;
            use cardinal_core::Color;
            open(ws, "Delivery", cx);
            let looks = [
                (
                    Color(255, 214, 209, 255),
                    Color(192, 41, 30, 255),
                    Color(120, 20, 10, 255),
                ),
                (
                    Color(207, 227, 255, 255),
                    Color(30, 80, 200, 255),
                    Color(10, 40, 120, 255),
                ),
                (
                    Color(201, 242, 199, 255),
                    Color(20, 120, 40, 255),
                    Color(10, 70, 20, 255),
                ),
            ];
            let shapes: Vec<_> = ws
                .doc()
                .map(|doc| {
                    doc.diagram
                        .elements
                        .iter()
                        .filter(|element| element.line().is_none())
                        .map(|element| element.id)
                        .collect()
                })
                .unwrap_or_default();
            for (i, id) in shapes.into_iter().skip(1).take(6).enumerate() {
                let Some(&(fill, border, text)) = looks.get(i % looks.len()) else {
                    continue;
                };
                if let Some(doc) = ws.doc_mut() {
                    doc.select(vec![id]);
                }
                ws.set_color(Slot::Fill, Some(fill), cx);
                ws.set_color(Slot::Border, Some(border), cx);
                ws.set_color(Slot::Text, Some(text), cx);
            }
            if let Some(doc) = ws.doc_mut() {
                doc.select(Vec::new());
            }
        })],
        "selection-bar" => vec![
            shot("selection-bar", |ws, _, cx| {
                open(ws, "Delivery", cx);
                select_first(ws);
                cx.notify();
            }),
            shot("selection-bar-scrolled", |ws, _, cx| {
                open(ws, "Delivery", cx);
                select_first(ws);
                cx.notify();
            })
            .then(|step, window, cx| {
                if step < 6 {
                    let at = point(px(700.0), px(500.0));
                    hover(window, cx, at);
                    wheel(window, cx, at, 30.0);
                }
            }),
        ],
        "settings" => Page::ALL
            .into_iter()
            .map(|page| {
                shot(
                    format!("settings-{page:?}").to_lowercase(),
                    move |ws, window, cx| {
                        ws.open_settings(window, cx);
                        ws.set_settings_page(page, cx);
                    },
                )
            })
            .collect(),
        "about" => vec![shot("about", |ws, window, cx| ws.open_about(window, cx))],
        "interface-zoom" => vec![shot("interface-zoom", |ws, window, cx| {
            open(ws, "Delivery", cx);
            // Straight on the window, so the user's settings keep their own size.
            window.set_interface_zoom(1.5, cx);
            ws.open_palette(window, cx);
        })],
        "palette" => vec![shot("palette", |ws, window, cx| {
            open(ws, "Delivery", cx);
            ws.open_palette(window, cx);
        })],
        "export" => vec![shot("export", |ws, window, cx| {
            open(ws, "Delivery", cx);
            ws.open_export(true, window, cx);
        })],
        "connect" => vec![shot("connect", |ws, window, cx| {
            ws.open_connect(window, cx)
        })],
        "unsupported" => vec![shot("unsupported", |ws, _, cx| {
            ws.report_unsupported(
                crate::panels::unsupported::Unsupported {
                    kind: cardinal_i18n::tr!("workspace.unsupported_mermaid", name = "gantt"),
                    name: "plan".into(),
                    text: "gantt".into(),
                },
                cx,
            );
        })],
        "space-name" => vec![shot("space-name", |ws, window, cx| {
            ws.open_space_name(false, window, cx)
        })],
        "space-search" => vec![shot("space-search", |ws, window, cx| {
            ws.open_space_search(window, cx)
        })],
        "app-menu-hover" => vec![shot("app-menu-hover", |ws, window, cx| {
            ws.toggle_app_menu(window, cx);
        })
        .then(|step, window, cx| {
            if step > 20 {
                hover(window, cx, point(px(70.0), px(80.0)));
            }
        })],
        "tooltip" => {
            vec![
                shot("tooltip", |ws, _, cx| open(ws, "Delivery", cx)).then(|step, window, cx| {
                    if step > 5 {
                        hover(window, cx, point(px(24.0), px(120.0)));
                    }
                }),
            ]
        }
        "palette-hover" => vec![shot("palette-hover", |ws, window, cx| {
            open(ws, "Delivery", cx);
            ws.open_palette(window, cx);
        })
        .then(|step, window, cx| {
            if step > 5 {
                hover(window, cx, point(px(640.0), px(190.0)));
            }
        })],
        "film-home" => vec![shot("film-home", |ws, window, cx| {
            close_all(ws, cx);
            start(StartTab::Examples, ws, window, cx);
        })
        .steps(150)
        .then(|step, window, cx| {
            // The side bar's rows top to bottom and back, then out, then the filter chips left to right and back.
            const SIDE: [(f32, f32); 6] = [
                (700.0, 500.0),
                (60.0, 57.0),
                (60.0, 165.0),
                (60.0, 93.0),
                (60.0, 129.0),
                (420.0, 420.0),
            ];
            const CHIPS: [(f32, f32); 4] = [
                (420.0, 420.0),
                (290.0, 170.0),
                (1100.0, 170.0),
                (290.0, 170.0),
            ];
            if let Some(at) = along(&SIDE, 10, 2, step).or_else(|| along(&CHIPS, 14, 52, step)) {
                hover(window, cx, at);
            }
            if step == 100 || step == 125 {
                let at = if step == 100 {
                    point(px(60.0), px(129.0))
                } else {
                    point(px(60.0), px(93.0))
                };
                hover(window, cx, at);
                press(window, cx, at);
                release(window, cx, at);
            }
        })],
        "film-menu" => vec![shot("film-menu", |_, _, _| {})
            .steps(150)
            .at(4, |ws, window, cx| ws.toggle_app_menu(window, cx))
            .at(140, |ws, window, cx| ws.close_app_menu(window, cx))
            .then(|step, window, cx| {
                const ROWS: [(f32, f32); 4] =
                    [(70.0, 60.0), (70.0, 340.0), (70.0, 60.0), (70.0, 200.0)];
                if let Some(at) = along(&ROWS, 20, 20, step) {
                    hover(window, cx, at);
                }
                let submenu = std::env::var("CARDINAL_FILM_SUBMENU")
                    .ok()
                    .and_then(|text| text.trim().parse::<f32>().ok());
                if let Some(y) = submenu {
                    // Rest on the submenu's row, then head diagonally down-right toward the submenu across the rows
                    // below it.
                    let path = [(70.0, y), (70.0, y), (330.0, y + 90.0)];
                    if let Some(at) = along(&path, 16, 90, step) {
                        hover(window, cx, at);
                    }
                }
            })],
        "film-palette" => vec![shot("film-palette", |ws, _, cx| open(ws, "Delivery", cx))
            .steps(130)
            .at(4, |ws, window, cx| ws.open_palette(window, cx))
            .at(115, |ws, window, cx| {
                ws.dismiss_modal(crate::shell::modal::Modal::Palette, window, cx)
            })
            .then(|step, window, cx| {
                const ROWS: [(f32, f32); 3] = [(640.0, 150.0), (640.0, 420.0), (640.0, 200.0)];
                if let Some(at) = along(&ROWS, 24, 30, step) {
                    hover(window, cx, at);
                }
                if matches!(step, 84 | 92 | 100) {
                    key(window, cx, "down");
                }
            })],
        "film-settings" => vec![shot("film-settings", |_, _, _| {})
            .steps(120)
            .at(4, |ws, window, cx| ws.open_settings(window, cx))
            .at(105, |ws, window, cx| {
                ws.dismiss_modal(crate::shell::modal::Modal::Settings, window, cx)
            })
            .then(|step, window, cx| {
                const ROWS: [(f32, f32); 3] = [(300.0, 150.0), (300.0, 400.0), (300.0, 150.0)];
                if let Some(at) = along(&ROWS, 24, 30, step) {
                    hover(window, cx, at);
                }
            })],
        "film-start-all" => vec![shot("film-start-all", |ws, window, cx| {
            close_all(ws, cx);
            start(StartTab::All, ws, window, cx);
        })
        .steps(160)
        .then(|step, window, cx| {
            // The "used by you" tiles, the filter chips (resting on the selected one), the kinds' rows left to right
            // on each line (resting on one long enough for its tooltip), then the document cards.
            const PATH: [(f32, f32); 22] = [
                (700.0, 170.0),
                (340.0, 250.0),
                (520.0, 250.0),
                (700.0, 250.0),
                (880.0, 250.0),
                (299.0, 395.0),
                (299.0, 395.0),
                (1180.0, 395.0),
                (330.0, 442.0),
                (1250.0, 442.0),
                (330.0, 488.0),
                (1250.0, 488.0),
                (330.0, 534.0),
                (710.0, 534.0),
                (710.0, 534.0),
                (710.0, 534.0),
                (710.0, 534.0),
                (360.0, 760.0),
                (530.0, 760.0),
                (720.0, 760.0),
                (900.0, 760.0),
                (900.0, 760.0),
            ];
            if let Some(at) = along(&PATH, 7, 4, step) {
                hover(window, cx, at);
            }
        })],
        "film-settings-look" => vec![shot("film-settings-look", |ws, window, cx| {
            ws.open_settings(window, cx);
            ws.set_settings_page(Page::Appearance, cx);
        })
        .steps(120)
        .then(|step, window, cx| {
            // Down the pages and back, then across the canvas backgrounds, the accent swatches and the mode.
            const PATH: [(f32, f32); 10] = [
                (350.0, 154.0),
                (350.0, 478.0),
                (350.0, 190.0),
                (565.0, 490.0),
                (760.0, 490.0),
                (953.0, 490.0),
                (490.0, 318.0),
                (886.0, 318.0),
                (960.0, 194.0),
                (1073.0, 194.0),
            ];
            if let Some(at) = along(&PATH, 10, 4, step) {
                hover(window, cx, at);
            }
        })],
        "film-peek" => {
            let example = |name: &'static str| {
                move |ws: &mut Workspace, _: &mut Window, cx: &mut Context<Workspace>| {
                    if let Some(template) = template(name) {
                        ws.open_peek(
                            crate::shell::start::peek::PeekKey::Example(template),
                            point(px(400.0), px(300.0)),
                            cx,
                        );
                    }
                }
            };
            vec![
                // Opens a preview, swaps it for another card's as the pointer would, then closes it.
                shot("film-peek", |ws, window, cx| {
                    close_all(ws, cx);
                    start(StartTab::Examples, ws, window, cx);
                })
                .steps(60)
                .at(4, example("Delivery"))
                .at(24, example("Architecture"))
                .at(40, |ws, _, cx| ws.close_peek(cx)),
                shot("film-peek-paper", |ws, window, cx| {
                    close_all(ws, cx);
                    start(StartTab::Documents, ws, window, cx);
                })
                .steps(50)
                .at(4, |ws, _, cx| {
                    let language = cardinal_i18n::language();
                    let slug = cardinal_paper::builtin_templates(language)
                        .into_iter()
                        .filter_map(Result::ok)
                        .map(|template| template.slug)
                        .find(|slug| slug.contains("banco"));
                    if let Some(slug) = slug {
                        ws.open_peek(
                            crate::shell::start::peek::PeekKey::Paper(slug),
                            point(px(420.0), px(420.0)),
                            cx,
                        );
                    }
                })
                .at(30, |ws, _, cx| ws.close_peek(cx)),
            ]
        }
        "film-tooltips" => vec![shot("film-tooltips", |ws, _, cx| open(ws, "Delivery", cx))
            .steps(150)
            .at(84, |ws, window, cx| start(StartTab::All, ws, window, cx))
            .then(|step, window, cx| {
                // Long enough on each for its tooltip: a document tab (GPUI's own tooltip), a rail tool and a kind's
                // row on the start screen (the kit's).
                let at = match step {
                    4..44 => (290.0, 16.0),
                    44..84 => (29.0, 260.0),
                    90.. => (710.0, 534.0),
                    _ => return,
                };
                hover(window, cx, point(px(at.0), px(at.1)));
            })],
        "caption-maximize" | "caption-restore" => {
            vec![shot(name, |_, _, _| {}).then(caption_step)]
        }
        "modal" => vec![shot("modal", |ws, _, _| {
            ws.recovered = ws.recovered.max(1);
            ws.start.discard_open = true;
        })],
        "sql-bar" => vec![shot("sql-bar", |ws, _, cx| open(ws, "Logical", cx))],
        "layers" => vec![shot("layers", |ws, _, cx| {
            open(ws, "Logical", cx);
            ws.add_layer(cx);
            ws.add_layer(cx);
            select_first(ws);
            show_side(ws, Side::Layers, cx);
        })],
        "sql-scroll" => vec![shot("sql-scroll", |ws, _, cx| {
            open(ws, "School", cx);
            show_side(ws, Side::Sql, cx);
        })
        .then(|step, window, cx| {
            if step < 10 {
                let at = point(px(1150.0), px(600.0));
                hover(window, cx, at);
                wheel(window, cx, at, -60.0);
            }
        })],
        "storm" => vec![shot("storm", |ws, _, cx| open(ws, "EventStorming", cx))],
        "lod" => vec![
            shot("lod-flowchart", |ws, _, cx| {
                open_generated(ws, generate::flowchart("Flowchart 800", 800), None, cx)
            }),
            shot("lod-flowchart-far", |ws, _, cx| {
                open_generated(
                    ws,
                    generate::flowchart("Flowchart 800", 800),
                    Some(0.03),
                    cx,
                )
            }),
            shot("lod-board", |ws, _, cx| {
                open_generated(ws, generate::board("Board", 150, 400), None, cx)
            }),
            shot("lod-board-far", |ws, _, cx| {
                open_generated(ws, generate::board("Board", 150, 400), Some(0.04), cx)
            }),
        ],
        "move" => vec![
            shot("move-held", |ws, _, cx| open(ws, "Delivery", cx))
                .at(30, begin_move)
                .at(40, |ws, window, cx| move_all(ws, false, window, cx)),
            shot("move-dropped", |ws, _, cx| open(ws, "Delivery", cx))
                .at(30, begin_move)
                .at(40, |ws, window, cx| move_all(ws, true, window, cx)),
            shot("move-inside", |ws, _, cx| open(ws, "Delivery", cx))
                .at(30, |ws, window, cx| {
                    select_where(ws, |e| shape_is(e, |s| s.contains("gateway")));
                    begin_move_selected(ws, window, cx);
                })
                .at(40, |ws, window, cx| move_all(ws, false, window, cx)),
        ],
        "rail-overflow" => vec![shot("rail-overflow", |ws, window, cx| {
            open(ws, "EventStorming", cx);
            window.resize(gpui::size(px(1100.0), px(520.0)));
        })
        .then(|step, window, cx| {
            if step == 0 {
                let at = point(px(28.0), px(300.0));
                hover(window, cx, at);
                wheel(window, cx, at, -60.0);
                hover(window, cx, point(px(600.0), px(300.0)));
            }
        })],
        "where-used" => vec![shot("where-used", |ws, window, cx| {
            open(ws, "Delivery", cx);
            let Some(target) = ws.doc().map(|doc| doc.active_model.clone()) else {
                return;
            };
            ws.run_cmd(Cmd::AddPresentation, window, cx);
            ws.add_slide(cardinal_core::presentation::SlideLayout::DiagramTitle, cx);
            ws.slides_set_diagram(Some(target.clone()), cx);
            ws.add_model(DiagramKind::Flowchart, cx);
            let linking = ws.doc_mut().map(|doc| {
                let bounds = cardinal_core::Rect::new(0.0, 0.0, 160.0, 60.0);
                doc.diagram.add(ElementKind::Text, bounds, "Entregas")
            });
            if let Some(id) = linking {
                let link = cardinal_core::refs::LinkTarget::Model(target.clone());
                ws.set_link(id, Some(link), cx);
            }
            ws.switch_model(&target, cx);
            ws.open_where_used(None, window, cx);
        })],
        "slides" => vec![shot("slides", |ws, window, cx| {
            open(ws, "Delivery", cx);
            ws.run_cmd(Cmd::AddPresentation, window, cx);
        })],
        "slides-tour" => vec![shot("slides-tour", |ws, window, cx| {
            open(ws, "Delivery", cx);
            ws.run_cmd(Cmd::AddPresentation, window, cx);
            ws.add_slide(cardinal_core::presentation::SlideLayout::DiagramTitle, cx);
            let model = ws.doc().and_then(|doc| {
                doc.models().into_iter().map(|(id, _, _)| id).find(|id| {
                    doc.model_diagram(id).is_some_and(|diagram| {
                        !cardinal_core::presentation::edit::tour_stops(diagram).is_empty()
                    })
                })
            });
            ws.slides_set_diagram(model, cx);
            show_side(ws, Side::Inspector, cx);
        })],
        "paper" => vec![shot("paper", |ws, cx_window, cx| {
            close_all(ws, cx);
            let language = cardinal_i18n::language();
            let slug = cardinal_paper::builtin_templates(language)
                .into_iter()
                .filter_map(Result::ok)
                .map(|template| template.slug)
                .next();
            match slug {
                Some(slug) => ws.new_paper_doc(&slug, cx),
                None => ws.run_cmd(Cmd::New(DiagramKind::Flowchart), cx_window, cx),
            }
        })],
        "doc-caret" => vec![shot("doc-caret", move |ws, window, cx| {
            open_document(ws, window, cx, |_| Some(Selection::caret(block(3, 21))));
        })],
        "doc-selection" => vec![shot("doc-selection", move |ws, window, cx| {
            open_document(ws, window, cx, |_| {
                Some(Selection::new(block(2, 14), block(4, 20)))
            });
        })],
        "doc-table" => vec![shot("doc-table", |ws, window, cx| {
            let cell = |row, column, offset| {
                Position::new(
                    Target::Cell {
                        block: BlockId(5),
                        row,
                        column,
                    },
                    offset,
                )
            };
            open_document(ws, window, cx, |_| {
                Some(Selection::new(cell(1, 0, 2), cell(1, 2, 2)))
            });
        })],
        "doc-autoscroll" => vec![shot("doc-autoscroll", move |ws, window, cx| {
            open_document(ws, window, cx, |_| Some(Selection::caret(block(2, 0))));
            ws.paper_middle_down(point(px(700.0), px(420.0)), cx);
        })],
        "doc-footnote" => vec![shot("doc-footnote", |ws, window, cx| {
            use cardinal_core::model::RichText;
            use cardinal_core::paper::BlockKind;
            let note = "segundo o painel de operação de dezembro";
            let mut text = RichText::new(&format!(
                "A fila atende 12 mil notas por hora no pico{note}, com folga de 30%."
            ));
            let start = "A fila atende 12 mil notas por hora no pico".len();
            if text.add_note(start..start + note.len()).is_none() {
                eprintln!("Cardinal: the shot's footnote was not added");
            }
            let blocks = vec![
                BlockKind::heading(1, "Capacidade"),
                BlockKind::Paragraph { text },
            ];
            open_blocks(ws, window, cx, blocks, None);
        })],
        "doc-callout" => vec![shot("doc-callout", |ws, window, cx| {
            use cardinal_core::model::RichText;
            use cardinal_core::paper::{BlockKind, CalloutTone};
            let mut blocks = vec![BlockKind::heading(1, "Primeira semana")];
            for (tone, text) in [
                (
                    CalloutTone::Note,
                    "O ambiente local sobe com um comando: make dev.",
                ),
                (
                    CalloutTone::Tip,
                    "Se algo aqui não funcionar, o erro é do guia. Corrija no mesmo dia.",
                ),
                (
                    CalloutTone::Warning,
                    "Nunca aponte o emissor local para a SEFAZ de produção.",
                ),
                (
                    CalloutTone::Danger,
                    "Apagar a fila de emissão perde notas já assinadas.",
                ),
            ] {
                blocks.push(BlockKind::Callout {
                    tone,
                    text: RichText::new(text),
                });
            }
            open_blocks(ws, window, cx, blocks, None);
        })],
        "doc-aesthetic" => vec![
            shot("doc-aesthetic", |ws, _, cx| {
                new_paper(ws, 0, cx);
                ws.set_paper_aesthetic(SWITCHED_AESTHETIC, cx);
            }),
            shot("doc-aesthetic-panel", |ws, _, cx| {
                new_paper(ws, 0, cx);
                ws.settings.side_hidden = false;
                ws.side = crate::panels::side::Side::Inspector;
                cx.notify();
            }),
            {
                let first = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
                let kept = first.clone();
                shot("doc-aesthetic-back", |ws, _, cx| new_paper(ws, 0, cx))
                    .at(0, move |ws, _, cx| {
                        if let Some(paper) = ws.doc().and_then(|doc| doc.paper()) {
                            kept.replace(paper.props.aesthetic.clone());
                        }
                        ws.set_paper_aesthetic(SWITCHED_AESTHETIC, cx);
                    })
                    .at(60, move |ws, _, cx| {
                        let slug = first.borrow().clone();
                        ws.set_paper_aesthetic(&slug, cx);
                    })
            },
        ],
        "doc-cover-edit" => vec![shot("doc-cover-edit", |ws, _, cx| new_paper(ws, 0, cx)).at(
            60,
            |ws, window, cx| {
                let title = ws.current_layout().and_then(|layout| {
                    layout
                        .covers
                        .iter()
                        .position(|f| f.key == cardinal_paper::CoverKey::Title)
                });
                let Some(title) = title else { return };
                ws.paper_cover_edit(title, None, window, cx);
                ws.paper.cover_input.update(cx, |state, cx| {
                    let typed = format!("{} 2027", state.value());
                    state.set_value(typed, window, cx);
                });
            },
        )],
        "doc-template" => vec![
            shot("doc-template", |ws, _, cx| {
                new_paper(ws, 0, cx);
                switch_template(ws, 1, cx);
            }),
            shot("doc-template-back", |ws, _, cx| new_paper(ws, 0, cx))
                .at(0, |ws, _, cx| switch_template(ws, 1, cx))
                .at(60, |ws, _, cx| switch_template(ws, 0, cx)),
        ],
        "doc-typing" => vec![
            typing("doc-typing-ahead", true),
            typing("doc-typing-landed", false),
        ],
        "doc-list-indent" => vec![shot("doc-list-indent", move |ws, window, cx| {
            use cardinal_core::model::RichText;
            use cardinal_core::paper::BlockKind;
            let item = |text: &str| BlockKind::ListItem {
                ordered: false,
                level: 0,
                text: RichText::new(text),
            };
            let blocks = vec![
                BlockKind::heading(1, "Próximos passos"),
                item("Avaliação do entregador"),
                item("Nota de um a cinco"),
                item("Comentário opcional"),
                item("Histórico de pedidos"),
            ];
            open_blocks(ws, window, cx, blocks, Some(Selection::caret(block(3, 4))));
        })
        .then(|step, window, cx| match step {
            0 => key(window, cx, "tab"),
            2 => key(window, cx, "down"),
            4 => key(window, cx, "tab"),
            6 => key(window, cx, "tab"),
            8 => key(window, cx, "shift-tab"),
            _ => {}
        })],
        "doc-table-tab" => vec![shot("doc-table-tab", |ws, window, cx| {
            let cell = Position::new(
                Target::Cell {
                    block: BlockId(5),
                    row: 2,
                    column: 1,
                },
                3,
            );
            open_document(ws, window, cx, |_| Some(Selection::caret(cell)));
        })
        .then(|step, window, cx| match step {
            0 | 4 => key(window, cx, "tab"),
            8 => key(window, cx, "S"),
            9 => key(window, cx, "a"),
            10 => key(window, cx, "l"),
            11 => key(window, cx, "v"),
            _ => {}
        })],
        "doc-open-top" => vec![shot("doc-open-top", |ws, _, cx| new_paper(ws, 0, cx))
            .at(0, |ws, _, _| ws.paper_scroll_by(1200.0))
            .at(20, |ws, _, cx| new_paper(ws, 1, cx))],
        "doc-spec" => vec![
            shot("doc-spec", |ws, _, cx| open_spec_with_diagram(ws, cx))
                .at(40, |ws, _, _| ws.paper_scroll_by(2600.0)),
            shot("doc-spec-diagram", |ws, _, cx| {
                open_spec_with_diagram(ws, cx)
            })
            .at(40, |ws, _, _| ws.paper_scroll_by(3550.0)),
        ],
        "peek-paper" => vec![shot("peek-paper", |ws, window, cx| {
            close_all(ws, cx);
            start(StartTab::Documents, ws, window, cx);
            let language = cardinal_i18n::language();
            let slug = cardinal_paper::builtin_templates(language)
                .into_iter()
                .filter_map(Result::ok)
                .map(|template| template.slug)
                .find(|slug| slug.contains("banco"));
            if let Some(slug) = slug {
                ws.open_peek(
                    crate::shell::start::peek::PeekKey::Paper(slug),
                    point(px(420.0), px(420.0)),
                    cx,
                );
            }
        })],
        "copy-image" => vec![
            shot("copy-image-selection", |ws, _, cx| {
                open(ws, "Delivery", cx);
                if let Some(doc) = ws.doc_mut() {
                    doc.selection = doc.diagram.elements.iter().take(2).map(|e| e.id).collect();
                }
            })
            .at(5, |ws, _, cx| ws.copy_image(cx))
            .at(10, |ws, _, cx| {
                save_clipboard(ws, cx, "copy-image-selection")
            }),
            shot("copy-image-whole", |ws, _, cx| {
                open(ws, "Delivery", cx);
                if let Some(doc) = ws.doc_mut() {
                    doc.selection.clear();
                }
            })
            .at(5, |ws, _, cx| ws.copy_image(cx))
            .at(10, |ws, _, cx| save_clipboard(ws, cx, "copy-image-whole")),
            shot("copy-image-doc-diagram", |ws, _, cx| {
                open_spec_with_diagram(ws, cx)
            })
            .at(30, |ws, _, _| select_first_diagram(ws))
            .at(35, |ws, _, cx| ws.copy_image(cx))
            .at(40, |ws, _, cx| {
                save_clipboard(ws, cx, "copy-image-doc-diagram")
            }),
            shot("copy-image-doc-page", |ws, _, cx| {
                open_spec_with_diagram(ws, cx)
            })
            .at(30, |ws, _, cx| {
                ws.paper.selected = None;
                ws.copy_image(cx);
            })
            .at(1190, |ws, _, cx| {
                save_clipboard(ws, cx, "copy-image-doc-page")
            })
            .steps(1200),
        ],
        "doc-print" => vec![shot("doc-print", |ws, _, cx| {
            open_spec_with_diagram(ws, cx);
            write_printed_page(ws, ws.tokens().dark);
        })],
        "paper-start" => vec![shot("paper-start", |ws, window, cx| {
            close_all(ws, cx);
            ws.new_paper_doc(crate::paper::BLANK_TEMPLATE, cx);
            start(StartTab::All, ws, window, cx);
        })],
        "tabs-menu" => vec![shot("tabs-menu", |ws, window, cx| {
            open(ws, "Delivery", cx);
            for id in ["Flowchart", "Logical", "EventStorming"] {
                if let Some(template) = template(id) {
                    ws.open_template(template, cx);
                }
            }
            ws.open_tab_actions_menu(gpui::point(gpui::px(300.0), gpui::px(34.0)), window, cx);
        })],
        "tabs-1" => vec![shot("tabs-1", |ws, _, cx| open(ws, "Delivery", cx))],
        "tabs-8" => vec![shot("tabs-8", |ws, _, cx| {
            close_all(ws, cx);
            for template in Template::ALL.into_iter().take(8) {
                ws.open_template(template, cx);
            }
        })],
        "empty" => [
            DiagramKind::Conceptual,
            DiagramKind::Logical,
            DiagramKind::Document,
            DiagramKind::Flowchart,
            DiagramKind::Free,
            DiagramKind::MindMap,
        ]
        .into_iter()
        .map(|kind| {
            shot(
                format!("empty-{kind:?}").to_lowercase(),
                move |ws, _, cx| {
                    close_all(ws, cx);
                    ws.open_blank(kind, cx);
                },
            )
        })
        .collect(),
        "menus" => vec![
            shot("menu-items", |ws, window, cx| {
                open(ws, "Delivery", cx);
                ws.toggle_items_menu(window, cx);
            }),
            shot("menu-space", |ws, window, cx| {
                open(ws, "Delivery", cx);
                ws.toggle_menu(crate::shell::appmenu::Which::Space, 44.0, window, cx);
            }),
            shot("menu-space-actions", |ws, window, cx| {
                open(ws, "Delivery", cx);
                ws.open_space_actions_menu(point(px(200.0), px(44.0)), window, cx);
            }),
            shot("menu-recent", |ws, window, cx| {
                start(StartTab::Recent, ws, window, cx);
                ws.open_recent_menu(
                    PathBuf::from("pedidos.cardinal"),
                    point(px(320.0), px(260.0)),
                    window,
                    cx,
                );
            }),
            shot("menu-new-item", |ws, window, cx| {
                open(ws, "Delivery", cx);
                ws.open_new_item_menu(point(px(200.0), px(120.0)), window, cx);
            }),
            shot("menu-item-actions", |ws, window, cx| {
                open(ws, "Delivery", cx);
                let Some(model) = ws.doc().map(|doc| doc.active_model.clone()) else {
                    return;
                };
                ws.open_item_actions_menu(model, point(px(120.0), px(120.0)), window, cx);
            }),
            shot("menu-canvas-element", |ws, window, cx| {
                open(ws, "Delivery", cx);
                let hit = ws.doc().and_then(|doc| {
                    doc.diagram
                        .elements
                        .iter()
                        .find(|element| element.line().is_none())
                        .map(|element| element.id)
                });
                ws.open_canvas_menu(point(px(620.0), px(360.0)), hit, window, cx);
            }),
            shot("menu-canvas-empty", |ws, window, cx| {
                open(ws, "Delivery", cx);
                ws.open_canvas_menu(point(px(620.0), px(360.0)), None, window, cx);
            }),
        ],
        "canvas-ui" => vec![
            shot("canvas-find", |ws, window, cx| {
                open(ws, "Delivery", cx);
                ws.open_find(window, cx);
            }),
            shot("canvas-replace", |ws, window, cx| {
                open(ws, "Delivery", cx);
                ws.open_replace(window, cx);
            }),
            shot("project-panel", |ws, _, cx| {
                open(ws, "Delivery", cx);
                ws.settings.project_panel = crate::settings::ProjectPanel::Open;
            }),
        ],
        "dialogs" => vec![
            shot("dialog-onboarding", |ws, window, cx| {
                open(ws, "Delivery", cx);
                ws.open_onboarding(window, cx);
            }),
            shot("dialog-gallery", |ws, window, cx| {
                ws.open_gallery(window, cx);
            }),
            shot("dialog-compare", |ws, _, cx| {
                open(ws, "Delivery", cx);
                // A template has no file, autosave or version to compare with, so mark one and change a name after it.
                if let Some(doc) = ws.doc_mut() {
                    let (diagram, model) = (doc.diagram.clone(), doc.active_model.clone());
                    doc.edit_project(|project| {
                        let id = project.next_snapshot_id();
                        project.snapshots.push(cardinal_core::project::Snapshot {
                            id,
                            model,
                            label: format!("v{id}"),
                            created: String::new(),
                            diagram,
                        });
                    });
                    doc.edit("rename", |diagram| {
                        if let Some(element) = diagram.elements.first_mut() {
                            element.text.push_str(" 2");
                        }
                    });
                }
                ws.open_compare(cx);
            }),
            shot("dialog-review", |ws, _, cx| {
                open(ws, "Conceptual", cx);
                ws.open_review(cx);
            }),
            shot("dialog-close-dirty", |ws, window, cx| {
                open(ws, "Delivery", cx);
                if let Some(doc) = ws.doc_mut() {
                    doc.dirty = true;
                }
                ws.close_tab(0, window, cx);
            }),
        ],
        "notes" => vec![
            shot("notes-notice", |ws, _, cx| {
                open(ws, "Delivery", cx);
                offer_notes(ws);
            }),
            shot("notes-popover", |ws, _, cx| {
                open(ws, "Delivery", cx);
                offer_notes(ws);
                ws.open_notes(cx);
            }),
            shot("notes-about", |ws, window, cx| ws.open_about(window, cx)),
        ],
        "film-buttons" => vec![shot("film-buttons", |ws, _, cx| {
            ws.settings.floating_tools = false;
            open(ws, "Delivery", cx);
        })
        .steps(150)
        .then(|step, window, cx| {
            // Rests off and on the Export button, a rail tool and a tab, long enough to see each fade whole.
            const STOPS: [(f32, f32); 6] = [
                (700.0, 500.0),
                (1098.0, 21.0),
                (700.0, 500.0),
                (30.0, 190.0),
                (700.0, 500.0),
                (90.0, 21.0),
            ];
            if step % 25 == 0 {
                if let Some(&(x, y)) = STOPS.get(step / 25) {
                    hover(window, cx, point(px(x), px(y)));
                }
            }
        })],
        "doc-cover-empty" => {
            let on_cover = |step: usize, window: &mut Window, cx: &mut App| {
                if step == 60 {
                    hover(window, cx, point(px(560.0), px(480.0)));
                }
            };
            let mut shots: Vec<Shot> = LOOKS
                .into_iter()
                .map(|slug| {
                    shot(format!("doc-cover-empty-{slug}"), move |ws, _, cx| {
                        open_unnumbered(ws, slug, "4 TB", cx);
                    })
                    .then(on_cover)
                })
                .collect();
            for (name, figure) in [("title", ""), ("long", "1.284.930 notas")] {
                shots.push(shot(
                    format!("doc-cover-empty-figure-{name}"),
                    move |ws, _, cx| open_unnumbered(ws, "grade-suica", figure, cx),
                ));
            }
            for slug in ["despojado", "academico"] {
                shots.push(
                    shot(
                        format!("doc-cover-empty-typing-{slug}"),
                        move |ws, _, cx| {
                            open_unnumbered(ws, slug, "4 TB", cx);
                        },
                    )
                    .at(60, |ws, window, cx| {
                        let [(_, code), _] = &ws.paper.cover_focus;
                        window.focus(code, cx);
                    })
                    .then(|step, window, cx| {
                        if step == 70 {
                            strike(window, cx, "enter", 1);
                        }
                    }),
                );
            }
            shots
        }
        "film-cover-empty" => vec![shot("film-cover-empty", |ws, _, cx| {
            open_unnumbered(ws, "despojado", "4 TB", cx);
        })
        .steps(120)
        .then(|step, window, cx| match step {
            0 => hover(window, cx, point(px(20.0), px(480.0))),
            20 => hover(window, cx, point(px(560.0), px(480.0))),
            70 => hover(window, cx, point(px(20.0), px(480.0))),
            _ => {}
        })],
        "legend-anchors" => [
            cardinal_core::extra::LegendAnchor::Top,
            cardinal_core::extra::LegendAnchor::Left,
            cardinal_core::extra::LegendAnchor::Right,
            cardinal_core::extra::LegendAnchor::Bottom,
        ]
        .into_iter()
        .map(|anchor| {
            shot(format!("legend-{}", anchor.id()), move |ws, _, cx| {
                open(ws, "Flowchart", cx);
                if let Some(doc) = ws.doc_mut() {
                    let mut diagram = doc.diagram.clone();
                    let id = cardinal_core::edit::add_legend(
                        &mut diagram,
                        cardinal_core::Point::new(0.0, 0.0),
                    );
                    if let Some(legend) = diagram.get_mut(id) {
                        cardinal_core::extra::set_legend_anchor(&mut legend.extra, Some(anchor));
                    }
                    cardinal_core::edit::refresh_legend(&mut diagram, id);
                    doc.diagram = diagram;
                    doc.select(vec![id]);
                }
                ws.inspector.invalidate();
                show_side(ws, Side::Inspector, cx);
                ws.zoom_fit(cx);
            })
        })
        .collect(),
        "organize" => [
            "Flowchart",
            "PasswordReset",
            "Dfd",
            "Payroll",
            "C4",
            "Banking",
            "Network",
            "HomeNetwork",
            "Bpmn",
            "Refund",
        ]
        .into_iter()
        .flat_map(|id| {
            [
                shot(format!("organize-{id}-before"), move |ws, _, cx| {
                    open(ws, id, cx)
                }),
                shot(format!("organize-{id}-after"), move |ws, _, cx| {
                    open(ws, id, cx);
                    ws.organize(cx);
                    ws.zoom_fit(cx);
                }),
            ]
        })
        .collect(),
        "flow-shapes" => vec![shot("flow-shapes", |ws, _, cx| {
            ws.settings.floating_tools = false;
            ws.settings.tool_rail = crate::settings::RailMode::Wide;
            open(ws, "Flowchart", cx);
        })],
        "film-notes" => vec![shot("film-notes", |ws, _, cx| {
            open(ws, "Delivery", cx);
            offer_notes(ws);
        })
        .steps(60)
        .at(4, |ws, _, cx| ws.open_notes(cx))
        .at(36, |ws, _, cx| ws.close_notes(cx))],
        "status" => vec![
            shot("status-error", |ws, _, cx| {
                open(ws, "Delivery", cx);
                ws.say(
                    crate::workspace::said!(cardinal_i18n::tr!("review.no_entities")),
                    Tone::Error,
                );
            }),
            shot("status-ok", |ws, _, cx| {
                open(ws, "Delivery", cx);
                ws.say(
                    crate::workspace::said!(cardinal_i18n::tr!("review.no_entities")),
                    Tone::Ok,
                );
            }),
        ],
        "status-failure" => {
            let fail = |ws: &mut Workspace, cx: &mut Context<Workspace>| {
                open(ws, "Delivery", cx);
                ws.fail(
                    crate::workspace::said!(cardinal_i18n::tr!(
                        "workspace.export_failed",
                        error = "Access is denied. (os error 5)"
                    )),
                    Some(std::env::temp_dir().join("diagram.drawio")),
                );
            };
            vec![
                shot("status-failure", move |ws, _, cx| fail(ws, cx)),
                shot("status-failure-details", move |ws, _, cx| {
                    fail(ws, cx);
                    ws.failure_open = true;
                }),
                shot("status-written", |ws, _, cx| {
                    open(ws, "Delivery", cx);
                    let path = std::env::temp_dir().join("diagram.drawio");
                    ws.say_written(
                        path,
                        crate::workspace::said!(cardinal_i18n::tr!(
                            "workspace.exported",
                            path = "diagram.drawio"
                        )),
                        Tone::Ok,
                    );
                }),
            ]
        }
        "wide-names" => vec![shot("wide-names", |ws, _, cx| {
            ws.settings.tool_rail = crate::settings::RailMode::Wide;
            open(ws, "Logical", cx);
            select_first(ws);
            show_side(ws, Side::Inspector, cx);
        })],
        "languages" => ["en", "es", "it", "pt-BR"]
            .into_iter()
            .map(|code| {
                shot(
                    format!("lang-{code}").to_lowercase(),
                    move |ws, window, cx| {
                        crate::ui::set_language(code);
                        window.resize(gpui::size(px(1024.0), px(720.0)));
                        open(ws, "Logical", cx);
                        select_first(ws);
                        show_side(ws, Side::Inspector, cx);
                    },
                )
            })
            .collect(),
        "templates" => Template::ALL
            .into_iter()
            .map(|template| {
                shot(format!("template-{template:?}"), move |ws, _, cx| {
                    open(ws, &format!("{template:?}"), cx);
                })
            })
            .collect(),
        "version-history" => vec![shot("version-history", |ws, _, cx| {
            open(ws, "Delivery", cx);
            keep_versions(ws);
            ws.open_version_history(cx);
        })],
        "custom-icons" => vec![shot("custom-icons", |ws, _, cx| {
            open(ws, "Architecture", cx);
            add_custom_icons(ws);
            if ws.shown_drawer() != Some(Drawer::Icons) {
                ws.toggle_drawer(Drawer::Icons, cx);
            }
        })],
        _ => Vec::new(),
    }
}

/// Starts taking the screenshots `list` names (a comma list of [`NAMES`]) into `out`.
pub fn start_shots(
    list: &str,
    out: PathBuf,
    workspace: &Entity<Workspace>,
    window: &Window,
    cx: &mut App,
) {
    let names: Vec<&str> = list
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .flat_map(|name| match name {
            "all" => NAMES.to_vec(),
            other => vec![other],
        })
        .collect();
    let unknown: Vec<&&str> = names.iter().filter(|name| !NAMES.contains(name)).collect();
    if !unknown.is_empty() {
        eprintln!(
            "shot: unknown screens {unknown:?}; known: {}",
            NAMES.join(", ")
        );
    }
    let shots: Vec<Shot> = names.iter().flat_map(|name| shots(name)).collect();
    if let Err(error) = std::fs::create_dir_all(&out) {
        eprintln!("shot: {}: {error}", out.display());
    }
    workspace.update(cx, |workspace, _| workspace.onboarding = None);
    let handle = window.window_handle();
    let hwnd = window_hwnd(window);
    let workspace = workspace.downgrade();
    let hover_at = point_from_env("CARDINAL_SHOT_HOVER");
    // Every shot starts from the same window size and language, so one that resizes or switches language does not
    // leak into the shots after it. CARDINAL_SHOT_SIZE ("1024,720") picks that size.
    let base = point_from_env("CARDINAL_SHOT_SIZE")
        .map(|at| gpui::size(at.x, at.y))
        .unwrap_or(window.viewport_size());
    let language = cardinal_i18n::language();
    let tabs = std::env::var("CARDINAL_SHOT_TABS")
        .ok()
        .and_then(|text| text.trim().parse::<usize>().ok())
        .unwrap_or(0);
    // CARDINAL_SHOT_FILM records every step of a shot's script as a numbered frame, in the light theme only, so motion
    // can be watched frame by frame.
    let film = std::env::var_os("CARDINAL_SHOT_FILM").is_some();
    // CARDINAL_SHOT_FILM_DARK films the dark theme instead.
    let film_dark = std::env::var_os("CARDINAL_SHOT_FILM_DARK").is_some();
    let themes: &[bool] = match (film, film_dark) {
        (true, true) => &[true],
        (true, false) => &[false],
        _ => &[false, true],
    };
    cx.spawn(async move |cx| {
        wait(cx, SETTLE).await;
        for &dark in themes {
            for shot in &shots {
                let done = cx.update_window(handle, |_, window, cx| {
                    let Some(workspace) = workspace.upgrade() else {
                        return false;
                    };
                    window.resize(base);
                    crate::ui::set_language(language);
                    workspace.update(cx, |workspace, cx| {
                        reset(workspace, window, cx);
                        set_dark(workspace, dark, window, cx);
                        (shot.setup)(workspace, window, cx);
                    });
                    window.refresh();
                    true
                });
                if !matches!(done, Ok(true)) {
                    break;
                }
                wait(cx, SETTLE).await;
                if shot.after.is_some() || !shot.later.is_empty() {
                    let mut frames = Vec::new();
                    let began = web_time::Instant::now();
                    for step in 0..shot.steps {
                        let stepped = cx.update_window(handle, |_, window, cx| {
                            if let Some(after) = &shot.after {
                                after(step, window, cx);
                            }
                            let changes = shot.later.iter().filter(|(at, _)| *at == step);
                            for (_, change) in changes {
                                if let Some(workspace) = workspace.upgrade() {
                                    workspace
                                        .update(cx, |workspace, cx| change(workspace, window, cx));
                                }
                            }
                            window.refresh();
                        });
                        if stepped.is_err() {
                            break;
                        }
                        if film {
                            wait(cx, Duration::from_millis(8)).await;
                            if let Some(capture) = hwnd.and_then(cardinal_perf::capture::window) {
                                frames.push((began.elapsed(), capture));
                            }
                        } else {
                            wait(cx, Duration::from_millis(16)).await;
                        }
                    }
                    if film {
                        save_film(&out.join(&shot.name), frames);
                    }
                    wait(cx, SETTLE).await;
                }
                if hover_at.is_some() || tabs > 0 {
                    let poked = cx.update_window(handle, |_, window, cx| {
                        tab(window, cx, tabs);
                        if let Some(at) = hover_at {
                            hover(window, cx, at);
                        }
                        window.refresh();
                    });
                    if poked.is_err() {
                        break;
                    }
                    wait(cx, SETTLE).await;
                }
                let theme = if dark { "dark" } else { "light" };
                save(hwnd, &out.join(format!("{}-{theme}.png", shot.name)));
            }
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

async fn wait(cx: &mut AsyncApp, time: Duration) {
    cx.background_executor().timer(time).await;
}

/// Shows the Cardinal theme in its light or dark variant, without saving the choice.
fn set_dark(
    workspace: &mut Workspace,
    dark: bool,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let appearance = crate::themes::Appearance {
        mode: if dark {
            crate::themes::Mode::Dark
        } else {
            crate::themes::Mode::Light
        },
        ..workspace.theme.appearance.clone()
    };
    let tokens = appearance.resolve_with(
        crate::workspace::os_dark(window),
        &workspace.settings.accessibility,
    );
    crate::theme::apply(&tokens, &workspace.settings.accessibility, cx);
    workspace.theme = crate::workspace::Theme { appearance, tokens };
    cx.notify();
}

#[cfg(windows)]
fn window_hwnd(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

#[cfg(not(windows))]
fn window_hwnd(_: &Window) -> Option<isize> {
    None
}

/// Writes the frames of a filmed shot into `dir` as `000.png`, `001.png`…, with `times.txt` holding each frame's
/// milliseconds since the script began.
fn save_film(dir: &Path, frames: Vec<(Duration, cardinal_perf::capture::Capture)>) {
    if let Err(error) = std::fs::create_dir_all(dir) {
        eprintln!("shot: {}: {error}", dir.display());
        return;
    }
    let mut times = String::new();
    for (i, (at, capture)) in frames.into_iter().enumerate() {
        times.push_str(&format!("{}\n", at.as_millis()));
        let Some(image) = image::RgbaImage::from_raw(capture.width, capture.height, capture.rgba)
        else {
            continue;
        };
        if let Err(error) = image.save(dir.join(format!("{i:03}.png"))) {
            eprintln!("shot: {}: {error}", dir.display());
        }
    }
    if let Err(error) = std::fs::write(dir.join("times.txt"), times) {
        eprintln!("shot: {}: {error}", dir.display());
    }
    eprintln!("shot: film {}", dir.display());
}

fn save(hwnd: Option<isize>, path: &Path) {
    let Some(capture) = hwnd.and_then(cardinal_perf::capture::window) else {
        eprintln!("shot: could not capture {}", path.display());
        return;
    };
    let Some(image) = image::RgbaImage::from_raw(capture.width, capture.height, capture.rgba)
    else {
        eprintln!("shot: bad capture size for {}", path.display());
        return;
    };
    match image.save(path) {
        Ok(()) => eprintln!("shot: {}", path.display()),
        Err(error) => eprintln!("shot: {}: {error}", path.display()),
    }
}
