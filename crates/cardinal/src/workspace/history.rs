use cardinal_core::project::ModelId;
use gpui::Context;

use super::Workspace;

/// How many places Back remembers.
const DEPTH: usize = 50;

/// What the window shows: a start screen (its tab's id, or none for the start screen that fills the window), or a
/// document's model, paper or presentation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    doc: Option<u64>,
    item: Option<ModelId>,
}

/// The places visited before and after the current one, for the mouse's Back and Forward buttons.
#[derive(Default)]
pub(crate) struct History {
    back: Vec<Place>,
    forward: Vec<Place>,
    current: Option<Place>,
}

impl History {
    /// Notes that the window now shows `place`; a new place clears the way forward, as in browsers.
    fn arrive(&mut self, place: Place) {
        let Some(previous) = self.current.replace(place.clone()) else {
            return;
        };
        if previous == place {
            return;
        }
        self.back.push(previous);
        if self.back.len() > DEPTH {
            self.back.remove(0);
        }
        self.forward.clear();
    }

    /// Moves one place back (`forward` false) or forward, returning where to go.
    fn step(&mut self, forward: bool) -> Option<Place> {
        let (from, to) = if forward {
            (&mut self.forward, &mut self.back)
        } else {
            (&mut self.back, &mut self.forward)
        };
        let target = from.pop()?;
        if let Some(current) = self.current.replace(target.clone()) {
            to.push(current);
        }
        Some(target)
    }

    /// Forgets the places of a document that left the window.
    fn forget(&mut self, doc: u64) {
        let kept = |place: &Place| place.doc != Some(doc);
        self.back.retain(kept);
        self.forward.retain(kept);
    }
}

impl Workspace {
    /// What the window shows now.
    fn place(&self) -> Place {
        let Some(doc) = self.doc().filter(|_| !self.home_tab()) else {
            return Place {
                doc: self.home,
                item: None,
            };
        };
        let item = doc
            .active_paper
            .clone()
            .or_else(|| doc.active_presentation.clone())
            .unwrap_or_else(|| doc.active_model.clone());
        Place {
            doc: Some(doc.id),
            item: Some(item),
        }
    }

    /// Records the place on screen; called on every render, so every way of switching (tabs, the project panel,
    /// links, the palette) lands in the history without each one telling it.
    pub(crate) fn track_place(&mut self) {
        let place = self.place();
        let open = |id: u64| {
            self.docs.iter().any(|d| d.id == id) || self.homes.iter().any(|(h, _)| *h == id)
        };
        let closed: Vec<u64> = self
            .history
            .back
            .iter()
            .chain(&self.history.forward)
            .filter_map(|p| p.doc)
            .filter(|id| !open(*id))
            .collect();
        for id in closed {
            self.history.forget(id);
        }
        self.history.arrive(place);
    }

    /// The mouse's Back button: first back from a followed link inside a paper, else to the previous place.
    pub(crate) fn go_back(&mut self, cx: &mut Context<Self>) {
        if self.paper_is_open() && self.paper.back.is_some() {
            self.paper_go_back(cx);
            return;
        }
        self.go_through_history(false, cx);
    }

    /// The mouse's Forward button.
    pub(crate) fn go_forward(&mut self, cx: &mut Context<Self>) {
        self.go_through_history(true, cx);
    }

    fn go_through_history(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(place) = self.history.step(forward) else {
            return;
        };
        let Some(doc) = place.doc else {
            self.show_home(cx);
            return;
        };
        if self.homes.iter().any(|(id, _)| *id == doc) {
            self.open_home(doc, cx);
            return;
        }
        let Some(i) = self.docs.iter().position(|d| d.id == doc) else {
            return;
        };
        if self.active != Some(i) || self.home_tab() {
            self.activate(Some(i), cx);
        }
        if let Some(item) = place
            .item
            .filter(|item| self.place().item.as_ref() != Some(item))
        {
            self.switch_model(&item, cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{History, Place};
    use cardinal_core::project::ModelId;

    fn place(doc: u64, item: &str) -> Place {
        Place {
            doc: Some(doc),
            item: Some(ModelId(item.into())),
        }
    }

    #[test]
    fn back_and_forward_retrace_the_places_visited_and_a_new_place_clears_forward() {
        let mut history = History::default();
        history.arrive(place(1, "a"));
        history.arrive(place(1, "b"));
        history.arrive(place(2, "c"));
        assert_eq!(history.step(false), Some(place(1, "b")));
        assert_eq!(history.step(false), Some(place(1, "a")));
        assert_eq!(history.step(false), None);
        assert_eq!(history.step(true), Some(place(1, "b")));
        history.arrive(place(3, "d"));
        assert_eq!(history.step(true), None);
        assert_eq!(history.step(false), Some(place(1, "b")));
    }

    #[test]
    fn a_closed_document_leaves_the_history() {
        let mut history = History::default();
        history.arrive(place(1, "a"));
        history.arrive(place(2, "b"));
        history.forget(1);
        assert_eq!(history.step(false), None);
    }
}

#[cfg(test)]
mod window_tests {
    use crate::doc::Document;
    use crate::shell::modal::tests::{settle, window};
    use cardinal_core::{Diagram, DiagramKind};
    use gpui::{MouseButton, NavigationDirection, TestAppContext, VisualTestContext};

    fn press(cx: &mut VisualTestContext, direction: NavigationDirection) {
        let at = gpui::point(gpui::px(600.0), gpui::px(400.0));
        cx.simulate_mouse_down(
            at,
            MouseButton::Navigate(direction),
            gpui::Modifiers::none(),
        );
        cx.simulate_mouse_up(
            at,
            MouseButton::Navigate(direction),
            gpui::Modifiers::none(),
        );
        settle(cx);
    }

    #[gpui::test]
    fn the_mouse_side_buttons_go_back_and_forward_between_the_tabs_visited(
        cx: &mut TestAppContext,
    ) {
        let (cx, workspace) = window(cx);
        for name in ["First", "Second"] {
            cx.update(|_, cx| {
                workspace.update(cx, |this, cx| {
                    let id = this.new_doc_id();
                    this.add_doc(
                        Document::new(id, Diagram::new(DiagramKind::Flowchart, name)),
                        cx,
                    );
                })
            });
            settle(cx);
        }
        let active = |cx: &mut VisualTestContext| workspace.read_with(cx, |this, _| this.active);
        assert_eq!(active(cx), Some(1));
        press(cx, NavigationDirection::Back);
        assert_eq!(active(cx), Some(0));
        press(cx, NavigationDirection::Forward);
        assert_eq!(active(cx), Some(1));
    }
}
