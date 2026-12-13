//! The "Connect to database" dialog, which reverse-engineers a live PostgreSQL or MySQL/MariaDB schema.
//!
//! [`ConnectForm`] holds the input fields; the connection runs on a background task through [`cardinal_reverse::live::import_live`] and the result opens as a new document.
//! Everything except the password is remembered in the settings as a [`crate::io::SavedConnection`]; the password is never written to disk.
use cardinal_i18n::tr;
use cardinal_reverse::live::{Backend, ConnectParams};
use gpui::{
    div, prelude::*, px, Context, Entity, IntoElement, ParentElement, SharedString, Styled, Window,
};
use gpui_component::input::{Input, InputState};
use gpui_component::Sizable;

use crate::io::SavedConnection;
use crate::shell::modal::Modal;
use crate::theme::tokens::{SPACE_10, SPACE_12, SPACE_4, SPACE_6};
use crate::theme::Tokens;
use crate::ui::{self, Control, Kind, TextRole, TextRoleExt as _};
use crate::workspace::Workspace;

/// State of the open dialog.
/// `busy` blocks a second connect while one is in flight and `error` holds the last failure shown under the form.
pub struct ConnectForm {
    mysql: bool,
    host: Entity<InputState>,
    port: Entity<InputState>,
    database: Entity<InputState>,
    user: Entity<InputState>,
    password: Entity<InputState>,
    schema: Entity<InputState>,
    busy: bool,
    error: Option<String>,
}

/// Width of the port field, in pixels.
const PORT_WIDTH: f32 = 96.0;

impl ConnectForm {
    fn new(
        saved: Option<&SavedConnection>,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Self {
        let saved_connection = saved.cloned().unwrap_or_default();
        let mut field = |value: &str, hint: &str, masked: bool| {
            let (value, hint) = (value.to_string(), hint.to_string());
            cx.new(|cx| {
                let mut st = InputState::new(window, cx).placeholder(hint).masked(masked);
                st.set_value(value, window, cx);
                st
            })
        };
        ConnectForm {
            mysql: saved_connection.mysql,
            host: field(&saved_connection.host, "localhost", false),
            port: field(&saved_connection.port, tr!("connect.ph_port"), false),
            database: field(
                &saved_connection.database,
                tr!("connect.ph_database"),
                false,
            ),
            user: field(&saved_connection.user, tr!("connect.ph_user"), false),
            password: field("", tr!("connect.ph_password"), true),
            schema: field(&saved_connection.schema, "public", false),
            busy: false,
            error: None,
        }
    }

    fn value(input: &Entity<InputState>, cx: &gpui::App) -> String {
        input.read(cx).value().trim().to_string()
    }

    fn saved(&self, cx: &gpui::App) -> SavedConnection {
        SavedConnection {
            mysql: self.mysql,
            host: Self::value(&self.host, cx),
            port: Self::value(&self.port, cx),
            database: Self::value(&self.database, cx),
            user: Self::value(&self.user, cx),
            schema: Self::value(&self.schema, cx),
        }
    }

    fn params(&self, cx: &gpui::App) -> Result<ConnectParams, String> {
        let saved_connection = self.saved(cx);
        let port = match saved_connection.port.as_str() {
            "" => None,
            p => Some(
                p.parse::<u16>()
                    .map_err(|_| tr!("connect.bad_port", port = p))?,
            ),
        };
        if saved_connection.database.is_empty() {
            return Err(tr!("connect.need_database").into());
        }
        Ok(ConnectParams {
            backend: if saved_connection.mysql {
                Backend::MySql
            } else {
                Backend::PostgreSql
            },
            host: saved_connection.host,
            port,
            user: saved_connection.user,
            password: self.password.read(cx).value().to_string(),
            database: saved_connection.database,
            schema: Some(saved_connection.schema).filter(|v| !v.is_empty()),
            timeout_secs: Some(10),
        })
    }
}

impl Workspace {
    /// Opens the dialog prefilled from the last saved connection, closing the command palette first.
    /// Focus goes to the database field when it is empty, otherwise to the password.
    pub fn open_connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette = None;
        self.inspector.cancel_focus();
        let form = ConnectForm::new(self.settings.connection.as_ref(), window, cx);
        let first = if form.database.read(cx).value().is_empty() {
            form.database.clone()
        } else {
            form.password.clone()
        };
        first.update(cx, |s, cx| s.focus(window, cx));
        self.connect = Some(form);
        self.open_modal(Modal::Connect, window, cx);
        cx.notify();
    }

    fn close_connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_modal(Modal::Connect, window, cx);
    }

    pub(crate) fn run_connect(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.connect.as_mut() else {
            return;
        };
        if form.busy {
            return;
        }
        let params = match form.params(cx) {
            Ok(params) => params,
            Err(error) => {
                form.error = Some(error);
                cx.notify();
                return;
            }
        };
        let name = params.database.clone();
        self.settings.connection = Some(form.saved(cx));
        self.settings.save();
        form.busy = true;
        form.error = None;
        cx.notify();
        let task = cx.background_spawn(async move {
            cardinal_reverse::live::import_live(&params).map(|mut imp| {
                cardinal_layout::arrange(&mut imp.diagram, &Default::default());
                imp
            })
        });
        cx.spawn(async move |this, cx| {
            let res = task.await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    match res {
                        Ok(imp) => {
                            this.connect = None;
                            this.focus_canvas_pending = true;
                            this.open_imported(imp, &name, cx);
                        }
                        Err(error) => {
                            if let Some(connect_form) = this.connect.as_mut() {
                                connect_form.busy = false;
                                connect_form.error = Some(error.to_string());
                            }
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// The content of the dialog, or an empty element when it is closed.
    pub(crate) fn connect_body(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let Some(dialog) = self.connect.as_ref() else {
            return div().into_any_element();
        };
        let label = |text: &'static str| {
            div()
                .text_role(TextRole::Label)
                .text_color(tokens.text_muted)
                .child(text)
        };
        let field = |text: &'static str, input: &Entity<InputState>| {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(SPACE_4))
                .child(label(text))
                .child(Input::new(input).small().h(ui::height(Control::Input)))
        };
        let ent = cx.entity().downgrade();
        let backend = ui::segmented(
            tokens,
            "connect-backend",
            &["PostgreSQL", "MySQL / MariaDB"],
            dialog.mysql as usize,
            move |i, _, cx| {
                if let Some(ent) = ent.upgrade() {
                    ent.update(cx, |this, cx| {
                        if let Some(connect_form) = this.connect.as_mut() {
                            connect_form.mysql = i == 1;
                        }
                        cx.notify();
                    });
                }
            },
        );
        let row = || div().flex().gap(px(SPACE_10));
        let busy = dialog.busy;
        let form = div()
            .id("connect")
            .flex()
            .flex_col()
            .gap(px(SPACE_12))
            .child(
                div()
                    .text_role(TextRole::Body)
                    .text_color(tokens.text_muted)
                    .child(tr!("connect.description")),
            )
            .child(backend)
            .child(
                row()
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .child(field(tr!("connect.host"), &dialog.host)),
                    )
                    .child(
                        div()
                            .w(px(PORT_WIDTH))
                            .child(field(tr!("connect.port"), &dialog.port)),
                    ),
            )
            .child(
                row()
                    .child(field(tr!("connect.database"), &dialog.database))
                    .when(!dialog.mysql, |d| {
                        d.child(field(tr!("connect.schema"), &dialog.schema))
                    }),
            )
            .child(
                row()
                    .child(field(tr!("connect.user"), &dialog.user))
                    .child(field(tr!("connect.password"), &dialog.password)),
            )
            .children(dialog.error.clone().map(|e| {
                div()
                    .text_role(TextRole::Body)
                    .text_color(tokens.danger)
                    .child(SharedString::from(e))
            }))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(SPACE_6))
                    .child(
                        ui::dialog_button(
                            tokens,
                            "connect-cancel",
                            tr!("connect.cancel"),
                            Kind::Quiet,
                        )
                        .on_click(
                            cx.listener(|this, _, window, cx| this.close_connect(window, cx)),
                        ),
                    )
                    .child(
                        ui::dialog_button(
                            tokens,
                            "connect-go",
                            if busy {
                                tr!("connect.connecting")
                            } else {
                                tr!("connect.import")
                            },
                            Kind::Primary,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.run_connect(cx))),
                    ),
            );
        form.into_any_element()
    }
}
