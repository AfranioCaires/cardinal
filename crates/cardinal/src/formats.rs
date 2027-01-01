//! Cardinal's file formats, which live in `cardinal-formats`.

pub use cardinal_formats::*;

#[cfg(test)]
mod tests {
    use cardinal_core::Diagram;

    #[test]
    fn an_exported_selection_opens_again_with_only_what_was_selected() {
        use crate::render::export::{png_with, svg_with, ImageOptions};
        use cardinal_core::{DiagramKind, ElementKind, Rect};
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "shop");
        let order = diagram.add(
            ElementKind::Entity,
            Rect::new(0.0, 0.0, 100.0, 40.0),
            "Order",
        );
        diagram.add(
            ElementKind::Entity,
            Rect::new(200.0, 0.0, 100.0, 40.0),
            "Client",
        );
        let image_options = ImageOptions {
            only: vec![order],
            transparent: true,
            embed: true,
        };
        let svg = svg_with(&diagram, &image_options).into_bytes();
        for (file, bytes) in [
            ("a.png", png_with(&diagram, &image_options, 1.0).unwrap()),
            ("a.svg", svg),
        ] {
            let docs = crate::io::open_bytes(bytes, file, None, &mut 0).unwrap();
            let texts: Vec<&str> = docs[0]
                .diagram
                .elements
                .iter()
                .map(|e| e.text.as_str())
                .collect();
            assert_eq!(texts, ["Order"], "{file}");
            assert!(docs[0].path.is_none());
        }
        let plain = png_with(&diagram, &ImageOptions::default(), 1.0).unwrap();
        assert!(crate::io::open_bytes(plain, "b.png", None, &mut 0).is_err());
    }
}
