//! Image, PDF and print exports of the active diagram.
use super::*;
use cardinal_i18n::tr;

use gpui::Context;

use crate::io::{self};

impl Workspace {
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
                    Ok(()) => this.say_written(
                        path.clone(),
                        crate::workspace::said!(tr!(
                            "workspace.drawio_exported",
                            path = path.display()
                        )),
                        Tone::Ok,
                    ),
                    Err(error) => this.fail(
                        crate::workspace::said!(tr!(
                            "workspace.export_failed",
                            error = format!("{error:#}")
                        )),
                        Some(path.clone()),
                    ),
                }
                cx.notify();
            },
        );
    }

    /// Writes the active model as a Visio drawing, leaving the document's own path alone.
    pub fn export_visio(&mut self, cx: &mut Context<Self>) {
        self.export_office(
            tr!("workspace.export_visio"),
            "Visio",
            io::VISIO_EXTENSION,
            cardinal_office::write_vsdx,
            cx,
        );
    }

    /// Writes the active model as a PowerPoint slide, leaving the document's own path alone.
    pub fn export_powerpoint(&mut self, cx: &mut Context<Self>) {
        self.export_office(
            tr!("workspace.export_powerpoint"),
            "PowerPoint",
            io::POWERPOINT_EXTENSION,
            cardinal_office::write_pptx,
            cx,
        );
    }

    fn export_office(
        &mut self,
        title: &str,
        filter: &str,
        extension: &'static str,
        write: fn(&cardinal_core::Diagram) -> Vec<u8>,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc() else { return };
        let id = doc.id;
        let sug = io::suggested_path(doc).with_extension(extension);
        self.ask_save_path(
            title,
            filter,
            &[extension],
            sug,
            cx,
            move |this, path, cx| {
                let Some(doc) = this.docs.iter().find(|d| d.id == id) else {
                    return;
                };
                match io::write_file(&path, &write(&doc.diagram)) {
                    Ok(()) => this.say_written(
                        path.clone(),
                        crate::workspace::said!(tr!(
                            "workspace.drawio_exported",
                            path = path.display()
                        )),
                        Tone::Ok,
                    ),
                    Err(error) => this.fail(
                        crate::workspace::said!(tr!(
                            "workspace.export_failed",
                            error = format!("{error:#}")
                        )),
                        Some(path.clone()),
                    ),
                }
                cx.notify();
            },
        );
    }

    /// Writes the active model as an Excalidraw scene, leaving the document's own path alone.
    pub fn export_excalidraw(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let id = doc.id;
        let sug = io::suggested_path(doc).with_extension(io::EXCALIDRAW_EXTENSION);
        self.ask_save_path(
            tr!("workspace.export_excalidraw"),
            "Excalidraw",
            &[io::EXCALIDRAW_EXTENSION],
            sug,
            cx,
            move |this, path, cx| {
                let Some(doc) = this.docs.iter().find(|d| d.id == id) else {
                    return;
                };
                let text = cardinal_excalidraw::write(&crate::render::services::cards_as_text(
                    &doc.diagram,
                ));
                match io::write_file(&path, text.as_bytes()) {
                    Ok(()) => this.say_written(
                        path.clone(),
                        crate::workspace::said!(tr!(
                            "workspace.drawio_exported",
                            path = path.display()
                        )),
                        Tone::Ok,
                    ),
                    Err(error) => this.fail(
                        crate::workspace::said!(tr!(
                            "workspace.export_failed",
                            error = format!("{error:#}")
                        )),
                        Some(path.clone()),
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
                    Ok(()) => this.say_written(
                        path.clone(),
                        crate::workspace::said!(tr!(
                            "workspace.pdf_exported",
                            path = path.display()
                        )),
                        Tone::Ok,
                    ),
                    Err(error) => this.fail(
                        crate::workspace::said!(tr!(
                            "workspace.export_failed",
                            error = format!("{error:#}")
                        )),
                        Some(path.clone()),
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
            Ok(()) => self.say(
                crate::workspace::said!(tr!("workspace.pdf_opened_tab")),
                Tone::Info,
            ),
            Err(error) => self.fail(
                crate::workspace::said!(tr!("workspace.pdf_open_failed", error = error)),
                None,
            ),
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
                self.say(
                    crate::workspace::said!(tr!("workspace.pdf_opened_viewer")),
                    Tone::Info,
                );
            }
            Err(error) => self.fail(
                crate::workspace::said!(tr!("workspace.print_failed", error = error)),
                Some(path),
            ),
        }
        cx.notify();
    }
}
