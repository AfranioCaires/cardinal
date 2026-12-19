//! The dialog that reports the crash the previous run left: what failed, in the code face, with the report to copy
//! and its folder to open.
use cardinal_i18n::tr;
use gpui::{div, prelude::*, ClipboardItem, Context, IntoElement, SharedString, Window};

use crate::shell::modal::Modal;
use crate::theme::Tokens;
use crate::ui::{dialog, Kind, TextRole, TextRoleExt as _};
use crate::workspace::{said, Tone, Workspace};

impl Workspace {
    /// Opens the crash dialog when a report waits and it is not up yet.
    pub(crate) fn open_pending_crash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.modals.iter().any(|(m, _)| *m == Modal::Crash);
        if self.crash.is_none() || shown {
            return;
        }
        cx.defer_in(window, |this, window, cx| {
            if this.crash.is_some() && !this.modals.iter().any(|(m, _)| *m == Modal::Crash) {
                this.open_modal(Modal::Crash, window, cx);
            }
        });
    }

    /// The panic message and its place, in the code face.
    pub(crate) fn crash_body(&self, tokens: &Tokens, _: &mut Context<Self>) -> impl IntoElement {
        let Some(report) = self.crash.as_ref() else {
            return div();
        };
        dialog::body().child(
            div()
                .text_role(TextRole::Code)
                .text_color(tokens.text_muted)
                .child(SharedString::from(report.summary.clone())),
        )
    }

    /// Open folder and Copy details, then Close.
    pub(crate) fn crash_footer(&self, tokens: &Tokens, cx: &mut Context<Self>) -> dialog::Footer {
        dialog::footer()
            .aside(
                dialog::action(
                    tokens,
                    "crash-folder",
                    tr!("shell.crash_open_folder"),
                    Kind::Quiet,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    if let Some(report) = this.crash.as_ref() {
                        cx.reveal_path(&report.path);
                    }
                })),
            )
            .action(
                dialog::action(tokens, "crash-copy", tr!("shell.copy_details"), Kind::Quiet)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let Some(details) = this.crash.as_ref().map(|r| r.details.clone()) else {
                            return;
                        };
                        cx.write_to_clipboard(ClipboardItem::new_string(details));
                        this.say(said!(tr!("shell.details_copied")), Tone::Ok);
                        cx.notify();
                    })),
            )
            .main(
                dialog::action(tokens, "crash-close", tr!("shell.close"), Kind::Primary).on_click(
                    cx.listener(|this, _, window, cx| this.dismiss_modal(Modal::Crash, window, cx)),
                ),
            )
    }
}
