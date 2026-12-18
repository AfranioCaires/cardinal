//! The suggestions under a free-text box of the inspector: SQL types, document types and foreign-key actions.
//!
//! The box keeps accepting any text, as the kit's `Input::list` is an HTML `<input list>`: the list narrows to the
//! options that contain what is typed, Down and Enter pick one, and Escape closes it.

use crate::theme::tokens::inset;
use crate::ui;
use gpui::{div, prelude::*, px, App, Context, Entity, SharedString, Styled, Task, Window};
use gpui_component::input::InputState;
use gpui_component::list::{ListDelegate, ListItem, ListState};
use gpui_component::IndexPath;

use crate::theme::MONO_FONT;

/// Common column types offered in the logical model.
pub(super) const SQL_TYPES: [&str; 22] = [
    "INTEGER",
    "BIGINT",
    "SMALLINT",
    "SERIAL",
    "BIGSERIAL",
    "DECIMAL(10,2)",
    "NUMERIC",
    "REAL",
    "DOUBLE PRECISION",
    "BOOLEAN",
    "CHAR(1)",
    "VARCHAR(255)",
    "TEXT",
    "DATE",
    "TIME",
    "TIMESTAMP",
    "TIMESTAMPTZ",
    "UUID",
    "JSON",
    "JSONB",
    "BLOB",
    "BYTEA",
];

/// Referential actions of a foreign key.
pub(super) const FK_ACTIONS: [&str; 5] = [
    "NO ACTION",
    "CASCADE",
    "RESTRICT",
    "SET NULL",
    "SET DEFAULT",
];

/// The options of one box and the ones that match what is typed.
pub struct SuggestDelegate {
    input: Entity<InputState>,
    options: Vec<&'static str>,
    shown: Vec<&'static str>,
    selected: Option<IndexPath>,
}

impl SuggestDelegate {
    pub fn new(input: Entity<InputState>, options: &[&'static str]) -> Self {
        Self {
            input,
            options: options.to_vec(),
            shown: Vec::new(),
            selected: None,
        }
    }
}

impl SuggestDelegate {
    pub fn set_options(&mut self, options: &[&'static str]) {
        if self.options != options {
            self.options = options.to_vec();
        }
    }
}

impl ListDelegate for SuggestDelegate {
    type Item = ListItem;

    fn perform_search(
        &mut self,
        query: &str,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Task<()> {
        let query = query.trim().to_lowercase();
        self.shown = if query.is_empty() {
            Vec::new()
        } else {
            self.options
                .iter()
                .copied()
                .filter(|option| option.to_lowercase().contains(&query))
                .collect()
        };
        Task::ready(())
    }

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.shown.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let option = self.shown.get(ix.row)?;
        Some(
            ListItem::new(SharedString::from(format!("suggest-{}", ix.row)))
                .h(px(26.0))
                .px(px(inset::CONTROL))
                .child(
                    div()
                        .font_family(MONO_FONT)
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .child(SharedString::from(*option)),
                ),
        )
    }

    fn set_selected_index(
        &mut self,
        ix: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
        self.selected = ix;
    }

    fn confirm(&mut self, _: bool, window: &mut Window, cx: &mut Context<ListState<Self>>) {
        let Some(option) = self.selected.and_then(|ix| self.shown.get(ix.row)) else {
            return;
        };
        let text = SharedString::from(*option);
        let input = self.input.clone();
        cx.defer_in(window, move |_, window, cx| {
            input.update(cx, |state, cx| state.replace_all(text, window, cx));
        });
    }
}
