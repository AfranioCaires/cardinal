use cardinal_core::project::Project;
use cardinal_core::Diagram;

/// A file format Cardinal opens, saves, or both.
///
/// Formats speak in [`Project`]s, the same model the editor and the native file use, so a format never touches the
/// editor itself. Every method is called on the main thread and must not block for long.
pub trait Format: Send + Sync {
    /// A stable id, such as `drawio`, unique among the formats of a session.
    fn id(&self) -> &str;

    /// The name shown in file dialogs and menus, such as `draw.io`.
    fn name(&self) -> String;

    /// The file extensions this format opens, without the dot. They match file names ignoring case; a spelling with
    /// capitals can be listed too for file dialogs that don't. The first one is the extension it saves with, when it
    /// saves.
    fn extensions(&self) -> Vec<String>;

    /// Whether `bytes` are in this format. `ext` is the lowercase extension of the file, for formats that can't tell
    /// by content alone; it is empty for pasted or dropped content.
    fn recognizes(&self, bytes: &[u8], ext: &str) -> bool;

    /// The documents in `bytes`; most formats hold one. `name` is the file name without its extension.
    fn read(&self, bytes: &[u8], name: &str) -> Result<Vec<Opened>, String>;

    /// `project` in this format, or `None` when the format is only opened. `active` is the model on screen, for
    /// formats that hold a single diagram.
    fn write(&self, project: &Project, active: &Diagram) -> Option<Result<Vec<u8>, String>> {
        // Formats that are only opened have nothing to write.
        let _ = (project, active);
        None
    }
}

/// One document read by a [`Format`].
#[derive(Debug)]
pub struct Opened {
    pub project: Project,
    pub origin: Origin,
}

/// Where an opened document came from, which decides where saving it goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Origin {
    /// A file in a format Cardinal saves: saving writes it back in place, in the same format.
    Own,
    /// A picture that carries a diagram: saving asks for a new file instead of writing over the picture.
    Picture,
    /// A file from another program, imported: saving asks for a new file. `label` names the source next to the title
    /// and `warnings` lists what the import worked around; `unsaved` marks content recovered from a crash.
    Imported {
        label: String,
        warnings: Vec<String>,
        unsaved: bool,
    },
}

impl Opened {
    /// A document saved back to where it came from.
    pub fn own(project: Project) -> Self {
        Self {
            project,
            origin: Origin::Own,
        }
    }
}

/// The formats of a session, in the order they are tried when a file is opened.
#[derive(Default)]
pub struct Registry {
    formats: Vec<Box<dyn Format>>,
}

impl Registry {
    /// Adds `format`, tried after the formats already there. A format whose id is taken replaces the earlier one in place.
    pub fn register(&mut self, format: Box<dyn Format>) {
        match self.formats.iter().position(|o| o.id() == format.id()) {
            Some(i) => self.formats[i] = format,
            None => self.formats.push(format),
        }
    }

    /// The first format that recognizes `bytes` from a file with extension `ext`.
    pub fn detect(&self, bytes: &[u8], ext: &str) -> Option<&dyn Format> {
        let ext = ext.to_ascii_lowercase();
        self.formats
            .iter()
            .find(|f| f.recognizes(bytes, &ext))
            .map(|f| f.as_ref())
    }

    /// The format that saves files with extension `ext`: the one whose first extension it is.
    pub fn writer(&self, ext: &str) -> Option<&dyn Format> {
        self.formats
            .iter()
            .find(|f| {
                f.extensions()
                    .first()
                    .is_some_and(|e| e.eq_ignore_ascii_case(ext))
            })
            .map(|f| f.as_ref())
    }

    /// The format with id `id`.
    pub fn by_id(&self, id: &str) -> Option<&dyn Format> {
        self.formats
            .iter()
            .find(|f| f.id() == id)
            .map(|f| f.as_ref())
    }

    /// Every format, in the order they are tried.
    pub fn all(&self) -> impl Iterator<Item = &dyn Format> {
        self.formats.iter().map(|f| f.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::DiagramKind;

    struct Fake(&'static str, &'static str);

    impl Format for Fake {
        fn id(&self) -> &str {
            self.0
        }
        fn name(&self) -> String {
            self.0.into()
        }
        fn extensions(&self) -> Vec<String> {
            vec![self.1.into()]
        }
        fn recognizes(&self, bytes: &[u8], ext: &str) -> bool {
            ext == self.1 || bytes.starts_with(self.0.as_bytes())
        }
        fn read(&self, _: &[u8], name: &str) -> Result<Vec<Opened>, String> {
            Ok(vec![Opened::own(Project::new(name))])
        }
    }

    #[test]
    fn formats_are_tried_in_order_and_replaced_by_id() {
        let mut registry = Registry::default();
        registry.register(Box::new(Fake("a", "x")));
        registry.register(Box::new(Fake("b", "x")));
        assert_eq!(registry.detect(b"", "X").map(|f| f.id()), Some("a"));
        assert_eq!(registry.detect(b"b...", "").map(|f| f.id()), Some("b"));
        registry.register(Box::new(Fake("a", "y")));
        assert_eq!(registry.detect(b"", "x").map(|f| f.id()), Some("b"));
        assert_eq!(registry.writer("y").map(|f| f.id()), Some("a"));
        let diagram = Diagram::new(DiagramKind::Free, "d");
        assert!(registry
            .writer("y")
            .unwrap()
            .write(&Project::new("p"), &diagram)
            .is_none());
    }
}
