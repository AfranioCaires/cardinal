//! The template covers of the start screen, kept as PNG files between runs so opening it does not lay out every
//! bundled template with Typst again.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cardinal_core::atomic::write_atomic;
use cardinal_paper::Markup;
use gpui::RenderImage;

use crate::render::picture::{gpui_image, png_of};

/// Where one cover is kept. Its name ends with a hash of what the cover was drawn from, so one drawn from an older
/// template, look or translation is not found.
pub(super) struct CoverFile {
    dir: PathBuf,
    /// The part of the name every version of this cover shares.
    stem: String,
    hash: u64,
}

impl CoverFile {
    /// The file of template `slug` in `language`, drawn from `markup` at `scale` pixels per point.
    // Today's date is left out of the hash: with it, the first start of every day would draw all the covers again.
    pub(super) fn new(
        dir: &Path,
        (language, slug): (&str, &str),
        dark: bool,
        markup: &Markup,
        scale: f32,
    ) -> Self {
        let mut hasher = std::hash::DefaultHasher::new();
        env!("CARGO_PKG_VERSION").hash(&mut hasher);
        scale.to_bits().hash(&mut hasher);
        markup.source.hash(&mut hasher);
        markup.files.hash(&mut hasher);
        let tone = if dark { "dark" } else { "light" };
        Self {
            dir: dir.to_path_buf(),
            stem: format!("{language}.{tone}.{slug}."),
            hash: hasher.finish(),
        }
    }

    fn path(&self) -> PathBuf {
        self.dir
            .join(format!("{}{:016x}.png", self.stem, self.hash))
    }

    /// The kept cover, or `None` when there is none or its file is damaged.
    pub(super) fn read(&self) -> Option<Arc<RenderImage>> {
        let bytes = std::fs::read(self.path()).ok()?;
        let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).ok()?;
        Some(gpui_image(image.into_rgba8()))
    }

    /// Keeps `image` as this cover, in place of the ones drawn from older content.
    // Every error is dropped on purpose: a cover that is not kept is drawn again on the next start.
    pub(super) fn write(&self, image: &RenderImage) {
        let Some(png) = png_of(image) else { return };
        std::fs::create_dir_all(&self.dir).ok();
        let files = std::fs::read_dir(&self.dir).into_iter().flatten().flatten();
        for file in files {
            if file.file_name().to_string_lossy().starts_with(&self.stem) {
                std::fs::remove_file(file.path()).ok();
            }
        }
        write_atomic(&self.path(), &png).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn markup(source: &str) -> Markup {
        Markup {
            source: source.to_string(),
            ..Markup::default()
        }
    }

    fn cover() -> Arc<RenderImage> {
        gpui_image(image::RgbaImage::from_fn(3, 2, |x, y| {
            image::Rgba([x as u8 * 80, y as u8 * 90, 7, 255])
        }))
    }

    #[test]
    fn a_kept_cover_comes_back_until_its_template_changes() {
        let dir = std::env::temp_dir().join(format!("cardinal-covers-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let file =
            |source: &str, dark| CoverFile::new(&dir, ("en", "adr"), dark, &markup(source), 0.5);
        assert!(file("one", false).read().is_none());

        file("one", false).write(&cover());
        file("one", true).write(&cover());
        let kept = file("one", false).read().unwrap();
        assert_eq!(kept.as_bytes(0), cover().as_bytes(0));
        assert!(file("two", false).read().is_none());

        file("two", false).write(&cover());
        assert!(
            file("one", false).read().is_none(),
            "the old one is removed"
        );
        assert!(file("one", true).read().is_some(), "the dark one stays");

        std::fs::write(file("two", false).path(), b"not a picture").unwrap();
        assert!(file("two", false).read().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
