use crate::theme::tokens::{inset, space};
use cardinal_core::Diagram;
use cardinal_i18n::tr;
use cardinal_sql::{Ddl, Dialect, Severity};
use gpui::{div, prelude::*, px, ClipboardItem, Context, FontWeight, IntoElement, SharedString};

use super::model::Compare;
use crate::panels::sql::as_logical;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::{Tone, Workspace};

/// Whether a migration script can be made between `before` and `now`: both are data models.
pub(super) fn migratable(before: &Diagram, now: &Diagram) -> bool {
    let data = |d: &Diagram| d.kind.is_relational();
    data(before) && data(now)
}

impl Compare {
    /// Makes sure the migration script for revision `rev` of `now`, in the chosen dialect, is ready.
    pub(super) fn prepare_script(&mut self, now: &Diagram, rev: u64) {
        let fresh = self
            .script
            .as_ref()
            .is_some_and(|(r, d, _)| *r == rev && *d == self.dialect);
        if fresh {
            return;
        }
        let (old, new) = (as_logical(&self.before), as_logical(now));
        let changes = cardinal_sql::diff(&old, &new);
        let ddl = cardinal_sql::migration_script(
            &changes,
            &old,
            &new,
            self.dialect,
            &cardinal_sql::Options::default(),
        );
        self.script = Some((rev, self.dialect, ddl));
    }

    /// The prepared script, empty before [`Compare::prepare_script`] ran.
    pub(super) fn ddl(&self) -> Ddl {
        self.script
            .as_ref()
            .map(|(_, _, d)| d.clone())
            .unwrap_or_default()
    }
}

impl Workspace {
    /// The middle column in migration mode: the dialect, what the script destroys, the script and ways to take it.
    pub(super) fn compare_migration(
        tokens: &Tokens,
        compare: &Compare,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ddl = compare.ddl();
        let dialects = Dialect::ALL.into_iter().map(|d| {
            let on = d == compare.dialect;
            ui::plain_button(SharedString::from(format!("cmp-dialect-{}", d.name())))
                .px(px(inset::CONTROL))
                .py(px(inset::ICON))
                .rounded(ui::radius(ui::Component::ListRow))
                .border_1()
                .border_color(if on {
                    tokens.accent
                } else {
                    tokens.hairline_strong
                })
                .text_size(ui::text_size(ui::TextRole::Control))
                .text_color(if on {
                    tokens.accent_text
                } else {
                    tokens.text_muted
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(compare) = &mut this.compare {
                        compare.dialect = d;
                    }
                    cx.notify();
                }))
                .child(d.label())
        });
        let warnings = ddl.problems.iter().map(|p| {
            let color = match p.severity {
                Severity::Error => tokens.danger,
                Severity::Warning => tokens.warning,
                Severity::Info => tokens.text_faint,
            };
            div()
                .flex()
                .gap(px(space::RELATED))
                .text_size(ui::text_size(ui::TextRole::Control))
                .child(div().flex_none().text_color(color).child("●"))
                .child(SharedString::from(p.message.clone()))
        });
        let empty = ddl.text.trim().is_empty();
        let lines = ddl.text.lines().map(|l| {
            div()
                .min_h(px(16.0))
                .child(SharedString::from(l.to_string()))
        });
        let text = ddl.text.clone();
        let actions = div()
            .flex()
            .gap(px(space::RELATED))
            .child(
                ui::button(
                    tokens,
                    "cmp-sql-copy",
                    tr!("compare.migration_copy"),
                    Kind::Quiet,
                )
                .when(empty, |b| b.opacity(0.45))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    this.say(
                        crate::workspace::said!(tr!("compare.migration_copied")),
                        Tone::Ok,
                    );
                    cx.notify();
                })),
            )
            .child(
                ui::button(
                    tokens,
                    "cmp-sql-save",
                    tr!("compare.migration_save"),
                    Kind::Quiet,
                )
                .when(empty, |b| b.opacity(0.45))
                .on_click(cx.listener(|this, _, _, cx| this.save_migration(cx))),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(space::ROWS))
            .p(px(inset::PANEL))
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("compare.migration_title")),
            )
            .child(
                div()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(tr!("compare.migration_hint")),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(space::LABEL))
                    .children(dialects),
            )
            .when(!ddl.problems.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(space::TIGHT))
                        .p(px(inset::CONTROL))
                        .rounded(ui::radius(ui::Component::ListRow))
                        .bg(tokens.raised)
                        .border_1()
                        .border_color(tokens.hairline)
                        .children(warnings),
                )
            })
            .child(
                div()
                    .p(px(inset::PANEL))
                    .rounded(ui::radius(ui::Component::ListRow))
                    .bg(tokens.sheet)
                    .border_1()
                    .border_color(tokens.hairline)
                    .font_family(MONO_FONT)
                    .text_size(ui::text_size(ui::TextRole::Label))
                    .when(empty, |d| {
                        d.text_color(tokens.text_muted)
                            .child(tr!("compare.migration_empty"))
                    })
                    .children(lines),
            )
            .child(actions)
    }

    /// Asks where to save the migration script of the open comparison and writes it there.
    fn save_migration(&mut self, cx: &mut Context<Self>) {
        let Some(text) = self.compare.as_ref().map(|c| c.ddl().text) else {
            return;
        };
        let Some(doc) = self.doc() else { return };
        let sug = crate::io::suggested_path(doc).with_extension("sql");
        self.ask_save_path(
            tr!("compare.migration_save"),
            "SQL",
            &["sql"],
            sug,
            cx,
            move |this, path, cx| {
                match crate::io::write_file(&path, text.as_bytes()) {
                    Ok(()) => this.say(
                        crate::workspace::said!(tr!("sql_panel.saved_to", path = path.display())),
                        Tone::Ok,
                    ),
                    Err(error) => this.say(
                        crate::workspace::said!(tr!("sql_panel.save_failed", error = error)),
                        Tone::Error,
                    ),
                }
                cx.notify();
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::HashSet;
    use std::rc::Rc;

    use super::*;
    use crate::panels::compare::model::Source;

    fn parse(text: &str) -> Diagram {
        cardinal_interop::dsl::parse(text).unwrap().diagram
    }

    #[test]
    fn the_script_adds_and_drops_columns_and_warns_about_the_drop() {
        let before =
            parse("model logical \"m\"\ntable clients { id: INT pk; phone: VARCHAR(20); }\n");
        let now =
            parse("model logical \"m\"\ntable clients { id: INT pk; email: VARCHAR(120); }\n");
        assert!(migratable(&before, &now));
        let mut compare = Compare {
            doc_id: 1,
            source: Source::Saved,
            sources: Vec::new(),
            before,
            rev: 0,
            changes: Vec::new(),
            picked: HashSet::new(),
            hover: None,
            migration: true,
            dialect: Dialect::PostgreSql,
            script: None,
            lview: Rc::new(Cell::new(None)),
            rview: Rc::new(Cell::new(None)),
        };
        compare.prepare_script(&now, 1);
        let ddl = compare.ddl();
        assert!(ddl.text.contains("ADD COLUMN"), "{}", ddl.text);
        assert!(ddl.text.contains("DROP COLUMN"), "{}", ddl.text);
        assert!(!ddl.problems.is_empty());
        compare.dialect = Dialect::Sqlite;
        compare.prepare_script(&now, 1);
        assert_ne!(
            compare.ddl().text,
            ddl.text,
            "changing the dialect remakes the script"
        );
    }
}
