//! Image, PDF and print exports of the active diagram.
use super::*;
use cardinal_i18n::tr;

use gpui::Context;

use crate::io::{self};

impl Workspace {
    /// Exports the diagram as PNG (`png`) or SVG.
    pub fn export(&mut self, png: bool, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let id = doc.id;
        let ext = if png { "png" } else { "svg" };
        let sug = io::suggested_path(doc).with_extension(ext);
        self.ask_save_path(
            tr!("workspace.export_image"),
            if png {
                tr!("workspace.image_png")
            } else {
                tr!("workspace.image_svg")
            },
            &[ext],
            sug,
            cx,
            move |this, path, cx| {
                let Some(doc) = this.docs.iter().find(|d| d.id == id) else {
                    return;
                };
                let res = if png {
                    crate::render::export::png(&doc.diagram, 2.0)
                        .and_then(|b| io::write_file(&path, &b))
                } else {
                    io::write_file(&path, crate::render::export::svg(&doc.diagram).as_bytes())
                };
                match res {
                    Ok(()) => this.say(
                        tr!("workspace.image_exported", path = path.display()),
                        Tone::Ok,
                    ),
                    Err(e) => this.say(
                        tr!("workspace.export_failed", error = format!("{e:#}")),
                        Tone::Error,
                    ),
                }
                cx.notify();
            },
        );
    }

    /// Exports the diagram as a PDF.
    /// Writes every model of the document as a page of a `.drawio` file, leaving the document's own path alone.
    pub fn export_drawio(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let id = doc.id;
        let sug = io::suggested_path(doc).with_extension(io::DRAWIO_EXTENSION);
        self.ask_save_path(
            tr!("workspace.export_drawio"),
            "draw.io",
            &[io::DRAWIO_EXTENSION],
            sug,
            cx,
            move |this, path, cx| {
                let Some(doc) = this.docs.iter().find(|d| d.id == id) else {
                    return;
                };
                let text = io::drawio_text(&doc.project());
                match io::write_file(&path, text.as_bytes()) {
                    Ok(()) => this.say(
                        tr!("workspace.drawio_exported", path = path.display()),
                        Tone::Ok,
                    ),
                    Err(e) => this.say(
                        tr!("workspace.export_failed", error = format!("{e:#}")),
                        Tone::Error,
                    ),
                }
                cx.notify();
            },
        );
    }

    pub fn export_pdf(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let id = doc.id;
        let sug = io::suggested_path(doc).with_extension("pdf");
        self.ask_save_path(
            tr!("workspace.export_pdf"),
            tr!("workspace.pdf_document"),
            &["pdf"],
            sug,
            cx,
            move |this, path, cx| {
                let Some(doc) = this.docs.iter().find(|d| d.id == id) else {
                    return;
                };
                match io::write_file(&path, &crate::render::pdf::pdf(&doc.diagram)) {
                    Ok(()) => this.say(
                        tr!("workspace.pdf_exported", path = path.display()),
                        Tone::Ok,
                    ),
                    Err(e) => this.say(
                        tr!("workspace.export_failed", error = format!("{e:#}")),
                        Tone::Error,
                    ),
                }
                cx.notify();
            },
        );
    }

    #[cfg(target_family = "wasm")]
    /// Renders the diagram to PDF and opens it in the system viewer, or in a new tab on the web.
    pub fn print(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        match crate::web::open_pdf(&crate::render::pdf::pdf(&doc.diagram)) {
            Ok(()) => self.say(tr!("workspace.pdf_opened_tab"), Tone::Info),
            Err(e) => self.say(tr!("workspace.pdf_open_failed", error = e), Tone::Error),
        }
        cx.notify();
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn print(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let name: String = io::suggested_path(doc)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr!("workspace.default_name").into());
        let path = std::env::temp_dir().join(format!("Cardinal - {name}.pdf"));
        match std::fs::write(&path, crate::render::pdf::pdf(&doc.diagram)) {
            Ok(()) => {
                cx.open_with_system(&path);
                self.say(tr!("workspace.pdf_opened_viewer"), Tone::Info);
            }
            Err(e) => self.say(tr!("workspace.print_failed", error = e), Tone::Error),
        }
        cx.notify();
    }
}
