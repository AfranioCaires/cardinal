//! Toolbar of the SQL panel.
//!
//! Holds the target picker, the copy and save buttons, "mark version" (which records the baseline for
//! migrations) and, once a version exists, the switch between the full script and the changes since it.
//! It only reads state and dispatches to the actions in [`super::actions`].

use super::*;

impl Workspace {
    pub(super) fn sql_toolbar(
        &self,
        tokens: &Tokens,
        doc: &Document,
        ddl: &cardinal_sql::Ddl,
        target: Target,
        snapshot: Option<String>,
        migration: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let hov = tokens.hover;
        let picker = div()
            .id("sql-target")
            .h(px(28.0))
            .pl(px(8.0))
            .pr(px(6.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .rounded(px(5.0))
            .border_1()
            .border_color(tokens.hairline_strong)
            .bg(tokens.raised)
            .cursor_pointer()
            .hover(move |s| s.bg(hov))
            .child(
                gpui::svg()
                    .path(target.icon())
                    .size(px(14.0))
                    .flex_none()
                    .text_color(tokens.text_muted),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(tokens.text)
                    .child(target.label()),
            )
            .child(ui::icon(
                gpui_kit_assets::IconName::ChevronDown,
                tokens.text_muted,
                13.0,
            ))
            .on_click(cx.listener(|this, _, _, cx| {
                this.sql_target_menu = !this.sql_target_menu;
                cx.notify();
            }));
        let menu = self.sql_target_menu.then(|| {
            let items = Target::all().map(|d| {
                let on = d == target;
                div()
                    .id(SharedString::from(format!("target-{}", d.name())))
                    .h(px(28.0))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .rounded(px(4.0))
                    .cursor_pointer()
                    .text_size(px(12.5))
                    .text_color(tokens.text)
                    .hover(move |s| s.bg(hov))
                    .child(div().size(px(14.0)).flex_none().when(on, |d| {
                        d.child(ui::icon(
                            gpui_kit_assets::IconName::Check,
                            tokens.accent_text,
                            14.0,
                        ))
                    }))
                    .child(
                        gpui::svg()
                            .path(d.icon())
                            .size(px(14.0))
                            .flex_none()
                            .text_color(tokens.text_muted),
                    )
                    .child(d.label())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.sql_target_menu = false;
                        this.set_target(d, cx);
                    }))
            });
            gpui::deferred(
                ui::popover(tokens)
                    .absolute()
                    .top(px(34.0))
                    .left(px(10.0))
                    .w(px(200.0))
                    .p(px(4.0))
                    .flex()
                    .flex_col()
                    .occlude()
                    .children(items),
            )
            .with_priority(1)
        });

        let copy_text = ddl.text.clone();
        let tip = |text: &'static str| {
            move |w: &mut gpui::Window, cx: &mut gpui::App| {
                gpui_component::tooltip::Tooltip::new(text).build(w, cx)
            }
        };
        let actions = div()
            .flex()
            .items_center()
            .gap(px(2.0))
            .child(
                ui::icon_button(tokens, "sql-copy", gpui_kit_assets::IconName::Copy, false)
                    .tooltip(tip(tr!("sql_panel.copy_script")))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copy_text.clone()));
                        this.say(tr!("sql_panel.script_copied"), Tone::Ok);
                        cx.notify();
                    })),
            )
            .child(
                ui::icon_button(
                    tokens,
                    "sql-save",
                    gpui_kit_assets::IconName::Download,
                    false,
                )
                .tooltip(tip(if target == Target::Prisma {
                    tr!("sql_panel.save_prisma")
                } else {
                    tr!("sql_panel.save_sql")
                }))
                .on_click(cx.listener(|this, _, _, cx| this.save_sql(cx))),
            )
            .when(target != Target::Prisma, |d| {
                d.child(
                    ui::icon_button(
                        tokens,
                        "sql-mark",
                        gpui_kit_assets::IconName::BookmarkPlus,
                        false,
                    )
                    .tooltip(tip(tr!("sql_panel.mark_version")))
                    .on_click(cx.listener(|this, _, _, cx| this.mark_version(cx))),
                )
            });

        let mode = snapshot.map(|label| {
            let ent = cx.entity().downgrade();
            ui::segmented(
                tokens,
                "sql-mode",
                &[
                    tr!("sql_panel.full_script"),
                    &tr!("sql_panel.changed_since", label = label),
                ],
                migration as usize,
                move |i, _, cx| {
                    if let Some(ent) = ent.upgrade() {
                        ent.update(cx, |this, cx| {
                            this.sql_migration = i == 1;
                            cx.notify();
                        });
                    }
                },
            )
        });

        let prisma_row = (target == Target::Prisma).then(|| {
            let (provider, version) = prisma_options(doc);
            let ent = cx.entity().downgrade();
            let versions = ui::segmented(
                tokens,
                "prisma-version",
                &["Prisma 7", "Prisma 6"],
                (version == cardinal_interop::PrismaVersion::V6) as usize,
                move |i, _, cx| {
                    if let Some(ent) = ent.upgrade() {
                        ent.update(cx, |this, cx| {
                            this.set_project_setting(
                                PRISMA_VERSION_KEY,
                                if i == 1 { "6" } else { "7" },
                                cx,
                            )
                        });
                    }
                },
            );
            let ent = cx.entity().downgrade();
            let labels: Vec<&str> = cardinal_interop::PrismaProvider::ALL
                .iter()
                .map(|p| p.label())
                .collect();
            let current = cardinal_interop::PrismaProvider::ALL
                .iter()
                .position(|p| *p == provider)
                .unwrap_or(0);
            let providers = ui::segmented(
                tokens,
                "prisma-provider",
                &labels,
                current,
                move |i, _, cx| {
                    let name = cardinal_interop::PrismaProvider::ALL[i].name();
                    if let Some(ent) = ent.upgrade() {
                        ent.update(cx, |this, cx| {
                            this.set_project_setting(PRISMA_PROVIDER_KEY, name, cx)
                        });
                    }
                },
            );
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(versions)
                .child(providers)
        });

        div()
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .px(px(10.0))
            .py(px(8.0))
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(picker)
                    .child(div().flex_1())
                    .child(actions),
            )
            .children(prisma_row)
            .children(mode)
            .children(menu)
    }
}
