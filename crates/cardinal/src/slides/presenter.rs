//! Presenter mode: the presenter's view in the editor's window (the slide on screen, what comes next, the notes in
//! large type, the timer and the clock) and, on a second screen when there is one, the audience's window with the
//! slide alone. Both draw the one [`super::Show`] of the workspace, so a step taken in either moves both; B blanks
//! the audience's screen and the laser draws a dot there where the pointer is over the presenter's slide.

use crate::theme::tokens::{inset, space};
use crate::ui::Face as _;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use cardinal_core::presentation::navigate;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, relative, AnyElement, AnyWindowHandle, App, Bounds, Context, DisplayId,
    Entity, FocusHandle, FontWeight, KeyDownEvent, MouseButton, MouseMoveEvent, Pixels,
    SharedString, Size, Styled, Subscription, Task, Window, WindowBounds, WindowOptions,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_kit_assets::IconName;
use web_time::Instant;

use super::stage::Mode;
use crate::settings::PresenterScreen;
use crate::theme::{DISPLAY_FONT, MONO_FONT};
use crate::ui;
use crate::workspace::{Tone, Workspace};

/// The diameter of the laser pointer dot, centred on the pointer.
const LASER: f32 = 16.0;

/// Width of the presenter's right column, with the timer and the next slide.
const SIDE_W: f32 = 280.0;
/// Type size of the notes, and the steps the zoom buttons take it through.
const NOTES_SIZE: f32 = 24.0;
const NOTES_SIZES: std::ops::RangeInclusive<f32> = 16.0..=40.0;
const NOTES_STEP: f32 = 4.0;

/// The presenter's side of a show.
pub(crate) struct Presenter {
    started: Instant,
    /// Whether the audience sees black instead of the slide.
    pub(crate) blank: bool,
    pub(crate) laser: bool,
    /// Where the pointer is over the presenter's view of the slide, as shares of its width and height.
    pub(crate) pointer: Option<(f32, f32)>,
    /// Where the presenter's view of the slide was drawn in the last frame.
    slide_bounds: Rc<Cell<Bounds<Pixels>>>,
    notes_size: f32,
    /// The audience's window, once it is open.
    pub(crate) audience: Option<AnyWindowHandle>,
    _tick: Task<()>,
}

/// The audience's window: the slide being shown, fitted to the screen over black.
struct Audience {
    workspace: Entity<Workspace>,
    /// The presenter's window, where the show's keys and clicks are handled.
    main: AnyWindowHandle,
    focus: FocusHandle,
    _observe: Subscription,
}

impl Audience {
    /// Runs `act` on the workspace in the presenter's window; when that window is gone, this one closes too.
    fn forward(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut Workspace, &mut Window, &mut Context<Workspace>),
    ) {
        let workspace = self.workspace.clone();
        let handled = self.main.update(cx, |_, main, cx| {
            workspace.update(cx, |this, cx| act(this, main, cx))
        });
        if handled.is_err() {
            window.remove_window();
        }
    }
}

impl Render for Audience {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let (content, moving) = self
            .workspace
            .update(cx, |this, cx| this.render_audience(size, cx));
        if moving {
            window.request_animation_frame();
        }
        div()
            .id("slide-audience")
            .track_focus(&self.focus)
            .size_full()
            .bg(gpui::black())
            .flex()
            .items_center()
            .justify_center()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let event = event.clone();
                this.forward(window, cx, move |workspace, window, cx| {
                    workspace.show_key(&event, window, cx)
                });
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.forward(window, cx, |workspace, window, cx| {
                        workspace.show_step(false, window, cx)
                    })
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, window, cx| {
                    this.forward(window, cx, |workspace, window, cx| {
                        workspace.show_step(true, window, cx)
                    })
                }),
            )
            .children(content)
    }
}

/// Opens the audience's window over the whole of screen `display`.
fn open_audience(
    workspace: Entity<Workspace>,
    main: AnyWindowHandle,
    display: DisplayId,
    cx: &mut App,
) -> anyhow::Result<AnyWindowHandle> {
    let Some(bounds) = cx
        .displays()
        .into_iter()
        .find(|screen| screen.id() == display)
        .map(|screen| screen.bounds())
    else {
        anyhow::bail!("the screen is gone");
    };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Fullscreen(bounds)),
        display_id: Some(display),
        titlebar: None,
        focus: false,
        ..WindowOptions::default()
    };
    let handle = cx.open_window(options, move |window, cx| {
        window.set_window_title("Cardinal");
        cx.new(|cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            let observe = cx.observe(&workspace, |_, _, cx| cx.notify());
            Audience {
                workspace,
                main,
                focus,
                _observe: observe,
            }
        })
    })?;
    Ok(handle.into())
}

impl Workspace {
    /// Shows the open presentation from its first slide in presenter mode, with the audience's window on another
    /// screen when the settings ask for one and there is one.
    pub(crate) fn present_with_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let display = self.audience_display(window, cx);
        self.start_presenter(display, window, cx);
    }

    /// The screen the audience sees: another one than the presenter's, when the settings put the slides there.
    fn audience_display(&self, window: &Window, cx: &App) -> Option<DisplayId> {
        if cfg!(target_family = "wasm") || self.settings.presenter.screen == PresenterScreen::Same {
            return None;
        }
        let here = window.display(cx).map(|screen| screen.id());
        cx.displays()
            .into_iter()
            .map(|screen| screen.id())
            .find(|id| Some(*id) != here)
    }

    /// Starts presenter mode, opening the audience's window on `display`, or none.
    pub(crate) fn start_presenter(
        &mut self,
        display: Option<DisplayId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.start_show(true, window, cx) {
            return;
        }
        let tick = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        });
        let Some(show) = &mut self.slides.show else {
            return;
        };
        show.presenter = Some(Presenter {
            started: cx.background_executor().now(),
            blank: false,
            laser: false,
            pointer: None,
            slide_bounds: Rc::default(),
            notes_size: NOTES_SIZE,
            audience: None,
            _tick: tick,
        });
        let Some(display) = display else { return };
        let (workspace, main) = (cx.entity(), window.window_handle());
        cx.defer(move |cx| {
            let opened = open_audience(workspace.clone(), main, display, cx);
            workspace.update(cx, |this, cx| {
                let presenter = this
                    .slides
                    .show
                    .as_mut()
                    .and_then(|show| show.presenter.as_mut());
                match (opened, presenter) {
                    (Ok(handle), Some(presenter)) => presenter.audience = Some(handle),
                    (Ok(handle), None) => cx.defer(move |cx| {
                        // The show ended before the window opened; closing it cannot fail in a way that matters.
                        handle
                            .update(cx, |_, window, _| window.remove_window())
                            .ok();
                    }),
                    (Err(_), _) => this.say(
                        crate::workspace::said!(tr!("slides.presenter.no_audience")),
                        Tone::Error,
                    ),
                }
                cx.notify();
            });
        });
    }

    fn presenter_mut(&mut self) -> Option<&mut Presenter> {
        self.slides.show.as_mut()?.presenter.as_mut()
    }

    /// Blanks the audience's screen, or shows the slide again.
    pub(crate) fn toggle_blank(&mut self, cx: &mut Context<Self>) {
        if let Some(presenter) = self.presenter_mut() {
            presenter.blank = !presenter.blank;
            cx.notify();
        }
    }

    fn toggle_laser(&mut self, cx: &mut Context<Self>) {
        if let Some(presenter) = self.presenter_mut() {
            presenter.laser = !presenter.laser;
            presenter.pointer = None;
            cx.notify();
        }
    }

    fn zoom_notes(&mut self, step: f32, cx: &mut Context<Self>) {
        if let Some(presenter) = self.presenter_mut() {
            presenter.notes_size =
                (presenter.notes_size + step).clamp(*NOTES_SIZES.start(), *NOTES_SIZES.end());
            cx.notify();
        }
    }

    /// Follows the pointer over the presenter's view of the slide while the laser is on.
    fn presenter_pointer(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(presenter) = self.presenter_mut() else {
            return;
        };
        if !presenter.laser {
            return;
        }
        let bounds = presenter.slide_bounds.get();
        let pointer = bounds.contains(&event.position).then(|| {
            let at = event.position - bounds.origin;
            (
                f32::from(at.x) / f32::from(bounds.size.width).max(1.0),
                f32::from(at.y) / f32::from(bounds.size.height).max(1.0),
            )
        });
        if presenter.pointer != pointer {
            presenter.pointer = pointer;
            cx.notify();
        }
    }

    /// Whole seconds since presenter mode started.
    pub(crate) fn presenter_elapsed(&self, cx: &App) -> Option<u32> {
        let presenter = self.slides.show.as_ref()?.presenter.as_ref()?;
        let elapsed = cx
            .background_executor()
            .now()
            .saturating_duration_since(presenter.started)
            .as_secs();
        Some(u32::try_from(elapsed).unwrap_or(u32::MAX))
    }

    /// What the audience's window shows at `size`: the slide with the laser's dot, or nothing while blanked. The
    /// flag says whether the camera still moves.
    fn render_audience(
        &mut self,
        size: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> (Option<AnyElement>, bool) {
        let Some(show) = &self.slides.show else {
            return (None, false);
        };
        let (cue, glide) = (show.cue, show.glide);
        let presenter = show.presenter.as_ref();
        if presenter.is_some_and(|p| p.blank) {
            return (None, false);
        }
        let pointer = presenter.filter(|p| p.laser).and_then(|p| p.pointer);
        let tokens = self.tokens();
        let Some((slide, moving)) = self.render_camera(cue, glide, size, &tokens, cx) else {
            return (None, false);
        };
        let dot = pointer.filter(|_| !moving).map(|(x, y)| {
            div()
                .absolute()
                .left(relative(x))
                .top(relative(y))
                .ml(px(-LASER / 2.0))
                .mt(px(-LASER / 2.0))
                .size(px(LASER))
                .rounded_full()
                .bg(tokens.accent)
                .shadow(vec![crate::paper::ring(tokens.accent_wash, 6.0)])
        });
        let content = div().relative().child(slide).children(dot);
        (Some(content.into_any_element()), moving)
    }

    /// The presenter's view over the whole window.
    pub(crate) fn render_presenter(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let tokens = self.tokens();
        let elapsed = self.presenter_elapsed(cx)?;
        let show = self.slides.show.as_ref()?;
        let cue = show.cue;
        let presenter = show.presenter.as_ref()?;
        let (blank, laser, notes_size) = (presenter.blank, presenter.laser, presenter.notes_size);
        let slide_bounds = presenter.slide_bounds.clone();
        let presentation = self.presentation()?;
        let total = presentation.slides.len();
        let slide = presentation.slides.get(cue.slide)?;
        let steps: Vec<String> = slide.steps.iter().map(|s| s.name.clone()).collect();
        let notes = slide.notes.clone();
        let name = presentation.name.clone();
        let next = navigate::next(presentation, cue);
        let next_title = next
            .and_then(|next| presentation.slides.get(next.slide))
            .map(|s| s.title.text.clone());
        let planned = navigate::total_seconds(presentation);
        let planned_left = navigate::seconds_from(presentation, cue.slide);

        let viewport = window.viewport_size();
        let now_view = self.slide_view(cue.slide, Mode::Presenter, Some(cue.step))?;
        let room_w = f32::from(viewport.width) - SIDE_W - 72.0;
        let room_h = f32::from(viewport.height) * 0.42;
        let scale = (room_w / now_view.width)
            .min(room_h / now_view.height)
            .max(0.05);
        let now_slide = self
            .render_slide_view(now_view, scale, Mode::Presenter, &tokens, cx)
            .rounded(ui::radius(ui::Component::Chip));
        let now_slide = div()
            .id("presenter-slide")
            .relative()
            .flex_none()
            .cursor_pointer()
            .child(now_slide)
            .child(
                gpui::canvas(
                    move |bounds, _, _| slide_bounds.set(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.show_step(false, window, cx)),
            );
        let next_slide = next
            .and_then(|next| self.slide_view(next.slide, Mode::Presenter, Some(next.step)))
            .map(|view| {
                let scale = SIDE_W / view.width;
                self.render_slide_view(view, scale, Mode::Presenter, &tokens, cx)
                    .rounded(ui::radius(ui::Component::Chip))
            });

        let label = |text: SharedString| {
            div()
                .text_size(ui::text_size(ui::TextRole::Control))
                .text_color(tokens.text_muted)
                .child(text)
        };
        let chip = |text: String| {
            div()
                .px(px(inset::CONTROL))
                .rounded(ui::radius(ui::Component::Chip))
                .bg(tokens.raised)
                .font_family(MONO_FONT)
                .text_size(ui::text_size(ui::TextRole::Label))
                .text_color(tokens.text_muted)
                .child(SharedString::from(text))
        };

        let header = div()
            .h(px(48.0))
            .flex_none()
            .px(px(inset::CARD))
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .border_b_1()
            .border_color(tokens.hairline)
            .child(label(tr!("slides.presenter.title").into()))
            .child(div().text_color(tokens.text_faint).child("/"))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(name)),
            )
            .child(div().flex_1())
            .child(
                ui::button(
                    &tokens,
                    "presenter-end",
                    tr!("slides.presenter.end"),
                    ui::Kind::Quiet,
                )
                .on_click(cx.listener(|this, _, window, cx| this.end_show(window, cx))),
            );

        let mut now_column = div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(label(tr!("slides.presenter.now").into()))
                    .child(chip(format!("{} / {}", cue.slide + 1, total))),
            )
            .child(now_slide);
        if !steps.is_empty() {
            let count = steps.len();
            let names: Vec<String> = steps
                .iter()
                .enumerate()
                .map(|(i, step)| format!("{}  {step}", i + 1))
                .collect();
            let options: Vec<&str> = names.iter().map(String::as_str).collect();
            let workspace = cx.entity().downgrade();
            now_column = now_column.child(
                div()
                    .debug_selector(|| "presenter-steps".into())
                    .flex()
                    .items_center()
                    .gap(px(space::ROWS))
                    .child(label(tr!("slides.presenter.steps").into()))
                    .child(div().flex_1().child(ui::segmented(
                        &tokens,
                        "presenter-steps",
                        &options,
                        cue.step,
                        move |step, _, cx| {
                            if let Some(workspace) = workspace.upgrade() {
                                workspace.update(cx, |this, cx| this.show_go_step(step, cx));
                            }
                        },
                    )))
                    .child(chip(format!("{} / {count}", cue.step + 1))),
            );
        }
        now_column = now_column.child(
            div()
                .flex()
                .gap(px(space::TIGHT))
                .pt(px(space::LABEL))
                .children((0..total).map(|i| {
                    let color = match i.cmp(&cue.slide) {
                        std::cmp::Ordering::Less => tokens.text,
                        std::cmp::Ordering::Equal => tokens.accent,
                        std::cmp::Ordering::Greater => tokens.hairline,
                    };
                    div()
                        .flex_1()
                        .h(px(3.0))
                        .rounded(ui::radius(ui::Component::Chip))
                        .bg(color)
                })),
        );

        let left = planned.saturating_sub(elapsed);
        let behind = planned > 0 && left < planned_left;
        let side = div()
            .w(px(SIDE_W))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(label(tr!("slides.presenter.elapsed").into()))
            .child(
                div()
                    .debug_selector(|| "presenter-elapsed".into())
                    .font_family(MONO_FONT)
                    .text_size(ui::text_size(ui::TextRole::Display))
                    .line_height(ui::line_height(ui::TextRole::Display))
                    .child(SharedString::from(navigate::clock(elapsed))),
            )
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(SharedString::from(tr!(
                        "slides.presenter.of_now",
                        planned = navigate::clock(planned),
                        now = chrono::Local::now().format("%H:%M").to_string()
                    ))),
            )
            .when(planned > 0, |side| {
                side.child(
                    div()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(if behind {
                            tokens.warning
                        } else {
                            tokens.text_muted
                        })
                        .child(SharedString::from(tr!(
                            "slides.presenter.left",
                            left = navigate::clock(left),
                            planned = navigate::clock(planned_left)
                        ))),
                )
            })
            .child(div().h(px(12.0)))
            .child(label(tr!("slides.presenter.next").into()))
            .children(next_slide)
            .children(next.zip(next_title).map(|(next, title)| {
                div()
                    .flex()
                    .gap(px(space::RELATED))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .child(
                        div()
                            .font_family(MONO_FONT)
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(format!("{:02}", next.slide + 1))),
                    )
                    .child(SharedString::from(title))
            }))
            .when(next.is_none(), |side| {
                side.child(
                    div()
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(tokens.text_muted)
                        .child(tr!("slides.presenter.last")),
                )
            });

        let notes_box = div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(label(tr!("slides.notes_of", n = cue.slide + 1).into()))
                    .child(div().flex_1())
                    .child(
                        ui::icon_button(
                            &tokens,
                            "presenter-notes-smaller",
                            IconName::ZoomOut,
                            false,
                        )
                        .tooltip(tr!("slides.presenter.smaller"))
                        .on_click(cx.listener(|this, _, _, cx| this.zoom_notes(-NOTES_STEP, cx))),
                    )
                    .child(
                        ui::icon_button(&tokens, "presenter-notes-larger", IconName::ZoomIn, false)
                            .tooltip(tr!("slides.presenter.larger"))
                            .on_click(
                                cx.listener(|this, _, _, cx| this.zoom_notes(NOTES_STEP, cx)),
                            ),
                    ),
            )
            .child(
                div()
                    .id("presenter-notes")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scrollbar()
                    .font_family(DISPLAY_FONT)
                    .text_size(px(notes_size))
                    .line_height(px(notes_size * 1.4))
                    .child(SharedString::from(notes)),
            );

        let footer = div()
            .h(px(56.0))
            .flex_none()
            .px(px(inset::CARD))
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .border_t_1()
            .border_color(tokens.hairline)
            .child(
                ui::button_with(&tokens, "presenter-back", ui::Kind::Quiet, |button| {
                    button.icon_caption(IconName::ChevronLeft, tr!("slides.presenter.back"))
                })
                .on_click(cx.listener(|this, _, window, cx| {
                    this.show_step(true, window, cx);
                    this.keep_show_focus(window, cx);
                })),
            )
            .child(
                ui::button(
                    &tokens,
                    "presenter-forward",
                    tr!("slides.presenter.forward"),
                    ui::Kind::Primary,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.show_step(false, window, cx);
                    this.keep_show_focus(window, cx);
                })),
            )
            .child(ui::kbd(&tokens, tr!("slides.presenter.space")))
            .child(div().flex_1())
            .child(
                ui::icon_button(&tokens, "presenter-laser", IconName::Crosshair, laser)
                    .tooltip(tr!("slides.presenter.laser"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_laser(cx);
                        this.keep_show_focus(window, cx);
                    })),
            )
            .child(
                ui::icon_button(&tokens, "presenter-blank", IconName::EyeOff, blank)
                    .tooltip(tr!("slides.presenter.blank"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_blank(cx);
                        this.keep_show_focus(window, cx);
                    })),
            );

        Some(
            div()
                .id("slide-presenter")
                .key_context("SlideShow")
                .track_focus(&self.slides.show_focus)
                .size_full()
                .flex()
                .flex_col()
                .bg(tokens.chrome)
                .text_color(tokens.text)
                .on_key_down(cx.listener(Self::show_key))
                .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                    this.presenter_pointer(event, cx)
                }))
                .child(header)
                .child(
                    div()
                        .flex_1()
                        .min_h(px(0.0))
                        .p(px(inset::PAGE))
                        .flex()
                        .flex_col()
                        .gap(px(space::SECTIONS))
                        .child(
                            div()
                                .flex()
                                .gap(px(space::SECTIONS))
                                .child(now_column)
                                .child(side),
                        )
                        .child(notes_box),
                )
                .child(footer)
                .into_any_element(),
        )
    }

    /// Gives the keys back to the show after a button of the presenter's view took the focus.
    fn keep_show_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.slides.show.is_some() {
            self.slides.show_focus.focus(window, cx);
        }
    }

    /// Shows step `step` of the slide on screen.
    fn show_go_step(&mut self, step: usize, cx: &mut Context<Self>) {
        let stops = self
            .slides
            .show
            .as_ref()
            .and_then(|show| self.presentation()?.slides.get(show.cue.slide))
            .map_or(1, |slide| slide.stops());
        if let Some(show) = &mut self.slides.show {
            show.cue.step = step.min(stops.saturating_sub(1));
            cx.notify();
        }
    }
}
