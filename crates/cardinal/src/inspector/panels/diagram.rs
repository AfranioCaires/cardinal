//! Inspector content when nothing is selected, and the alignment tools shown for a multi-selection.

use super::*;
use crate::theme::tokens::space;
use cardinal_i18n::tr;

use cardinal_core::DiagramKind;
use gpui::{div, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled};

use crate::doc::Document;
use crate::render::notation::Notation;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

impl Workspace {
    /// Align and distribute buttons for `picked` selected shapes. Distribution is disabled below three shapes (see [`cardinal_core::layout::guides::Arrange::needs`]).
    pub(super) fn arrange_buttons(
        &self,
        tokens: &Tokens,
        picked: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use cardinal_core::layout::guides::Arrange;
        let groups: [(&str, [(Arrange, &str); 3]); 2] = [
            (
                tr!("inspector.align"),
                [
                    (Arrange::Left, tr!("inspector.align_left")),
                    (Arrange::CenterX, tr!("inspector.align_center")),
                    (Arrange::Right, tr!("inspector.align_right")),
                ],
            ),
            (
                "",
                [
                    (Arrange::Top, tr!("inspector.align_top")),
                    (Arrange::Middle, tr!("inspector.align_middle")),
                    (Arrange::Bottom, tr!("inspector.align_bottom")),
                ],
            ),
        ];
        let btn = |a: Arrange, label: &str, cx: &mut Context<Self>| {
            ui::button(
                tokens,
                SharedString::from(format!("arrange-{a:?}")),
                label.to_string(),
                Kind::Quiet,
            )
            .flex_1()
            .when(picked < a.needs(), |b| b.opacity(0.45))
            .on_click(cx.listener(move |this, _, _, cx| this.arrange(a, cx)))
        };
        let mut col = div()
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .pt(px(space::ROWS));
        for (title, items) in groups {
            if !title.is_empty() {
                col = col.child(muted(tokens, title));
            }
            let mut row = div().flex().gap(px(space::RELATED));
            for (arrange, label) in items {
                row = row.child(btn(arrange, label, cx));
            }
            col = col.child(row);
        }
        col.child(
            div()
                .pt(px(space::RELATED))
                .child(muted(tokens, tr!("inspector.distribute"))),
        )
        .child(
            div()
                .flex()
                .gap(px(space::RELATED))
                .child(btn(Arrange::SpreadX, tr!("inspector.horizontal"), cx))
                .child(btn(Arrange::SpreadY, tr!("inspector.vertical"), cx)),
        )
        .into_any_element()
    }

    /// Properties of the diagram itself: name, author, notation when more than one fits the kind, SQL generation options for logical models, notes, the legacy origin of an imported file, and a count of shapes by kind.
    pub(super) fn panel_diagram(
        &self,
        tokens: &Tokens,
        doc: &Document,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let diagram = &doc.diagram;
        let mut out = vec![
            row(
                tokens,
                tr!("inspector.diagram_name"),
                self.input(Key::Name, tr!("inspector.diagram_name")),
            ),
            row(
                tokens,
                tr!("inspector.authorship"),
                self.input(Key::Author, tr!("inspector.authorship")),
            ),
        ];
        let options = Notation::for_kind(diagram.kind);
        if options.len() > 1 {
            let current = Notation::of(diagram);
            let labels: Vec<&str> = options.iter().map(|n| n.label()).collect();
            let sel = options.iter().position(|n| *n == current).unwrap_or(0);
            let ent = cx.entity().downgrade();
            out.push(row(
                tokens,
                tr!("inspector.notation"),
                ui::segmented(tokens, "notation", &labels, sel, move |i, _, cx| {
                    let notation = options[i];
                    if let Some(ent) = ent.upgrade() {
                        ent.update(cx, |this, cx| {
                            this.edit_doc(tr!("inspector.edit.notation"), cx, |d| notation.set(d))
                        });
                    }
                }),
            ));
        }
        let ent = cx.entity().downgrade();
        // Clean lines or Excalidraw's hand-drawn look; how rough each stroke is stays a per-element choice.
        let labels = [tr!("inspector.stroke_precise"), "Excalidraw"];
        let always_hand = diagram.kind.spec().whiteboard;
        out.extend((!always_hand).then(|| {
            row(
                tokens,
                tr!("inspector.stroke_style"),
                ui::segmented(
                    tokens,
                    "sketch",
                    &labels,
                    cardinal_core::extra::sketch_level(&diagram.extra).is_some() as usize,
                    move |i, _, cx| {
                        // Excalidraw's own default roughness, "artist".
                        let level = (i == 1).then_some(1);
                        if let Some(ent) = ent.upgrade() {
                            ent.update(cx, |this, cx| this.set_sketch(level, cx));
                        }
                    },
                ),
            )
        }));
        out.extend(self.section_tree_direction(tokens, diagram, cx));
        out.extend(self.section_dfd_notation(tokens, diagram, cx));
        if diagram.kind == DiagramKind::Logical {
            out.push(ui::section_label(tokens, tr!("inspector.sql_generation")).into_any_element());
            out.push(row(
                tokens,
                tr!("inspector.command_separator"),
                self.mono_input(Key::SqlSep, tr!("inspector.command_separator")),
            ));
            out.push(row(
                tokens,
                tr!("inspector.name_prefix"),
                self.mono_input(Key::SqlPrefix, tr!("inspector.name_prefix")),
            ));
        }
        out.push(row(
            tokens,
            tr!("inspector.notes"),
            self.area(Area::Notes, tr!("inspector.notes")),
        ));
        if let Some(import_origin) = &doc.imported {
            out.push(ui::section_label(tokens, tr!("inspector.origin")).into_any_element());
            out.push(muted(tokens, import_origin.label.clone()).into_any_element());
            if let Some(name) = doc.source.as_ref().and_then(|path| path.file_name()) {
                out.push(muted(tokens, name.to_string_lossy().to_string()).into_any_element());
            }
            for w in import_origin.warnings.iter().take(8) {
                out.push(
                    div()
                        .pt(px(space::LABEL))
                        .text_size(ui::text_size(ui::TextRole::Control))
                        .text_color(tokens.warning)
                        .child(SharedString::from(w.clone()))
                        .into_any_element(),
                );
            }
        }
        out.push(ui::section_label(tokens, tr!("inspector.content")).into_any_element());
        for (label, count) in count_summary(diagram) {
            out.push(
                div()
                    .h(px(24.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .child(SharedString::from(label))
                    .child(
                        div()
                            .font_family(MONO_FONT)
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(count.to_string())),
                    )
                    .into_any_element(),
            );
        }
        out
    }
}
