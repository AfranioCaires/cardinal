use crate::theme::tokens::space;
use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, Styled};
use gpui_component::scroll::ScrollableElement as _;

use crate::doc::Document;
use crate::shell::modal::Modal;
use crate::templates::mine::{self, Mine};
use crate::theme::Tokens;
use crate::ui::Kind;
use crate::workspace::{Tone, Workspace};

impl Workspace {
    /// Opens the gallery of blank kinds and templates over the editor.
    pub fn open_gallery(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) {
        self.gallery_open = true;
        self.paper_thumbs(cx);
        self.open_modal(Modal::Gallery, window, cx);
        cx.notify();
    }

    /// Saves the active diagram as one of the user's templates, under its name.
    pub fn save_as_template(&mut self, cx: &mut Context<Self>) {
        let Some(diagram) = self.doc().map(|d| d.diagram.clone()) else {
            return;
        };
        let name = if diagram.name.trim().is_empty() {
            diagram.kind.label().to_string()
        } else {
            diagram.name.clone()
        };
        self.my_templates.push(Mine {
            name: name.clone(),
            diagram,
        });
        self.persist_templates();
        self.say(
            crate::workspace::said!(tr!("start.template_saved", name = name)),
            Tone::Info,
        );
        cx.notify();
    }

    /// Opens a new document holding a copy of the user's template `i`.
    pub fn new_from_mine(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(mine) = self.my_templates.get(i).cloned() else {
            return;
        };
        self.gallery_open = false;
        let id = self.new_doc_id();
        let mut doc = Document::new(id, mine.diagram);
        self.seed_defaults(&mut doc);
        self.add_doc(doc, cx);
        self.say(
            crate::workspace::said!(tr!("workspace.new_from_template", name = mine.name)),
            Tone::Info,
        );
    }

    /// Writes the user's templates to disk, telling the user when that fails.
    fn persist_templates(&mut self) {
        if let Err(error) = mine::save(self.settings.space_dir(), &self.my_templates) {
            self.say(
                crate::workspace::said!(tr!("start.template_save_failed", error = error)),
                Tone::Error,
            );
        }
    }

    /// Asks before removing the user's template `i`.
    pub fn ask_remove_mine(&mut self, i: usize, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let Some(name) = self.my_templates.get(i).map(|m| m.name.clone()) else {
            return;
        };
        let confirm = crate::panels::confirm::Confirm::new(
            tr!("start.remove_template_title"),
            tr!("start.remove_template_detail", name = name),
            vec![
                (tr!("start.remove_template"), Kind::Danger),
                (tr!("shell.cancel"), Kind::Quiet),
            ],
            1,
            move |this, choice, _, cx| {
                if choice == 0 && i < this.my_templates.len() {
                    this.my_templates.remove(i);
                    this.persist_templates();
                    cx.notify();
                }
            },
        );
        self.ask(confirm, window, cx);
    }

    /// The content of the gallery dialog: blank kinds, templates and the user's own, each card creating its diagram.
    pub(crate) fn gallery_body(
        &self,
        tokens: &Tokens,
        _window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id("gallery-body")
            .h(px(560.0))
            .overflow_y_scrollbar()
            .child(
                div()
                    .py(px(space::TIGHT))
                    .flex()
                    .flex_col()
                    .gap(px(space::SECTIONS))
                    .children(self.gallery_blocks(tokens, cx)),
            )
            .into_any_element()
    }
}
