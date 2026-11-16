use std::time::Duration;

use gpui::{px, size, AnyWindowHandle, App, Bounds, Context, Pixels, Point};

use super::tabs::Windows;
use super::Workspace;
use crate::io;

/// Height of the band at the top of a window where a dropped window joins its tabs.
const STRIP: f32 = 44.0;

/// How often the mouse button is checked while the system moves a window.
const POLL: Duration = Duration::from_millis(40);

/// Waits until the system move of `handle` ends, then joins it to the window whose tab strip is under the pointer.
///
/// While the window moves, the window that would receive its tabs highlights its tab strip. `grab` is where the pointer
/// holds the moving window, from its top-left corner, so the pointer is found from the window's position alone, in the
/// same units as every window's bounds.
pub(crate) fn watch(handle: AnyWindowHandle, grab: Point<Pixels>, cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(POLL).await;
            if !super::window_move::button_down() {
                break;
            }
            cx.update(|cx| {
                let target = target_under(handle, grab, cx).map(|(h, _)| h);
                hint(target, cx);
            });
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

/// Moves every tab of `handle` into the window whose tab strip holds the pointer, then closes `handle`.
fn join(handle: AnyWindowHandle, grab: Point<Pixels>, cx: &mut App) {
    let Some((h, target)) = target_under(handle, grab, cx) else {
        return;
    };
    let list = cx
        .try_global::<Windows>()
        .map(|w| w.0.clone())
        .unwrap_or_default();
    let Some(source) = list
        .iter()
        .find(|(w, _)| *w == handle)
        .and_then(|(_, ws)| ws.upgrade())
    else {
        return;
    };
    let docs = source.update(cx, |w, cx| w.hand_over(cx));
    target.update(cx, |workspace, cx| {
        for doc in docs {
            workspace.adopt(doc, cx);
        }
    });
    // Either window may have closed meanwhile, which leaves nothing to remove or bring forward.
    handle.update(cx, |_, w, _| w.remove_window()).ok();
    h.update(cx, |_, w, _| w.activate_window()).ok();
}

impl Workspace {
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
