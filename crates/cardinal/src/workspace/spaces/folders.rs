//! The workspace operations that touch folders: opening one, removing one from the list and sending a project to
//! another workspace.
use std::path::{Path, PathBuf};

use cardinal_core::space::Transfer;
use cardinal_i18n::tr;
use gpui::{Context, Window};

use crate::panels::confirm::Confirm;
use crate::ui::Kind;
use crate::workspace::{Tone, Workspace};

impl Workspace {
    /// Asks for a folder and opens it as a workspace, creating its manifest when it has none.
    pub(crate) fn open_space_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = rfd::AsyncFileDialog::new().set_title(tr!("workspace.space_open_title"));
        cx.spawn_in(window, async move |this, cx| {
            let Some(handle) = dialog.pick_folder().await else {
                return;
            };
            let root: PathBuf = handle.path().to_path_buf();
            this.update_in(cx, |this, window, cx| {
                this.enter_space_folder(&root, window, cx)
            })
            .ok();
        })
        .detach();
    }

    fn enter_space_folder(&mut self, root: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let name = root
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        match self.settings.enter_space(root, &name) {
            Ok(()) => self.space_changed(window, cx),
            Err(error) => self.say(error.to_string(), Tone::Error),
        }
        cx.notify();
    }

    /// Asks before taking the current workspace off the list. Its folder and projects stay on disk.
    pub(crate) fn ask_remove_space(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.settings.space.clone() else {
            return;
        };
        if self.settings.spaces.len() < 2 {
            self.say(
                crate::workspace::said!(tr!("workspace.space_last")),
                Tone::Info,
            );
            cx.notify();
            return;
        }
        let name = self.settings.space_name.clone();
        let confirm = Confirm::new(
            tr!("workspace.space_remove_title", name = name),
            tr!("workspace.space_remove_detail"),
            vec![
                (tr!("shell.remove"), Kind::Danger),
                (tr!("shell.cancel"), Kind::Quiet),
            ],
            1,
            move |this, choice, window, cx| {
                if choice != 0 {
                    return;
                }
                let first = tr!("workspace.space_default_name");
                match this.settings.remove_space(&root, first) {
                    Ok(true) => {
                        this.space_changed(window, cx);
                        this.say(
                            crate::workspace::said!(tr!("workspace.space_removed", name = name)),
                            Tone::Ok,
                        );
                    }
                    Ok(false) => {}
                    Err(error) => this.say(error.to_string(), Tone::Error),
                }
            },
        );
        self.ask(confirm, window, cx);
    }

    /// Moves or copies the project `path` into the workspace at `index` of the menu list.
    pub(crate) fn send_to_space(
        &mut self,
        path: &Path,
        index: usize,
        copy: bool,
        cx: &mut Context<Self>,
    ) {
        let Some((target, name)) = self.settings.space_list().into_iter().nth(index) else {
            return;
        };
        let how = if copy { Transfer::Copy } else { Transfer::Move };
        match self.settings.transfer_project(path, &target, how) {
            Ok(placed) => {
                if !copy {
                    for doc in self
                        .docs
                        .iter_mut()
                        .filter(|doc| doc.path.as_deref() == Some(path))
                    {
                        doc.path = Some(placed.clone());
                    }
                }
                let text = if copy {
                    tr!("workspace.space_copied", name = name)
                } else {
                    tr!("workspace.space_moved", name = name)
                };
                self.say(text, Tone::Ok);
            }
            Err(error) => self.say(error.to_string(), Tone::Error),
        }
        cx.notify();
    }
}
