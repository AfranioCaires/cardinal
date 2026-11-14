//! The "Connect to database" dialog, which reverse-engineers a live PostgreSQL or MySQL/MariaDB schema.
//!
//! [`ConnectForm`] holds the input fields; the connection runs on a background task through [`cardinal_reverse::live::import_live`] and the result opens as a new document.
//! Everything except the password is remembered in the settings as a [`crate::io::SavedConnection`]; the password is never written to disk.
use cardinal_i18n::tr;
use cardinal_reverse::live::{Backend, ConnectParams};
use gpui::{
    div, prelude::*, px, Context, Entity, FontWeight, IntoElement, ParentElement, SharedString,
    Styled, Window,
};
use gpui_component::input::{Input, InputState};
use gpui_component::Sizable;

use crate::io::SavedConnection;
use crate::theme::Tokens;
use crate::ui::{self, Kind};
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

impl ConnectForm {
    fn new(
        saved: Option<&SavedConnection>,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Self {
        let s = saved.cloned().unwrap_or_default();
        let mut field = |value: &str, hint: &str, masked: bool| {
            let (value, hint) = (value.to_string(), hint.to_string());
            cx.new(|cx| {
                let mut st = InputState::new(window, cx).placeholder(hint).masked(masked);
                st.set_value(value, window, cx);
                st
            })
        };
        ConnectForm {
            mysql: s.mysql,
            host: field(&s.host, "localhost", false),
            port: field(&s.port, tr!("connect.ph_port"), false),
            database: field(&s.database, tr!("connect.ph_database"), false),
            user: field(&s.user, tr!("connect.ph_user"), false),
            password: field("", tr!("connect.ph_password"), true),
            schema: field(&s.schema, "public", false),
            busy: false,
            error: None,
        }
    }

    fn value(e: &Entity<InputState>, cx: &gpui::App) -> String {
        e.read(cx).value().trim().to_string()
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
        let s = self.saved(cx);
        let port = match s.port.as_str() {
            "" => None,
            p => Some(
                p.parse::<u16>()
                    .map_err(|_| tr!("connect.bad_port", port = p))?,
            ),
        };
        if s.database.is_empty() {
            return Err(tr!("connect.need_database").into());
        }
        Ok(ConnectParams {
            backend: if s.mysql {
                Backend::MySql
            } else {
                Backend::PostgreSql
            },
            host: s.host,
            port,
            user: s.user,
            password: self.password.read(cx).value().to_string(),
            database: s.database,
            schema: Some(s.schema).filter(|v| !v.is_empty()),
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
        cx.notify();
    }

    fn close_connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.connect = None;
        self.canvas_focus.focus(window, cx);
        cx.notify();
    }

    fn run_connect(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.connect.as_mut() else {
            return;
        };
        if form.busy {
            return;
        }
        let params = match form.params(cx) {
            Ok(p) => p,
            Err(e) => {
                form.error = Some(e);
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
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(imp) => {
                        this.connect = None;
                        this.focus_canvas_pending = true;
                        this.open_imported(imp, &name, cx);
                    }
                    Err(e) => {
                        if let Some(f) = this.connect.as_mut() {
                            f.busy = false;
                            f.error = Some(e.to_string());
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Renders the dialog, or an empty element when it is closed.
    pub fn render_connect(&mut self, t: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(f) = self.connect.as_ref() else {
            return div().into_any_element();
        };
        let label = |text: &'static str| {
            div()
                .text_size(px(12.0))
                .text_color(t.text_muted)
                .child(text)
        };
        let field = |text: &'static str, input: &Entity<InputState>| {
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(label(text))
                .child(Input::new(input).small())
        };
        let ent = cx.entity().downgrade();
        let backend = ui::segmented(
            t,
            "connect-backend",
            &["PostgreSQL", "MySQL / MariaDB"],
            f.mysql as usize,
            move |i, _, cx| {
                let _ = ent.update(cx, |this, cx| {
                    if let Some(f) = this.connect.as_mut() {
                        f.mysql = i == 1;
                    }
                    cx.notify();
                });
            },
        );
        let row = || div().flex().gap(px(10.0));
        let busy = f.busy;
        let form = div()
            .id("connect")
            .w(px(460.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(18.0))
            .bg(t.raised)
            .rounded(px(10.0))
            .border_1()
            .border_color(t.hairline_strong)
            .shadow(vec![gpui::BoxShadow {
                color: t.shadow,
                offset: gpui::point(px(0.0), px(12.0)),
                blur_radius: px(32.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(tr!("connect.title")),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(t.text_muted)
                            .child(tr!("connect.description")),
                    ),
            )
            .child(backend)
            .child(
                row()
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .child(field(tr!("connect.host"), &f.host)),
                    )
                    .child(div().w(px(96.0)).child(field(tr!("connect.port"), &f.port))),
            )
            .child(
                row()
                    .child(field(tr!("connect.database"), &f.database))
                    .when(!f.mysql, |d| {
                        d.child(field(tr!("connect.schema"), &f.schema))
                    }),
            )
            .child(
                row()
                    .child(field(tr!("connect.user"), &f.user))
                    .child(field(tr!("connect.password"), &f.password)),
            )
            .children(f.error.clone().map(|e| {
                div()
                    .text_size(px(12.5))
                    .text_color(t.danger)
                    .child(SharedString::from(e))
            }))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(6.0))
                    .child(
                        ui::dialog_button(t, "connect-cancel", tr!("connect.cancel"), Kind::Quiet)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.close_connect(window, cx)),
                            ),
                    )
                    .child(
                        ui::dialog_button(
                            t,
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
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_start()
            .justify_center()
            .pt(px(72.0))
            .bg(if t.dark {
                gpui::hsla(0.0, 0.0, 0.0, 0.35)
            } else {
                gpui::hsla(220.0 / 360.0, 0.2, 0.2, 0.12)
            })
            .id("connect-backdrop")
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, window, cx| this.close_connect(window, cx)))
            .child(form)
            .into_any_element()
    }
}
