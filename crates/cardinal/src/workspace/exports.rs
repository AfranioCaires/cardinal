//! Text exports of the active diagram: SQL dialects, Prisma, DBML, Mermaid, Eraser, PlantUML, TikZ, data dictionaries and the brModelo 3 XML.
//!
//! Formats that need tables (SQL, Prisma, DBML, PlantUML) convert a conceptual diagram to logical first, using default options.
use cardinal_i18n::tr;
use gpui::Context;

use super::{Tone, Workspace};
use crate::io;

pub use cardinal_formats::exports::TextExport;

impl Workspace {
    /// Asks for a destination and writes the diagram in `fmt`.
    pub fn export_text(&mut self, fmt: TextExport, cx: &mut Context<Self>) {
        let Some(doc) = self.doc() else { return };
        let dialect = crate::panels::sql::code_dialect(&doc.project_ref().settings);
        let text = fmt.render(&doc.diagram, dialect);
        let ext = fmt.ext();
        let sug = io::suggested_path(doc).with_extension(ext);
        self.ask_save_path(
            tr!("workspace.export"),
            &ext.to_uppercase(),
            &[ext],
            sug,
            cx,
            move |this, path, cx| {
                match crate::io::write_file(&path, text.as_bytes()) {
                    Ok(()) => this.say_written(
                        path.clone(),
                        crate::workspace::said!(tr!("workspace.exported", path = path.display())),
                        Tone::Ok,
                    ),
                    Err(error) => this.fail(
                        crate::workspace::said!(tr!("workspace.export_failed", error = error)),
                        Some(path.clone()),
                    ),
                }
                cx.notify();
            },
        );
    }
}
