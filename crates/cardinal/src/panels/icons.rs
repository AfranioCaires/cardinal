use cardinal_core::{edit, extra, shapes};
use cardinal_i18n::tr;
use gpui::{
    div, img, prelude::*, px, App, Context, ImageSource, IntoElement, ObjectFit, SharedString,
    Styled,
};
use gpui_component::input::Input;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::Sizable as _;
use gpui_kit_assets::IconName;

use crate::render::paint::icon_picture;
use crate::render::services::{ServiceIcon, ICONS};
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// The sets the filter offers, after "all".
const SETS: [&str; 4] = ["aws", "azure", "gcp", "brands"];
/// Side of an icon's cell in the grid.
const CELL: f32 = 46.0;
/// Side of the picture in a cell, drawn at twice its size for sharp high-density screens.
const PICTURE: f32 = 30.0;

/// Whether `icon` matches the lowercase search `text`, by product name, category or id.
fn matches(icon: &ServiceIcon, text: &str) -> bool {
    text.is_empty()
        || icon.label.to_lowercase().contains(text)
        || icon.category.contains(text)
        || icon.id.contains(text)
}

impl Workspace {
    /// The icons matching the search box and the chosen set, in manifest order.
    fn shown_icons(&self, cx: &App) -> Vec<&'static ServiceIcon> {
        let text = self
            .panes
            .icon_search
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let set = self.panes.icon_set.checked_sub(1).map(|i| SETS[i]);
        ICONS
            .iter()
            .filter(|i| set.is_none_or(|s| i.set == s))
            .filter(|i| matches(i, &text))
            .collect()
    }

    /// Adds `icon` to the middle of the canvas on the current layer, labelled with its product name, and selects it.
    ///
    /// In system design the service comes as the shape that plays its part, such as a bucket for S3, bound to it;
    /// elsewhere as its bare icon. While the panel picks a service for a shape, the click binds that shape instead.
    pub fn insert_icon(&mut self, icon: &'static ServiceIcon, cx: &mut Context<Self>) {
        if let Some(id) = self.panes.icon_target.take() {
            self.bind_service(id, icon, cx);
            return;
        }
        let system = self.doc().is_some_and(|d| {
            crate::kinds::ui(d.diagram.kind).services == crate::kinds::Services::Shapes
        });
        let Some(def) = shapes::def(icon.shape(system)) else {
            return;
        };
        let mid = self.to_diagram(self.canvas_bounds.get().center());
        let Some(doc) = self.doc_mut() else { return };
        let layer = doc.layer;
        let mut made = None;
        doc.edit(tr!("side.edit.insert_icon"), |diagram| {
            let id = edit::create_shape(diagram, def, mid);
            if let Some(element) = diagram.get_mut(id) {
                element.text = icon.label.to_string();
                element.extra.insert(extra::ICON.into(), icon.id.into());
                element.layer = layer;
            }
            made = Some(id);
        });
        doc.select(made.into_iter().collect());
        self.inspector.invalidate();
        cx.notify();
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
                .gap(px(6.0))
                .px(px(8.0))
                .py(px(6.0))
                .rounded(px(6.0))
                .bg(tokens.accent_wash)
                .text_size(px(12.0))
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

    /// The icons panel: a search box, the set filter and a grid of the matching icons; a click inserts one.
    pub fn render_icons(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.shown_icons(cx);
        let me = cx.entity().downgrade();
        let sets = [
            tr!("side.icons_all"),
            "AWS",
            "Azure",
            "GCP",
            tr!("side.icons_brands"),
        ];
        let filter = ui::segmented(
            tokens,
            "icon-set",
            &sets,
            self.panes.icon_set,
            move |i, _, cx| {
                me.update(cx, |this, cx| {
                    this.panes.icon_set = i;
                    cx.notify();
                })
                .ok();
            },
        );
        let hov = tokens.hover;
        let cells = shown.iter().map(|icon| {
            let icon: &'static ServiceIcon = icon;
            let picture = icon_picture(icon.id, (PICTURE * 2.0) as u32);
            div()
                .id(SharedString::from(format!("icon-{}", icon.id)))
                .size(px(CELL))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .cursor_pointer()
                .hover(move |s| s.bg(hov))
                .tooltip(move |w, cx| {
                    gpui_component::tooltip::Tooltip::new(icon.label).build(w, cx)
                })
                .on_click(cx.listener(move |this, _, _, cx| this.insert_icon(icon, cx)))
                .children(picture.map(|p| {
                    img(ImageSource::Render(p))
                        .size(px(PICTURE))
                        .object_fit(ObjectFit::Contain)
                }))
        });
        let grid = div().flex().flex_wrap().gap(px(2.0)).children(cells);
        let empty = shown.is_empty();
        div()
            .id("icons")
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .px(px(10.0))
            .pt(px(10.0))
            .pb(px(16.0))
            .overflow_y_scrollbar()
            .child(Input::new(&self.panes.icon_search).small().prefix(ui::icon(
                IconName::Search,
                tokens.text_muted,
                13.0,
            )))
            .child(filter)
            .children(self.picking_banner(tokens, cx))
            .child(grid)
            .when(empty, |d| {
                d.child(
                    div()
                        .px(px(4.0))
                        .text_size(px(12.0))
                        .text_color(tokens.text_muted)
                        .child(tr!("side.icons_none")),
                )
            })
            .child(
                div()
                    .px(px(4.0))
                    .text_size(px(11.5))
                    .text_color(tokens.text_faint)
                    .child(tr!("side.icons_hint")),
            )
    }
}
