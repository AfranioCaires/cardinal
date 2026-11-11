use super::*;
use cardinal_i18n::tr;

use cardinal_core::{Bends, Line, LinePath};
use gpui::{AnyElement, Context, IntoElement};

use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

const PATHS: [LinePath; 2] = [LinePath::Straight, LinePath::Orthogonal];
const BENDS: [Bends; 3] = [Bends::Sharp, Bends::Rounded, Bends::Curved];

impl Workspace {
    /// How the line runs: straight or orthogonal, how it turns at its bends, and whether it hops over crossings.
    pub(super) fn section_connector(
        &self,
        t: &Tokens,
        l: &Line,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ent = cx.entity().downgrade();
        let path_ent = ent.clone();
        let jumps = l.jumps;
        vec![
            row(
                t,
                tr!("inspector.line_path"),
                ui::segmented(
                    t,
                    "ln-path",
                    &[
                        tr!("inspector.path_straight"),
                        tr!("inspector.path_orthogonal"),
                    ],
                    PATHS.iter().position(|p| *p == l.path).unwrap_or(0),
                    move |i, _, cx| {
                        let _ = path_ent.update(cx, |this, cx| {
                            this.edit_one(tr!("inspector.line_path"), cx, |d, id| {
                                if let Some(l) = d.get_mut(id).and_then(|e| e.line_mut()) {
                                    l.path = PATHS[i];
                                }
                            })
                        });
                    },
                ),
            ),
            row(
                t,
                tr!("inspector.line_bends"),
                ui::segmented(
                    t,
                    "ln-bends",
                    &[
                        tr!("inspector.bends_sharp"),
                        tr!("inspector.bends_rounded"),
                        tr!("inspector.bends_curved"),
                    ],
                    BENDS.iter().position(|b| *b == l.bends).unwrap_or(0),
                    move |i, _, cx| {
                        let _ = ent.update(cx, |this, cx| {
                            this.edit_one(tr!("inspector.line_bends"), cx, |d, id| {
                                if let Some(l) = d.get_mut(id).and_then(|e| e.line_mut()) {
                                    l.bends = BENDS[i];
                                }
                            })
                        });
                    },
                ),
            ),
            ui::toggle(
                t,
                "ln-jumps",
                tr!("inspector.line_jumps"),
                jumps,
                true,
                cx.listener(move |this, _, _, cx| {
                    this.edit_one(tr!("inspector.line_jumps"), cx, |d, id| {
                        if let Some(l) = d.get_mut(id).and_then(|e| e.line_mut()) {
                            l.jumps = !jumps;
                        }
                    })
                }),
            ),
            muted(t, tr!("inspector.bend_hint"))
                .pt(px(4.0))
                .pb(px(6.0))
                .into_any_element(),
        ]
    }
}
