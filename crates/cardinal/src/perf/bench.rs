//! The scenarios of `CARDINAL_BENCH`: what the app does to itself, frame after frame, while the meter times it.
//!
//! Every action goes through the code a person's input reaches: the canvas's own pointer handlers, the workspace's
//! commands and the editing API of the text box. No operating system input is sent.

use cardinal_core::project::ModelId;
use cardinal_core::{DiagramKind, ElementKind};
use gpui::{
    point, px, Context, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
};
use gpui::{ScrollDelta, ScrollEvent, ScrollSource, TouchPhase, Window};

use crate::commands::Cmd;
use crate::panels::drawer::Drawer;
use crate::panels::side::Side;
use crate::workspace::{Drag, Workspace};

/// A thing to do while measuring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    Idle,
    PanZoom,
    /// [`Scenario::PanZoom`] over a whiteboard of pictures and freehand strokes.
    PanZoomBoard,
    /// [`Scenario::PanZoom`] with every element of the diagram selected.
    PanZoomSelected,
    DragMany,
    Hover,
    Type,
    /// [`Scenario::Type`] while the project is saved and autosaved every second or so.
    TypeWhileSaving,
    /// [`Scenario::PanZoomBoard`] while the project is saved and autosaved every second or so.
    PanWhileSaving,
    Tabs,
    IconsScroll,
    DocumentScroll,
    SlidesPresent,
    PaperType,
    ListsLayers,
    ListsCheck,
    ListsSql,
    ListsComments,
    BigLoad,
    /// The project opened and closed over and over, then left closed, to see its memory come back.
    Reopen,
    /// The mouse wheel over the examples of the start screen.
    HomeWheel,
    /// The mouse wheel over a document from a bundled template.
    PaperWheel,
    /// The mouse wheel over a large example, opened at the start.
    ExampleWheel,
    Soak,
}

/// What the soak cycles through, each for [`SOAK_SLICE`].
const SOAK_ORDER: [Scenario; 7] = [
    Scenario::PanZoom,
    Scenario::DragMany,
    Scenario::Type,
    Scenario::Tabs,
    Scenario::IconsScroll,
    Scenario::DocumentScroll,
    Scenario::SlidesPresent,
];

const SOAK_SLICE: f64 = 20.0;

/// Frames of one press, drag and release of the selection.
const DRAG_FRAMES: u64 = 180;

impl Scenario {
    pub const NAMES: [(&'static str, Scenario); 24] = [
        ("idle", Scenario::Idle),
        ("pan-zoom", Scenario::PanZoom),
        ("pan-zoom-board", Scenario::PanZoomBoard),
        ("pan-zoom-selected", Scenario::PanZoomSelected),
        ("drag-many", Scenario::DragMany),
        ("hover", Scenario::Hover),
        ("type", Scenario::Type),
        ("type-while-saving", Scenario::TypeWhileSaving),
        ("pan-while-saving", Scenario::PanWhileSaving),
        ("tabs", Scenario::Tabs),
        ("icons-scroll", Scenario::IconsScroll),
        ("document-scroll", Scenario::DocumentScroll),
        ("slides-present", Scenario::SlidesPresent),
        ("paper-type", Scenario::PaperType),
        ("lists-layers", Scenario::ListsLayers),
        ("lists-check", Scenario::ListsCheck),
        ("lists-sql", Scenario::ListsSql),
        ("lists-comments", Scenario::ListsComments),
        ("big-load", Scenario::BigLoad),
        ("reopen", Scenario::Reopen),
        ("home-wheel", Scenario::HomeWheel),
        ("paper-wheel", Scenario::PaperWheel),
        ("example-wheel", Scenario::ExampleWheel),
        ("soak", Scenario::Soak),
    ];

    pub fn parse(name: &str) -> Option<Scenario> {
        Self::NAMES
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, scenario)| *scenario)
    }

    pub fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(_, scenario)| *scenario == self)
            .map_or("scenario", |(name, _)| name)
    }

    /// How long the scenario runs unless `CARDINAL_BENCH_SECONDS` says otherwise.
    pub fn default_seconds(self) -> f64 {
        match self {
            Scenario::Idle => 60.0,
            Scenario::BigLoad => 20.0,
            Scenario::Reopen => REOPEN_CYCLE * REOPEN_TIMES + 6.0,
            Scenario::ListsLayers
            | Scenario::ListsCheck
            | Scenario::ListsSql
            | Scenario::ListsComments => 15.0,
            Scenario::Soak => 720.0,
            _ => 30.0,
        }
    }

    /// Whether the scenario needs the frame loop. An idle app has none, because asking for frames is work.
    pub fn drives_frames(self) -> bool {
        self != Scenario::Idle
    }

    /// The kinds of diagram the scenario works on, in order of preference; empty when it does not care.
    fn wants(self) -> &'static [DiagramKind] {
        match self {
            Scenario::PanZoom
            | Scenario::PanZoomSelected
            | Scenario::DragMany
            | Scenario::Hover
            | Scenario::Type
            | Scenario::TypeWhileSaving => &[DiagramKind::Logical, DiagramKind::Flowchart],
            Scenario::IconsScroll => &[DiagramKind::SystemDesign],
            Scenario::ListsLayers
            | Scenario::ListsCheck
            | Scenario::ListsSql
            | Scenario::ListsComments => &[DiagramKind::Logical],
            Scenario::PanZoomBoard | Scenario::PanWhileSaving => &[DiagramKind::Excalidraw],
            _ => &[],
        }
    }
}

/// The state of a scenario that is running.
pub struct Run {
    scenario: Scenario,
    /// The scenario being done right now, which differs from `scenario` only in the soak.
    phase: Option<Scenario>,
    phase_began: f64,
    frame: u64,
    dragging: Option<gpui::Point<gpui::Pixels>>,
    drag_began: u64,
    typed: u64,
    scroll: f32,
    /// Typing on the page of `paper-type`.
    pub paper: PaperTyping,
    /// What `hover` measures.
    pub hover: HoverTiming,
    /// The frames the wheel scenarios keep with `CARDINAL_BENCH_FRAMES`.
    recording: super::scroll::Recording,
    /// Notes a scenario adds to the summary.
    pub notes: Vec<(&'static str, String)>,
}

/// What `paper-type` measures: from each key to the first frame that shows it, and to the frame that shows Typst's
/// layout of it.
#[derive(Default)]
pub struct PaperTyping {
    /// Keys for the frame loop to send through the window, which it cannot do while the workspace is being updated.
    pub keys: Vec<gpui::Keystroke>,
    /// Keys sent and not yet laid out: the revision each made, when it was sent and whether a frame showed it.
    waiting: Vec<(u64, std::time::Instant, bool)>,
    shown_ms: Vec<f64>,
    laid_out_ms: Vec<f64>,
    /// The frame the caret was placed on, after which typing starts.
    placed: Option<u64>,
}

/// Pointer moves sent per frame by `hover`, as a gaming mouse reports them at 1000 Hz on a 60 Hz display.
const HOVER_MOVES_PER_FRAME: usize = 16;

/// What `hover` measures: the time of each `mouse_move` call, and the hover hit tests plus the calls per frame.
#[derive(Default)]
pub struct HoverTiming {
    per_event_us: Vec<f64>,
    per_frame_ms: Vec<f64>,
}

impl HoverTiming {
    /// Whether any move was sent.
    pub fn measured(&self) -> bool {
        !self.per_frame_ms.is_empty()
    }

    /// The median, 95th percentile and worst of both timings, for the summary.
    pub fn notes(&self) -> Vec<(&'static str, String)> {
        let line = |values: &[f64]| {
            let mut sorted = values.to_vec();
            sorted.sort_by(f64::total_cmp);
            let at = |share: f64| {
                let index = ((sorted.len().saturating_sub(1)) as f64 * share).round() as usize;
                sorted.get(index).copied().unwrap_or(0.0)
            };
            format!(
                "n={} median={:.3} p95={:.3} max={:.3}",
                sorted.len(),
                at(0.5),
                at(0.95),
                at(1.0)
            )
        };
        vec![
            ("move_event_us", line(&self.per_event_us)),
            ("hover_work_ms_per_frame", line(&self.per_frame_ms)),
        ]
    }
}

impl PaperTyping {
    /// Notes that the key sent at `at` made revision `rev`.
    pub fn sent(&mut self, rev: u64, at: std::time::Instant) {
        if self.waiting.last().is_none_or(|(last, _, _)| *last < rev) {
            self.waiting.push((rev, at, false));
        }
    }

    /// Whether any key was typed on the page.
    pub fn measured(&self) -> bool {
        !self.shown_ms.is_empty() || !self.laid_out_ms.is_empty() || !self.waiting.is_empty()
    }

    /// Checks the keys waiting against what the last frame showed: revision `shown` on the page and `laid_out` from
    /// Typst.
    fn frame(&mut self, shown: u64, laid_out: u64, now: std::time::Instant) {
        let ms = |at: std::time::Instant| now.saturating_duration_since(at).as_secs_f64() * 1000.0;
        for (rev, at, seen) in &mut self.waiting {
            if !*seen && shown >= *rev {
                *seen = true;
                self.shown_ms.push(ms(*at));
            }
        }
        let mut kept = Vec::with_capacity(self.waiting.len());
        for (rev, at, seen) in self.waiting.drain(..) {
            if laid_out >= rev {
                self.laid_out_ms.push(ms(at));
            } else {
                kept.push((rev, at, seen));
            }
        }
        self.waiting = kept;
    }

    /// The median, 95th percentile and worst of both latencies, for the summary.
    pub fn notes(&self) -> Vec<(&'static str, String)> {
        let line = |values: &[f64]| {
            let mut sorted = values.to_vec();
            sorted.sort_by(f64::total_cmp);
            let at = |share: f64| {
                let index = ((sorted.len().saturating_sub(1)) as f64 * share).round() as usize;
                sorted.get(index).copied().unwrap_or(0.0)
            };
            format!(
                "n={} median={:.1} p95={:.1} max={:.1}",
                sorted.len(),
                at(0.5),
                at(0.95),
                at(1.0)
            )
        };
        vec![
            ("key_to_shown_ms", line(&self.shown_ms)),
            ("key_to_layout_ms", line(&self.laid_out_ms)),
        ]
    }
}

impl Run {
    pub fn new(scenario: Scenario) -> Self {
        Self {
            scenario,
            phase: None,
            phase_began: 0.0,
            frame: 0,
            dragging: None,
            drag_began: 0,
            typed: 0,
            scroll: 0.0,
            paper: PaperTyping::default(),
            hover: HoverTiming::default(),
            recording: super::scroll::Recording::from_env(),
            notes: Vec::new(),
        }
    }
}

/// Does one frame's share of the scenario at `elapsed` seconds in.
pub fn step(
    run: &mut Run,
    elapsed: f64,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    run.frame += 1;
    let phase = match run.scenario {
        Scenario::Soak => SOAK_ORDER
            .get((elapsed / SOAK_SLICE) as usize % SOAK_ORDER.len())
            .copied(),
        other => Some(other),
    };
    if phase != run.phase {
        if let Some(finished) = run.phase {
            leave(finished, run, workspace, window, cx);
        }
        run.phase = phase;
        run.phase_began = elapsed;
        run.frame = 0;
        if let Some(next) = phase {
            enter(next, run, workspace, window, cx);
        }
    }
    let Some(phase) = phase else { return };
    let local = elapsed - run.phase_began;
    match phase {
        Scenario::PanZoom | Scenario::PanZoomBoard | Scenario::PanZoomSelected => {
            pan_zoom(run, local, workspace, window, cx)
        }
        Scenario::PanWhileSaving => {
            pan_zoom(run, local, workspace, window, cx);
            force_saves(run, workspace, cx);
        }
        Scenario::TypeWhileSaving => {
            type_text(run, workspace, window, cx);
            force_saves(run, workspace, cx);
        }
        Scenario::DragMany => drag_many(run, workspace, window, cx),
        Scenario::Hover => hover(run, local, workspace, window, cx),
        Scenario::Type => type_text(run, workspace, window, cx),
        Scenario::Tabs => switch_tabs(run, workspace, window, cx),
        Scenario::IconsScroll => scroll_icons(run, workspace, cx),
        Scenario::DocumentScroll => scroll_document(run, workspace, cx),
        Scenario::SlidesPresent => present(run, workspace, window, cx),
        Scenario::PaperType => type_on_paper(run, workspace, window, cx),
        Scenario::ListsLayers
        | Scenario::ListsCheck
        | Scenario::ListsSql
        | Scenario::ListsComments => scroll_side(run, local, window, cx),
        Scenario::HomeWheel | Scenario::PaperWheel | Scenario::ExampleWheel => {
            turn_wheel(run, window, cx)
        }
        Scenario::Reopen => reopen(elapsed, workspace, cx),
        Scenario::Idle | Scenario::BigLoad | Scenario::Soak => {}
    }
}

/// Seconds from one opening of the project to the next, the last third of them closed.
const REOPEN_CYCLE: f64 = 2.4;
const REOPEN_TIMES: f64 = 10.0;

fn reopen(elapsed: f64, workspace: &mut Workspace, cx: &mut Context<Workspace>) {
    let open =
        elapsed < REOPEN_CYCLE * REOPEN_TIMES && elapsed % REOPEN_CYCLE < REOPEN_CYCLE * 2.0 / 3.0;
    if open == workspace.doc().is_some() {
        return;
    }
    if !open {
        workspace.force_close(0, cx);
    } else if let Some(path) = std::env::var_os("CARDINAL_BENCH_PROJECT") {
        workspace.open_path(std::path::Path::new(&path), cx);
    }
}

/// Frames a wheel scenario waits for its screen to be laid out before the first notch.
const WHEEL_WAIT: u64 = 60;

fn turn_wheel(run: &mut Run, window: &mut Window, cx: &mut Context<Workspace>) {
    use super::scroll;
    if let Some(lines) = scroll::notch_at(run.frame, WHEEL_WAIT) {
        scroll::send_notch(lines, scroll::wheel_point(window), window, cx);
    }
    run.recording.frame(run.frame, WHEEL_WAIT, window);
}

/// Stops what `finished` left running.
pub fn leave(
    finished: Scenario,
    run: &mut Run,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if let Some(from) = run.dragging.take() {
        release(workspace, from, window, cx);
    }
    match finished {
        Scenario::Type | Scenario::TypeWhileSaving => workspace.commit_text(cx),
        Scenario::IconsScroll => workspace.drawer = None,
        Scenario::SlidesPresent => workspace.end_show(window, cx),
        _ => {}
    }
}

fn enter(
    scenario: Scenario,
    run: &mut Run,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    run.dragging = None;
    run.scroll = 0.0;
    run.typed = 0;
    if let Some(id) = first_model(workspace, scenario.wants()) {
        workspace.run_cmd(Cmd::SwitchModel(id), window, cx);
    }
    match scenario {
        Scenario::TypeWhileSaving | Scenario::PanWhileSaving => {
            // The saves go to a copy, never over the project that was opened.
            if let Some(doc) = workspace.doc_mut() {
                doc.path = Some(std::env::temp_dir().join("cardinal-bench-save.cardinal"));
            }
            if scenario == Scenario::PanWhileSaving {
                workspace.zoom_fit(cx);
            }
        }
        Scenario::PaperType => open_bench_paper(workspace, cx),
        Scenario::PanZoomSelected => {
            workspace.zoom_fit(cx);
            workspace.run_cmd(Cmd::SelectAll, window, cx);
        }
        Scenario::DocumentScroll => {
            if let Some(id) = workspace
                .doc()
                .and_then(|doc| doc.papers().first().map(|p| p.0.clone()))
            {
                workspace.open_paper(&id, cx);
            }
        }
        Scenario::SlidesPresent => {
            let first = workspace
                .doc()
                .and_then(|doc| doc.presentations().first().map(|p| p.0.clone()));
            if let Some(id) = first {
                workspace.open_presentation(&id, cx);
            }
            workspace.run_cmd(Cmd::Present(true), window, cx);
        }
        Scenario::ListsLayers
        | Scenario::ListsCheck
        | Scenario::ListsSql
        | Scenario::ListsComments => {
            let side = match scenario {
                Scenario::ListsLayers => Side::Layers,
                Scenario::ListsCheck => Side::Check,
                Scenario::ListsSql => Side::Sql,
                _ => Side::Comments,
            };
            workspace.settings.side_hidden = false;
            workspace.side = side;
            cx.notify();
        }
        Scenario::HomeWheel => super::scroll::enter_home(workspace, window, cx),
        Scenario::PaperWheel => super::scroll::enter_paper(workspace, cx),
        Scenario::ExampleWheel => {
            let ms = super::scroll::enter_example(workspace, cx);
            run.notes.push(("example_open_ms", format!("{ms:.1}")));
        }
        Scenario::IconsScroll => {
            if workspace.drawer != Some(Drawer::Icons) {
                workspace.toggle_drawer(Drawer::Icons, cx);
            }
        }
        Scenario::DragMany
        | Scenario::Hover
        | Scenario::BigLoad
        | Scenario::PanZoom
        | Scenario::PanZoomBoard => workspace.zoom_fit(cx),
        _ => {}
    }
}

/// The first diagram of the active project whose kind is one of `kinds`.
fn first_model(workspace: &Workspace, kinds: &[DiagramKind]) -> Option<ModelId> {
    let doc = workspace.doc()?;
    kinds.iter().find_map(|kind| {
        doc.models()
            .into_iter()
            .find(|(_, model_kind, _)| model_kind == kind)
            .map(|(id, _, _)| id)
    })
}

fn pan_zoom(
    run: &Run,
    local: f64,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let center = workspace.canvas_bounds.get().center();
    let wave = local * 2.0;
    let zooming = (local / 6.0).fract() > 0.66;
    let (delta, modifiers) = if zooming {
        (
            point(px(0.0), px((wave.sin() * 14.0) as f32)),
            Modifiers::control(),
        )
    } else {
        (
            point(
                px((wave.sin() * 18.0) as f32),
                px((wave.cos() * 18.0) as f32),
            ),
            Modifiers::default(),
        )
    };
    if run.frame.is_multiple_of(2) {
        wheel(workspace, center, delta, modifiers, window, cx);
    }
}

fn wheel(
    workspace: &mut Workspace,
    at: gpui::Point<gpui::Pixels>,
    delta: gpui::Point<gpui::Pixels>,
    modifiers: Modifiers,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let event = ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(delta),
        modifiers,
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    };
    workspace.scroll(&event, window, cx);
}

fn hover(
    run: &mut Run,
    local: f64,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    // The first frames wait for the canvas to be laid out and fitted.
    if run.frame < 10 {
        return;
    }
    let bounds = workspace.canvas_bounds.get();
    let (center, size) = (bounds.center(), bounds.size);
    let mut calls = std::time::Duration::ZERO;
    for step in 0..HOVER_MOVES_PER_FRAME {
        let t = local as f32 * 0.7 + step as f32 * 0.004;
        let event = MouseMoveEvent {
            position: center
                + point(
                    size.width * (0.45 * (t * 3.1).sin()),
                    size.height * (0.45 * (t * 4.7).cos()),
                ),
            pressed_button: None,
            modifiers: Modifiers::default(),
        };
        let began = std::time::Instant::now();
        workspace.mouse_move(&event, window, cx);
        let spent = began.elapsed();
        calls += spent;
        run.hover.per_event_us.push(spent.as_secs_f64() * 1e6);
    }
    // The tests run just before a frame is drawn, so what is read here was spent for the previous frame's moves.
    let settled = std::mem::take(&mut workspace.hover_spent);
    run.hover
        .per_frame_ms
        .push((calls + settled).as_secs_f64() * 1e3);
}

fn drag_many(
    run: &mut Run,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(from) = run.dragging else {
        // The first frames wait for the canvas to be laid out and fitted.
        if run.frame < 10 {
            return;
        }
        workspace.select_all(cx);
        let Some(from) = grab_point(workspace) else {
            return;
        };
        let event = MouseDownEvent {
            button: MouseButton::Left,
            position: from,
            modifiers: Modifiers::default(),
            click_count: 1,
            first_mouse: false,
        };
        workspace.mouse_down(&event, window, cx);
        // Fitted to flowchart-800 the zoom is 0.15, where a shape is smaller than the reach of its link ports, so
        // the press starts a link; the move begins as a press beside the ports would begin it.
        if !matches!(workspace.drag, Drag::Move { .. }) {
            workspace.drag = Drag::Move {
                start: workspace.to_diagram(from),
                moved: cardinal_core::Point::new(0.0, 0.0),
                recorded: false,
                then_pick: None,
            };
        }
        run.dragging = Some(from);
        run.drag_began = run.frame;
        return;
    };
    let progress = (run.frame - run.drag_began) as f32 / DRAG_FRAMES as f32;
    if progress >= 1.0 {
        run.dragging = None;
        release(workspace, from, window, cx);
        return;
    }
    let angle = progress * std::f32::consts::TAU;
    let event = MouseMoveEvent {
        position: from + point(px(angle.sin() * 120.0), px((1.0 - angle.cos()) * 80.0)),
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    };
    workspace.mouse_move(&event, window, cx);
}

fn release(
    workspace: &mut Workspace,
    at: gpui::Point<gpui::Pixels>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let event = MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::default(),
        click_count: 1,
    };
    workspace.mouse_up(&event, window, cx);
}

/// The window position of the center of the first selected element, where a press starts moving the selection.
fn grab_point(workspace: &Workspace) -> Option<gpui::Point<gpui::Pixels>> {
    let doc = workspace.doc()?;
    let element = doc.diagram.get(*doc.selection.first()?)?;
    let rect = cardinal_core::layout::element_rect(&doc.diagram, element);
    let view = workspace.view()?;
    Some(view.to_screen(cardinal_core::Point::new(
        rect.x + rect.w / 2.0,
        rect.y + rect.h / 2.0,
    )))
}

/// Edits the document and saves it and autosaves it once a second at 60 frames a second, one of the edits landing while
/// the save runs.
fn force_saves(run: &Run, workspace: &mut Workspace, cx: &mut Context<Workspace>) {
    if run.frame < 30 {
        return;
    }
    let edit = |workspace: &mut Workspace| {
        if let Some(doc) = workspace.doc_mut() {
            doc.touch();
        }
    };
    match run.frame % 60 {
        0 => {
            edit(workspace);
            workspace.autosave_tick(cx);
        }
        20 => {
            edit(workspace);
            workspace.save(false, cx);
        }
        40 => edit(workspace),
        _ => {}
    }
}

fn type_text(
    run: &mut Run,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if workspace.panes.text_draft.is_none() {
        if run.frame < 10 || !run.frame.is_multiple_of(30) {
            return;
        }
        let target = workspace.doc().and_then(|doc| {
            doc.diagram
                .elements
                .iter()
                .find(|e| matches!(e.kind, ElementKind::Shape { .. } | ElementKind::Table(_)))
                .map(|e| e.id)
        });
        let Some(id) = target else { return };
        workspace.edit_text_of(id, window, cx);
        return;
    }
    // About twenty characters a second at 60 frames a second, faster than anyone types.
    if !run.frame.is_multiple_of(3) {
        return;
    }
    run.typed += 1;
    let reset = run.typed.is_multiple_of(400);
    workspace.panes.text_input.update(cx, |state, cx| {
        if reset {
            state.set_value("", window, cx);
        }
        state.insert("a", window, cx);
    });
}

fn switch_tabs(
    run: &Run,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if !run.frame.is_multiple_of(20) {
        return;
    }
    let Some(doc) = workspace.doc() else { return };
    let mut items: Vec<(Option<Kind>, ModelId)> = doc
        .models()
        .into_iter()
        .map(|(id, _, _)| (None, id))
        .collect();
    items.extend(
        doc.papers()
            .into_iter()
            .map(|(id, _)| (Some(Kind::Paper), id)),
    );
    items.extend(
        doc.presentations()
            .into_iter()
            .map(|(id, _)| (Some(Kind::Presentation), id)),
    );
    // CARDINAL_BENCH_TABS names the tabs to switch between, to tell which of them holds the memory.
    let only = std::env::var("CARDINAL_BENCH_TABS").unwrap_or_default();
    items.retain(|(kind, _)| match only.trim() {
        "diagrams" => kind.is_none(),
        "papers" => matches!(kind, Some(Kind::Paper)),
        "slides" => matches!(kind, Some(Kind::Presentation)),
        _ => true,
    });
    let turn = (run.frame / 20) as usize;
    let Some((kind, id)) = items.get(turn % items.len().max(1)).cloned() else {
        return;
    };
    match kind {
        None => workspace.run_cmd(Cmd::SwitchModel(id), window, cx),
        Some(Kind::Paper) => workspace.open_paper(&id, cx),
        Some(Kind::Presentation) => workspace.open_presentation(&id, cx),
    }
}

/// What a tab of a project holds besides a diagram.
#[derive(Clone, Copy)]
enum Kind {
    Paper,
    Presentation,
}

fn scroll_icons(run: &mut Run, workspace: &mut Workspace, cx: &mut Context<Workspace>) {
    let list = workspace.panes.icon_list.clone();
    run.scroll += 14.0;
    let travel = run.scroll;
    list.update(cx, |state, cx| {
        let handle = state.scroll_handle().base_handle();
        let longest = f32::from(handle.max_offset().y).max(1.0);
        handle.set_offset(point(px(0.0), px(-(travel % longest))));
        cx.notify();
    });
}

/// Turns the mouse wheel over the side panel as the platform delivers it, down and up again, after the current
/// update ends because the handlers it reaches update the workspace.
fn scroll_side(run: &Run, local: f64, window: &mut Window, cx: &mut Context<Workspace>) {
    if run.frame < 20 {
        return;
    }
    let width = f32::from(window.viewport_size().width);
    let at = point(px(width - 150.0), px(420.0));
    let delta = (((local * 0.8).sin() * 70.0) as f32).round();
    window.defer(cx, move |window, cx| {
        let event = ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.0), px(-delta))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            source: ScrollSource::Pointer,
        };
        window.dispatch_event(gpui::PlatformInput::Scroll(event), cx);
    });
}

fn scroll_document(run: &mut Run, workspace: &mut Workspace, cx: &mut Context<Workspace>) {
    run.scroll += 16.0;
    let longest = f32::from(workspace.paper.scroll.max_offset().y).max(1.0);
    workspace
        .paper
        .scroll
        .set_offset(point(px(0.0), px(-(run.scroll % longest))));
    cx.notify();
}

fn present(run: &Run, workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    if workspace.slides.show.is_none() {
        workspace.run_cmd(Cmd::Present(true), window, cx);
        return;
    }
    if run.frame.is_multiple_of(45) {
        workspace.show_step(false, window, cx);
    }
}

/// Opens the paper `paper-type` types in: the project's first, or with `CARDINAL_BENCH_TEMPLATE`, a new document from
/// that bundled template.
fn open_bench_paper(workspace: &mut Workspace, cx: &mut Context<Workspace>) {
    if let Ok(slug) = std::env::var("CARDINAL_BENCH_TEMPLATE") {
        workspace.new_paper_doc(slug.trim(), cx);
        return;
    }
    if let Some(id) = workspace
        .doc()
        .and_then(|doc| doc.papers().first().map(|p| p.0.clone()))
    {
        workspace.open_paper(&id, cx);
    }
}

/// The keys `paper-type` types, over and over: words, spaces, and a Backspace now and then.
const PAPER_KEYS: [&str; 12] = [
    "l",
    "o",
    "r",
    "e",
    "m",
    "space",
    "backspace",
    "i",
    "p",
    "s",
    "backspace",
    "space",
];

/// Puts the caret in the middle of the paragraph line halfway through the paper's text, then types there a key every
/// six frames.
fn type_on_paper(
    run: &mut Run,
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    use cardinal_core::paper::selection::{self, Position, Selection, Target};
    let now = std::time::Instant::now();
    if !workspace.paper_is_open() {
        open_bench_paper(workspace, cx);
        return;
    }
    let Some(layout) = workspace.current_layout() else {
        return;
    };
    run.paper
        .frame(workspace.paper_shown_rev(), layout.rev, now);
    let Some(placed) = run.paper.placed else {
        if run.frame < 30 {
            return;
        }
        let paper = workspace.doc().and_then(|doc| doc.paper());
        let lines: Vec<_> = layout
            .text
            .lines()
            .iter()
            .filter(|line| {
                let Target::Block(block) = line.target else {
                    return false;
                };
                let paragraph = paper.and_then(|p| p.block(block)).is_some_and(|b| {
                    matches!(b.kind, cardinal_core::paper::BlockKind::Paragraph { .. })
                });
                paragraph && line.end() - line.start() > 40
            })
            .collect();
        let Some(line) = lines.get(lines.len() / 2).copied().cloned() else {
            return;
        };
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
        run.paper.placed = Some(run.frame);
        return;
    };
    if run.frame < placed + 60 || !run.frame.is_multiple_of(6) {
        return;
    }
    let key = PAPER_KEYS
        .get(run.typed as usize % PAPER_KEYS.len())
        .copied()
        .unwrap_or("a");
    run.typed += 1;
    if let Ok(keystroke) = gpui::Keystroke::parse(key) {
        run.paper.keys.push(keystroke);
    }
}
