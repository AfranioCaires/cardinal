use std::sync::Arc;

use cardinal_i18n::{tr, tr_n};
use gpui::{
    canvas, div, fill, img, point, prelude::*, px, size, Bounds, ClipboardItem, Context, Image,
    ImageFormat, IntoElement, KeyDownEvent, ObjectFit, ParentElement, Pixels, SharedString, Styled,
    Window,
};

use crate::io;
use crate::render::export::{self, ImageOptions};
use crate::theme::Tokens;
use crate::ui::{self, Kind};
use crate::workspace::{Tone, Workspace};

/// Room the preview may take in the dialog, in pixels.
const PREVIEW: (f32, f32) = (512.0, 260.0);

/// Export choices kept from one opening of the dialog to the next.
#[derive(Clone, Copy, Debug)]
pub struct ExportPrefs {
    pub png: bool,
    pub transparent: bool,
    /// PNG pixels per diagram unit: 1, 2 or 3.
    pub scale: u8,
    pub embed: bool,
}

impl Default for ExportPrefs {
    fn default() -> Self {
        Self {
            png: true,
            transparent: false,
            scale: 2,
            embed: true,
        }
    }
}

/// The open export dialog.
pub struct ExportDialog {
    /// Exports the selection and what is attached to it instead of the whole diagram.
    pub selection: bool,
    preview: Option<Arc<Image>>,
}

/// Paints `bounds` with the light gray checkerboard that stands for transparency.
fn checkers(bounds: Bounds<Pixels>, window: &mut Window) {
    const CELL: f32 = 8.0;
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let (cols, rows) = ((w / CELL).ceil() as usize, (h / CELL).ceil() as usize);
    for (row, column) in (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))) {
        if (row + column) % 2 == 0 {
            continue;
        }
        let origin = bounds.origin + point(px(column as f32 * CELL), px(row as f32 * CELL));
        window.paint_quad(fill(
            Bounds::new(origin, size(px(CELL), px(CELL))),
            gpui::rgb(0xe6e7eb),
        ));
    }
}

impl Workspace {
    /// Opens the export dialog on PNG or SVG. It starts on the selection when there is one. Does nothing without a document.
    pub fn open_export(&mut self, png: bool, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let selection = !doc.selection.is_empty();
        self.export_prefs.png = png;
        self.export_dialog = Some(ExportDialog {
            selection,
            preview: None,
        });
        self.refresh_export_preview();
        cx.notify();
    }

    /// Closes the dialog without exporting.
    pub fn close_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.export_dialog = None;
        self.canvas_focus.focus(window, cx);
        cx.notify();
    }

    /// What the dialog's choices export from the active document.
    fn export_options(&self) -> ImageOptions {
        let selection = self.export_dialog.as_ref().is_some_and(|d| d.selection);
        ImageOptions {
            only: self
                .doc()
                .filter(|_| selection)
                .map(|doc| doc.selection.clone())
                .unwrap_or_default(),
            transparent: self.export_prefs.transparent,
            embed: self.export_prefs.embed,
        }
    }

    /// Renders the preview again for the current choices, small enough to fit the dialog.
    fn refresh_export_preview(&mut self) {
        let image_options = ImageOptions {
            embed: false,
            ..self.export_options()
        };
        let preview = self.doc().and_then(|doc| {
            let (w, h) = export::png_size(&doc.diagram, &image_options, 1.0);
            let fit = (PREVIEW.0 * 2.0 / w.max(1) as f32)
                .min(PREVIEW.1 * 2.0 / h.max(1) as f32)
                .min(2.0);
            let bytes = export::png_with(&doc.diagram, &image_options, fit).ok()?;
            Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)))
        });
        if let Some(export_dialog) = &mut self.export_dialog {
            export_dialog.preview = preview;
        }
    }

    /// Changes one of the remembered choices and redraws the preview.
    fn set_export_pref(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut ExportPrefs)) {
        change(&mut self.export_prefs);
        self.refresh_export_preview();
        cx.notify();
    }

    /// Asks where to save, then writes the image with the dialog's choices.
    pub fn save_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let (id, image_options, prefs) = (doc.id, self.export_options(), self.export_prefs);
        let ext = ["svg", "png"][prefs.png as usize];
        let sug = io::suggested_path(doc).with_extension(ext);
        self.close_export(window, cx);
        self.ask_save_path(
            tr!("workspace.export_image"),
            [tr!("workspace.image_svg"), tr!("workspace.image_png")][prefs.png as usize],
            &[ext],
            sug,
            cx,
            move |this, path, cx| {
                let Some(doc) = this.docs.iter().find(|d| d.id == id) else {
                    return;
                };
                let res = if prefs.png {
                    export::png_with(&doc.diagram, &image_options, prefs.scale as f32)
                        .and_then(|b| io::write_file(&path, &b))
                } else {
                    io::write_file(
                        &path,
                        export::svg_with(&doc.diagram, &image_options).as_bytes(),
                    )
                };
                match res {
                    Ok(()) => this.say(
                        tr!("workspace.image_exported", path = path.display()),
                        Tone::Ok,
                    ),
                    Err(error) => this.say(
                        tr!("workspace.export_failed", error = format!("{error:#}")),
                        Tone::Error,
                    ),
                }
                cx.notify();
            },
        );
    }

    /// Puts the image on the clipboard at the chosen scale, whatever the format, and closes the dialog.
    ///
    /// It goes as a PNG, which keeps transparency, and on Windows also as a bitmap for programs that read only that.
    fn copy_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let image_options = self.export_options();
        self.close_export(window, cx);
        self.copy_image_with(&image_options, cx);
    }

    /// Puts the selection, or the whole diagram when nothing is selected, on the clipboard as an image, skipping the
    /// export dialog. Uses the scale and background last chosen there.
    pub fn copy_image(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let image_options = ImageOptions {
            only: doc.selection.clone(),
            transparent: self.export_prefs.transparent,
            embed: false,
        };
        self.copy_image_with(&image_options, cx);
    }

    fn copy_image_with(&mut self, image_options: &ImageOptions, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let res = export::pixmap_with(&doc.diagram, image_options, self.export_prefs.scale as f32)
            .and_then(|pix| Ok((pix.encode_png()?, pix)));
        match res {
            Ok((bytes, _pix)) => {
                let image = Image::from_bytes(ImageFormat::Png, bytes);
                cx.write_to_clipboard(ClipboardItem::new_image(&image));
                #[cfg(windows)]
                crate::render::dib::add_to_clipboard(&crate::render::dib::encode(&_pix));
                self.say(tr!("workspace.image_copied"), Tone::Ok);
            }
            Err(error) => self.say(
                tr!("workspace.export_failed", error = format!("{error:#}")),
                Tone::Error,
            ),
        }
        cx.notify();
    }

    /// The export dialog over a dimmed window: preview, choices, then Copy image, Cancel and Save.
    pub(crate) fn render_export(
        &self,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let prefs = self.export_prefs;
        let dlg = self.export_dialog.as_ref();
        let selection = dlg.is_some_and(|d| d.selection);
        let picked = self.doc().map_or(0, |d| d.selection.len());
        let image_options = self.export_options();
        let size = self
            .doc()
            .map(|d| export::png_size(&d.diagram, &image_options, prefs.scale as f32))
            .unwrap_or_default();
        let ent = cx.entity();
        let pick = |set: fn(&mut Workspace, usize, &mut Context<Workspace>)| {
            let ent = ent.clone();
            move |i: usize, _: &mut Window, cx: &mut gpui::App| {
                ent.update(cx, |this, cx| set(this, i, cx));
            }
        };
        let whole = tr!("canvas.export_whole").to_string();
        let only = match picked {
            0 => tr!("canvas.export_selection").to_string(),
            n => tr_n!("canvas.export_selection_n", n),
        };
        let preview = div()
            .h(px(PREVIEW.1))
            .mx(px(20.0))
            .relative()
            .rounded(px(8.0))
            .border_1()
            .border_color(tokens.hairline)
            .bg(gpui::rgb(0xffffff))
            .when(prefs.transparent, |d| {
                d.child(
                    canvas(
                        |_, _, _| {},
                        |bounds, _, window, _| checkers(bounds, window),
                    )
                    .absolute()
                    .size_full(),
                )
            })
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .children(dlg.and_then(|d| d.preview.clone()).map(|image| {
                img(image)
                    .max_w(px(PREVIEW.0 - 16.0))
                    .max_h(px(PREVIEW.1 - 16.0))
                    .object_fit(ObjectFit::Contain)
            }));
        let caption = if prefs.png {
            tr!("canvas.export_pixels", w = size.0, h = size.1)
        } else {
            tr!("canvas.export_vector").to_string()
        };
        let label = |text: &str| {
            div()
                .w(px(96.0))
                .flex_none()
                .text_size(px(12.5))
                .text_color(tokens.text_muted)
                .child(SharedString::from(text.to_string()))
        };
        let row = |name: &str, control: gpui::AnyElement| {
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(label(name))
                .child(div().flex_1().child(control))
        };
        let choices = div()
            .px(px(20.0))
            .pt(px(14.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(row(
                tr!("canvas.export_format"),
                ui::segmented(
                    tokens,
                    "exp-format",
                    &["SVG", "PNG"],
                    prefs.png as usize,
                    pick(|this, i, cx| this.set_export_pref(cx, |p| p.png = i == 1)),
                ),
            ))
            .child(row(
                tr!("canvas.export_content"),
                ui::segmented(
                    tokens,
                    "exp-scope",
                    &[&whole, &only],
                    selection as usize,
                    pick(|this, i, cx| {
                        let has = this.doc().is_some_and(|d| !d.selection.is_empty());
                        if let Some(export_dialog) = &mut this.export_dialog {
                            export_dialog.selection = i == 1 && has;
                        }
                        this.refresh_export_preview();
                        cx.notify();
                    }),
                ),
            ))
            .when(prefs.png, |d| {
                d.child(row(
                    tr!("canvas.export_scale"),
                    ui::segmented(
                        tokens,
                        "exp-scale",
                        &["1×", "2×", "3×"],
                        prefs.scale as usize - 1,
                        pick(|this, i, cx| this.set_export_pref(cx, |p| p.scale = i as u8 + 1)),
                    ),
                ))
            })
            .child(div().pt(px(4.0)).child(ui::toggle(
                tokens,
                "exp-transparent",
                tr!("canvas.export_transparent"),
                prefs.transparent,
                true,
                cx.listener(|this, _, _, cx| {
                    this.set_export_pref(cx, |p| p.transparent = !p.transparent)
                }),
            )))
            .child(ui::toggle(
                tokens,
                "exp-embed",
                tr!("canvas.export_embed"),
                prefs.embed,
                true,
                cx.listener(|this, _, _, cx| this.set_export_pref(cx, |p| p.embed = !p.embed)),
            ))
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(tokens.text_faint)
                    .child(tr!("canvas.export_embed_hint")),
            );
        let footer = div()
            .px(px(20.0))
            .pt(px(18.0))
            .pb(px(18.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                ui::button(tokens, "exp-copy", tr!("canvas.export_copy"), Kind::Quiet)
                    .h(px(30.0))
                    .px(px(12.0))
                    .on_click(cx.listener(|this, _, window, cx| this.copy_export(window, cx))),
            )
            .child(div().flex_1())
            .child(
                ui::button(
                    tokens,
                    "exp-cancel",
                    tr!("canvas.export_cancel"),
                    Kind::Quiet,
                )
                .h(px(30.0))
                .px(px(12.0))
                .on_click(cx.listener(|this, _, window, cx| this.close_export(window, cx))),
            )
            .child(
                ui::button(tokens, "exp-save", tr!("canvas.export_save"), Kind::Primary)
                    .h(px(30.0))
                    .px(px(14.0))
                    .on_click(cx.listener(|this, _, window, cx| this.save_export(window, cx))),
            );
        let dialog = div()
            .id("export")
            .track_focus(&self.confirm_focus)
            .w(px(552.0))
            .max_w_full()
            .max_h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .bg(tokens.raised)
            .rounded(px(10.0))
            .border_1()
            .border_color(tokens.hairline_strong)
            .shadow(vec![gpui::BoxShadow {
                color: tokens.shadow,
                offset: gpui::point(px(0.0), px(12.0)),
                blur_radius: px(32.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                cx.stop_propagation();
                match ev.keystroke.key.as_str() {
                    "escape" => this.close_export(window, cx),
                    "enter" => this.save_export(window, cx),
                    _ => {}
                }
            }))
            .child(
                div()
                    .px(px(20.0))
                    .pt(px(18.0))
                    .pb(px(12.0))
                    .text_size(px(15.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(tr!("canvas.export_title")),
            )
            .child(preview)
            .child(
                div()
                    .px(px(20.0))
                    .pt(px(6.0))
                    .text_size(px(11.5))
                    .text_color(tokens.text_muted)
                    .child(caption),
            )
            .child(choices)
            .child(footer);
        div()
            .id("export-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(if tokens.dark {
                gpui::hsla(0.0, 0.0, 0.0, 0.45)
            } else {
                gpui::hsla(220.0 / 360.0, 0.2, 0.2, 0.18)
            })
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, window, cx| this.close_export(window, cx)))
            .child(dialog)
    }
}
