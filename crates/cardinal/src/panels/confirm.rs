//! Modal confirmation dialog.
//!
//! Callers build a [`Confirm`] and hand it to `Workspace::ask`; the chosen button index (or the cancel index for Escape or a backdrop click) is passed to the stored action, which runs once after the dialog closes.
//! The kit's dialog owns focus, Escape and the backdrop. Enter picks the last choice. The committing button is drawn on
//! the right: the [`Kind::Primary`] one, or else the [`Kind::Danger`] one, which sits on the left when a primary
//! button exists.
use gpui::{div, prelude::*, Context, IntoElement, SharedString, Window};

use crate::shell::modal::Modal;
use crate::theme::Tokens;
use crate::ui::dialog::{self, Footer};
use crate::ui::Kind;
use crate::workspace::Workspace;

type Action = Box<dyn FnOnce(&mut Workspace, usize, &mut Window, &mut Context<Workspace>)>;

/// A pending confirmation: title, detail text, the buttons and the closure that runs with the answer.
pub struct Confirm {
    title: String,
    detail: String,
    choices: Vec<(&'static str, Kind)>,
    cancel: usize,
    action: Action,
}

impl Confirm {
    /// The dialog's title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Builds a confirmation.
    /// `choices` are button labels with their style, `cancel` is the index reported for Escape or a click outside the dialog, and `action` receives the chosen index.
    pub fn new(
        title: impl Into<String>,
        detail: impl Into<String>,
        choices: Vec<(&'static str, Kind)>,
        cancel: usize,
        action: impl FnOnce(&mut Workspace, usize, &mut Window, &mut Context<Workspace>) + 'static,
    ) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            choices,
            cancel,
            action: Box::new(action),
        }
    }
}

impl Workspace {
    /// Opens `confirm` as the active dialog, replacing any dialog already open.
    pub(crate) fn ask(&mut self, confirm: Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm = Some(confirm);
        self.open_modal(Modal::Confirm, window, cx);
        cx.notify();
    }

    /// Closes the dialog, then runs its action with `choice`, or with the cancel index when `choice` is `None`.
    /// The dialog closes first so an action that opens another dialog is not closed with this one.
    pub(crate) fn answer(
        &mut self,
        choice: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(confirm) = self.confirm.take() else {
            return;
        };
        self.shut(Modal::Confirm, window, cx);
        (confirm.action)(self, choice.unwrap_or(confirm.cancel), window, cx);
        cx.notify();
    }

    /// What Enter does: picks the last choice.
    pub(crate) fn answer_default(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let main = self
            .confirm
            .as_ref()
            .map(|confirm| confirm.choices.len().saturating_sub(1));
        self.answer(main, window, cx);
    }

    /// The detail text of the open confirmation.
    pub(crate) fn confirm_body(&self, tokens: &Tokens, _: &mut Context<Self>) -> impl IntoElement {
        let Some(confirm) = self.confirm.as_ref() else {
            return div();
        };
        dialog::body().child(dialog::description(
            tokens,
            SharedString::from(confirm.detail.clone()),
        ))
    }

    /// The buttons of the open confirmation, the committing one on the right.
    pub(crate) fn confirm_footer(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Option<Footer> {
        let confirm = self.confirm.as_ref()?;
        let primary = confirm
            .choices
            .iter()
            .any(|&(_, kind)| kind == Kind::Primary);
        let mut footer = dialog::footer();
        for (i, &(label, kind)) in confirm.choices.iter().enumerate() {
            let button = dialog::action(
                tokens,
                SharedString::from(format!("confirm-{i}")),
                label,
                kind,
            )
            .on_click(cx.listener(move |this, _, window, cx| this.answer(Some(i), window, cx)));
            footer = match kind {
                Kind::Primary => footer.main(button),
                Kind::Danger if primary => footer.aside(button),
                Kind::Danger => footer.main(button),
                Kind::Quiet => footer.action(button),
            };
        }
        Some(footer)
    }
}
