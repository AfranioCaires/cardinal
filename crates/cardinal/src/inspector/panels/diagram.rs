//! Inspector content when nothing is selected, and the alignment tools shown for a multi-selection.

use super::*;
use cardinal_i18n::tr;

use cardinal_core::DiagramKind;
use gpui::{div, px, AnyElement, Context, IntoElement, ParentElement, SharedString, Styled};

use crate::doc::Document;
use crate::render::notation::Notation;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui::{self, Kind};
use crate::workspace::Workspace;

impl Workspace {
    /// Align and distribute buttons for `picked` selected shapes. Distribution is disabled below three shapes (see [`crate::canvas::guides::Arrange::needs`]).
    pub(super) fn arrange_buttons(
        &self,
        t: &Tokens,
        picked: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use crate::canvas::guides::Arrange;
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
                t,
                SharedString::from(format!("arrange-{a:?}")),
                label.to_string(),
                Kind::Quiet,
            )
            .flex_1()
            .when(picked < a.needs(), |b| b.opacity(0.45))
            .on_click(cx.listener(move |this, _, _, cx| this.arrange(a, cx)))
        };
        let mut col = div().flex().flex_col().gap(px(6.0)).pt(px(14.0));
        for (title, items) in groups {
            if !title.is_empty() {
                col = col.child(muted(t, title));
            }
            let mut r = div().flex().gap(px(6.0));
            for (a, label) in items {
                r = r.child(btn(a, label, cx));
            }
            col = col.child(r);
        }
        col.child(
            div()
                .pt(px(8.0))
                .child(muted(t, tr!("inspector.distribute"))),
        )
        .child(
            div()
                .flex()
                .gap(px(6.0))
                .child(btn(Arrange::SpreadX, tr!("inspector.horizontal"), cx))
                .child(btn(Arrange::SpreadY, tr!("inspector.vertical"), cx)),
        )
        .into_any_element()
    }

    /// Properties of the diagram itself: name, author, notation when more than one fits the kind, SQL generation options for logical models, notes, the legacy origin of an imported file, and a count of shapes by kind.
    pub(super) fn panel_diagram(
        &self,
        t: &Tokens,
        doc: &Document,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let d = &doc.diagram;
        let mut out = vec![
            row(t, tr!("inspector.diagram_name"), self.input(Key::Name)),
            row(t, tr!("inspector.authorship"), self.input(Key::Author)),
        ];
        let options = Notation::for_kind(d.kind);
        if options.len() > 1 {
            let current = Notation::of(d);
            let labels: Vec<&str> = options.iter().map(|n| n.label()).collect();
            let sel = options.iter().position(|n| *n == current).unwrap_or(0);
            let ent = cx.entity().downgrade();
            out.push(row(
                t,
                tr!("inspector.notation"),
                ui::segmented(t, "notation", &labels, sel, move |i, _, cx| {
                    let n = options[i];
                    let _ = ent.update(cx, |this, cx| {
                        this.edit_doc(tr!("inspector.edit.notation"), cx, |d| n.set(d))
                    });
                }),
            ));
        }
        let ent = cx.entity().downgrade();
        let labels = [
            tr!("inspector.stroke_precise"),
            tr!("inspector.sketch.sloppy_architect"),
            tr!("inspector.sketch.sloppy_artist"),
            tr!("inspector.sketch.sloppy_cartoonist"),
        ];
        let always_hand = d.kind == DiagramKind::Excalidraw;
        out.extend((!always_hand).then(|| {
            row(
                t,
                tr!("inspector.stroke_style"),
                ui::segmented(
                    t,
                    "sketch",
                    &labels,
                    cardinal_core::extra::sketch_level(&d.extra).map_or(0, |l| l as usize + 1),
                    move |i, _, cx| {
                        let level = i.checked_sub(1).map(|l| l as u8);
                        let _ = ent.update(cx, |this, cx| this.set_sketch(level, cx));
                    },
                ),
            )
        }));
        out.extend(self.section_tree_direction(t, d, cx));
        out.extend(self.section_dfd_notation(t, d, cx));
        if d.kind == DiagramKind::Logical {
            out.push(ui::section_label(t, tr!("inspector.sql_generation")).into_any_element());
            out.push(row(
                t,
                tr!("inspector.command_separator"),
                self.mono_input(Key::SqlSep),
            ));
            out.push(row(
                t,
                tr!("inspector.name_prefix"),
                self.mono_input(Key::SqlPrefix),
            ));
        }
        out.push(row(t, tr!("inspector.notes"), self.area(Area::Notes)));
        if let Some(l) = &doc.legacy {
            out.push(ui::section_label(t, tr!("inspector.origin")).into_any_element());
            out.push(muted(t, tr!("inspector.imported_from", label = l.label)).into_any_element());
            for w in l.warnings.iter().take(8) {
                out.push(
                    div()
                        .pt(px(6.0))
                        .text_size(px(12.0))
                        .text_color(t.warning)
                        .child(SharedString::from(w.clone()))
                        .into_any_element(),
                );
            }
        }
        out.push(ui::section_label(t, tr!("inspector.content")).into_any_element());
        for (label, n) in count_summary(d) {
            out.push(
                div()
                    .h(px(24.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(12.5))
                    .child(SharedString::from(label))
                    .child(
                        div()
                            .font_family(MONO_FONT)
                            .text_color(t.text_muted)
                            .child(SharedString::from(n.to_string())),
                    )
                    .into_any_element(),
            );
        }
        out
    }
}
