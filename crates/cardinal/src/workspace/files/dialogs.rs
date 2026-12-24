//! Native file dialogs. They are asynchronous, so the callback runs with a fresh borrow of the workspace.
use super::*;
use cardinal_i18n::tr;

use gpui::Context;

impl Workspace {
    // rfd's blocking dialogs pump a nested message loop on the main thread; a GPUI task firing inside it (the autosave timer) would re-enter the Workspace while it is borrowed and panic. The async dialog resumes with a fresh borrow.
    /// Asks where to save and calls `then` with the chosen path; cancelling calls nothing.
    /// On the web build there is no dialog and `then` receives the suggested file name.
    pub fn ask_save_path(
        &mut self,
        title: &str,
        filter: &str,
        exts: &[&str],
        suggested: std::path::PathBuf,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, std::path::PathBuf, &mut Context<Self>) + 'static,
    ) {
        #[cfg(target_family = "wasm")]
        {
            // A browser download has no dialog to title or filter.
            let _ = (title, filter, exts);
            let name = suggested
                .file_name()
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| tr!("workspace.default_name").into());
            then(self, name, cx);
        }
        #[cfg(not(target_family = "wasm"))]
        self.ask_save_dialog(title, filter, exts, suggested, cx, then);
    }

    #[cfg(not(target_family = "wasm"))]
    pub(crate) fn ask_save_dialog(
        &mut self,
        title: &str,
        filter: &str,
        exts: &[&str],
        suggested: std::path::PathBuf,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, std::path::PathBuf, &mut Context<Self>) + 'static,
    ) {
        let mut dlg = rfd::AsyncFileDialog::new()
            .set_title(title)
            .add_filter(filter, exts);
        if let Some(dir) = suggested.parent() {
            dlg = dlg.set_directory(dir);
        }
        if let Some(name) = suggested.file_name() {
            dlg = dlg.set_file_name(name.to_string_lossy());
        }
        cx.spawn(async move |this, cx| {
            if let Some(file_handle) = dlg.save_file().await {
                let path = file_handle.path().to_path_buf();
                if let Some(this) = this.upgrade() {
                    this.update(cx, |this, cx| then(this, path, cx));
                }
            }
        })
        .detach();
    }

    /// Shows `dlg` in the folder of the active document (or the documents folder) and opens or imports every file
    /// picked.
    fn pick_and_open(&mut self, dlg: rfd::AsyncFileDialog, cx: &mut Context<Self>) {
        #[cfg(not(target_family = "wasm"))]
        let dlg = match self
            .doc()
            .and_then(|d| d.path.clone().or(d.source.clone()))
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .or_else(dirs::document_dir)
        {
            Some(dir) => dlg.set_directory(dir),
            None => dlg,
        };
        cx.spawn(async move |this, cx| {
            let Some(files) = dlg.pick_files().await else {
                return;
            };
            for file in files {
                #[cfg(not(target_family = "wasm"))]
                if let Some(this) = this.upgrade() {
                    this.update(cx, |this, cx| this.open_path(file.path(), cx));
                }
                #[cfg(target_family = "wasm")]
                {
                    let (name, bytes) = (file.file_name(), file.read().await);
                    if let Some(this) = this.upgrade() {
                        this.update(cx, |this, cx| this.open_bytes(bytes, &name, cx));
                    }
                }
            }
        })
        .detach();
    }

    /// Asks for files of the format named `name` in the open dialog's filters, then opens or imports each.
    pub fn open_format_dialog(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some((name, exts)) = crate::formats::dialog_filters()
            .into_iter()
            .find(|(n, _)| n == name)
        else {
            return self.open_dialog(cx);
        };
        let dlg = rfd::AsyncFileDialog::new()
            .set_title(tr!("workspace.open_title"))
            .add_filter(name, &exts)
            .add_filter(tr!("workspace.filter_all"), &["*"]);
        self.pick_and_open(dlg, cx);
    }

    /// Asks for one or more files of any supported format and opens or imports each.
    pub fn open_dialog(&mut self, cx: &mut Context<Self>) {
        let mut dlg = rfd::AsyncFileDialog::new()
            .set_title(tr!("workspace.open_title"))
            .add_filter(
                tr!("workspace.filter_supported"),
                &crate::formats::readable_extensions(),
            );
        for (name, exts) in crate::formats::dialog_filters() {
            dlg = dlg.add_filter(name, &exts);
        }
        let dlg = dlg
            .add_filter(tr!("workspace.filter_sql"), &["sql", "ddl"])
            .add_filter("Mermaid", &["mmd", "mermaid"])
            .add_filter("Eraser", &["eraser"])
            .add_filter("Prisma", &["prisma"])
            .add_filter("DBML", &["dbml"])
            .add_filter(tr!("workspace.filter_all"), &["*"]);
        self.pick_and_open(dlg, cx);
    }
}
