//! The project panel: the diagrams of the open project with their views, then its documents and presentations.
//!
//! It opens from the button at the top of the tool rail, over the canvas, and closes on a click outside or Escape.
//! Pinned, it becomes a column beside the rail that pushes the canvas. The kit's tree owns the expansion state of
//! its rows, so [`ProjectTree`] keeps the expanded keys and the tree is only rebuilt when what it shows changes.
//! The width is stored in the user settings under [`WIDTH_KEY`].
use crate::theme::tokens::{inset, optical, space};
use std::collections::{hash_map::DefaultHasher, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use web_time::Instant;

use cardinal_core::project::ModelId;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, App, Axis, Context, DragMoveEvent, Entity, FontWeight,
    IntoElement, MouseButton, ParentElement, SharedString, Styled, Subscription, Window,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::list::ListItem;
use gpui_component::resizable::{resize_handle, HandleEdge};
use gpui_component::tree::{tree, TreeEvent, TreeItem, TreeState};
use gpui_kit_assets::IconName;

use crate::io::ProjectPanel;
use crate::theme::{Tokens, MONO_FONT};
use crate::ui;
use crate::workspace::Workspace;

pub(crate) const WIDTH_KEY: &str = "project";
const DEFAULT_W: f32 = 264.0;
const MIN_W: f32 = 200.0;
const MAX_W: f32 = 420.0;
const ROW_H: f32 = 28.0;
const INDENT: f32 = space::GROUPS;
/// The width of a row's chevron slot.
const LEAD_W: f32 = 14.0;
/// How long after the panel closed on an outside click a click on its own button is taken as that click.
const REOPEN_GUARD_MS: u128 = 250;

/// Keys of the two section labels, which sit in the tree as rows that do nothing.
const DIAGRAMS_KEY: &str = "#diagrams";
const DOCUMENTS_KEY: &str = "#documents";
const PRESENTATIONS_KEY: &str = "#presentations";

/// Key of the row of a view of model `model`.
fn view_key(model: &ModelId, view: &str) -> String {
    format!("{}#{view}", model.0)
}

/// What a row of the tree is.
#[derive(Clone)]
enum Row {
    Section,
    Item {
        id: ModelId,
        chip: &'static str,
        changed: bool,
    },
    View {
        model: ModelId,
        view: String,
    },
}

/// An item name being edited in the panel.
pub struct ItemRename {
    id: ModelId,
    input: Entity<InputState>,
    _sub: Subscription,
}

/// The panel's own state: the tree, the keys the user expanded and the item being renamed.
pub struct ProjectTree {
    tree: Entity<TreeState>,
    rename: Option<ItemRename>,
    expanded: HashSet<String>,
    built: Option<u64>,
    last_open: Option<ModelId>,
    closed_at: Option<Instant>,
    _subs: Vec<Subscription>,
}

impl ProjectTree {
    pub fn new(cx: &mut Context<Workspace>) -> Self {
        let tree = cx.new(|cx| TreeState::new(cx));
        let on_tree = cx.subscribe(&tree, |this: &mut Workspace, _, event: &TreeEvent, _| {
            let expanded = &mut this.panes.project.expanded;
            match event {
                TreeEvent::Expanded(id) => expanded.insert(id.to_string()),
                TreeEvent::Collapsed(id) => expanded.remove(id.as_str()),
            };
        });
        Self {
            tree,
            rename: None,
            expanded: HashSet::new(),
            built: None,
            last_open: None,
            closed_at: None,
            _subs: vec![on_tree],
        }
    }
}

impl Workspace {
    /// Width of the panel, from the settings.
    fn project_panel_setting(&self) -> f32 {
        self.settings
            .side_widths
            .get(WIDTH_KEY)
            .copied()
            .unwrap_or(DEFAULT_W)
            .clamp(MIN_W, MAX_W)
    }

    /// Width the pinned panel takes in the layout: none when it is closed or floats.
    pub(crate) fn project_panel_width(&self) -> f32 {
        if self.settings.project_panel == ProjectPanel::Pinned {
            self.project_panel_setting()
        } else {
            0.0
        }
    }

    /// Sets how the panel shows, saves it, and pans every open document by the change in width so diagrams stay put
    /// on screen.
    pub(crate) fn set_project_panel(&mut self, panel: ProjectPanel, cx: &mut Context<Self>) {
        let before = self.project_panel_width();
        if panel == ProjectPanel::Closed && self.settings.project_panel == ProjectPanel::Open {
            self.panes.project.closed_at = Some(Instant::now());
        }
        self.settings.project_panel = panel;
        let shift = self.project_panel_width() - before;
        for doc in &mut self.docs {
            doc.ox -= shift;
        }
        self.settings.save();
        cx.notify();
    }

    /// Opens the panel over the canvas, or closes it when it shows.
    pub(crate) fn toggle_project_panel(&mut self, cx: &mut Context<Self>) {
        let just_closed = self
            .panes
            .project
            .closed_at
            .take()
            .is_some_and(|at| at.elapsed().as_millis() < REOPEN_GUARD_MS);
        let next = match self.settings.project_panel {
            ProjectPanel::Closed if just_closed => ProjectPanel::Closed,
            ProjectPanel::Closed => ProjectPanel::Open,
            ProjectPanel::Open | ProjectPanel::Pinned => ProjectPanel::Closed,
        };
        self.set_project_panel(next, cx);
    }

    /// Closes the panel when it is open over the canvas. Returns whether it was.
    pub(crate) fn close_project_overlay(&mut self, cx: &mut Context<Self>) -> bool {
        if self.settings.project_panel != ProjectPanel::Open {
            return false;
        }
        self.set_project_panel(ProjectPanel::Closed, cx);
        true
    }

    /// The rows of the tree, keyed, with the items the tree shows.
    fn project_rows(&self) -> (Vec<TreeItem>, HashMap<String, Row>, u64) {
        let mut rows = HashMap::new();
        let mut items = Vec::new();
        let mut hasher = DefaultHasher::new();
        let Some(doc) = self.doc() else {
            return (items, rows, hasher.finish());
        };
        let open = doc.open_item().clone();
        let expanded = &self.panes.project.expanded;
        rows.insert(DIAGRAMS_KEY.into(), Row::Section);
        items.push(TreeItem::new(DIAGRAMS_KEY, tr!("shell.items.diagrams")));
        for (id, kind, name) in doc.models() {
            let views = doc
                .project_ref()
                .model(&id)
                .map(|model| model.views.clone())
                .unwrap_or_default();
            let key = id.0.clone();
            let children: Vec<TreeItem> = views
                .iter()
                .map(|view| {
                    let child = view_key(&id, &view.id);
                    rows.insert(
                        child.clone(),
                        Row::View {
                            model: id.clone(),
                            view: view.id.clone(),
                        },
                    );
                    child.hash(&mut hasher);
                    view.name.hash(&mut hasher);
                    TreeItem::new(child, view.name.clone())
                })
                .collect();
            let changed = doc.item_changed(&id);
            (&key, &name, changed).hash(&mut hasher);
            rows.insert(
                key.clone(),
                Row::Item {
                    id,
                    chip: (crate::kinds::ui(kind).chip)(),
                    changed,
                },
            );
            items.push(
                TreeItem::new(key.clone(), name)
                    .expanded(expanded.contains(&key))
                    .children(children),
            );
        }
        rows.insert(DOCUMENTS_KEY.into(), Row::Section);
        items.push(TreeItem::new(DOCUMENTS_KEY, tr!("shell.items.documents")));
        for (id, name) in doc.papers() {
            let changed = doc.item_changed(&id);
            (&id.0, &name, changed).hash(&mut hasher);
            items.push(TreeItem::new(id.0.clone(), name));
            rows.insert(
                id.0.clone(),
                Row::Item {
                    id,
                    chip: tr!("shell.chip.paper"),
                    changed,
                },
            );
        }
        rows.insert(PRESENTATIONS_KEY.into(), Row::Section);
        items.push(TreeItem::new(
            PRESENTATIONS_KEY,
            tr!("shell.items.presentations"),
        ));
        for (id, name) in doc.presentations() {
            let changed = doc.item_changed(&id);
            (&id.0, &name, changed).hash(&mut hasher);
            items.push(TreeItem::new(id.0.clone(), name));
            rows.insert(
                id.0.clone(),
                Row::Item {
                    id,
                    chip: tr!("shell.chip.presentation"),
                    changed,
                },
            );
        }
        open.0.hash(&mut hasher);
        doc.view.hash(&mut hasher);
        let mut keys: Vec<&String> = expanded.iter().collect();
        keys.sort();
        keys.hash(&mut hasher);
        (items, rows, hasher.finish())
    }

    /// Shows the tree for the open project. It is rebuilt only when its rows change.
    fn sync_project_tree(&mut self, cx: &mut Context<Self>) -> HashMap<String, Row> {
        let open = self.doc().map(|doc| doc.open_item().clone());
        if open != self.panes.project.last_open {
            if let Some(id) = &open {
                self.panes.project.expanded.insert(id.0.clone());
            }
            self.panes.project.last_open = open;
        }
        let (items, rows, built) = self.project_rows();
        if self.panes.project.built == Some(built) {
            return rows;
        }
        self.panes.project.built = Some(built);
        let selected =
            self.doc().map(
                |doc| match (&doc.view, doc.open_item() == &doc.active_model) {
                    (Some(view), true) => view_key(&doc.active_model, view),
                    _ => doc.open_item().0.clone(),
                },
            );
        self.panes.project.tree.update(cx, |state, cx| {
            state.set_items(items, cx);
            let at = selected.and_then(|key| state.index_of(&SharedString::from(key)));
            state.set_selected_index(at, cx);
        });
        rows
    }

    /// Opens item `id`, and closes the panel when it floats over the canvas.
    fn project_open_item(&mut self, id: &ModelId, cx: &mut Context<Self>) {
        self.switch_model(id, cx);
        if self.doc().is_some_and(|doc| doc.view.is_some()) {
            self.set_view(None, cx);
        }
        self.close_project_overlay(cx);
    }

    /// Opens view `view` of model `model`.
    fn project_open_view(&mut self, model: &ModelId, view: &str, cx: &mut Context<Self>) {
        self.switch_model(model, cx);
        self.set_view(Some(view.to_string()), cx);
        self.close_project_overlay(cx);
    }

    /// Starts editing the name of item `id` in place.
    pub(crate) fn rename_item(
        &mut self,
        id: &ModelId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc() else { return };
        let name = doc
            .models()
            .into_iter()
            .find(|(model, _, _)| model == id)
            .map(|(_, _, name)| name)
            .or_else(|| {
                doc.papers()
                    .into_iter()
                    .chain(doc.presentations())
                    .find(|(item, _)| item == id)
                    .map(|(_, name)| name)
            });
        let Some(name) = name else { return };
        if self.settings.project_panel == ProjectPanel::Closed {
            self.set_project_panel(ProjectPanel::Open, cx);
        }
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Workspace, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.finish_item_rename(cx);
                }
            },
        );
        input.update(cx, |state, cx| state.focus(window, cx));
        self.panes.project.rename = Some(ItemRename {
            id: id.clone(),
            input,
            _sub: sub,
        });
        cx.notify();
    }

    /// Applies the name being edited, unless it is blank. The shown item changes as an undo step.
    fn finish_item_rename(&mut self, cx: &mut Context<Self>) {
        let Some(rename) = self.panes.project.rename.take() else {
            return;
        };
        cx.notify();
        let name = rename.input.read(cx).value().trim().to_string();
        if name.is_empty() {
            return;
        }
        let item = rename.id;
        let Some(doc) = self.doc_mut() else { return };
        let label = tr!("shell.project.rename");
        if doc.project_ref().presentation(&item).is_some() {
            if doc.open_item() == &item {
                doc.edit_presentation(label, |presentation| presentation.name = name);
                return;
            }
            doc.edit_project(|project| {
                if let Some(presentation) = project.presentation_mut(&item) {
                    presentation.name = name;
                }
            });
            return;
        }
        let is_paper = doc.project_ref().paper(&item).is_some();
        match (is_paper, doc.open_item() == &item) {
            (true, true) => {
                doc.edit_paper(label, |paper| paper.name = name);
            }
            (true, false) => doc.edit_project(|project| {
                if let Some(paper) = project.paper_mut(&item) {
                    paper.name = name;
                }
            }),
            (false, true) => doc.edit(label, |diagram| diagram.name = name),
            (false, false) => doc.edit_project(|project| {
                if let Some(model) = project.model_mut(&item) {
                    model.diagram.name = name;
                }
            }),
        }
        self.inspector.invalidate();
    }

    /// Adds a copy of item `id` and opens it.
    pub(crate) fn duplicate_item(&mut self, id: &ModelId, cx: &mut Context<Self>) {
        self.finish_recorded_move();
        self.paper_commit(cx);
        self.slides_commit(cx);
        let Some(doc) = self.doc_mut() else { return };
        let name = doc
            .models()
            .into_iter()
            .map(|(model, _, name)| (model, name))
            .chain(doc.papers())
            .chain(doc.presentations())
            .find(|(item, _)| item == id)
            .map(|(_, name)| name);
        let Some(name) = name else { return };
        if doc.duplicate_item(id, tr!("shell.project.copy_name", name = name)) {
            self.after_switch(cx);
        }
    }

    /// Opens item `id`, then asks to remove it.
    pub(crate) fn remove_item(
        &mut self,
        id: &ModelId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.switch_model(id, cx);
        self.remove_active_model(window, cx);
    }

    /// One row of the tree: a section label, or an item with its chevron, type chip, name and unsaved dot, or a view.
    #[allow(clippy::too_many_arguments)]
    fn project_row(
        tokens: Tokens,
        ix: usize,
        entry: &gpui_component::tree::TreeEntry,
        rows: &HashMap<String, Row>,
        open: Option<&ModelId>,
        rename: Option<(&ModelId, &Entity<InputState>)>,
        workspace: gpui::WeakEntity<Workspace>,
    ) -> ListItem {
        let key = entry.item().id.to_string();
        let base = ListItem::new(ix)
            .h(px(ROW_H))
            .rounded(ui::radius(ui::Component::ListRow))
            .text_size(ui::text_size(ui::TextRole::Control));
        let Some(row) = rows.get(&key).cloned() else {
            return base;
        };
        let label = entry.item().label.clone();
        match row {
            Row::Section => base.disabled(true).pl(px(inset::CONTROL)).child(
                div()
                    .h_full()
                    .flex()
                    .items_end()
                    .pb(px(space::LABEL))
                    .text_size(ui::text_size(ui::TextRole::Control))
                    .text_color(tokens.text_muted)
                    .child(label),
            ),
            Row::View { model, view } => {
                let on_click = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                    if let Some(workspace) = workspace.upgrade() {
                        workspace.update(cx, |this, cx| this.project_open_view(&model, &view, cx));
                    }
                };
                base.pl(px(inset::CONTROL
                    + entry.depth() as f32 * INDENT
                    + LEAD_W
                    + space::INSIDE))
                    .pr(px(inset::CONTROL))
                    .child(
                        div()
                            .w_full()
                            .h_full()
                            .flex()
                            .items_center()
                            .gap(px(space::INSIDE))
                            .child(ui::icon_sized(
                                IconName::ScanEye,
                                tokens.text_faint,
                                ui::Region::Indicator,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .truncate()
                                    .text_color(tokens.text)
                                    .child(label),
                            ),
                    )
                    .on_click(on_click)
            }
            Row::Item { id, chip, changed } => {
                let is_open = open == Some(&id);
                let lead = div()
                    .w(px(LEAD_W))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(entry.is_folder(), |d| {
                        d.child(ui::icon_sized(
                            if entry.is_expanded() {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            },
                            tokens.text_faint,
                            ui::Region::Indicator,
                        ))
                    });
                let name: AnyElement = match rename.filter(|(editing, _)| **editing == id) {
                    Some((_, input)) => div()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(ui::input(input))
                        .into_any_element(),
                    None => div()
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate()
                        .text_color(tokens.text)
                        .child(label)
                        .into_any_element(),
                };
                let menu_id = id.clone();
                let menu_workspace = workspace.clone();
                let more = ui::icon_button(
                    &tokens,
                    SharedString::from(format!("item-more-{}", id.0)),
                    IconName::Ellipsis,
                    false,
                )
                .tooltip(tr!("shell.project.more"))
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    let at = event.position();
                    if let Some(workspace) = menu_workspace.upgrade() {
                        workspace.update(cx, |this, cx| {
                            this.open_item_actions_menu(menu_id.clone(), at, window, cx)
                        });
                    }
                });
                let group = SharedString::from(format!("item-row-{}", id.0));
                let on_click =
                    move |event: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                        let Some(workspace) = workspace.upgrade() else {
                            return;
                        };
                        workspace.update(cx, |this, cx| {
                            if event.click_count() >= 2 {
                                this.rename_item(&id, window, cx);
                            } else {
                                this.project_open_item(&id, cx);
                            }
                        });
                    };
                base.pl(px(inset::CONTROL + entry.depth() as f32 * INDENT))
                    .pr(px(inset::ICON))
                    .child(
                        div()
                            .group(group.clone())
                            .w_full()
                            .h_full()
                            .flex()
                            .items_center()
                            .gap(px(space::INSIDE))
                            .child(lead)
                            .child(
                                div()
                                    .w(px(30.0))
                                    .flex_none()
                                    .font_family(MONO_FONT)
                                    .text_size(ui::text_size(ui::TextRole::Chip))
                                    .text_color(if is_open {
                                        tokens.accent_text
                                    } else {
                                        tokens.text_faint
                                    })
                                    .child(chip),
                            )
                            .child(name)
                            .when(changed, |d| {
                                d.child(
                                    div()
                                        .size(px(6.0))
                                        .flex_none()
                                        .rounded(ui::radius(ui::Component::Chip))
                                        .bg(tokens.text_muted),
                                )
                            })
                            .child(
                                div()
                                    .flex_none()
                                    .invisible()
                                    .group_hover(group, |d| d.visible())
                                    .child(more),
                            ),
                    )
                    .on_click(on_click)
            }
        }
    }

    /// The panel's content: its header with the add and pin buttons, and the tree.
    fn render_project_panel_body(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> AnyElement {
        let rows = Rc::new(self.sync_project_tree(cx));
        let open = self.doc().map(|doc| doc.open_item().clone());
        let rename = self
            .panes
            .project
            .rename
            .as_ref()
            .map(|rename| (rename.id.clone(), rename.input.clone()));
        let workspace = cx.entity().downgrade();
        let tokens = *tokens;
        let list = tree(&self.panes.project.tree, move |ix, entry, _, _, _| {
            Workspace::project_row(
                tokens,
                ix,
                entry,
                &rows,
                open.as_ref(),
                rename.as_ref().map(|(id, input)| (id, input)),
                workspace.clone(),
            )
        });
        let pinned = self.settings.project_panel == ProjectPanel::Pinned;
        let header = div()
            .h(px(40.0))
            .flex_none()
            .flex()
            .items_center()
            .pl(px(inset::PANEL))
            .pr(px(inset::PANEL - optical::GLYPH_INSET))
            .gap(px(space::TIGHT))
            .border_b_1()
            .border_color(tokens.hairline)
            .child(
                div()
                    .flex_1()
                    .text_size(ui::text_size(ui::TextRole::Body))
                    .font_weight(FontWeight::MEDIUM)
                    .child(tr!("shell.project.title")),
            )
            .child(
                ui::icon_button(&tokens, "project-add", IconName::Plus, false)
                    .tooltip(tr!("shell.project.add"))
                    .on_click(cx.listener(|this, event: &gpui::ClickEvent, window, cx| {
                        this.open_new_item_menu(event.position(), window, cx)
                    })),
            )
            .child(
                ui::icon_button(&tokens, "project-pin", IconName::Pin, pinned)
                    .tooltip(if pinned {
                        tr!("shell.project.unpin")
                    } else {
                        tr!("shell.project.pin")
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_project_panel(
                            if pinned {
                                ProjectPanel::Open
                            } else {
                                ProjectPanel::Pinned
                            },
                            cx,
                        )
                    })),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .id("project-tree")
                    .flex_1()
                    .min_h(px(0.0))
                    .px(px(inset::ICON))
                    .pt(px(space::TIGHT))
                    .child(list),
            )
            .into_any_element()
    }

    /// The edge that resizes the panel; the width is saved when the drag ends.
    fn project_resize_handle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let left = self.rail_width()
            + if self.settings.project_panel == ProjectPanel::Open {
                inset::OVERLAY
            } else {
                0.0
            };
        resize_handle::<ProjectResize, ProjectResize>("project-resize", Axis::Horizontal)
            .inside(HandleEdge::Trailing)
            .on_drag(ProjectResize, |drag, _, _, cx| cx.new(|_| drag.clone()))
            .on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<ProjectResize>, _, cx| {
                    let width = f32::from(event.event.position.x) - left;
                    let before = this.project_panel_width();
                    this.settings
                        .side_widths
                        .insert(WIDTH_KEY.into(), width.clamp(MIN_W, MAX_W));
                    let shift = this.project_panel_width() - before;
                    for doc in &mut this.docs {
                        doc.ox -= shift;
                    }
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.settings.save()),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.settings.save()),
            )
    }

    /// The pinned panel as a column beside the rail, or nothing.
    pub(crate) fn render_project_column(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.settings.project_panel != ProjectPanel::Pinned || self.doc().is_none() {
            return None;
        }
        let body = self.render_project_panel_body(tokens, cx);
        let handle = self.project_resize_handle(cx);
        Some(
            div()
                .relative()
                .w(px(self.project_panel_setting()))
                .flex_none()
                .h_full()
                .bg(tokens.panel)
                .border_r_1()
                .border_color(tokens.hairline)
                .child(body)
                .child(handle)
                .into_any_element(),
        )
    }

    /// The panel open over the canvas, inset from the rail, or nothing.
    pub(crate) fn render_project_overlay(
        &mut self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.settings.project_panel != ProjectPanel::Open || self.doc().is_none() {
            return None;
        }
        let body = self.render_project_panel_body(tokens, cx);
        let handle = self.project_resize_handle(cx);
        Some(
            div()
                .id("project-overlay")
                .absolute()
                .top(px(inset::OVERLAY))
                .bottom(px(inset::OVERLAY))
                .left(px(self.rail_width() + inset::OVERLAY))
                .w(px(self.project_panel_setting()))
                .bg(tokens.panel)
                .rounded(ui::radius(ui::Component::Menu))
                .border_1()
                .border_color(tokens.hairline)
                .shadow(ui::shadow(tokens, ui::Elevation::Floating))
                .occlude()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    if this.app_menu.is_none() && this.panes.project.rename.is_none() {
                        this.close_project_overlay(cx);
                    }
                }))
                .child(body)
                .child(handle)
                .into_any_element(),
        )
    }
}

/// Drag payload of the panel's resize edge.
#[derive(Clone)]
struct ProjectResize;

impl Render for ProjectResize {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        gpui::Empty
    }
}
