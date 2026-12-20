//! The isometric drawings of the setup and of the first empty canvas, repainted in the colors of the theme. They
//! carry no words.
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use gpui::{img, prelude::*, px, IntoElement, ObjectFit, Rgba};

use crate::paper::layout::rasterize;
use crate::shell::start::parts::{hex, recolor};
use crate::theme::Tokens;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Art {
    Product,
    Editor,
    Blank,
    Example,
    Files,
    Arrival,
}

impl Art {
    fn svg(self) -> &'static str {
        match self {
            Art::Product => include_str!("../../../assets/onboarding/product.svg"),
            Art::Editor => include_str!("../../../assets/onboarding/editor.svg"),
            Art::Blank => include_str!("../../../assets/onboarding/blank.svg"),
            Art::Example => include_str!("../../../assets/onboarding/example.svg"),
            Art::Files => include_str!("../../../assets/onboarding/files.svg"),
            Art::Arrival => include_str!("../../../assets/onboarding/arrival.svg"),
        }
    }
}

thread_local! {
    static DRAWN: RefCell<HashMap<(Art, String), Arc<gpui::RenderImage>>> =
        RefCell::new(HashMap::new());
}

fn mix(color: Rgba, toward: f32, amount: f32) -> Rgba {
    Rgba {
        r: color.r + (toward - color.r) * amount,
        g: color.g + (toward - color.g) * amount,
        b: color.b + (toward - color.b) * amount,
        a: 1.0,
    }
}

/// The drawing in the colors of `tokens`: `#AA00nn` is a face of the selection block (1 top, 2 front, 3 side) or a
/// status color (11 error, 12 warning, 13 success).
fn paint(art: Art, tokens: &Tokens) -> String {
    let block = tokens.selection;
    // Lit from above: in the light the top is the block lifted toward white; in the dark the top is the block itself
    // and the sides fall into shadow, so it does not glow brighter than the theme's own accent.
    let (top, front, side) = if tokens.dark {
        (block, mix(block, 0.0, 0.3), mix(block, 0.0, 0.48))
    } else {
        (mix(block, 1.0, 0.2), block, mix(block, 0.0, 0.24))
    };
    let colors = [
        ("#AA0001", top),
        ("#AA0002", front),
        ("#AA0003", side),
        ("#AA0011", tokens.danger),
        ("#AA0012", tokens.warning),
        ("#AA0013", tokens.success),
    ];
    let mut svg = recolor(art.svg(), tokens);
    for (from, to) in colors {
        svg = svg.replace(from, &hex(to));
    }
    svg
}

/// The drawing in the colors of `tokens`.
pub(crate) fn drawing(art: Art, tokens: &Tokens) -> Option<Arc<gpui::RenderImage>> {
    let key = (
        art,
        format!(
            "{}{}{}{}",
            hex(tokens.accent),
            hex(tokens.selection),
            hex(tokens.danger),
            tokens.dark
        ),
    );
    if let Some(image) = DRAWN.with(|drawn| drawn.borrow().get(&key).cloned()) {
        return Some(image);
    }
    let image = rasterize(&paint(art, tokens), 2.0)?;
    DRAWN.with(|drawn| drawn.borrow_mut().insert(key, image.clone()));
    Some(image)
}

/// The drawing as an element `width` by `height` pixels, scaled to fit; nothing when it cannot be drawn.
pub(crate) fn picture(
    art: Art,
    tokens: &Tokens,
    width: f32,
    height: f32,
) -> Option<impl IntoElement> {
    drawing(art, tokens).map(|image| {
        img(gpui::ImageSource::Render(image))
            .w(px(width))
            .h(px(height))
            .flex_none()
            .object_fit(ObjectFit::Contain)
    })
}
