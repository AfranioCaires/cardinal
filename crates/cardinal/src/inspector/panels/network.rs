use super::*;
use cardinal_i18n::tr;

use cardinal_core::extra::CIDR;
use cardinal_core::network::{address_problem, parse_cidr, AddressProblem};
use cardinal_core::shapes::{self, Glyph};
use cardinal_core::{Color, Diagram, Element, ElementKind};
use gpui::{AnyElement, Context, IntoElement};

use crate::theme::Tokens;
use crate::workspace::Workspace;

/// Kinds of cable, in picker order: copper is plain, fiber orange and wireless dashed.
const CABLES: [&str; 3] = ["copper", "fiber", "wireless"];
/// Color fiber cables are drawn in.
const FIBER: Color = Color(0xe8, 0x89, 0x0c, 255);
/// Speeds offered as one-click labels for a cable.
const SPEEDS: [&str; 4] = ["100 Mb", "1 Gb", "10 Gb", "40 Gb"];

/// The glyph of `e` when it is a registered shape.
fn glyph_of(e: &Element) -> Option<Glyph> {
    match &e.kind {
        ElementKind::Shape { shape } => Some(shapes::glyph(shape)),
        _ => None,
    }
}

/// Which of [`CABLES`] line `e` is drawn as.
fn cable_of(e: &Element) -> usize {
    let dashed = e.line().is_some_and(|l| l.dashed);
    let fiber = e.style.border == Some(FIBER);
    [[0, 1][fiber as usize], 2][dashed as usize]
}

impl Workspace {
    /// The IP box of a network device or the address block box of a zone, with a warning under it when the
    /// address cannot be read or a device's falls outside its zone; empty for anything else.
    pub(super) fn section_address(&self, t: &Tokens, d: &Diagram, e: &Element) -> Vec<AnyElement> {
        let mut out = Vec::new();
        match glyph_of(e) {
            Some(Glyph::Device(_)) => {
                out.push(row(t, tr!("inspector.ip"), self.mono_input(Key::Ip)));
                let warning = address_problem(d, e).map(|p| match p {
                    AddressProblem::Unreadable => tr!("inspector.ip_unreadable"),
                    AddressProblem::OutsideZone => tr!("inspector.ip_outside"),
                });
                out.extend(warning.map(|w| muted(t, w).pb(px(6.0)).into_any_element()));
            }
            Some(Glyph::Zone) => {
                out.push(row(t, tr!("inspector.cidr"), self.mono_input(Key::Cidr)));
                let cidr = e.extra.get(CIDR).map_or("", |c| c.trim());
                if !cidr.is_empty() && parse_cidr(cidr).is_none() {
                    out.push(
                        muted(t, tr!("inspector.cidr_unreadable"))
                            .pb(px(6.0))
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
        t: &Tokens,
        e: &Element,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ent = cx.entity().downgrade();
        let names = [
            tr!("inspector.cable_copper"),
            tr!("inspector.cable_fiber"),
            tr!("inspector.cable_wireless"),
        ];
        let kind = ui::segmented(t, "cable-kind", &names, cable_of(e), move |i, _, cx| {
            let _ = ent.update(cx, |this, cx| {
                this.edit_one(tr!("inspector.cable"), cx, |d, id| {
                    let Some(e) = d.get_mut(id) else { return };
                    e.style.border = [None, Some(FIBER), None][i];
                    if let Some(l) = e.line_mut() {
                        l.dashed = CABLES[i] == "wireless";
                    }
                })
            });
        });
        let ent = cx.entity().downgrade();
        let speed = ui::segmented(
            t,
            "cable-speed",
            &SPEEDS,
            SPEEDS
                .iter()
                .position(|s| *s == e.text)
                .unwrap_or(usize::MAX),
            move |i, _, cx| {
                let _ = ent.update(cx, |this, cx| {
                    this.edit_one(tr!("inspector.cable_speed"), cx, |d, id| {
                        if let Some(e) = d.get_mut(id) {
                            e.set_text(SPEEDS[i].to_string());
                        }
                    })
                });
            },
        );
        vec![
            ui::section_label(t, tr!("inspector.cable")).into_any_element(),
            row(t, tr!("inspector.cable_kind"), kind),
            row(t, tr!("inspector.cable_speed"), speed),
            row(t, tr!("inspector.port_a"), self.mono_input(Key::EndA)),
            row(t, tr!("inspector.port_b"), self.mono_input(Key::EndB)),
        ]
    }
}
