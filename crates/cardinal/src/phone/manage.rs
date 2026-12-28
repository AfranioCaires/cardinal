//! What the start screen does to a stored file besides opening it: the sheet of its actions, renaming, duplicating
//! and deleting.

use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, AppContext, ClickEvent, Context, Entity, SharedString,
    Subscription, Window,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_kit_assets::IconName;

use super::home::{sheet_header, MARGIN};
use super::look::{self, PhoneText as _, Text};
use super::sheet::{self, Drawer};
use super::{files, Phone};
use crate::doc::Document;
use crate::theme::tokens::{space, Elevation, BORDER, FOCUS_RING};
use crate::ui::{self, ButtonSize, ButtonVariant};

/// The sheet open over the list of files, and the title it shows: the file's when the sheet opened, so a deleted file
/// keeps it while the sheet lowers.
pub(super) struct Managed {
    pub(super) sheet: Drawer,
    title: SharedString,
    step: Managing,
}

/// What the sheet over the list of files shows for file `id`.
pub(super) enum Managing {
    /// Its actions.
    Actions(u64),
    /// Its new name being typed.
    Rename {
        id: u64,
        input: Entity<InputState>,
        _subscription: Subscription,
    },
    /// Asking before it is deleted for good.
    Delete(u64),
}

impl Managing {
    fn id(&self) -> u64 {
        match self {
            Managing::Actions(id) | Managing::Delete(id) | Managing::Rename { id, .. } => *id,
        }
    }
}

impl Phone {
    pub(super) fn manage(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(doc) = self.docs.iter().find(|doc| doc.id == id) else {
            return;
        };
        self.managing = Some(Managed {
            sheet: Drawer::opening(ui::motion::now(cx), cx.reduce_motion()),
            title: SharedString::from(doc.title()),
            step: Managing::Actions(id),
        });
        cx.notify();
    }

    /// Shows `step` in the open sheet.
    fn manage_step(&mut self, step: Managing, cx: &mut Context<Self>) {
        if let Some(managed) = &mut self.managing {
            managed.step = step;
        }
        cx.notify();
    }

    /// Lowers the sheet, and drops it once it is down.
    pub(super) fn stop_managing(&mut self, cx: &mut Context<Self>) {
        let reduced = cx.reduce_motion();
        let now = ui::motion::now(cx);
        let Some(managed) = self
            .managing
            .as_mut()
            .filter(|managed| !managed.sheet.closing())
        else {
            return;
        };
        let number = managed.sheet.close(now, reduced);
        let duration = managed.sheet.duration();
        Self::after_managing_closes(duration, number, cx);
    }

    fn after_managing_closes(duration: std::time::Duration, number: u64, cx: &mut Context<Self>) {
        sheet::after_close(
            duration,
            move |this: &Self| {
                this.managing
                    .as_ref()
                    .is_some_and(|managed| managed.sheet.gone(number))
            },
            |this, cx| {
                this.managing = None;
                cx.notify();
            },
            cx,
        );
        cx.notify();
    }

    fn pull_managing(&mut self, phase: gpui::TouchPhase, y: f32, cx: &mut Context<Self>) {
        let reduced = cx.reduce_motion();
        let now = ui::motion::now(cx);
        let Some(managed) = &mut self.managing else {
            return;
        };
        let closed = managed.sheet.follow(phase, y, now, reduced);
        let duration = managed.sheet.duration();
        match closed {
            Some(number) => Self::after_managing_closes(duration, number, cx),
            None => cx.notify(),
        }
    }

    fn start_rename(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.docs.iter().find(|doc| doc.id == id) else {
            return;
        };
        let title = doc.title();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(title));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this: &mut Phone, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.finish_rename(cx);
                }
            },
        );
        input.update(cx, |state, cx| {
            state.focus(window, cx);
            state.select_all(window, cx);
        });
        self.manage_step(
            Managing::Rename {
                id,
                input,
                _subscription: subscription,
            },
            cx,
        );
    }

    /// Gives the file the typed name, unless it is blank, and stores it.
    fn finish_rename(&mut self, cx: &mut Context<Self>) {
        let Some(Managing::Rename { id, input, .. }) =
            self.managing.as_ref().map(|managed| &managed.step)
        else {
            return;
        };
        let (id, input) = (*id, input.clone());
        self.stop_managing(cx);
        let name = input.read(cx).value().trim().to_string();
        let Some(doc) = self
            .docs
            .iter_mut()
            .find(|doc| doc.id == id)
            .filter(|_| !name.is_empty())
        else {
            return;
        };
        doc.rename(name);
        self.failure = Self::store(doc).err();
        self.reload();
    }

    /// Stores a copy of file `id` under a new number, named as a copy, and puts it first.
    fn duplicate(&mut self, id: u64, cx: &mut Context<Self>) {
        self.stop_managing(cx);
        let Some(doc) = self.docs.iter().find(|doc| doc.id == id) else {
            return;
        };
        let (project, title) = (doc.project(), doc.title());
        let mut copy = Document::from_project(self.next_id(), project);
        copy.rename(self.free_name(&tr!("phone.copy_of", name = title)));
        self.failure = Self::store(&copy).err();
        self.reload();
    }

    fn delete(&mut self, id: u64, cx: &mut Context<Self>) {
        self.stop_managing(cx);
        if let Err(error) = files::remove(id) {
            self.failure = Some(super::Failure {
                title: tr!("phone.delete_failed").to_string(),
                detail: format!("{error:#}"),
            });
        }
        self.reload();
    }

    /// The sheet over the list while a file is being managed.
    pub(super) fn render_managing(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let managed = self.managing.as_ref()?;
        let managing = &managed.step;
        let id = managing.id();
        let tokens = self.tokens;
        let bottom = window.insets().effective().bottom;
        let title = managed.title.clone();
        let closing = managed.sheet.closing();
        let (offset, scrim) = sheet::sample(&managed.sheet, window, cx);
        let header = sheet_header(&tokens, title, None).child(
            look::icon_button(
                "phone-manage-close",
                IconName::X,
                tokens.text_muted,
                look::Icon::Control,
            )
            .tooltip(tr!("phone.close"))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.stop_managing(cx))),
        );
        let row = |key: &'static str, icon: IconName, label: &str, color: Option<gpui::Rgba>| {
            let label = SharedString::from(label.to_string());
            ui::control(key, ButtonVariant::Ghost, ButtonSize::Default)
                .w_full()
                .h(px(look::ROW))
                .px(px(MARGIN - FOCUS_RING))
                .accessibility_label(label.clone())
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(look::ACTION_GAP))
                        .phone_text(Text::Row)
                        .text_color(color.unwrap_or(tokens.text))
                        .child(look::icon(
                            icon,
                            color.unwrap_or(tokens.text_muted),
                            look::Icon::Control,
                        ))
                        .child(label),
                )
        };
        let body = match managing {
            Managing::Actions(_) => div()
                .flex()
                .flex_col()
                .child(
                    row(
                        "phone-manage-rename",
                        IconName::Pencil,
                        tr!("phone.rename"),
                        None,
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, window, cx| this.start_rename(id, window, cx),
                    )),
                )
                .child(
                    row(
                        "phone-manage-duplicate",
                        IconName::Copy,
                        tr!("phone.duplicate"),
                        None,
                    )
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.duplicate(id, cx)),
                    ),
                )
                .child(
                    div()
                        .mx(px(MARGIN))
                        .my(px(space::INSIDE))
                        .h(px(BORDER))
                        .bg(tokens.hairline),
                )
                .child(
                    row(
                        "phone-manage-delete",
                        IconName::Trash,
                        tr!("phone.delete"),
                        Some(tokens.danger),
                    )
                    .on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| {
                            this.manage_step(Managing::Delete(id), cx);
                            cx.notify();
                        },
                    )),
                ),
            Managing::Rename { input, .. } => div()
                .px(px(MARGIN))
                .flex()
                .flex_col()
                .gap(px(space::RELATED))
                .child(ui::touch_input(input).phone_text(Text::Row))
                .child(
                    look::button(
                        &tokens,
                        "phone-manage-rename-done",
                        ButtonVariant::Primary,
                        None,
                        tr!("phone.done"),
                    )
                    .w_full()
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.finish_rename(cx))),
                ),
            Managing::Delete(_) => div()
                .px(px(MARGIN))
                .flex()
                .flex_col()
                .gap(px(space::RELATED))
                .child(
                    div()
                        .phone_text(Text::Body)
                        .text_color(tokens.text_muted)
                        .child(tr!("phone.delete_detail")),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(space::RELATED))
                        .child(
                            look::button(
                                &tokens,
                                "phone-manage-keep",
                                ButtonVariant::Secondary,
                                None,
                                tr!("phone.cancel"),
                            )
                            .flex_1()
                            .on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| this.stop_managing(cx)),
                            ),
                        )
                        .child(
                            look::button(
                                &tokens,
                                "phone-manage-delete-done",
                                ButtonVariant::Danger,
                                None,
                                tr!("phone.delete"),
                            )
                            .flex_1()
                            .on_click(
                                cx.listener(move |this, _: &ClickEvent, _, cx| this.delete(id, cx)),
                            ),
                        ),
                ),
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .id("phone-manage-scrim")
                        .absolute()
                        .inset_0()
                        .bg(gpui::black().opacity(scrim))
                        .when(!closing, |scrim| {
                            // A tap outside the sheet closes it; the sheet's own close button is the control for it.
                            scrim.occlude().on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
                                    this.stop_managing(cx)
                                }),
                            )
                        }),
                )
                .child(
                    div()
                        .id("phone-manage")
                        .occlude()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(px(-offset))
                        .pt(px(look::OVER_HANDLE))
                        .pb(bottom + px(look::ABOVE_HOME))
                        .flex()
                        .flex_col()
                        .bg(tokens.raised)
                        .rounded_t(ui::radius(ui::Component::Dialog))
                        .shadow(ui::shadow(&tokens, Elevation::Floating))
                        .child(managed.sheet.measure())
                        .child(sheet::below(tokens.raised))
                        .when(tokens.dark, |sheet| {
                            sheet.border_t_1().border_color(tokens.hairline_strong)
                        })
                        .child(sheet::grip(
                            managed.sheet.grasp(),
                            cx.entity(),
                            Self::pull_managing,
                        ))
                        .child(sheet::handle(look::handle(&tokens)))
                        .child(header)
                        .child(body),
                )
                .into_any_element(),
        )
    }
}
