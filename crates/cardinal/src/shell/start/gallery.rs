use cardinal_i18n::tr;
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, KeyDownEvent, Styled};
use gpui_component::scroll::ScrollableElement as _;
use gpui_kit_assets::IconName;

use crate::doc::Document;
use crate::templates::mine::{self, Mine};
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::{Tone, Workspace};

impl Workspace {
    /// Opens the gallery of blank kinds and templates over the editor.
    pub fn open_gallery(&mut self, cx: &mut Context<Self>) {
        self.gallery_open = true;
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
        mine::save(&self.my_templates);
        self.say(tr!("start.template_saved", name = name), Tone::Info);
        cx.notify();
    }

    /// Opens a new document holding a copy of the user's template `i`.
    pub fn new_from_mine(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(mine) = self.my_templates.get(i).cloned() else {
            return;
        };
        self.gallery_open = false;
        let id = self.new_doc_id();
        let doc = Document::new(id, mine.diagram);
        self.add_doc(doc, cx);
        self.say(
            tr!("workspace.new_from_template", name = mine.name),
            Tone::Info,
        );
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
                    mine::save(&this.my_templates);
                    cx.notify();
                }
            },
        );
        self.ask(confirm, window, cx);
    }

    /// The gallery dialog: blank kinds, templates and the user's own, each card creating its diagram.
    pub fn render_gallery(&self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let head = div()
            .h(px(48.0))
            .flex_none()
            .px(px(20.0))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .flex_1()
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("start.gallery_title")),
            )
            .child(
                ui::icon_button(tokens, "gallery-close", IconName::Close, false).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.gallery_open = false;
                        cx.notify();
                    }),
                ),
            );
        let body = div()
            .id("gallery-body")
            .flex_1()
            .min_h(px(0.0))
            .overflow_y_scrollbar()
            .child(
                div()
                    .p(px(20.0))
                    .flex()
                    .flex_col()
                    .gap(px(22.0))
                    .children(self.create_blocks(tokens, None, cx)),
            );
        let dialog = div()
            .id("gallery")
            .w(px(900.0))
            .h(px(640.0))
            .max_w_full()
            .max_h_full()
            .flex()
            .flex_col()
            .bg(tokens.raised)
            .rounded(px(10.0))
            .border_1()
            .border_color(tokens.hairline_strong)
            .overflow_hidden()
            .shadow(vec![gpui::BoxShadow {
                color: tokens.shadow,
                offset: gpui::point(px(0.0), px(12.0)),
                blur_radius: px(32.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" {
                    this.gallery_open = false;
                    cx.notify();
                }
            }))
            .child(head)
            .child(body);
        div()
            .id("gallery-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .p(px(24.0))
            .flex()
            .items_center()
            .justify_center()
            .bg(if tokens.dark {
                gpui::hsla(0.0, 0.0, 0.0, 0.45)
            } else {
                gpui::hsla(220.0 / 360.0, 0.2, 0.2, 0.18)
            })
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| {
                this.gallery_open = false;
                cx.notify();
            }))
            .child(dialog)
            .into_any_element()
    }
}
