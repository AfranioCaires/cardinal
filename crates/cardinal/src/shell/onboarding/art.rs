//! The isometric drawings of the setup and of the first empty canvas, repainted in the colors of the theme.
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use cardinal_i18n::tr;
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

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The drawing's own words and colors: `@@name@@` marks a translated label, `#AA00nn` a face of the selection block
/// (1 top, 2 front, 3 side) or a status color (11 error, 12 warning, 13 success). `safe` is a color-vision mode.
fn paint(art: Art, tokens: &Tokens, safe: bool) -> String {
    let labels = [
        ("flow", tr!("onboarding.art.flow")),
        ("architecture", tr!("onboarding.art.architecture")),
        ("mind", tr!("onboarding.art.mind")),
        ("board", tr!("onboarding.art.board")),
        ("document", tr!("onboarding.art.document")),
        ("data", tr!("onboarding.art.data")),
        ("one_file", tr!("onboarding.art.one_file")),
        ("all_diagrams", tr!("onboarding.art.all_diagrams")),
        ("surfaces", tr!("onboarding.art.surfaces")),
        (
            "surfaces_value",
            if tokens.dark {
                tr!("onboarding.art.surfaces_dark")
            } else {
                tr!("onboarding.art.surfaces_light")
            },
        ),
        ("selection", tr!("onboarding.art.selection")),
        (
            "selection_value",
            if safe {
                tr!("onboarding.art.selection_value_safe")
            } else {
                tr!("onboarding.art.selection_value")
            },
        ),
        ("panel", tr!("onboarding.art.panel")),
        ("status", tr!("onboarding.art.status")),
        (
            "status_value",
            if safe {
                tr!("onboarding.art.status_value_safe")
            } else {
                tr!("onboarding.art.status_value")
            },
        ),
        ("zero_shapes", tr!("onboarding.art.zero_shapes")),
    ];
    let block = tokens.selection;
    let colors = [
        ("#AA0001", mix(block, 1.0, 0.2)),
        ("#AA0002", block),
        ("#AA0003", mix(block, 0.0, 0.24)),
        ("#AA0011", tokens.danger),
        ("#AA0012", tokens.warning),
        ("#AA0013", tokens.success),
    ];
    let mut svg = recolor(art.svg(), tokens);
    for (name, text) in labels.iter() {
        svg = svg.replace(&format!("@@{name}@@"), &escape(text));
    }
    for (from, to) in colors {
        svg = svg.replace(from, &hex(to));
    }
    svg
}

/// The drawing in the colors of `tokens`; `safe` is whether a color-vision mode is on.
pub(crate) fn drawing(art: Art, tokens: &Tokens, safe: bool) -> Option<Arc<gpui::RenderImage>> {
    let key = (
        art,
        format!(
            "{}{}{}{}{}",
            hex(tokens.accent),
            hex(tokens.selection),
            hex(tokens.danger),
            tokens.dark,
            safe
        ),
    );
    if let Some(image) = DRAWN.with(|drawn| drawn.borrow().get(&key).cloned()) {
        return Some(image);
    }
    let image = rasterize(&paint(art, tokens, safe), 2.0)?;
    DRAWN.with(|drawn| drawn.borrow_mut().insert(key, image.clone()));
    Some(image)
}

/// The drawing as an element `width` by `height` pixels, scaled to fit; nothing when it cannot be drawn.
pub(crate) fn picture(
    art: Art,
    tokens: &Tokens,
    safe: bool,
    width: f32,
    height: f32,
) -> Option<impl IntoElement> {
    drawing(art, tokens, safe).map(|image| {
        img(gpui::ImageSource::Render(image))
            .w(px(width))
            .h(px(height))
            .flex_none()
            .object_fit(ObjectFit::Contain)
    })
}
