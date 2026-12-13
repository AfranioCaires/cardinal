use std::collections::HashSet;

use cardinal_core::layout::element_rect;
use cardinal_core::project::ModelId;
use cardinal_core::text::fold;
use cardinal_core::{Diagram, Element, ElementId, ElementKind};
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, Context, Entity, IntoElement, ParentElement, SharedString, Styled,
    Subscription, Window,
};
use gpui_component::input::{Escape, Input, InputEvent, InputState, SelectAll};
use gpui_component::live_region::LiveRegion;
use gpui_kit_assets::IconName;

use crate::doc::Document;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// The open find bar: its query, the matches and the one on screen.
pub struct FindState {
    pub input: Entity<InputState>,
    /// Matches of the searched models, the active model's first, each model's in reading order.
    pub hits: Vec<(ModelId, ElementId)>,
    /// Index into `hits` of the match on screen.
    pub at: usize,
    /// Searches every model of the project instead of only the active one.
    pub all_models: bool,
    /// The replacement text.
    pub with: Entity<InputState>,
    /// Shows the replace row under the search.
    pub replacing: bool,
    _subs: [Subscription; 2],
}

/// Whether find and replace look at `element`. Cardinalities are left out because they only repeat `(0,n)` style
/// numbers.
pub(crate) fn searched(element: &Element) -> bool {
    !matches!(element.kind, ElementKind::Cardinality(_))
}

/// The text of `element` a search looks at: its label, plus both end labels for a line.
fn haystack(element: &Element) -> Option<String> {
    searched(element).then(|| match &element.kind {
        ElementKind::Line(line) => {
            format!("{} {} {}", element.text, line.a.label, line.line_end.label)
        }
        _ => element.text.clone(),
    })
}

/// Elements of `diagram` whose text holds every word of `query`, ignoring case and accents, sorted top to bottom and then left to right.
pub fn matches(diagram: &Diagram, query: &str) -> Vec<ElementId> {
    let folded = fold(query);
    let words: Vec<&str> = folded.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<(ElementId, f32, f32)> = diagram
        .elements
        .iter()
        .filter(|e| {
            haystack(e).is_some_and(|h| {
                let text = fold(&h);
                words.iter().all(|w| text.contains(w))
            })
        })
        .map(|e| {
            let rect = element_rect(diagram, e);
            (e.id, rect.y, rect.x)
        })
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)));
    found.into_iter().map(|(id, _, _)| id).collect()
}

/// Matches of `query` in the active model, followed by the other models' when `all` is set.
fn hits(doc: &Document, query: &str, all: bool) -> Vec<(ModelId, ElementId)> {
    let active = doc.active_model.clone();
    let mut v: Vec<(ModelId, ElementId)> = matches(&doc.diagram, query)
        .into_iter()
        .map(|id| (active.clone(), id))
        .collect();
    if !all {
        return v;
    }
    for (model, _, _) in doc.models() {
        if model == active {
            continue;
        }
        let Some(diagram) = doc.model_diagram(&model) else {
            continue;
        };
        v.extend(
            matches(diagram, query)
                .into_iter()
                .map(|id| (model.clone(), id)),
        );
    }
    v
}

impl Workspace {
    /// Opens the find bar, or focuses it and selects the query when it is already open. Does nothing without a document.
    pub fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.doc().is_none() {
            return;
        }
        if let Some(find_state) = &self.find {
            let input = find_state.input.clone();
            input.update(cx, |s, cx| s.focus(window, cx));
            window.dispatch_action(Box::new(SelectAll), cx);
            return;
        }
        self.palette = None;
        self.inspector.cancel_focus();
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr!("canvas.find_placeholder")));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Workspace, _, ev: &InputEvent, _, cx| match ev {
                InputEvent::Change => this.refresh_find(cx),
                InputEvent::PressEnter { shift, .. } => {
                    this.step_find([1, -1][*shift as usize], cx)
                }
                _ => {}
            },
        );
        let with =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr!("canvas.replace_placeholder")));
        let with_sub = cx.subscribe_in(
            &with,
            window,
            |this: &mut Workspace, _, ev: &InputEvent, _, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.replace_one(cx)
                }
            },
        );
        input.update(cx, |s, cx| s.focus(window, cx));
        self.find = Some(FindState {
            input,
            hits: Vec::new(),
            at: 0,
            all_models: false,
            with,
            replacing: false,
            _subs: [sub, with_sub],
        });
        cx.notify();
    }

    /// Closes the find bar and gives the keyboard back to the canvas.
    pub fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find = None;
        self.canvas_focus.focus(window, cx);
        cx.notify();
    }

    /// Searches again for the current query and shows the first match.
    fn refresh_find(&mut self, cx: &mut Context<Self>) {
        self.refresh_find_keeping(0, cx);
    }

    /// Searches again for the current query and shows match `at`, or the last one when there are fewer.
    pub(super) fn refresh_find_keeping(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(find) = &self.find else { return };
        let query = find.input.read(cx).value().to_string();
        let all = find.all_models;
        let found = self
            .doc()
            .map(|doc| hits(doc, &query, all))
            .unwrap_or_default();
        if let Some(find_state) = &mut self.find {
            find_state.at = at.min(found.len().saturating_sub(1));
            find_state.hits = found;
        }
        self.show_hit(cx);
    }

    /// Moves `delta` matches forward, wrapping around at both ends.
    pub(super) fn step_find(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(find_state) = &mut self.find else {
            return;
        };
        let count = find_state.hits.len() as isize;
        if count == 0 {
            return;
        }
        find_state.at = (find_state.at as isize + delta).rem_euclid(count) as usize;
        self.show_hit(cx);
    }

    /// Switches between searching the active model and the whole project.
    fn toggle_find_scope(&mut self, cx: &mut Context<Self>) {
        if let Some(find_state) = &mut self.find {
            find_state.all_models = !find_state.all_models;
        }
        self.refresh_find(cx);
    }

    /// Centers the current match, switching models when it lives in another one, while the keyboard stays in the bar.
    fn show_hit(&mut self, cx: &mut Context<Self>) {
        let hit = self.find.as_ref().and_then(|f| f.hits.get(f.at).cloned());
        let Some((model, id)) = hit else {
            cx.notify();
            return;
        };
        if self.doc().is_some_and(|d| d.active_model != model) {
            self.switch_model(&model, cx);
            self.focus_canvas_pending = false;
            // A model shown for the first time asks to be fitted on the next paint, which would undo the centering below.
            if let Some(doc) = self.doc_mut() {
                doc.needs_fit = false;
            }
        }
        self.reveal(id, cx);
    }

    /// The matches in the active model, which the canvas draws at full strength while it dims the rest. `None` when there are none.
    pub(crate) fn find_set(&self) -> Option<HashSet<ElementId>> {
        let find_state = self.find.as_ref()?;
        let active = &self.doc()?.active_model;
        let set: HashSet<ElementId> = find_state
            .hits
            .iter()
            .filter(|(m, _)| m == active)
            .map(|(_, id)| *id)
            .collect();
        (!set.is_empty()).then_some(set)
    }

    /// The floating find bar at the top of the canvas, or nothing while it is closed.
    pub(crate) fn render_find(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let find_state = self.find.as_ref()?;
        let typed = !find_state.input.read(cx).value().trim().is_empty();
        let count: SharedString = match find_state.hits.len() {
            0 => tr!("canvas.find_none").into(),
            n => tr!("canvas.find_count", at = find_state.at + 1, n = n).into(),
        };
        let many = self.doc().is_some_and(|d| d.models().len() > 1);
        let tool = |name: &str, icon: IconName, active: bool, tip: &'static str| {
            ui::icon_button(
                tokens,
                SharedString::from(format!("find-{name}")),
                icon,
                active,
            )
            .size(px(26.0))
            .tooltip(tip)
        };
        let replace_row = self.render_replace_row(tokens, cx);
        let row = div()
            .h(px(40.0))
            .pl(px(10.0))
            .pr(px(4.0))
            .flex()
            .items_center()
            .gap(px(4.0));
        let bar = div()
            .id("find-bar")
            .occlude()
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                cx.stop_propagation();
                this.close_find(window, cx);
            }))
            .w(px(460.0))
            .max_w_full()
            .flex()
            .flex_col()
            .bg(tokens.raised)
            .border_1()
            .border_color(tokens.hairline_strong)
            .rounded(px(8.0))
            .shadow(vec![gpui::BoxShadow {
                color: tokens.shadow,
                offset: gpui::point(px(0.0), px(2.0)),
                blur_radius: px(6.0),
                spread_radius: px(0.0),
                inset: false,
            }]);
        let row = row
            .child(ui::icon_sized(
                IconName::Search,
                tokens.text_muted,
                ui::IconSize::Inline,
            ))
            .child(
                div().flex_1().min_w(px(0.0)).child(
                    Input::new(&find_state.input)
                        .appearance(false)
                        .aria_label(tr!("canvas.find_placeholder")),
                ),
            )
            .when(typed, |d| {
                d.child(
                    LiveRegion::new("find-count", count)
                        .px(px(4.0))
                        .text_size(px(12.0))
                        .text_color(tokens.text_muted)
                        .whitespace_nowrap(),
                )
            })
            .when(many, |d| {
                d.child(
                    tool(
                        "scope",
                        IconName::Files,
                        find_state.all_models,
                        tr!("canvas.find_all_models"),
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_find_scope(cx))),
                )
            })
            .child(
                tool("prev", IconName::ChevronUp, false, tr!("canvas.find_prev"))
                    .on_click(cx.listener(|this, _, _, cx| this.step_find(-1, cx))),
            )
            .child(
                tool(
                    "next",
                    IconName::ChevronDown,
                    false,
                    tr!("canvas.find_next"),
                )
                .on_click(cx.listener(|this, _, _, cx| this.step_find(1, cx))),
            )
            .child(
                tool(
                    "replace",
                    IconName::Replace,
                    find_state.replacing,
                    tr!("canvas.replace_toggle"),
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_replace(cx))),
            )
            .child(
                tool("close", IconName::X, false, tr!("canvas.close_tip"))
                    .on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx))),
            );
        let bar = bar.child(row).children(replace_row);
        Some(
            div()
                .absolute()
                .top(px(12.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(bar),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::{DiagramKind, Rect};

    fn diagram(texts: &[(&str, f32, f32)]) -> Diagram {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "test");
        for (text, x, y) in texts {
            diagram.add(ElementKind::Entity, Rect::new(*x, *y, 100.0, 40.0), *text);
        }
        diagram
    }

    fn texts(diagram: &Diagram, query: &str) -> Vec<String> {
        matches(diagram, query)
            .into_iter()
            .map(|id| diagram.get(id).unwrap().text.clone())
            .collect()
    }

    #[test]
    fn matching_ignores_case_and_accents_and_needs_every_word() {
        let diagram = diagram(&[
            ("Order Item", 0.0, 0.0),
            ("Ação", 0.0, 100.0),
            ("Order", 0.0, 200.0),
        ]);
        assert_eq!(texts(&diagram, "item order"), ["Order Item"]);
        assert_eq!(texts(&diagram, "ACAO"), ["Ação"]);
        assert_eq!(texts(&diagram, "order").len(), 2);
        assert!(texts(&diagram, "   ").is_empty());
    }

    #[test]
    fn matches_come_in_reading_order() {
        let diagram = diagram(&[
            ("box b", 300.0, 0.0),
            ("box c", 0.0, 100.0),
            ("box a", 0.0, 0.0),
        ]);
        assert_eq!(texts(&diagram, "box"), ["box a", "box b", "box c"]);
    }

    use crate::shell::modal::tests::{settle, window};
    use gpui::TestAppContext;

    fn open_bar(cx: &mut gpui::VisualTestContext, workspace: &Entity<Workspace>) {
        cx.update(|_, cx| {
            workspace.update(cx, |this, cx| this.open_blank(DiagramKind::Conceptual, cx))
        });
        settle(cx);
        cx.update(|window, cx| workspace.update(cx, |this, cx| this.open_find(window, cx)));
        settle(cx);
    }

    #[gpui::test]
    fn escape_closes_the_find_bar_and_returns_focus_to_the_canvas(cx: &mut TestAppContext) {
        let (cx, workspace) = window(cx);
        open_bar(cx, &workspace);
        assert!(workspace.read_with(cx, |this, _| this.find.is_some()));
        let canvas = workspace.read_with(cx, |this, _| this.canvas_focus.clone());
        assert!(!cx.update(|window, _| canvas.is_focused(window)));
        cx.simulate_keystrokes("escape");
        settle(cx);
        assert!(workspace.read_with(cx, |this, _| this.find.is_none()));
        assert!(cx.update(|window, _| canvas.is_focused(window)));
    }
}
