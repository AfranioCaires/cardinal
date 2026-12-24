use std::sync::Arc;

use cardinal_i18n::{tr, tr_n};
use gpui::{
    canvas, div, fill, img, point, prelude::*, px, size, Bounds, Context, Image, ImageFormat,
    IntoElement, ObjectFit, ParentElement, Pixels, SharedString, Styled, Window,
};

use crate::io;
use crate::render::export::{self, ImageOptions};
use crate::settings::ExportPrefs;
use crate::shell::modal::Modal;
use crate::theme::tokens::{inset, space};
use crate::theme::Tokens;
use crate::ui::{self, dialog, Component, Kind, TextRole, TextRoleExt as _};
use crate::workspace::{Tone, Workspace};

/// Width of the label column of the options, in pixels.
const LABEL_WIDTH: f32 = 96.0;

/// Room the preview may take in the dialog, in pixels.
const PREVIEW: (f32, f32) = (512.0, 260.0);

/// The open export dialog.
pub struct ExportDialog {
    /// Exports the selection and what is attached to it instead of the whole diagram.
    pub selection: bool,
    preview: Option<Arc<Image>>,
}

/// Paints `bounds` with the light gray checkerboard that stands for transparency.
fn checkers(bounds: Bounds<Pixels>, color: gpui::Rgba, window: &mut Window) {
    const CELL: f32 = 8.0;
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let (cols, rows) = ((w / CELL).ceil() as usize, (h / CELL).ceil() as usize);
    for (row, column) in (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))) {
        if (row + column) % 2 == 0 {
            continue;
        }
        let origin = bounds.origin + point(px(column as f32 * CELL), px(row as f32 * CELL));
        window.paint_quad(fill(Bounds::new(origin, size(px(CELL), px(CELL))), color));
    }
}

impl Workspace {
    /// Opens the export dialog on PNG or SVG. It starts on the selection when there is one. Does nothing without a document.
    pub fn open_export(&mut self, png: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let selection = !doc.selection.is_empty();
        self.settings.export.png = png;
        self.export_dialog = Some(ExportDialog {
            selection,
            preview: None,
        });
        self.refresh_export_preview();
        self.open_modal(Modal::Export, window, cx);
        cx.notify();
    }

    /// Closes the dialog without exporting.
    pub fn close_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss_modal(Modal::Export, window, cx);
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
            transparent: self.settings.export.transparent,
            embed: self.settings.export.embed,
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
        change(&mut self.settings.export);
        self.settings.save();
        self.refresh_export_preview();
        cx.notify();
    }

    /// Asks where to save, then writes the image with the dialog's choices.
    pub fn save_export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let (id, image_options, prefs) = (doc.id, self.export_options(), self.settings.export);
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
                    Ok(()) => this.say_written(
                        path.clone(),
                        crate::workspace::said!(tr!(
                            "workspace.image_exported",
                            path = path.display()
                        )),
                        Tone::Ok,
                    ),
                    Err(error) => this.fail(
                        crate::workspace::said!(tr!(
                            "workspace.export_failed",
                            error = format!("{error:#}")
                        )),
                        Some(path),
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
    /// export dialog. Uses the scale and background last chosen there. In a document it copies the selected diagram,
    /// or the page in view.
    pub fn copy_image(&mut self, cx: &mut Context<Self>) {
        if self.paper_is_open() {
            self.copy_paper_image(cx);
            return;
        }
        let Some(doc) = self.doc() else { return };
        let image_options = ImageOptions {
            only: doc.selection.clone(),
            transparent: self.settings.export.transparent,
            embed: false,
        };
        self.copy_image_with(&image_options, cx);
    }

    /// Puts the SVG code of the selection, or of the whole diagram, on the clipboard as text.
    pub fn copy_svg(&mut self, cx: &mut Context<Self>) {
        if self.paper_is_open() {
            return;
        }
        let Some(doc) = self.doc() else { return };
        let image_options = ImageOptions {
            only: doc.selection.clone(),
            transparent: true,
            embed: false,
        };
        let svg = export::svg_with(&doc.diagram, &image_options);
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(svg));
        self.say(
            crate::workspace::said!(tr!("workspace.svg_copied")),
            Tone::Ok,
        );
        cx.notify();
    }

    pub fn copy_description(&mut self, cx: &mut Context<Self>) {
        if self.paper_is_open() {
            return;
        }
        let Some(doc) = self.doc() else { return };
        let markdown = cardinal_core::describe::outline(&doc.diagram).to_markdown();
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(markdown));
        self.say(
            crate::workspace::said!(tr!("workspace.description_copied")),
            Tone::Ok,
        );
        cx.notify();
    }

    fn copy_image_with(&mut self, image_options: &ImageOptions, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let scale = self.settings.export.scale as f32;
        let drawn = export::pixmap_with(&doc.diagram, image_options, scale);
        let svg = export::svg_with(&doc.diagram, image_options);
        self.put_image(drawn, Some(svg), cx);
    }

    /// Puts `drawn` on the clipboard as a PNG, with `svg` beside it for programs that paste vector pictures, and says
    /// whether it worked.
    pub(crate) fn put_image(
        &mut self,
        drawn: anyhow::Result<resvg::tiny_skia::Pixmap>,
        svg: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let written = drawn
            .and_then(|pix| Ok((pix.encode_png()?, pix)))
            .and_then(|(bytes, pix)| write_image(bytes, svg, &pix, cx));
        match written {
            Ok(()) => self.say(
                crate::workspace::said!(tr!("workspace.image_copied")),
                Tone::Ok,
            ),
            Err(error) => self.fail(
                crate::workspace::said!(tr!(
                    "workspace.export_failed",
                    error = format!("{error:#}")
                )),
                None,
            ),
        }
        cx.notify();
    }

    /// The content of the export dialog: the preview and the choices.
    pub(crate) fn export_body(&self, tokens: &Tokens, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = self.settings.export;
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
        let hairline = tokens.hairline;
        let preview = div()
            .h(px(PREVIEW.1))
            .relative()
            .rounded(ui::radius(Component::Control))
            .border_1()
            .border_color(tokens.hairline)
            .bg(tokens.sheet)
            .when(prefs.transparent, |d| {
                d.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| checkers(bounds, hairline, window),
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
                    .max_w(px(PREVIEW.0 - 2.0 * inset::CONTROL))
                    .max_h(px(PREVIEW.1 - 2.0 * inset::CONTROL))
                    .object_fit(ObjectFit::Contain)
            }));
        let caption = if prefs.png {
            tr!("canvas.export_pixels", w = size.0, h = size.1)
        } else {
            tr!("canvas.export_vector").to_string()
        };
        let label = |text: &str| {
            div()
                .w(px(LABEL_WIDTH))
                .flex_none()
                .text_role(TextRole::Label)
                .text_color(tokens.text_muted)
                .child(SharedString::from(text.to_string()))
        };
        let row = |name: &str, control: gpui::AnyElement| {
            div()
                .flex()
                .items_center()
                .gap(px(space::ROWS))
                .child(label(name))
                .child(div().flex_1().child(control))
        };
        let choices = div()
            .flex()
            .flex_col()
            .gap(px(space::RELATED))
            .child(row(
                tr!("canvas.export_format"),
                ui::segmented(
                    tokens,
                    "exp-format",
                    &["PNG", "SVG"],
                    usize::from(!prefs.png),
                    pick(|this, i, cx| this.set_export_pref(cx, |p| p.png = i == 0)),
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
            .child(ui::toggle(
                tokens,
                "exp-transparent",
                tr!("canvas.export_transparent"),
                prefs.transparent,
                true,
                cx.listener(|this, _, _, cx| {
                    this.set_export_pref(cx, |p| p.transparent = !p.transparent)
                }),
            ))
            .child(ui::toggle(
                tokens,
                "exp-embed",
                tr!("canvas.export_embed"),
                prefs.embed,
                true,
                cx.listener(|this, _, _, cx| this.set_export_pref(cx, |p| p.embed = !p.embed)),
            ));
        dialog::body()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::LABEL))
                    .child(preview)
                    .child(
                        div()
                            .text_role(if prefs.png {
                                TextRole::Code
                            } else {
                                TextRole::Label
                            })
                            .text_color(tokens.text_muted)
                            .child(caption),
                    ),
            )
            .child(choices)
    }

    /// Copy image on the left, then Cancel and Save.
    pub(crate) fn export_footer(&self, tokens: &Tokens, cx: &mut Context<Self>) -> dialog::Footer {
        dialog::footer()
            .aside(
                dialog::action(tokens, "exp-copy", tr!("canvas.export_copy"), Kind::Quiet)
                    .on_click(cx.listener(|this, _, window, cx| this.copy_export(window, cx))),
            )
            .action(
                dialog::action(
                    tokens,
                    "exp-cancel",
                    tr!("canvas.export_cancel"),
                    Kind::Quiet,
                )
                .on_click(cx.listener(|this, _, window, cx| this.close_export(window, cx))),
            )
            .main(
                dialog::action(tokens, "exp-save", tr!("canvas.export_save"), Kind::Primary)
                    .on_click(cx.listener(|this, _, window, cx| this.save_export(window, cx))),
            )
    }
}

/// Writes the PNG `png` to the clipboard, with the SVG `svg` as a second format and, on Windows, `pixmap` as a bitmap
/// for programs that read only that.
#[cfg(not(target_family = "wasm"))]
#[cfg_attr(not(windows), allow(unused_variables))]
fn write_image(
    png: Vec<u8>,
    svg: Option<String>,
    pixmap: &resvg::tiny_skia::Pixmap,
    cx: &mut Context<Workspace>,
) -> anyhow::Result<()> {
    let mut entries = vec![gpui::ClipboardEntry::Image(Image::from_bytes(
        ImageFormat::Png,
        png,
    ))];
    if let Some(svg) = svg {
        entries.push(gpui::ClipboardEntry::Image(Image::from_bytes(
            ImageFormat::Svg,
            svg.into_bytes(),
        )));
    }
    cx.write_to_clipboard(gpui::ClipboardItem { entries });
    // The PNG is already there; only programs that read nothing but bitmaps miss the picture if this fails.
    #[cfg(windows)]
    crate::render::dib::add_to_clipboard(&crate::render::dib::encode(pixmap));
    Ok(())
}

/// Writes the PNG `png` to the browser's clipboard; the browser takes one picture format, so `svg` is left out.
#[cfg(target_family = "wasm")]
fn write_image(
    png: Vec<u8>,
    _svg: Option<String>,
    _pixmap: &resvg::tiny_skia::Pixmap,
    _cx: &mut Context<Workspace>,
) -> anyhow::Result<()> {
    crate::web::copy_png(&png).map_err(|message| anyhow::anyhow!(message))
}
