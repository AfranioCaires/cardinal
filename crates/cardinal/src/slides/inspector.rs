//! The side panel of a presentation: the slide shown, in three tabs. Slide holds its layout, title, diagram (which
//! one, whole or a chosen area) and reveal; Notes the speaker notes and the planned time; Transition how the
//! presenter moves into it.

use crate::theme::tokens::{SPACE_10, SPACE_12, SPACE_4, SPACE_6, SPACE_8};
use cardinal_core::presentation::edit;
use cardinal_core::presentation::navigate::{clock, parse_clock};
use cardinal_core::presentation::{DiagramCrop, Slide, SlideDiagram, SlideLayout, Transition};
use cardinal_core::project::ModelId;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, App, Context, Entity, Focusable, FontWeight, SharedString,
    Styled, Window,
};
use gpui_component::button::Button;
use gpui_component::input::{InputState, Textarea};
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::Sizable as _;
use gpui_kit_assets::IconName;

use super::stage::Cropping;
use super::text::Target;
use super::Tab;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui;
use crate::workspace::{Tone, Workspace};

/// A box of the inspector that is applied when it is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Field {
    Title,
    Duration,
}

/// The planned time as the duration box shows it: empty when unplanned.
fn duration_text(seconds: u32) -> String {
    if seconds == 0 {
        String::new()
    } else {
        clock(seconds)
    }
}

/// Sets `input` to `value` unless it has the keyboard or already shows it.
fn refill(input: &Entity<InputState>, value: String, window: &mut Window, cx: &mut App) {
    if input.focus_handle(cx).is_focused(window) || input.read(cx).value().as_ref() == value {
        return;
    }
    input.update(cx, |state, cx| state.set_value(value, window, cx));
}

/// A label on the left and its control on the right.
fn field_row(tokens: &Tokens, label: &'static str, control: impl IntoElement) -> impl IntoElement {
    div()
        .min_h(px(32.0))
        .flex()
        .items_center()
        .gap(px(SPACE_8))
        .child(
            div()
                .w(px(72.0))
                .flex_none()
                .text_size(ui::text_size(ui::TextRole::Control))
                .text_color(tokens.text_muted)
                .child(label),
        )
        .child(div().flex_1().min_w(px(0.0)).child(control))
}

/// A closed list as an outlined button showing the current value; `items` are the labels with the chosen one
/// checked, and `on_pick` gets the index picked.
fn select(
    tokens: &Tokens,
    id: &'static str,
    face: AnyElement,
    name: SharedString,
    items: Vec<(SharedString, bool)>,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let on_pick = std::rc::Rc::new(on_pick);
    Button::new(id)
        .outline()
        .small()
        .w_full()
        .h(ui::height(ui::Control::Button))
        .accessibility_label(name)
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_left()
                .child(face),
        )
        .child(ui::icon_sized(
            IconName::ChevronDown,
            tokens.text_muted,
            ui::IconSize::Small,
        ))
        .dropdown_menu(move |menu, _, _| {
            let mut menu = menu;
            for (index, (label, chosen)) in items.iter().enumerate() {
                let on_pick = on_pick.clone();
                menu = menu.item(
                    PopupMenuItem::new(label.clone())
                        .checked(*chosen)
                        .on_click(move |_, window, cx| on_pick(index, window, cx)),
                );
            }
            menu
        })
        .into_any_element()
}

impl Workspace {
    /// Runs `change` on the workspace from a control's handler, which only gets the window and the app.
    fn on_workspace(
        &self,
        cx: &mut Context<Self>,
        change: impl Fn(&mut Workspace, usize, &mut Context<Workspace>) + 'static,
    ) -> impl Fn(usize, &mut Window, &mut App) + 'static {
        let workspace = cx.entity().downgrade();
        move |index, _, cx| {
            if let Some(workspace) = workspace.upgrade() {
                workspace.update(cx, |this, cx| change(this, index, cx));
            }
        }
    }

    /// Fills the inspector's boxes and the notes from the slide shown, except a box that has the keyboard.
    pub(crate) fn slides_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let Some(slide) = self
            .slide_id()
            .and_then(|id| doc.presentation()?.slide(id).cloned())
        else {
            return;
        };
        let Some(presentation) = doc.active_presentation.clone() else {
            return;
        };
        let key = (doc.id, presentation, slide.id);
        if self.slides.synced.as_ref() != Some(&key) {
            self.slides_commit(cx);
            self.slides.synced = Some(key);
        }
        refill(
            &self.slides.side_title_input,
            slide.title.text.clone(),
            window,
            cx,
        );
        refill(
            &self.slides.duration_input,
            duration_text(slide.duration),
            window,
            cx,
        );
        let writing_notes = self
            .slides
            .writing
            .as_ref()
            .is_some_and(|w| w.target == Target::Notes);
        if !writing_notes {
            for input in [&self.slides.notes_input, &self.slides.side_notes_input] {
                if input.read(cx).value().as_ref() != slide.notes {
                    input.update(cx, |state, cx| {
                        state.set_value(slide.notes.clone(), window, cx)
                    });
                }
            }
        }
    }

    /// Applies the title or the planned time typed in the inspector.
    pub(crate) fn slides_field_done(&mut self, field: Field, cx: &mut Context<Self>) {
        let Some(slide) = self.slide_id() else { return };
        match field {
            Field::Title => {
                let text = self.slides.side_title_input.read(cx).value().to_string();
                let same = self
                    .presentation()
                    .and_then(|p| p.slide(slide))
                    .is_some_and(|s| s.title.text == text);
                if !same {
                    self.slides_step(tr!("slides.edit.text"), |presentation| {
                        edit::set_title_text(presentation, slide, &text)
                    });
                }
            }
            Field::Duration => {
                let text = self.slides.duration_input.read(cx).value().to_string();
                let Some(seconds) = parse_clock(&text) else {
                    self.say(tr!("slides.bad_duration"), Tone::Error);
                    self.slides.synced = None;
                    cx.notify();
                    return;
                };
                let same = self
                    .presentation()
                    .and_then(|p| p.slide(slide))
                    .is_some_and(|s| s.duration == seconds);
                if !same {
                    self.slides_step(tr!("slides.edit.duration"), |presentation| {
                        edit::set_duration(presentation, slide, seconds)
                    });
                }
            }
        }
        cx.notify();
    }

    /// Gives the slide shown layout `layout`.
    pub(crate) fn slides_set_layout(&mut self, layout: SlideLayout, cx: &mut Context<Self>) {
        let Some(slide) = self.slide_id() else { return };
        self.slides_step(tr!("slides.edit.layout"), |presentation| {
            edit::set_layout(presentation, slide, layout)
        });
        cx.notify();
    }

    /// Links the slide shown to model `model`, whole, or unlinks it.
    fn slides_set_diagram(&mut self, model: Option<ModelId>, cx: &mut Context<Self>) {
        let Some(slide) = self.slide_id() else { return };
        let diagram = model.map(|model| SlideDiagram {
            model,
            crop: DiagramCrop::Whole,
        });
        self.slides.step = None;
        self.slides.cropping = None;
        self.slides_step(tr!("slides.edit.diagram"), |presentation| {
            edit::set_diagram(presentation, slide, diagram)
        });
        cx.notify();
    }

    /// Shows the whole diagram, or starts choosing an area of it on the slide.
    fn slides_pick_crop(&mut self, area: bool, cx: &mut Context<Self>) {
        let Some(slide) = self.slide_id() else { return };
        if area {
            self.slides.cropping = Some(Cropping { slide, drag: None });
        } else {
            self.slides.cropping = None;
            self.slides_step(tr!("slides.edit.crop"), |presentation| {
                edit::set_crop(presentation, slide, DiagramCrop::Whole)
            });
        }
        cx.notify();
    }

    /// Reveals the diagram all at once, or one step per layer.
    fn slides_pick_reveal(&mut self, by_layer: bool, cx: &mut Context<Self>) {
        let Some(slide) = self.slide_id() else { return };
        let steps = if by_layer {
            self.presentation()
                .and_then(|p| p.slide(slide)?.diagram.as_ref().map(|d| d.model.clone()))
                .and_then(|model| self.doc()?.model_diagram(&model).map(edit::steps_by_layer))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        if by_layer && steps.is_empty() {
            self.say(tr!("slides.no_layers"), Tone::Info);
            cx.notify();
            return;
        }
        self.slides.step = None;
        self.slides_step(tr!("slides.edit.reveal"), |presentation| {
            edit::set_steps(presentation, slide, steps)
        });
        cx.notify();
    }

    fn slides_set_transition(&mut self, transition: Option<Transition>, cx: &mut Context<Self>) {
        let Some(slide) = self.slide_id() else { return };
        self.slides_step(tr!("slides.edit.transition"), |presentation| {
            edit::set_transition(presentation, slide, transition)
        });
        cx.notify();
    }

    /// The inspector of the slide shown: its number, the tabs and the tab's fields.
    pub(crate) fn render_slides_inspector(
        &mut self,
        tokens: &Tokens,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(index) = self.slide_index() else {
            return div().into_any_element();
        };
        let Some(slide) = self
            .presentation()
            .and_then(|p| p.slides.get(index))
            .cloned()
        else {
            return div().into_any_element();
        };
        let header = div()
            .h(px(40.0))
            .flex_none()
            .px(px(SPACE_12))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(tokens.hairline)
            .text_size(ui::text_size(ui::TextRole::Control))
            .font_weight(FontWeight::SEMIBOLD)
            .child(SharedString::from(tr!("slides.slide_n", n = index + 1)));
        let tabs = [Tab::Slide, Tab::Notes, Tab::Transition];
        let current = tabs.iter().position(|t| *t == self.slides.tab).unwrap_or(0);
        let pick_tab = self.on_workspace(cx, move |this, index, cx| {
            this.slides.tab = tabs.get(index).copied().unwrap_or_default();
            cx.notify();
        });
        let tab_bar = ui::segmented(
            tokens,
            "slides-tabs",
            &[
                tr!("slides.tab.slide"),
                tr!("slides.tab.notes"),
                tr!("slides.tab.transition"),
            ],
            current,
            pick_tab,
        );
        let body = match self.slides.tab {
            Tab::Slide => self.render_slide_tab(&slide, tokens, cx),
            Tab::Notes => self.render_notes_tab(tokens),
            Tab::Transition => self.render_transition_tab(&slide, tokens, cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .id("slides-inspector")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .px(px(SPACE_12))
                    .py(px(SPACE_10))
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_4))
                    .child(tab_bar)
                    .child(body),
            )
            .into_any_element()
    }

    fn render_slide_tab(
        &self,
        slide: &Slide,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let layouts: Vec<(SharedString, bool)> = SlideLayout::ALL
            .iter()
            .map(|l| (SharedString::from(l.label()), *l == slide.layout))
            .collect();
        let layout = select(
            tokens,
            "slides-layout",
            div().child(slide.layout.label()).into_any_element(),
            tr!("slides.layout.label").into(),
            layouts,
            self.on_workspace(cx, |this, index, cx| {
                if let Some(layout) = SlideLayout::ALL.get(index) {
                    this.slides_set_layout(*layout, cx);
                }
            }),
        );
        let title = ui::input(&self.slides.side_title_input).aria_label(tr!("slides.title"));
        let mut column = div()
            .pt(px(SPACE_8))
            .flex()
            .flex_col()
            .child(field_row(tokens, tr!("slides.layout.label"), layout))
            .child(field_row(tokens, tr!("slides.title"), title));
        if !Self::layout_shows_diagram(slide.layout) {
            return column.into_any_element();
        }
        let Some(doc) = self.doc() else {
            return column.into_any_element();
        };
        let linked = slide.diagram.as_ref().map(|d| d.model.clone());
        let models = doc.models();
        let found = linked
            .as_ref()
            .and_then(|id| models.iter().find(|(model, _, _)| model == id));
        let face = match found {
            Some((_, kind, name)) => div()
                .flex()
                .items_center()
                .gap(px(SPACE_6))
                .child(
                    div()
                        .font_family(MONO_FONT)
                        .text_size(ui::text_size(ui::TextRole::Chip))
                        .text_color(tokens.text_muted)
                        .child((crate::kinds::ui(*kind).chip)()),
                )
                .child(div().truncate().child(SharedString::from(name.clone())))
                .into_any_element(),
            None if linked.is_some() => div()
                .text_color(tokens.text_muted)
                .child(tr!("paper.missing_diagram"))
                .into_any_element(),
            None => div()
                .text_color(tokens.text_muted)
                .child(tr!("slides.no_diagram"))
                .into_any_element(),
        };
        let mut choices: Vec<(SharedString, bool)> = models
            .iter()
            .map(|(id, kind, name)| {
                (
                    SharedString::from(format!("{}  {name}", (crate::kinds::ui(*kind).chip)())),
                    Some(id) == linked.as_ref(),
                )
            })
            .collect();
        choices.push((tr!("slides.no_diagram").into(), linked.is_none()));
        let ids: Vec<Option<ModelId>> = models
            .iter()
            .map(|(id, _, _)| Some(id.clone()))
            .chain([None])
            .collect();
        let origin = select(
            tokens,
            "slides-origin",
            face,
            tr!("slides.origin").into(),
            choices,
            self.on_workspace(cx, move |this, index, cx| {
                if let Some(model) = ids.get(index).cloned() {
                    this.slides_set_diagram(model, cx);
                }
            }),
        );
        column = column
            .child(ui::section_label(tokens, tr!("slides.diagram")))
            .child(field_row(tokens, tr!("slides.origin"), origin));
        let Some(diagram) = &slide.diagram else {
            return column.into_any_element();
        };
        let area = matches!(diagram.crop, DiagramCrop::Area(_))
            || self.slides.cropping.is_some_and(|c| c.slide == slide.id);
        let crop = ui::segmented(
            tokens,
            "slides-crop",
            &[tr!("slides.crop.whole"), tr!("slides.crop.area")],
            usize::from(area),
            self.on_workspace(cx, |this, index, cx| this.slides_pick_crop(index == 1, cx)),
        );
        let link = div()
            .flex()
            .items_center()
            .gap(px(SPACE_6))
            .text_size(ui::text_size(ui::TextRole::Control))
            .child(ui::icon_sized(
                IconName::Link,
                tokens.text_muted,
                ui::IconSize::Inline,
            ))
            .child(if found.is_some() {
                tr!("slides.linked")
            } else {
                tr!("paper.missing_diagram")
            });
        column = column
            .child(field_row(tokens, tr!("slides.crop.label"), crop))
            .child(field_row(tokens, tr!("slides.link"), link))
            .child(ui::section_label(tokens, tr!("slides.reveal.label")));
        let by_layer = !slide.steps.is_empty();
        let mode = ui::segmented(
            tokens,
            "slides-reveal",
            &[tr!("slides.reveal.all"), tr!("slides.reveal.by_layer")],
            usize::from(by_layer),
            self.on_workspace(cx, |this, index, cx| {
                this.slides_pick_reveal(index == 1, cx)
            }),
        );
        column = column.child(field_row(tokens, tr!("slides.reveal.mode"), mode));
        let previewed = self.slides.step;
        let steps = slide.steps.iter().enumerate().map(|(i, step)| {
            let on = previewed == Some(i);
            let later = previewed.is_some_and(|p| i > p);
            ui::plain_button(SharedString::from(format!("slides-step-{i}")))
                .w_full()
                .h(ui::height(ui::Control::Button))
                .px(px(SPACE_6))
                .rounded(ui::radius(ui::Component::ListRow))
                .when(on, |row| row.bg(tokens.selected))
                .accessibility_label(SharedString::from(step.name.clone()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.slides.step = if this.slides.step == Some(i) {
                        None
                    } else {
                        Some(i)
                    };
                    cx.notify();
                }))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(SPACE_8))
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(if later {
                            tokens.text_faint
                        } else {
                            tokens.text
                        })
                        .child(ui::icon_sized(
                            if later {
                                IconName::EyeOff
                            } else {
                                IconName::Eye
                            },
                            tokens.text_muted,
                            ui::IconSize::Inline,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .truncate()
                                .text_left()
                                .child(SharedString::from(step.name.clone())),
                        )
                        .child(
                            div()
                                .font_family(MONO_FONT)
                                .text_size(ui::text_size(ui::TextRole::Chip))
                                .text_color(tokens.text_muted)
                                .child(SharedString::from((i + 1).to_string())),
                        ),
                )
        });
        column.children(steps).into_any_element()
    }

    fn render_notes_tab(&self, tokens: &Tokens) -> AnyElement {
        div()
            .pt(px(SPACE_8))
            .flex()
            .flex_col()
            .gap(px(SPACE_8))
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("slides.presenter_notes")),
            )
            .child(
                div()
                    .p(px(SPACE_8))
                    .rounded(ui::radius(ui::Component::ListRow))
                    .border_1()
                    .border_color(tokens.hairline)
                    .bg(tokens.raised)
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .child(
                        Textarea::new(&self.slides.side_notes_input)
                            .appearance(false)
                            .aria_label(tr!("slides.presenter_notes")),
                    ),
            )
            .child(field_row(
                tokens,
                tr!("slides.duration"),
                ui::input(&self.slides.duration_input).aria_label(tr!("slides.duration")),
            ))
            .into_any_element()
    }

    fn render_transition_tab(
        &self,
        slide: &Slide,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const CHOICES: [Option<Transition>; 3] = [
            None,
            Some(Transition::Smooth { ms: 600 }),
            Some(Transition::Cut),
        ];
        let selected = match slide.transition {
            None => 0,
            Some(Transition::Smooth { .. }) => 1,
            Some(Transition::Cut) => 2,
        };
        let choice = ui::segmented(
            tokens,
            "slides-transition",
            &[
                tr!("slides.transition.default"),
                Transition::default().label(),
                Transition::Cut.label(),
            ],
            selected,
            self.on_workspace(cx, |this, index, cx| {
                if let Some(transition) = CHOICES.get(index) {
                    this.slides_set_transition(*transition, cx);
                }
            }),
        );
        div()
            .pt(px(SPACE_8))
            .child(field_row(tokens, tr!("slides.transition.label"), choice))
            .into_any_element()
    }
}
