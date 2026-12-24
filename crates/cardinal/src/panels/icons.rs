use crate::theme::tokens::{inset, space};
use std::sync::Arc;

use cardinal_core::project::IconProblem;
use cardinal_core::{edit, extra, shapes, IconQuery, Point};
use cardinal_i18n::tr;
use gpui::{
    div, img, prelude::*, px, App, Context, Entity, ImageSource, IntoElement, ObjectFit, Render,
    RenderImage, SharedString, Styled, WeakEntity, Window,
};
use gpui_component::list::{List, ListDelegate, ListItem, ListState};
use gpui_component::IndexPath;
use gpui_kit_assets::IconName;

use crate::render::paint::icon_picture;
use crate::render::services::{self, Icon, ServiceIcon, ICONS};
use crate::shell::start::parts::{empty, Illustration};
use crate::theme::Tokens;
use crate::ui;
use crate::ui::TextRoleExt as _;
use crate::workspace::Workspace;

/// The sets the filter offers after "all", as they are named in the manifest.
pub const SETS: [&str; 6] = ["general", "aws", "azure", "gcp", "k8s", "brands"];
/// Side of an icon's cell in the grid.
const CELL: f32 = 46.0;
/// Cells in a row of the grid.
const COLUMNS: usize = 5;
/// Side of the picture in a cell, drawn at twice its size for sharp high-density screens.
const PICTURE: f32 = 30.0;
/// Side of the picture that follows the pointer while an icon is dragged.
const GHOST: f32 = 44.0;

/// The icon being dragged from the panel to the canvas.
#[derive(Clone)]
pub struct IconDrag(pub Icon);

/// What follows the pointer while an icon is dragged.
struct IconGhost {
    picture: Option<Arc<RenderImage>>,
}

impl Render for IconGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size(px(GHOST))
            .children(self.picture.clone().map(|picture| {
                img(ImageSource::Render(picture))
                    .size(px(GHOST))
                    .object_fit(ObjectFit::Contain)
            }))
    }
}

/// How many bundled icons answer `query`, per set of [`SETS`].
pub fn set_counts(query: &IconQuery) -> [usize; SETS.len()] {
    let mut counts = [0; SETS.len()];
    for icon in ICONS
        .iter()
        .filter(|i| query.matches(i.label, i.category, i.id))
    {
        if let Some(i) = SETS.iter().position(|set| *set == icon.set) {
            counts[i] += 1;
        }
    }
    counts
}

/// The bundled icons that answer `query` in `set` (an index of [`SETS`] plus one; 0 for every set), in manifest order.
pub fn found(query: &IconQuery, set: usize) -> Vec<&'static ServiceIcon> {
    let set = set.checked_sub(1).and_then(|i| SETS.get(i));
    ICONS
        .iter()
        .filter(|i| set.is_none_or(|s| i.set == *s))
        .filter(|i| query.matches(i.label, i.category, i.id))
        .collect()
}

/// The open project's own icons whose name answers `query`, in the order they were added.
pub fn found_in_project(query: &IconQuery) -> Vec<Icon> {
    services::project_icons()
        .into_iter()
        .filter(|icon| query.matches(icon.label(), "", icon.id()))
        .collect()
}

/// The name and SVG text of the icon file `file` holding `bytes`: the file's stem and its text, when that is an SVG
/// document Cardinal draws and no larger than [`cardinal_core::project::MAX_ICON_BYTES`].
pub fn read_custom_icon(file: &str, bytes: Vec<u8>) -> Result<(String, String), IconProblem> {
    if bytes.len() > cardinal_core::project::MAX_ICON_BYTES {
        return Err(IconProblem::TooLarge);
    }
    let svg = String::from_utf8(bytes).map_err(|_| IconProblem::NotSvg)?;
    cardinal_core::project::check_icon(&svg)?;
    if !services::readable(&svg) {
        return Err(IconProblem::NotSvg);
    }
    let name = std::path::Path::new(file)
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    Ok((name, svg))
}

/// Feeds the kit's list with the icons in rows. The workspace refreshes `rows` on every render.
pub struct IconsDelegate {
    workspace: WeakEntity<Workspace>,
    rows: Vec<Vec<&'static ServiceIcon>>,
}

impl IconsDelegate {
    pub fn new(workspace: WeakEntity<Workspace>) -> Self {
        Self {
            workspace,
            rows: Vec::new(),
        }
    }
}

/// One cell of the grid: the icon's picture, which a click inserts and a drag carries to the canvas.
fn cell(icon: Icon, prefix: &str, workspace: &WeakEntity<Workspace>) -> impl IntoElement {
    let fitted = crate::assets::optics(&format!("services/{}", icon.id())).fit(PICTURE);
    let picture = icon_picture(&icon, (fitted.side * 2.0) as u32);
    let workspace = workspace.clone();
    let id = SharedString::from(format!("{prefix}-{}", icon.id()));
    let label = SharedString::from(icon.label().to_string());
    div()
        .id(SharedString::from(format!("{id}-drag")))
        .on_drag(IconDrag(icon.clone()), |drag, _, _, cx| {
            let picture = icon_picture(&drag.0, (GHOST * 2.0) as u32);
            cx.new(|_| IconGhost { picture })
        })
        .child(
            ui::plain_button(id)
                .size(px(CELL))
                .flex()
                .items_center()
                .justify_center()
                .rounded(ui::radius(ui::Component::ListRow))
                .tooltip(label)
                .on_click(move |_, window, cx| {
                    if let Some(workspace) = workspace.upgrade() {
                        let icon = icon.clone();
                        workspace.update(cx, |this, cx| this.insert_icon(icon, window, cx));
                    }
                })
                .children(picture.map(|p| {
                    img(ImageSource::Render(p))
                        .size(px(fitted.side))
                        .relative()
                        .left(px(fitted.dx))
                        .top(px(fitted.dy))
                        .object_fit(ObjectFit::Contain)
                })),
        )
}

impl ListDelegate for IconsDelegate {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &App) -> usize {
        self.rows.len()
    }

    fn render_item(
        &mut self,
        ix: IndexPath,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let row = self.rows.get(ix.row)?;
        Some(
            ListItem::new(SharedString::from(format!("icon-row-{}", ix.row)))
                .h(px(CELL + 2.0))
                .px_0()
                .child(
                    div().flex().gap(px(space::TIGHT)).children(
                        row.iter()
                            .map(|icon| cell(Icon::Bundled(icon), "icon", &self.workspace)),
                    ),
                ),
        )
    }

    fn set_selected_index(
        &mut self,
        _: Option<IndexPath>,
        _: &mut Window,
        _: &mut Context<ListState<Self>>,
    ) {
    }
}

impl Workspace {
    /// The search of the icons panel.
    fn icon_query(&self, cx: &App) -> IconQuery {
        IconQuery::new(&self.panes.icon_search.read(cx).value())
    }

    /// Adds `icon` to the canvas centered on `at` on the current layer, labelled with its product name, inside the
    /// container that lies there, and opens its label for editing.
    ///
    /// In system design the service comes as the shape that plays its part, such as a bucket for S3, bound to it;
    /// elsewhere as its bare icon.
    pub fn place_icon(
        &mut self,
        icon: Icon,
        at: Point,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let system = self.doc().is_some_and(|d| {
            crate::kinds::ui(d.diagram.kind).services == crate::kinds::Services::Shapes
        });
        let Some(def) = shapes::def(icon.shape(system)) else {
            return;
        };
        let Some(doc) = self.doc_mut() else { return };
        let layer = doc.layer;
        let mut made = None;
        doc.edit(tr!("side.edit.insert_icon"), |diagram| {
            let id = edit::create_shape(diagram, def, at);
            if let Some(element) = diagram.get_mut(id) {
                element.text = icon.label().to_string();
                element.extra.insert(extra::ICON.into(), icon.id().into());
                element.layer = layer;
            }
            diagram.adopt(&[id]);
            made = Some(id);
        });
        doc.select(made.into_iter().collect());
        self.settings.push_recent_icon(icon.id());
        self.inspector.invalidate();
        if let Some(id) = made {
            self.edit_text_of(id, window, cx);
        }
        cx.notify();
    }

    /// Adds `icon` to the middle of the canvas; while the panel picks a service for a shape, binds that shape instead.
    pub fn insert_icon(&mut self, icon: Icon, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.panes.icon_target.take() {
            self.bind_service(id, icon, cx);
            return;
        }
        let spot = self
            .panes
            .icon_at
            .take()
            .unwrap_or_else(|| self.to_diagram(self.canvas_bounds.get().center()));
        self.place_icon(icon, spot, window, cx);
    }

    /// Drops a dragged icon where the pointer is.
    pub fn drop_icon(&mut self, icon: Icon, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.to_diagram(window.mouse_position());
        self.place_icon(icon, at, window, cx);
    }

    /// The note on top of the grid while the panel picks the service of a shape, naming it, with a way out.
    fn picking_banner(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let id = self.panes.icon_target?;
        let name = self
            .doc()?
            .diagram
            .get(id)?
            .text
            .lines()
            .next()
            .unwrap_or("")
            .to_string();
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(space::INSIDE))
                .px(px(inset::CONTROL))
                .py(px(inset::CONTROL))
                .rounded(ui::radius(ui::Component::ListRow))
                .bg(tokens.recessed)
                .text_size(ui::text_size(ui::TextRole::Control))
                .text_color(tokens.text)
                .child(
                    div()
                        .flex_1()
                        .child(tr!("side.icons_pick_for", name = name)),
                )
                .child(
                    ui::button(
                        tokens,
                        "icon-pick-cancel",
                        tr!("workspace.cancel"),
                        ui::Kind::Quiet,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.cancel_pick_service(cx))),
                )
                .into_any_element(),
        )
    }

    /// The chips that filter by set, each with how many icons it holds for the search.
    fn icon_chips(
        &self,
        tokens: &Tokens,
        query: &IconQuery,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let counts = set_counts(query);
        let names = [
            tr!("side.icons_general"),
            "AWS",
            "Azure",
            "GCP",
            "Kubernetes",
            tr!("side.icons_brands"),
        ];
        let all = (tr!("side.icons_all"), counts.iter().sum::<usize>());
        let chips = std::iter::once(all)
            .chain(names.into_iter().zip(counts))
            .enumerate()
            .map(|(i, (name, count))| {
                let on = self.panes.icon_set == i;
                ui::picked(
                    ui::plain_button(SharedString::from(format!("icon-set-{i}"))),
                    tokens,
                    on,
                )
                .h(ui::height(ui::Control::Chip))
                .px(px(inset::CONTROL))
                .rounded(ui::radius(ui::Component::Chip))
                .when(!on, |chip| chip.bg(tokens.recessed))
                .text_color(if on { tokens.text } else { tokens.text_muted })
                .text_role(ui::TextRole::Chip)
                .toggled(on)
                .child(SharedString::from(format!("{name} {count}")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.panes.icon_set = i;
                    cx.notify();
                }))
            });
        div()
            .flex()
            .flex_wrap()
            .gap(px(space::TIGHT))
            .children(chips)
    }

    /// The icons placed last, as a row of cells.
    fn recent_icons(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let icons: Vec<Icon> = self
            .settings
            .recent_icons
            .iter()
            .filter_map(|id| services::resolve(id))
            .collect();
        if icons.is_empty() {
            return None;
        }
        let workspace = cx.weak_entity();
        Some(
            div()
                .flex()
                .flex_col()
                .child(ui::section_label(tokens, tr!("side.icons_recent")))
                .child(
                    div().flex().flex_wrap().gap(px(space::TIGHT)).children(
                        icons
                            .into_iter()
                            .map(|icon| cell(icon, "recent", &workspace)),
                    ),
                )
                .into_any_element(),
        )
    }

    /// The open project's own icons that answer the search, under a title with the button that imports more; shown
    /// while no set is picked, and while searching only when some answer.
    fn project_icons(
        &self,
        tokens: &Tokens,
        mine: Vec<Icon>,
        browsing: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        if self.panes.icon_set != 0 || (mine.is_empty() && !browsing) {
            return None;
        }
        let workspace = cx.weak_entity();
        Some(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_end()
                        .justify_between()
                        .child(ui::section_label(tokens, tr!("side.icons_project")))
                        .child(
                            ui::button(
                                tokens,
                                "icons-import",
                                tr!("side.icons_import"),
                                ui::Kind::Quiet,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.pick_custom_icons(cx))),
                        ),
                )
                .child(
                    div().flex().flex_wrap().gap(px(space::TIGHT)).children(
                        mine.into_iter()
                            .map(|icon| cell(icon, "project", &workspace)),
                    ),
                )
                .into_any_element(),
        )
    }

    /// Asks for SVG files and adds each to the project's own icons, named after the file.
    pub fn pick_custom_icons(&mut self, cx: &mut Context<Self>) {
        let dlg = rfd::AsyncFileDialog::new()
            .set_title(tr!("side.icons_import"))
            .add_filter("SVG", &["svg"]);
        cx.spawn(async move |this, cx| {
            let Some(handles) = dlg.pick_files().await else {
                return;
            };
            let mut files = Vec::new();
            for handle in handles {
                files.push((handle.file_name(), handle.read().await));
            }
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| this.add_custom_icons(files, cx));
            }
        })
        .detach();
    }

    /// Adds the SVG `files`, given as name and bytes, to the open project's own icons in one change, and says why
    /// the first one that cannot be an icon was left out.
    pub fn add_custom_icons(&mut self, files: Vec<(String, Vec<u8>)>, cx: &mut Context<Self>) {
        let mut icons = Vec::new();
        let mut refused = None;
        for (file, bytes) in files {
            match read_custom_icon(&file, bytes) {
                Ok(icon) => icons.push(icon),
                Err(problem) => {
                    refused.get_or_insert((file, problem));
                }
            }
        }
        if let Some((file, problem)) = refused {
            let said = match problem {
                IconProblem::TooLarge => {
                    crate::workspace::said!(tr!("side.icons_too_large", file = file))
                }
                IconProblem::NotSvg => {
                    crate::workspace::said!(tr!("side.icons_not_svg", file = file))
                }
            };
            self.say(said, crate::workspace::Tone::Error);
        }
        if let Some(doc) = self.doc_mut().filter(|_| !icons.is_empty()) {
            doc.edit_project(|project| {
                for (name, svg) in icons {
                    project.add_icon(&name, svg);
                }
            });
        }
        cx.notify();
    }

    /// The icons panel: a search box, the set filter, the project's own icons, the recent icons and a grid of the
    /// matching icons; a click inserts one and a drag carries it to the canvas.
    pub fn render_icons(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.icon_query(cx);
        let shown = found(&query, self.panes.icon_set);
        let mine = found_in_project(&query);
        let none = shown.is_empty() && (mine.is_empty() || self.panes.icon_set != 0);
        let rows: Vec<Vec<&'static ServiceIcon>> =
            shown.chunks(COLUMNS).map(<[_]>::to_vec).collect();
        let list: Entity<ListState<IconsDelegate>> = self.panes.icon_list.clone();
        list.update(cx, |state, cx| {
            let delegate = state.delegate_mut();
            delegate.rows = rows;
            cx.notify();
        });
        let browsing = query.is_empty() && self.panes.icon_set == 0;
        div()
            .id("icons")
            .size_full()
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .px(px(inset::PANEL))
            .pt(px(inset::PANEL))
            .pb(px(inset::PANEL))
            .child(ui::input(&self.panes.icon_search).prefix(ui::icon_sized(
                IconName::Search,
                tokens.text_muted,
                ui::Region::Field,
            )))
            .child(self.icon_chips(tokens, &query, cx))
            .children(self.picking_banner(tokens, cx))
            .children(self.project_icons(tokens, mine, browsing, cx))
            .children(browsing.then(|| self.recent_icons(tokens, cx)).flatten())
            .child(if none {
                empty(tokens, Illustration::NoResult, tr!("side.icons_none"), None)
            } else {
                div()
                    .id("icons-grid")
                    .flex_1()
                    .min_h(px(0.0))
                    .child(List::new(&list))
                    .into_any_element()
            })
    }
}

#[cfg(test)]
mod tests;
