use super::*;
use cardinal_i18n::tr;

use cardinal_core::model::picture::{mime_of_path, sniff, FORMATS};
use cardinal_core::{edit, Picture, Point};

/// Longest side, in diagram units, of a newly placed image.
const PLACED_MAX: f32 = 480.0;
/// How far each further image of one drop or pick is moved from the one before.
const STEP: f32 = 24.0;

/// Every file extension an image may have, for file dialogs.
pub(crate) fn picture_extensions() -> Vec<&'static str> {
    FORMATS
        .iter()
        .flat_map(|(_, exts)| exts.iter().copied())
        .collect()
}

/// Whether the file at `path` is named like an image this app places in diagrams.
pub(crate) fn is_picture_path(path: &std::path::Path) -> bool {
    mime_of_path(&path.to_string_lossy()).is_some()
}

/// The picture of image `bytes` named `name`, with its size in diagram units; `None` when they are not an image.
fn read_picture(bytes: &[u8], name: &str) -> Option<(Picture, (f32, f32))> {
    let mime = sniff(bytes).or_else(|| mime_of_path(name))?;
    let (w, h) = crate::render::picture::size_of(bytes)?;
    let size = edit::picture_size((w as f32, h as f32), PLACED_MAX);
    Some((Picture::from_bytes(mime, bytes), size))
}

impl Workspace {
    /// Adds the images `files`, given as name and bytes, around `at` or the middle of the canvas, on the current
    /// layer, and selects them. With no diagram open, they go into a new free diagram.
    pub(crate) fn insert_pictures(
        &mut self,
        files: Vec<(String, Vec<u8>)>,
        at: Option<Point>,
        cx: &mut Context<Self>,
    ) {
        let read: Vec<_> = files
            .iter()
            .filter_map(|(name, bytes)| read_picture(bytes, name))
            .collect();
        if read.len() < files.len() {
            self.say(
                crate::workspace::said!(tr!("workspace.picture_unreadable")),
                Tone::Error,
            );
        }
        if read.is_empty() {
            cx.notify();
            return;
        }
        if self.doc().is_none() {
            self.new_doc(DiagramKind::Free, cx);
        }
        let mid = at.unwrap_or_else(|| self.to_diagram(self.canvas_bounds.get().center()));
        let Some(doc) = self.doc_mut() else { return };
        let layer = doc.layer;
        let mut made = Vec::new();
        doc.edit(tr!("workspace.edit.insert_picture"), |diagram| {
            for (i, (pic, size)) in read.into_iter().enumerate() {
                let shift = i as f32 * STEP;
                let id = edit::create_picture(
                    diagram,
                    pic,
                    Point::new(mid.x + shift, mid.y + shift),
                    size,
                );
                if let Some(element) = diagram.get_mut(id) {
                    element.layer = layer;
                }
                made.push(id);
            }
        });
        doc.select(made);
        self.inspector.invalidate();
        cx.notify();
    }

    /// Asks for image files and adds them to the middle of the canvas.
    pub fn pick_pictures(&mut self, cx: &mut Context<Self>) {
        let dlg = rfd::AsyncFileDialog::new()
            .set_title(tr!("workspace.picture_title"))
            .add_filter(tr!("workspace.filter_picture"), &picture_extensions());
        cx.spawn(async move |this, cx| {
            let Some(handles) = dlg.pick_files().await else {
                return;
            };
            let mut files = Vec::new();
            for h in handles {
                files.push((h.file_name(), h.read().await));
            }
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| this.insert_pictures(files, None, cx));
            }
        })
        .detach();
    }

    /// Asks for an image file and shows it in the selected image shapes instead of their own, keeping their width.
    pub fn replace_picture(&mut self, cx: &mut Context<Self>) {
        let dlg = rfd::AsyncFileDialog::new()
            .set_title(tr!("workspace.picture_replace_title"))
            .add_filter(tr!("workspace.filter_picture"), &picture_extensions());
        cx.spawn(async move |this, cx| {
            let Some(file_handle) = dlg.pick_file().await else {
                return;
            };
            let (name, bytes) = (file_handle.file_name(), file_handle.read().await);
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    let Some((pic, size)) = read_picture(&bytes, &name) else {
                        this.say(
                            crate::workspace::said!(tr!("workspace.picture_unreadable")),
                            Tone::Error,
                        );
                        cx.notify();
                        return;
                    };
                    this.edit_pictures(tr!("workspace.edit.replace_picture"), cx, |element| {
                        let h = (element.bounds.w * size.1 / size.0).round();
                        element.bounds.h = h.max(8.0);
                        element.picture = Some(pic.clone());
                    });
                });
            }
        })
        .detach();
    }

    /// Gives the selected image shapes the proportions of their images back, keeping their width.
    pub fn restore_picture_shape(&mut self, cx: &mut Context<Self>) {
        self.edit_pictures(tr!("workspace.edit.restore_picture"), cx, |element| {
            let size = match element.crop {
                Some(crop) => Some((crop.w, crop.h)),
                None => element
                    .picture
                    .as_ref()
                    .and_then(|p| p.bytes())
                    .and_then(|b| crate::render::picture::size_of(&b))
                    .map(|(w, h)| (w as f32, h as f32)),
            };
            if let Some((w, h)) = size.filter(|(w, h)| *w > 0.0 && *h > 0.0) {
                element.bounds.h = (element.bounds.w * h / w).round().max(8.0);
            }
        });
    }

    /// Runs `change` on every selected element that shows an image, as one undo step named `label`.
    fn edit_pictures(
        &mut self,
        label: &str,
        cx: &mut Context<Self>,
        change: impl Fn(&mut cardinal_core::Element),
    ) {
        let Some(doc) = self.doc_mut() else { return };
        let ids = doc.selection.clone();
        doc.edit(label, |diagram| {
            for element in diagram.elements.iter_mut() {
                if ids.contains(&element.id) && element.picture.is_some() {
                    change(element);
                }
            }
        });
        self.inspector.invalidate();
        cx.notify();
    }
}
