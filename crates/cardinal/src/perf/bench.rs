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
use crate::workspace::Workspace;

/// A thing to do while measuring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    Idle,
    PanZoom,
    DragMany,
    Type,
    Tabs,
    IconsScroll,
    DocumentScroll,
    SlidesPresent,
    BigLoad,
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
    pub const NAMES: [(&'static str, Scenario); 10] = [
        ("idle", Scenario::Idle),
        ("pan-zoom", Scenario::PanZoom),
        ("drag-many", Scenario::DragMany),
        ("type", Scenario::Type),
        ("tabs", Scenario::Tabs),
        ("icons-scroll", Scenario::IconsScroll),
        ("document-scroll", Scenario::DocumentScroll),
        ("slides-present", Scenario::SlidesPresent),
        ("big-load", Scenario::BigLoad),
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
            Scenario::PanZoom | Scenario::DragMany | Scenario::Type => {
                &[DiagramKind::Logical, DiagramKind::Flowchart]
            }
            Scenario::IconsScroll => &[DiagramKind::SystemDesign],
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
        Scenario::PanZoom => pan_zoom(run, local, workspace, window, cx),
        Scenario::DragMany => drag_many(run, workspace, window, cx),
        Scenario::Type => type_text(run, workspace, window, cx),
        Scenario::Tabs => switch_tabs(run, workspace, window, cx),
        Scenario::IconsScroll => scroll_icons(run, workspace, cx),
        Scenario::DocumentScroll => scroll_document(run, workspace, cx),
        Scenario::SlidesPresent => present(run, workspace, window, cx),
        Scenario::Idle | Scenario::BigLoad | Scenario::Soak => {}
    }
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
        Scenario::Type => workspace.commit_text(cx),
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
        Scenario::IconsScroll => {
            if workspace.drawer != Some(Drawer::Icons) {
                workspace.toggle_drawer(Drawer::Icons, cx);
            }
        }
        Scenario::DragMany | Scenario::BigLoad | Scenario::PanZoom => workspace.zoom_fit(cx),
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
