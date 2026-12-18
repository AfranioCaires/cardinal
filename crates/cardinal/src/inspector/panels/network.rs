use super::*;
use crate::theme::tokens::space;
use cardinal_i18n::tr;

use cardinal_core::extra::CIDR;
use cardinal_core::network::{address_problem, parse_cidr, AddressProblem};
use cardinal_core::shapes::Glyph;
use cardinal_core::{Color, Diagram, Element};
use gpui::{AnyElement, Context, IntoElement};

use crate::theme::Tokens;
use crate::workspace::Workspace;

/// Kinds of cable, in picker order: copper is plain, fiber orange and wireless dashed.
const CABLES: [&str; 3] = ["copper", "fiber", "wireless"];
/// Color fiber cables are drawn in.
const FIBER: Color = Color(0xb2, 0x6a, 0x00, 255);
/// Speeds offered as one-click labels for a cable.
const SPEEDS: [&str; 4] = ["100 Mb", "1 Gb", "10 Gb", "40 Gb"];

/// Which of [`CABLES`] line `element` is drawn as.
fn cable_of(element: &Element) -> usize {
    let dashed = element.line().is_some_and(|l| l.dashed);
    let fiber = element.style.border == Some(FIBER);
    [[0, 1][fiber as usize], 2][dashed as usize]
}

impl Workspace {
    /// The IP box of a network device or the address block box of a zone, with a warning under it when the
    /// address cannot be read or a device's falls outside its zone; empty for anything else.
    pub(super) fn section_address(
        &self,
        tokens: &Tokens,
        diagram: &Diagram,
        element: &Element,
    ) -> Vec<AnyElement> {
        let mut out = Vec::new();
        match element.glyph() {
            Some(Glyph::Device(_)) => {
                out.push(row(
                    tokens,
                    tr!("inspector.ip"),
                    self.mono_input(Key::Ip, tr!("inspector.ip")),
                ));
                let warning = address_problem(diagram, element).map(|p| match p {
                    AddressProblem::Unreadable => tr!("inspector.ip_unreadable"),
                    AddressProblem::OutsideZone => tr!("inspector.ip_outside"),
                });
                out.extend(
                    warning.map(|w| muted(tokens, w).pb(px(space::LABEL)).into_any_element()),
                );
            }
            Some(Glyph::Zone) => {
                out.push(row(
                    tokens,
                    tr!("inspector.cidr"),
                    self.mono_input(Key::Cidr, tr!("inspector.cidr")),
                ));
                let cidr = element.extra.get(CIDR).map_or("", |c| c.trim());
                if !cidr.is_empty() && parse_cidr(cidr).is_none() {
                    out.push(
                        muted(tokens, tr!("inspector.cidr_unreadable"))
                            .pb(px(space::LABEL))
                            .into_any_element(),
                    );
                }
            }
            _ => {}
        }
        out
    }

    /// The kind, speed and port labels of a cable in a network diagram.
    pub(super) fn section_cable(
        &self,
        tokens: &Tokens,
        element: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ent = cx.entity().downgrade();
        let names = [
            tr!("inspector.cable_copper"),
            tr!("inspector.cable_fiber"),
            tr!("inspector.cable_wireless"),
        ];
        let kind = ui::segmented(
            tokens,
            "cable-kind",
            &names,
            cable_of(element),
            move |i, _, cx| {
                if let Some(ent) = ent.upgrade() {
                    ent.update(cx, |this, cx| {
                        this.edit_one(tr!("inspector.cable"), cx, |diagram, id| {
                            let Some(element) = diagram.get_mut(id) else {
                                return;
                            };
                            element.style.border = [None, Some(FIBER), None][i];
                            if let Some(line) = element.line_mut() {
                                line.dashed = CABLES[i] == "wireless";
                            }
                        })
                    });
                }
            },
        );
        let ent = cx.entity().downgrade();
        let speed = ui::segmented(
            tokens,
            "cable-speed",
            &SPEEDS,
            SPEEDS
                .iter()
                .position(|s| *s == element.text)
                .unwrap_or(usize::MAX),
            move |i, _, cx| {
                if let Some(ent) = ent.upgrade() {
                    ent.update(cx, |this, cx| {
                        this.edit_one(tr!("inspector.cable_speed"), cx, |diagram, id| {
                            if let Some(element) = diagram.get_mut(id) {
                                element.set_text(SPEEDS[i].to_string());
                            }
                        })
                    });
                }
            },
        );
        vec![
            ui::section_label(tokens, tr!("inspector.cable")).into_any_element(),
            row(tokens, tr!("inspector.cable_kind"), kind),
            row(tokens, tr!("inspector.cable_speed"), speed),
            row(
                tokens,
                tr!("inspector.port_a"),
                self.mono_input(Key::EndA, tr!("inspector.port_a")),
            ),
            row(
                tokens,
                tr!("inspector.port_b"),
                self.mono_input(Key::EndB, tr!("inspector.port_b")),
            ),
        ]
    }
}
