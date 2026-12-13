//! Toolbar of the SQL panel.
//!
//! Holds the target picker, the copy and save buttons, "mark version" (which records the baseline for
//! migrations) and, once a version exists, the switch between the full script and the changes since it.
//! It only reads state and dispatches to the actions in [`super::actions`].

use super::*;
use crate::theme::tokens::{SPACE_10, SPACE_2, SPACE_6, SPACE_8};
use crate::ui;
use gpui_component::button::Button;
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::{Icon, Sizable as _};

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
        let workspace = cx.entity().downgrade();
        let picker = Button::new("sql-target")
            .outline()
            .small()
            .h(ui::height(ui::Control::Button))
            .child(ui::mark_sized(
                target.icon(),
                tokens.text_muted,
                ui::IconSize::Inline,
            ))
            .child(target.label())
            .child(ui::icon_sized(
                gpui_kit_assets::IconName::ChevronDown,
                tokens.text_muted,
                ui::IconSize::Small,
            ))
            .dropdown_menu(move |menu, _, _| {
                Target::all().fold(menu, |menu, option| {
                    let workspace = workspace.clone();
                    menu.item(
                        PopupMenuItem::new(option.label())
                            .icon(Icon::empty().path(option.icon()))
                            .checked(option == target)
                            .on_click(move |_, _, cx| {
                                if let Some(workspace) = workspace.upgrade() {
                                    workspace.update(cx, |this, cx| this.set_target(option, cx));
                                }
                            }),
                    )
                })
            });

        let copy_text = ddl.text.clone();
        let actions = div()
            .flex()
            .items_center()
            .gap(px(SPACE_2))
            .child(
                ui::icon_button(tokens, "sql-copy", gpui_kit_assets::IconName::Copy, false)
                    .tooltip(tr!("sql_panel.copy_script"))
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
                .tooltip(if target == Target::Prisma {
                    tr!("sql_panel.save_prisma")
                } else {
                    tr!("sql_panel.save_sql")
                })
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
                    .tooltip(tr!("sql_panel.mark_version"))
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
                .gap(px(SPACE_6))
                .child(versions)
                .child(providers)
        });

        div()
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(SPACE_8))
            .px(px(SPACE_10))
            .py(px(SPACE_8))
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_6))
                    .child(picker)
                    .child(div().flex_1())
                    .child(actions),
            )
            .children(prisma_row)
            .children(mode)
    }
}
