use super::*;
use crate::theme::tokens::space;
use cardinal_i18n::tr;

use cardinal_core::extra::{code_numbers, is_code, set_code_numbers};
use cardinal_core::Element;
use gpui::{AnyElement, ClipboardItem, Context, IntoElement};

use crate::theme::Tokens;
use crate::workspace::{Tone, Workspace};

impl Workspace {
    /// The file name and language of a code block, whether it numbers its lines, and a button copying its code;
    /// empty for anything that is not a code block.
    pub(super) fn section_code(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !is_code(&element.extra) {
            return Vec::new();
        }
        let id = element.id;
        let code = element.text.clone();
        let me = cx.entity().downgrade();
        let numbers = ui::field_toggle(
            tokens,
            "code-numbers",
            tr!("inspector.code_numbers"),
            code_numbers(&element.extra),
            true,
            move |on, _, cx| {
                let on = *on;
                if let Some(this) = me.upgrade() {
                    this.update(cx, |this, cx| {
                        this.edit_doc(tr!("inspector.edit_code"), cx, |diagram| {
                            if let Some(block) = diagram.get_mut(id) {
                                set_code_numbers(&mut block.extra, on);
                            }
                        });
                    });
                }
            },
        );
        let copy = ui::button(
            tokens,
            "code-copy",
            tr!("inspector.code_copy"),
            ui::Kind::Quiet,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
            this.say(
                crate::workspace::said!(tr!("inspector.code_copied")),
                Tone::Ok,
            );
            cx.notify();
        }))
        .into_any_element();
        vec![
            row(
                tokens,
                tr!("inspector.code_file"),
                self.input(Key::CodeFile, tr!("inspector.code_file")),
            ),
            row(
                tokens,
                tr!("inspector.code_language"),
                self.input(Key::CodeLang, tr!("inspector.code_language")),
            ),
            numbers,
            div().pt(px(space::RELATED)).child(copy).into_any_element(),
        ]
    }
}
