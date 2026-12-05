//! The left bar: the workspace switcher, a search box, the project tree and the layers of the open diagram.
//!
//! The tree lists every open project with its diagrams and documents (built by [`Workspace::outline_nodes`], filtered
//! by `cardinal_core::outline`). The kit's tree owns the expansion state of its items, so [`OutlineState`] keeps the
//! expanded keys and the tree is only rebuilt when what it shows changes.
//! The width is stored in the user settings under [`WIDTH_KEY`].
use std::collections::{hash_map::DefaultHasher, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use cardinal_core::outline::{self, OutlineKind, OutlineNode};
use cardinal_core::project::ModelId;
use cardinal_i18n::tr;
use gpui::{
    div, prelude::*, px, AnyElement, App, ClickEvent, Context, Entity, FontWeight, IntoElement,
    KeyDownEvent, ParentElement, Pixels, SharedString, Styled, Subscription, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::list::ListItem;
use gpui_component::menu::PopupMenuItem;
use gpui_component::resizable::{h_resizable, resizable_panel};
use gpui_component::tree::{tree, TreeEvent, TreeItem, TreeState};
use gpui_component::Sizable;
use gpui_kit_assets::IconName;

use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

pub(crate) const WIDTH_KEY: &str = "left_bar";
const DEFAULT_W: f32 = 248.0;
const MIN_W: f32 = 200.0;
const MAX_W: f32 = 420.0;
/// Narrowest the editor gets beside the left bar.
const CONTENT_MIN_W: f32 = 420.0;
/// Canvas left visible beside the left bar when it floats over a narrow window.
const FLOAT_MARGIN: f32 = 48.0;
/// Row height of the tree, as drawn in the Figma round of the redesign.
const ROW_H: f32 = 28.0;
/// Indent per tree level.
const INDENT: f32 = 16.0;
/// Tallest the layers section gets before it scrolls.
const LAYERS_MAX_H: f32 = 280.0;
/// Where the workspace menu opens: under the workspace row.
const MENU_TOP: f32 = 76.0;

/// Key of the tree node of a project (a document of the workspace).
pub(crate) fn project_key(doc: u64) -> String {
    format!("d{doc}")
}

/// Key of the tree node of a diagram or document inside a project.
pub(crate) fn item_key(doc: u64, item: &ModelId) -> String {
    format!("d{doc}/{}", item.0)
}

/// The document id and, for an item, its model id that a key names.
pub(crate) fn parse_key(key: &str) -> Option<(u64, Option<ModelId>)> {
    let rest = key.strip_prefix('d')?;
    match rest.split_once('/') {
        Some((doc, item)) => Some((doc.parse().ok()?, Some(ModelId(item.to_string())))),
        None => Some((rest.parse().ok()?, None)),
    }
}

/// An item name being edited in the tree.
pub struct ItemRename {
    pub key: String,
    input: Entity<InputState>,
    _sub: Subscription,
}

/// What a tree row needs to be drawn, found by key.
struct RowInfo {
    kind: OutlineKind,
    chip: &'static str,
}

/// The left bar's own state: the tree, its search box and the keys the user expanded.
pub struct OutlineState {
    pub tree: Entity<TreeState>,
    pub search: Entity<InputState>,
    pub rename: Option<ItemRename>,
    expanded: HashSet<String>,
    built: Option<u64>,
    last_project: Option<String>,
    _subs: Vec<Subscription>,
}

impl OutlineState {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let tree = cx.new(|cx| TreeState::new(cx));
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(tr!("shell.sidebar.search")));
        let on_search = cx.subscribe_in(
            &search,
            window,
            |this: &mut Workspace, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => this.outline_open_first(window, cx),
                _ => {}
            },
        );
        let on_tree = cx.subscribe(&tree, |this: &mut Workspace, _, event: &TreeEvent, cx| {
            if !this.panes.outline.search.read(cx).value().trim().is_empty() {
                return;
            }
            match event {
                TreeEvent::Expanded(id) => this.panes.outline.expanded.insert(id.to_string()),
                TreeEvent::Collapsed(id) => this.panes.outline.expanded.remove(id.as_str()),
            };
        });
        Self {
            tree,
            search,
            rename: None,
            expanded: HashSet::new(),
            built: None,
            last_project: None,
            _subs: vec![on_search, on_tree],
        }
    }
}

fn to_item(node: &OutlineNode, expanded: &HashSet<String>, all: bool) -> TreeItem {
    TreeItem::new(node.key.clone(), node.label.clone())
        .expanded(all || expanded.contains(&node.key))
        .children(
            node.children
                .iter()
                .map(|child| to_item(child, expanded, all)),
        )
}

fn signature(nodes: &[OutlineNode], searching: bool, open: Option<&str>) -> u64 {
    fn walk(nodes: &[OutlineNode], hasher: &mut DefaultHasher) {
        for node in nodes {
            node.key.hash(hasher);
            node.label.hash(hasher);
            walk(&node.children, hasher);
        }
    }
    let mut hasher = DefaultHasher::new();
    walk(nodes, &mut hasher);
    searching.hash(&mut hasher);
    open.hash(&mut hasher);
    hasher.finish()
}

fn collect_rows(nodes: &[OutlineNode], rows: &mut HashMap<String, RowInfo>) {
    for node in nodes {
        let chip = match node.kind {
            OutlineKind::Project => "",
            OutlineKind::Diagram(kind) => (crate::kinds::ui(kind).chip)(),
            OutlineKind::Paper => tr!("shell.chip.paper"),
        };
        rows.insert(
            node.key.clone(),
            RowInfo {
                kind: node.kind,
                chip,
            },
        );
        collect_rows(&node.children, rows);
    }
}

impl Workspace {
    /// Width the left bar takes in the layout: nothing when it is hidden or floats over a narrow window.
    pub(crate) fn left_bar_width(&self) -> f32 {
        if self.settings.left_hidden || self.narrow.get() {
            return 0.0;
        }
        self.left_bar_setting()
    }

    fn left_bar_setting(&self) -> f32 {
        self.settings
            .side_widths
            .get(WIDTH_KEY)
            .copied()
            .unwrap_or(DEFAULT_W)
            .clamp(MIN_W, MAX_W)
    }

    /// Every open project with its diagrams and documents.
    pub(crate) fn outline_nodes(&self) -> Vec<OutlineNode> {
        self.docs
            .iter()
            .map(|doc| {
                let mut children: Vec<OutlineNode> = doc
                    .models()
                    .into_iter()
                    .map(|(id, kind, name)| {
                        OutlineNode::leaf(item_key(doc.id, &id), name, OutlineKind::Diagram(kind))
                    })
                    .collect();
                children.extend(doc.papers().into_iter().map(|(id, name)| {
                    OutlineNode::leaf(item_key(doc.id, &id), name, OutlineKind::Paper)
                }));
                OutlineNode::project(project_key(doc.id), doc.title(), children)
            })
            .collect()
    }

    /// The key of the item the editor shows.
    fn open_item_key(&self) -> Option<String> {
        let doc = self.doc()?;
        Some(item_key(doc.id, doc.open_item()))
    }

    /// Shows the tree for the current projects and search. The tree is rebuilt only when its rows change.
    fn sync_outline(&mut self, query: &str, cx: &mut Context<Self>) -> HashMap<String, RowInfo> {
        let nodes = outline::filter(&self.outline_nodes(), query);
        let open = self.open_item_key();
        let searching = !query.trim().is_empty();
        let mut rows = HashMap::new();
        collect_rows(&nodes, &mut rows);
        let project = self.doc().map(|doc| project_key(doc.id));
        if project != self.panes.outline.last_project {
            if let Some(project) = &project {
                self.panes.outline.expanded.insert(project.clone());
            }
            self.panes.outline.last_project = project;
        }
        let built = signature(&nodes, searching, open.as_deref());
        if self.panes.outline.built == Some(built) {
            return rows;
        }
        self.panes.outline.built = Some(built);
        let items: Vec<TreeItem> = nodes
            .iter()
            .map(|node| to_item(node, &self.panes.outline.expanded, searching))
            .collect();
        self.panes.outline.tree.update(cx, |state, cx| {
            state.set_items(items, cx);
            let at = open
                .as_deref()
                .and_then(|key| state.index_of(&SharedString::from(key.to_string())));
            state.set_selected_index(at, cx);
        });
        rows
    }

    /// Opens the item `key` names, switching to its project first.
    pub(crate) fn outline_open(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some((doc_id, item)) = parse_key(key) else {
            return;
        };
        let Some(at) = self.docs.iter().position(|doc| doc.id == doc_id) else {
            return;
        };
        if self.active != Some(at) || self.home_tab {
            self.activate(Some(at), cx);
        }
        if let Some(item) = item {
            self.switch_model(&item, cx);
        }
    }

    /// Opens the first diagram or document the search found, for Enter in the search box.
    fn outline_open_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let query = self.panes.outline.search.read(cx).value().to_string();
        let first = outline::filter(&self.outline_nodes(), &query)
            .iter()
            .flat_map(|project| project.children.iter())
            .map(|item| item.key.clone())
            .next();
        if let Some(key) = first {
            self.outline_open(&key, cx);
            self.canvas_focus.focus(window, cx);
        }
    }

    /// Opens what the tree has selected, for Enter. A project row opens its project.
    fn outline_open_selected(&mut self, cx: &mut Context<Self>) {
        let key = self
            .panes
            .outline
            .tree
            .read(cx)
            .selected_item()
            .map(|item| item.id.to_string());
        if let Some(key) = key {
            self.outline_open(&key, cx);
        }
    }

    /// Starts editing the name of the item `key` names in place. Projects are named by their file.
    pub(crate) fn outline_rename(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((doc_id, Some(item))) = parse_key(key) else {
            return;
        };
        let Some(doc) = self.docs.iter().find(|doc| doc.id == doc_id) else {
            return;
        };
        let name = doc
            .models()
            .into_iter()
            .find(|(id, _, _)| *id == item)
            .map(|(_, _, name)| name)
            .or_else(|| {
                doc.papers()
                    .into_iter()
                    .find(|(id, _)| *id == item)
                    .map(|(_, name)| name)
            });
        let Some(name) = name else { return };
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
        self.panes.outline.rename = Some(ItemRename {
            key: key.to_string(),
            input,
            _sub: sub,
        });
        cx.notify();
    }

    /// Applies the name being edited, unless it is blank. The open item changes as an undo step.
    fn finish_item_rename(&mut self, cx: &mut Context<Self>) {
        let Some(rename) = self.panes.outline.rename.take() else {
            return;
        };
        cx.notify();
        let name = rename.input.read(cx).value().trim().to_string();
        let Some((doc_id, Some(item))) = parse_key(&rename.key) else {
            return;
        };
        if name.is_empty() {
            return;
        }
        let Some(doc) = self.docs.iter_mut().find(|doc| doc.id == doc_id) else {
            return;
        };
        let is_paper = doc.project_ref().paper(&item).is_some();
        let label = tr!("shell.sidebar.edit_rename");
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

    /// Opens `key`, then asks to remove it.
    fn outline_remove(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.outline_open(key, cx);
        self.remove_active_model(window, cx);
    }

    /// The project's row actions: adding to it, and closing it.
    fn outline_project_menu(
        key: String,
        menu: gpui_component::menu::PopupMenu,
        workspace: gpui::WeakEntity<Workspace>,
    ) -> gpui_component::menu::PopupMenu {
        let act =
            |label: &'static str,
             key: String,
             run: fn(&mut Workspace, &mut Window, &mut Context<Workspace>)| {
                let workspace = workspace.clone();
                PopupMenuItem::new(label).on_click(move |_, window, cx| {
                    let Some(workspace) = workspace.upgrade() else {
                        return;
                    };
                    workspace.update(cx, |this, cx| {
                        this.outline_open(&key, cx);
                        run(this, window, cx);
                    });
                })
            };
        menu.item(act(
            tr!("shell.sidebar.new_document"),
            key.clone(),
            |this, _, cx| this.add_paper(cx),
        ))
        .item(act(
            tr!("shell.sidebar.new_diagram"),
            key.clone(),
            |this, window, cx| {
                this.open_palette_with(tr!("palette.search_add_model"), window, cx);
            },
        ))
        .item(act(
            tr!("shell.sidebar.close_project"),
            key,
            |this, window, cx| this.run_cmd(crate::commands::Cmd::Close, window, cx),
        ))
    }

    /// One row of the tree: indent, chevron or kind chip, name (or its edit box) and the open marker.
    fn outline_row(
        tokens: Tokens,
        ix: usize,
        entry: &gpui_component::tree::TreeEntry,
        rows: &HashMap<String, RowInfo>,
        open: Option<&str>,
        rename: Option<(&str, &Entity<InputState>)>,
        workspace: gpui::WeakEntity<Workspace>,
    ) -> ListItem {
        let key = entry.item().id.to_string();
        let info = rows.get(&key);
        let is_open = open == Some(key.as_str());
        let folder = entry.is_folder();
        let lead: AnyElement = match (folder, info) {
            (true, _) => div()
                .w(px(16.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(ui::icon(
                    if entry.is_expanded() {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    },
                    tokens.text_muted,
                    13.0,
                ))
                .into_any_element(),
            (false, _) => div().w(px(16.0)).flex_none().into_any_element(),
        };
        let mark: AnyElement = match info.map(|info| info.kind) {
            Some(OutlineKind::Project) | None => ui::icon(
                if entry.is_expanded() {
                    IconName::FolderOpen
                } else {
                    IconName::Folder
                },
                tokens.text_muted,
                14.0,
            )
            .into_any_element(),
            Some(_) => div()
                .w(px(30.0))
                .flex_none()
                .text_size(px(9.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens.text_muted)
                .child(info.map_or("", |info| info.chip))
                .into_any_element(),
        };
        let name: AnyElement = match rename.filter(|(editing, _)| *editing == key) {
            Some((_, input)) => div()
                .flex_1()
                .min_w(px(0.0))
                .child(
                    Input::new(input)
                        .small()
                        .aria_label(tr!("shell.sidebar.edit_rename")),
                )
                .into_any_element(),
            None => div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .when(is_open, |d| d.font_weight(FontWeight::SEMIBOLD))
                .text_color(tokens.text)
                .child(entry.item().label.clone())
                .into_any_element(),
        };
        let click_key = key.clone();
        let on_row_click = move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
            let Some(workspace) = workspace.upgrade() else {
                return;
            };
            workspace.update(cx, |this, cx| {
                if event.click_count() >= 2 {
                    this.outline_rename(&click_key, window, cx);
                } else {
                    this.outline_open(&click_key, cx);
                }
            });
        };
        ListItem::new(ix)
            .h(px(ROW_H))
            .pl(px(4.0 + entry.depth() as f32 * INDENT))
            .pr(px(6.0))
            .rounded(px(6.0))
            .text_size(px(12.5))
            .child(
                div()
                    .w_full()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(lead)
                    .child(mark)
                    .child(name),
            )
            .when(!folder, |item| item.on_click(on_row_click))
    }

    /// The workspace row: its initial and name open the menu that switches workspaces; settings sit on its right.
    fn render_workspace_row(&self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self
            .app_menu
            .as_ref()
            .is_some_and(|menu| menu.which == crate::shell::appmenu::Which::Space);
        let name = self.settings.space_name.clone();
        let initial: String = name
            .chars()
            .next()
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_default();
        div()
            .h(px(28.0))
            .mx(px(8.0))
            .mt(px(8.0))
            .mb(px(4.0))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.0))
            .child(
                ui::plain_button("space-button")
                    .h(px(28.0))
                    .flex_1()
                    .min_w(px(0.0))
                    .px(px(4.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .rounded(px(7.0))
                    .when(self.app_menu.is_none(), |d| {
                        d.tooltip(tr!("shell.space_tip"))
                    })
                    .when(open, |d| d.bg(tokens.selected))
                    .on_mouse_down(
                        gpui::MouseButton::Right,
                        cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                            this.open_space_actions_menu(event.position, window, cx);
                        }),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_menu_at(
                            crate::shell::appmenu::Which::Space,
                            gpui::point(px(8.0), px(MENU_TOP)),
                            window,
                            cx,
                        )
                    }))
                    .child(
                        div()
                            .size(px(20.0))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(5.0))
                            .bg(tokens.recessed)
                            .border_1()
                            .border_color(tokens.hairline_strong)
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tokens.text_muted)
                            .child(SharedString::from(initial)),
                    )
                    .child(
                        div()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(name)),
                    )
                    .child(ui::icon(IconName::ChevronDown, tokens.text_muted, 13.0)),
            )
            .child(
                ui::icon_button(tokens, "rail-settings", IconName::Settings, false)
                    .tooltip(tr!("shell.settings_tip"))
                    .on_click(cx.listener(|this, _, window, cx| this.open_settings(window, cx))),
            )
    }

    /// The left bar's content: workspace, search, project tree and, for a diagram, its layers.
    pub(crate) fn render_left_bar(
        &mut self,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let query = self.panes.outline.search.read(cx).value().to_string();
        let rows = Rc::new(self.sync_outline(&query, cx));
        let open = self.open_item_key();
        let rename = self
            .panes
            .outline
            .rename
            .as_ref()
            .map(|rename| (rename.key.clone(), rename.input.clone()));
        let workspace = cx.entity().downgrade();
        let tokens = *tokens;
        let state = self.panes.outline.tree.clone();
        let empty = state.read(cx).selected_index().is_none() && !query.trim().is_empty() && {
            outline::filter(&self.outline_nodes(), &query).is_empty()
        };
        let menu_workspace = workspace.clone();
        let menu_rows = rows.clone();
        let list = tree(&state, {
            move |ix, entry, _, _, _| {
                Workspace::outline_row(
                    tokens,
                    ix,
                    entry,
                    &rows,
                    open.as_deref(),
                    rename.as_ref().map(|(key, input)| (key.as_str(), input)),
                    workspace.clone(),
                )
            }
        })
        .context_menu(move |_, entry, menu, _, _| {
            let key = entry.item().id.to_string();
            let workspace = menu_workspace.clone();
            let is_project = menu_rows
                .get(&key)
                .is_some_and(|info| info.kind == OutlineKind::Project);
            if is_project {
                return Workspace::outline_project_menu(key, menu, workspace);
            }
            let item = |label: &'static str, run: fn(&mut Workspace, &str, &mut Window, &mut Context<Workspace>)| {
                let (workspace, key) = (workspace.clone(), key.clone());
                PopupMenuItem::new(label).on_click(move |_, window, cx| {
                    let Some(workspace) = workspace.upgrade() else {
                        return;
                    };
                    workspace.update(cx, |this, cx| run(this, &key, window, cx));
                })
            };
            menu.item(item(tr!("shell.sidebar.open"), |this, key, window, cx| {
                this.outline_open(key, cx);
                this.canvas_focus.focus(window, cx);
            }))
            .item(item(tr!("shell.sidebar.rename"), |this, key, window, cx| {
                this.outline_rename(key, window, cx)
            }))
            .item(item(tr!("shell.remove"), |this, key, window, cx| {
                this.outline_remove(key, window, cx)
            }))
        });
        let keys = cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if this.panes.outline.rename.is_some() {
                return;
            }
            let selected = this
                .panes
                .outline
                .tree
                .read(cx)
                .selected_item()
                .map(|item| item.id.to_string());
            match (event.keystroke.key.as_str(), selected) {
                ("enter", _) => this.outline_open_selected(cx),
                ("f2", Some(key)) => this.outline_rename(&key, window, cx),
                _ => return,
            }
            cx.stop_propagation();
        });
        let search_keys = cx.listener(|this, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "down" {
                this.panes
                    .outline
                    .tree
                    .update(cx, |state, cx| state.focus(window, cx));
                cx.stop_propagation();
            }
        });
        let section = |text: &'static str| {
            div()
                .h(px(32.0))
                .px(px(12.0))
                .flex()
                .flex_none()
                .items_center()
                .text_size(px(12.0))
                .text_color(tokens.text_muted)
                .child(text)
        };
        let search = div()
            .mx(px(12.0))
            .mt(px(4.0))
            .mb(px(8.0))
            .flex_none()
            .on_key_down(search_keys)
            .child(
                Input::new(&self.panes.outline.search)
                    .small()
                    .cleanable(true)
                    .prefix(ui::icon(IconName::Search, tokens.text_muted, 13.0)),
            );
        let projects = section(tr!("shell.sidebar.projects"))
            .child(div().flex_1())
            .child(
                ui::icon_button(&tokens, "sidebar-new", IconName::Plus, false)
                    .tooltip(tr!("shell.sidebar.new_project"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.run_cmd(crate::commands::Cmd::Gallery, window, cx)
                    })),
            );
        let layers = (self.doc().is_some() && !self.paper_is_open()).then(|| {
            div()
                .flex_none()
                .max_h(px(LAYERS_MAX_H))
                .flex()
                .flex_col()
                .border_t_1()
                .border_color(tokens.hairline)
                .child(section(tr!("side.layers")))
                .child(
                    div()
                        .id("left-layers")
                        .min_h(px(0.0))
                        .overflow_y_scroll()
                        .child(self.render_layers(&tokens, window, cx)),
                )
        });
        div()
            .id("left-bar")
            .size_full()
            .flex()
            .flex_col()
            .bg(tokens.panel)
            .border_r_1()
            .border_color(tokens.hairline)
            .child(self.render_workspace_row(&tokens, cx))
            .child(search)
            .child(projects)
            .child(
                div()
                    .id("left-tree")
                    .flex_1()
                    .min_h(px(0.0))
                    .px(px(4.0))
                    .on_key_down(keys)
                    .child(list)
                    .when(empty, |d| {
                        d.child(
                            div()
                                .px(px(8.0))
                                .text_size(px(12.0))
                                .text_color(tokens.text_muted)
                                .child(tr!("shell.sidebar.nothing")),
                        )
                    }),
            )
            .children(layers)
            .into_any_element()
    }

    /// Lays out `content` beside the left bar: a wide window resizes it with the kit's panel group and keeps its
    /// width in the settings; a narrow one floats it over the content; a hidden one leaves only `content`.
    pub(crate) fn render_left(
        &mut self,
        content: AnyElement,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.settings.left_hidden {
            return content;
        }
        let bar = self.render_left_bar(tokens, window, cx);
        let viewport = f32::from(window.viewport_size().width);
        let width = self.left_bar_setting();
        if self.narrow.get() {
            let width = width.min(viewport - FLOAT_MARGIN);
            let floating = div()
                .absolute()
                .top_0()
                .left_0()
                .bottom_0()
                .w(px(width))
                .shadow(vec![gpui::BoxShadow {
                    color: tokens.shadow,
                    offset: gpui::point(px(6.0), px(0.0)),
                    blur_radius: px(24.0),
                    spread_radius: px(0.0),
                    inset: false,
                }])
                .child(bar);
            return div()
                .relative()
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .flex()
                .child(content)
                .child(floating)
                .into_any_element();
        }
        let max = (viewport - CONTENT_MIN_W).clamp(MIN_W, MAX_W);
        let workspace = cx.entity().downgrade();
        let split = h_resizable("left-split")
            .on_resize(move |state, _, cx| {
                let Some(width) = state.read(cx).sizes().first().copied() else {
                    return;
                };
                let Some(workspace) = workspace.upgrade() else {
                    return;
                };
                let width = f32::from(width);
                workspace.update(cx, |this, cx| {
                    let before = this.left_bar_width();
                    this.settings
                        .side_widths
                        .insert(WIDTH_KEY.into(), width.clamp(MIN_W, MAX_W));
                    let shift = this.left_bar_width() - before;
                    for doc in &mut this.docs {
                        doc.ox -= shift;
                    }
                    this.settings.save();
                    cx.notify();
                });
            })
            .child(
                resizable_panel()
                    .size(px(width))
                    .size_range(px(MIN_W)..px(max))
                    .fixed()
                    .child(bar),
            )
            .child(
                resizable_panel()
                    .size_range(px(CONTENT_MIN_W)..Pixels::MAX)
                    .child(content),
            );
        div()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .child(split)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::modal::tests::{settle, window};
    use cardinal_core::DiagramKind;
    use gpui::{Entity, TestAppContext, VisualTestContext};

    #[test]
    fn keys_name_a_project_or_an_item_of_it() {
        let item = ModelId("m3".into());
        assert_eq!(parse_key(&project_key(7)), Some((7, None)));
        assert_eq!(parse_key(&item_key(7, &item)), Some((7, Some(item))));
        assert_eq!(parse_key("x7"), None);
        assert_eq!(parse_key("dseven"), None);
    }

    /// A project with a logical model (m1) and a flowchart (m2), the flowchart open, the tree drawn.
    fn two_models(
        cx: &mut TestAppContext,
    ) -> (&mut VisualTestContext, Entity<Workspace>, String, String) {
        let (cx, workspace) = window(cx);
        workspace.update(cx, |this, cx| {
            this.open_blank(DiagramKind::Logical, cx);
            this.add_model(DiagramKind::Flowchart, cx);
        });
        settle(cx);
        let (first, second) = workspace.read_with(cx, |this, _| {
            let doc = this.doc().expect("a document is open");
            let models = doc.models();
            (
                item_key(doc.id, &models[0].0),
                item_key(doc.id, &models[1].0),
            )
        });
        (cx, workspace, first, second)
    }

    fn visible(cx: &mut VisualTestContext, workspace: &Entity<Workspace>, key: &str) -> bool {
        workspace.read_with(cx, |this, cx| {
            let tree = this.panes.outline.tree.read(cx);
            tree.index_of(&SharedString::from(key.to_string()))
                .is_some()
        })
    }

    fn focus_tree(cx: &mut VisualTestContext, workspace: &Entity<Workspace>) {
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.panes
                    .outline
                    .tree
                    .update(cx, |state, cx| state.focus(window, cx))
            })
        });
        settle(cx);
    }

    #[gpui::test]
    fn the_tree_lists_the_models_of_the_open_project_with_the_open_one_selected(
        cx: &mut TestAppContext,
    ) {
        let (cx, workspace, first, second) = two_models(cx);
        assert!(visible(cx, &workspace, &first));
        assert!(visible(cx, &workspace, &second));
        let selected = workspace.read_with(cx, |this, cx| {
            this.panes
                .outline
                .tree
                .read(cx)
                .selected_item()
                .map(|item| item.id.to_string())
        });
        assert_eq!(selected, Some(second));
    }

    #[gpui::test]
    fn typing_in_the_search_box_filters_the_tree(cx: &mut TestAppContext) {
        let (cx, workspace, first, second) = two_models(cx);
        let name = workspace.read_with(cx, |this, _| {
            this.doc()
                .map(|doc| doc.models()[1].2.clone())
                .unwrap_or_default()
        });
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.panes
                    .outline
                    .search
                    .update(cx, |state, cx| state.set_value(name.clone(), window, cx))
            })
        });
        settle(cx);
        assert!(!visible(cx, &workspace, &first));
        assert!(visible(cx, &workspace, &second));
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.panes
                    .outline
                    .search
                    .update(cx, |state, cx| state.set_value("", window, cx))
            })
        });
        settle(cx);
        assert!(visible(cx, &workspace, &first));
    }

    #[gpui::test]
    fn arrows_move_through_the_tree_and_enter_opens_the_row(cx: &mut TestAppContext) {
        let (cx, workspace, first, _) = two_models(cx);
        focus_tree(cx, &workspace);
        cx.simulate_keystrokes("up enter");
        settle(cx);
        let open = workspace.read_with(cx, |this, _| this.open_item_key());
        assert_eq!(open, Some(first));
    }

    #[gpui::test]
    fn f2_renames_the_selected_row_in_place(cx: &mut TestAppContext) {
        let (cx, workspace, _, second) = two_models(cx);
        focus_tree(cx, &workspace);
        cx.simulate_keystrokes("f2");
        settle(cx);
        assert!(workspace.read_with(cx, |this, _| this.panes.outline.rename.is_some()));
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                if let Some(rename) = &this.panes.outline.rename {
                    rename
                        .input
                        .update(cx, |state, cx| state.set_value("Fluxo", window, cx));
                }
            })
        });
        cx.simulate_keystrokes("enter");
        settle(cx);
        let names = workspace.read_with(cx, |this, _| {
            this.doc()
                .map(|doc| doc.models().into_iter().map(|m| m.2).collect::<Vec<_>>())
                .unwrap_or_default()
        });
        assert!(names.contains(&"Fluxo".to_string()), "{names:?} {second}");
        assert!(workspace.read_with(cx, |this, _| this.panes.outline.rename.is_none()));
    }
}
