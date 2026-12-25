use std::time::Duration;

use gpui::{px, size, AnyWindowHandle, App, Bounds, Context, Pixels, Point};

use super::tabs::Windows;
use super::Workspace;
use crate::io;

/// Height of the band at the top of a window where a moving window joins its tabs: the title bar and as much again
/// below it. A band only as tall as the tabs asked for a precise drop, and the strip of a maximized window sits on the
/// screen edge, where Windows snaps the moving window instead.
const STRIP: f32 = 88.0;

/// How often the mouse button is checked while the system moves a window.
const POLL: Duration = Duration::from_millis(40);

/// How many polls in a row the pointer rests over a tab strip before the moving window joins it, as in browsers: long
/// enough that sweeping across a strip on the way elsewhere does not join it.
const DWELL: u32 = 3;

/// Follows the system move of `handle` and joins it to the window whose tab strip the pointer rests on, without
/// waiting for the button to come up; a release over a strip joins at once.
///
/// While the window moves, the window that would receive its tabs highlights its tab strip. `grab` is where the pointer
/// holds the moving window, from its top-left corner, so the pointer is found from the window's position alone, in the
/// same units as every window's bounds.
pub(crate) fn watch(handle: AnyWindowHandle, grab: Point<Pixels>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let mut resting: Option<(AnyWindowHandle, u32)> = None;
        loop {
            cx.background_executor().timer(POLL).await;
            if !super::window_move::button_down() {
                break;
            }
            let joined = cx.update(|cx| {
                let target = target_under(handle, grab, cx).map(|(h, _)| h);
                hint(target, cx);
                resting = match (target, resting) {
                    (Some(h), Some((was, polls))) if h == was => Some((h, polls + 1)),
                    (Some(h), _) => Some((h, 1)),
                    (None, _) => None,
                };
                if resting.is_some_and(|(_, polls)| polls >= DWELL) {
                    hint(None, cx);
                    return join(handle, grab, cx);
                }
                false
            });
            if joined {
                return;
            }
        }
        cx.update(|cx| {
            hint(None, cx);
            join(handle, grab, cx)
        });
    })
    .detach();
}

/// Turns the drop highlight on for the window `target` and off for every other.
fn hint(target: Option<AnyWindowHandle>, cx: &mut App) {
    let list = cx
        .try_global::<Windows>()
        .map(|w| w.0.clone())
        .unwrap_or_default();
    for (h, ws) in list {
        let Some(ws) = ws.upgrade() else { continue };
        let on = target == Some(h);
        ws.update(cx, |w, cx| {
            if w.merge_hint != on {
                w.merge_hint = on;
                cx.notify();
            }
        });
    }
}

/// The other window whose tab strip holds the pointer of the moving window `handle`.
fn target_under(
    handle: AnyWindowHandle,
    grab: Point<Pixels>,
    cx: &mut App,
) -> Option<(AnyWindowHandle, gpui::Entity<Workspace>)> {
    let origin = handle.update(cx, |_, w, _| w.bounds().origin).ok()?;
    let pointer = origin + grab;
    let list = cx
        .try_global::<Windows>()
        .map(|w| w.0.clone())
        .unwrap_or_default();
    list.into_iter().find_map(|(h, ws)| {
        let target = ws.upgrade().filter(|_| h != handle)?;
        let over = h
            .update(cx, |_, w, _| {
                let bounds = w.bounds();
                Bounds::new(bounds.origin, size(bounds.size.width, px(STRIP))).contains(&pointer)
            })
            .unwrap_or(false);
        over.then_some((h, target))
    })
}

/// Moves every tab of `handle` into the window whose tab strip holds the pointer, at the slot under it, then closes
/// `handle`. Returns whether it joined.
fn join(handle: AnyWindowHandle, grab: Point<Pixels>, cx: &mut App) -> bool {
    let Some((h, target)) = target_under(handle, grab, cx) else {
        return false;
    };
    let pointer = handle
        .update(cx, |_, w, _| w.bounds().origin)
        .ok()
        .map(|origin| origin + grab);
    let x = pointer.and_then(|pointer| {
        h.update(cx, |_, w, _| f32::from(pointer.x - w.bounds().origin.x))
            .ok()
    });
    let list = cx
        .try_global::<Windows>()
        .map(|w| w.0.clone())
        .unwrap_or_default();
    let Some(source) = list
        .iter()
        .find(|(w, _)| *w == handle)
        .and_then(|(_, ws)| ws.upgrade())
    else {
        return false;
    };
    let docs = source.update(cx, |w, cx| w.hand_over(cx));
    target.update(cx, |workspace, cx| workspace.adopt_at(docs, x, cx));
    // Either window may have closed meanwhile, which leaves nothing to remove or bring forward.
    handle.update(cx, |_, w, _| w.remove_window()).ok();
    h.update(cx, |_, w, _| w.activate_window()).ok();
    true
}

impl Workspace {
    /// Takes the documents of a window that joins this one, placing them at the slot under window x `x`, or after the
    /// last tab when it is unknown.
    fn adopt_at(
        &mut self,
        docs: Vec<crate::doc::Document>,
        x: Option<f32>,
        cx: &mut Context<Self>,
    ) {
        let slot = x.map(|x| super::tabs::drop_slot(&self.tab_edges.borrow(), x));
        let me = cx.entity_id();
        // A window holding only a start screen brings a start screen tab.
        if docs.is_empty() {
            self.new_home(cx);
            let (Some(slot), Some(id)) = (slot, self.home) else {
                return;
            };
            let drag = super::tabs::TabDrag {
                from: me,
                tab: super::tabs::Tab::Home(id),
            };
            let Some(from) = self.strip().iter().position(|t| *t == drag.tab) else {
                return;
            };
            self.tab_drop_on(&drag, super::tabs::drop_index(from, slot), cx);
            return;
        }
        for (k, doc) in docs.into_iter().enumerate() {
            self.adopt(doc, cx);
            let (Some(slot), Some(id)) = (slot, self.doc().map(|d| d.id)) else {
                continue;
            };
            let drag = super::tabs::TabDrag {
                from: me,
                tab: super::tabs::Tab::Doc(id),
            };
            self.tab_drop_on(&drag, slot + k, cx);
        }
    }

    /// Gives up every open document, for a window that is about to close into another.
    fn hand_over(&mut self, cx: &mut Context<Self>) -> Vec<crate::doc::Document> {
        let docs = std::mem::take(&mut self.docs);
        for doc in &docs {
            io::clear_autosave(doc.id);
        }
        self.active = None;
        cx.notify();
        docs
    }
}
