use crate::theme::tokens::{inset, space};
use std::rc::Rc;

use cardinal_core::{layout, Diagram, ElementKind};
use cardinal_i18n::tr;
use gpui::{
    canvas, div, list, prelude::*, px, AnyElement, Context, Entity, IntoElement, ParentElement,
    SharedString, Styled, Subscription, Window,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::scroll::Scrollbar;
use gpui_component::Disableable;
use gpui_kit_assets::IconName;

use crate::library::{self, Item};
use crate::render::paint::{self, View};
use crate::render::scene::{self, Paint};
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::{Tone, Workspace};

/// Width and height of an item's preview in the library panel.
const THUMB: (f32, f32) = (72.0, 52.0);

/// A library item name being edited in place.
pub struct LibraryRename {
    pub index: usize,
    pub input: Entity<InputState>,
    _sub: Subscription,
}

/// Scales diagram `diagram` to fit `bounds`, never past its real size.
fn fit(diagram: &Diagram, bounds: gpui::Bounds<gpui::Pixels>) -> View {
    let rect = scene::bounds(diagram);
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let pad = 5.0;
    let zoom = ((w - pad * 2.0) / rect.w.max(1.0))
        .min((h - pad * 2.0) / rect.h.max(1.0))
        .min(1.0);
    View {
        ox: f32::from(bounds.origin.x) + (w - rect.w * zoom) / 2.0 - rect.x * zoom,
        oy: f32::from(bounds.origin.y) + (h - rect.h * zoom) / 2.0 - rect.y * zoom,
        zoom,
    }
}

impl Workspace {
    /// Rereads the library, which another window may have changed.
    pub fn reload_library(&mut self) {
        self.library = library::load(self.settings.space_dir());
    }

    /// Saves the selection as a new library item, named after its first text.
    pub fn save_to_library(&mut self, cx: &mut Context<Self>) {
        self.reload_library();
        let number = self.library.len() + 1;
        let Some(doc) = self.doc() else { return };
        let diagram = &doc.diagram;
        let name = library::suggest_name(diagram, &doc.selection)
            .unwrap_or_else(|| tr!("side.library_item_n", n = number));
        let Some(item) = Item::from_selection(diagram, &doc.selection, name) else {
            self.say(
                crate::workspace::said!(tr!("side.library_pick_first")),
                Tone::Info,
            );
            cx.notify();
            return;
        };
        let msg = tr!("side.library_saved", name = item.name);
        self.library.push(item);
        self.persist_library();
        self.say(msg, Tone::Info);
        cx.notify();
    }

    /// Adds a copy of library item `index` in the middle of the visible canvas, on the active layer, as one undo step, and selects it.
    pub fn insert_from_library(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(item) = self.library.get(index).cloned() else {
            return;
        };
        let bounds = self.canvas_bounds.get();
        let mid = self.to_diagram(bounds.center());
        let Some(doc) = self.doc_mut() else { return };
        let size = layout::extent(&item.diagram()).unwrap_or_default();
        let (dx, dy) = (
            (mid.x - size.w / 2.0).round(),
            (mid.y - size.h / 2.0).round(),
        );
        let layer = doc.layer;
        let mut picked = Vec::new();
        doc.edit(tr!("side.edit.insert_item"), |diagram| {
            let fresh = layout::clone_remapped(&item.elements, diagram.next_id().0, dx, dy);
            picked = fresh
                .iter()
                .filter(|e| !matches!(e.kind, ElementKind::Cardinality(_)))
                .filter(|e| e.owner.is_none() && e.parent.is_none())
                .map(|e| e.id)
                .collect();
            let ids: Vec<_> = fresh.iter().map(|e| e.id).collect();
            diagram.elements.extend(fresh.into_iter().map(|mut e| {
                e.layer = layer;
                e
            }));
            diagram.adopt(&ids);
        });
        doc.select(picked);
        self.inspector.invalidate();
        cx.notify();
    }

    /// Asks before deleting library item `index`, which no undo brings back.
    fn remove_from_library(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.library.get(index).map(|i| i.name.clone()) else {
            return;
        };
        let confirm = crate::panels::confirm::Confirm::new(
            tr!("side.library_delete_title"),
            tr!("side.library_delete_detail", name = name),
            vec![
                (tr!("side.library_delete_confirm"), Kind::Danger),
                (tr!("shell.cancel"), Kind::Quiet),
            ],
            1,
            move |this, choice, _, cx| {
                if choice == 0 && index < this.library.len() {
                    this.library.remove(index);
                    this.persist_library();
                    cx.notify();
                }
            },
        );
        self.ask(confirm, window, cx);
    }

    /// Writes the library to disk, telling the user when that fails.
    fn persist_library(&mut self) {
        if let Err(error) = library::save(self.settings.space_dir(), &self.library) {
            self.say(
                crate::workspace::said!(tr!("side.library_save_failed", error = error)),
                Tone::Error,
            );
        }
    }

    /// Starts editing the name of library item `index` in place.
    fn rename_library_item(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.library.get(index).map(|i| i.name.clone()) else {
            return;
        };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut Workspace, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.finish_library_rename(cx);
                }
            },
        );
        input.update(cx, |s, cx| s.focus(window, cx));
        self.library_rename = Some(LibraryRename {
            index,
            input,
            _sub: sub,
        });
        cx.notify();
    }

    /// Applies the name being edited, unless it is blank.
    fn finish_library_rename(&mut self, cx: &mut Context<Self>) {
        let Some(library_rename) = self.library_rename.take() else {
            return;
        };
        let name = library_rename.input.read(cx).value().trim().to_string();
        if let Some(item) = self
            .library
            .get_mut(library_rename.index)
            .filter(|_| !name.is_empty())
        {
            item.name = name;
            self.persist_library();
        }
        cx.notify();
    }

    /// Asks for a draw.io library file and adds its shapes to the library.
    #[cfg(not(target_family = "wasm"))]
    fn import_library(&mut self, cx: &mut Context<Self>) {
        let dlg = rfd::AsyncFileDialog::new()
            .set_title(tr!("side.library_import"))
            .add_filter(tr!("side.library_filter"), &["xml"]);
        cx.spawn(async move |this, cx| {
            let Some(file_handle) = dlg.pick_file().await else {
                return;
            };
            let text = String::from_utf8_lossy(&file_handle.read().await).into_owned();
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| this.add_library_text(&text, cx));
            }
        })
        .detach();
    }

    /// Adds the shapes of draw.io library `text`, naming untitled ones by number.
    #[cfg(not(target_family = "wasm"))]
    fn add_library_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let entries = match cardinal_drawio::read_library(text) {
            Ok(read) => read,
            Err(error) => {
                self.say(
                    crate::workspace::said!(tr!("workspace.import_failed", error = error)),
                    Tone::Error,
                );
                cx.notify();
                return;
            }
        };
        self.reload_library();
        let mut added = 0;
        for (title, diagram) in entries {
            let number = self.library.len() + 1;
            let name = if title.trim().is_empty() {
                tr!("side.library_item_n", n = number)
            } else {
                title
            };
            if let Some(item) = Item::from_elements(name, diagram.kind, diagram.elements) {
                self.library.push(item);
                added += 1;
            }
        }
        self.persist_library();
        self.say(
            crate::workspace::said!(cardinal_i18n::tr_n!("side.library_imported_n", added)),
            Tone::Info,
        );
        cx.notify();
    }

    /// Asks where to save the library as a draw.io library file, then writes it.
    #[cfg(not(target_family = "wasm"))]
    fn export_library(&mut self, cx: &mut Context<Self>) {
        let suggested = dirs::document_dir()
            .unwrap_or_default()
            .join(format!("{}.xml", tr!("side.library")));
        self.ask_save_dialog(
            tr!("side.library_export"),
            tr!("side.library_filter"),
            &["xml"],
            suggested,
            cx,
            |this, path, cx| {
                let ds: Vec<_> = this
                    .library
                    .iter()
                    .map(|i| (i.name.as_str(), i.diagram()))
                    .collect();
                let pairs: Vec<_> = ds.iter().map(|(n, d)| (*n, d)).collect();
                match cardinal_core::atomic::write_atomic(
                    &path,
                    cardinal_drawio::write_library(&pairs).as_bytes(),
                ) {
                    Ok(()) => this.say(
                        crate::workspace::said!(tr!("side.library_exported")),
                        Tone::Info,
                    ),
                    Err(error) => this.say(
                        crate::workspace::said!(tr!("workspace.export_failed", error = error)),
                        Tone::Error,
                    ),
                }
                cx.notify();
            },
        );
    }

    /// Buttons that import a draw.io library and export this one as a draw.io library.
    #[cfg(not(target_family = "wasm"))]
    fn library_file_actions(&self, tokens: &Tokens, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut out = vec![ui::button(
            tokens,
            "lib-import",
            tr!("side.library_import"),
            Kind::Quiet,
        )
        .on_click(cx.listener(|this, _, _, cx| this.import_library(cx)))
        .into_any_element()];
        if !self.library.is_empty() {
            out.push(
                ui::button(
                    tokens,
                    "lib-export",
                    tr!("side.library_export"),
                    Kind::Quiet,
                )
                .on_click(cx.listener(|this, _, _, cx| this.export_library(cx)))
                .into_any_element(),
            );
        }
        out
    }

    /// No file dialogs on the web, so no import or export there.
    #[cfg(target_family = "wasm")]
    fn library_file_actions(&self, _t: &Tokens, _cx: &mut Context<Self>) -> Vec<AnyElement> {
        Vec::new()
    }

    /// The library panel: the saved items with a preview each, and the actions that add to it. Only the rows in view
    /// are built, because every row paints a preview of its diagram.
    pub fn render_library(&mut self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.library.len() + 1;
        let state = self.panes.library_list.clone();
        let old = state.item_count();
        if old == 0 {
            state
                .reset_with_uniform_height(rows, px(THUMB.1 + 2.0 * inset::CONTROL + space::TIGHT));
        } else if old != rows {
            state.splice(0..old, rows);
        }
        let workspace = cx.entity();
        let tokens = *tokens;
        div()
            .id("library")
            .flex_1()
            .min_h(px(0.0))
            .relative()
            .child(
                list(state.clone(), move |ix, _, cx| {
                    ui::list_row(
                        workspace.update(cx, |this, cx| this.library_entry(ix, rows, &tokens, cx)),
                    )
                })
                .size_full(),
            )
            .child(Scrollbar::new(&state))
    }

    /// Row `ix` of the library list: the actions on top, then one item per row.
    fn library_entry(
        &mut self,
        ix: usize,
        rows: usize,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = div().px(px(inset::PANEL));
        let Some(item) = ix.checked_sub(1) else {
            let picked = self.doc().is_some_and(|d| !d.selection.is_empty());
            let actions = div()
                .flex()
                .flex_wrap()
                .gap(px(space::RELATED))
                .child(
                    ui::button(tokens, "lib-save", tr!("side.library_save"), Kind::Quiet)
                        .when(!picked, |b| b.opacity(0.5))
                        .on_click(cx.listener(|this, _, _, cx| this.save_to_library(cx))),
                )
                .children(self.library_file_actions(tokens, cx));
            let alone = rows == 1;
            return body
                .pt(px(inset::PANEL))
                .pb(px(if alone { space::SECTIONS } else { space::ROWS }))
                .child(actions)
                .into_any_element();
        };
        body.when(ix + 1 < rows, |d| d.pb(px(space::TIGHT)))
            .when(ix + 1 == rows, |d| d.pb(px(space::GROUPS)))
            .child(self.library_row(tokens, item, cx))
            .into_any_element()
    }

    /// One library item: its preview, its name or the box renaming it, and rename and delete buttons. A click inserts it.
    fn library_row(&self, tokens: &Tokens, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let item = &self.library[i];
        let diagram = item.diagram();
        let prims = Rc::new(scene::build(&diagram, &Paint::plain(tokens)));
        let editing = self.library_rename.as_ref().filter(|r| r.index == i);
        let name: AnyElement = match editing {
            Some(draft) => div()
                .flex_1()
                .child(ui::input(&draft.input).aria_label(tr!("side.library_rename")))
                .into_any_element(),
            None => div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .child(SharedString::from(item.name.clone()))
                .into_any_element(),
        };
        let renaming = editing.is_some();
        let pick = ui::plain_button(SharedString::from(format!("lib-item-{i}")))
            .disabled(renaming)
            .flex_1()
            .min_w(px(0.0))
            .p(px(inset::CONTROL))
            .flex()
            .items_center()
            .gap(px(space::RELATED))
            .rounded(ui::radius(ui::Component::ListRow))
            .on_click(cx.listener(move |this, _, _, cx| this.insert_from_library(i, cx)))
            .child(
                div()
                    .w(px(THUMB.0))
                    .h(px(THUMB.1))
                    .flex_none()
                    .rounded(ui::radius(ui::Component::Chip))
                    .bg(tokens.sheet)
                    .border_1()
                    .border_color(tokens.hairline)
                    .overflow_hidden()
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                let view = fit(&diagram, bounds);
                                window.with_content_mask(
                                    Some(gpui::ContentMask { bounds }),
                                    |window| paint::paint(&prims, &view, window, cx),
                                );
                            },
                        )
                        .size_full(),
                    ),
            )
            .child(name);
        div()
            .flex()
            .items_center()
            .gap(px(space::TIGHT))
            .text_size(ui::text_size(ui::TextRole::Control))
            .child(pick)
            .child(
                ui::icon_button(
                    tokens,
                    SharedString::from(format!("lib-ren-{i}")),
                    IconName::Pencil,
                    false,
                )
                .tooltip(tr!("side.library_rename"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.rename_library_item(i, window, cx);
                })),
            )
            .child(
                ui::icon_button(
                    tokens,
                    SharedString::from(format!("lib-del-{i}")),
                    IconName::Trash,
                    false,
                )
                .tooltip(tr!("side.library_delete"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.remove_from_library(i, window, cx);
                })),
            )
            .into_any_element()
    }
}
