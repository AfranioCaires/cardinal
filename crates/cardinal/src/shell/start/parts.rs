use crate::theme::tokens::{inset, space};
use crate::ui::Face as _;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use cardinal_i18n::tr;
use gpui::{
    div, img, prelude::*, px, AnyElement, Div, FontWeight, ImageSource, IntoElement, Rgba,
    SharedString,
};

use crate::paper::layout::rasterize;
use crate::theme::Tokens;
use crate::ui;

/// The isometric drawings of the empty states.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Illustration {
    Recents,
    Templates,
    NoResult,
    Broken,
}

impl Illustration {
    fn svg(self) -> &'static str {
        match self {
            Illustration::Recents => include_str!("../../../assets/empty/recents.svg"),
            Illustration::Templates => include_str!("../../../assets/empty/templates.svg"),
            Illustration::NoResult => include_str!("../../../assets/empty/no-result.svg"),
            Illustration::Broken => include_str!("../../../assets/empty/broken.svg"),
        }
    }
}

pub(crate) fn hex(color: Rgba) -> String {
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}",
        byte(color.r),
        byte(color.g),
        byte(color.b)
    )
}

/// `color` moved `amount` of the way toward `toward`.
fn toward(color: Rgba, toward: Rgba, amount: f32) -> Rgba {
    let step = |from: f32, to: f32| from + (to - from) * amount;
    Rgba {
        r: step(color.r, toward.r),
        g: step(color.g, toward.g),
        b: step(color.b, toward.b),
        a: 1.0,
    }
}

/// `svg`, drawn in the book's light colors, repainted with the greys of `tokens` and its accent. The six digit, upper
/// case hexes are the book's colors; the lower case `fill="#fff"` is the inside of a drawn shape, while the masks'
/// `stop-color="#fff"` stays.
///
/// In the dark the drawing is a dark object lit from above, not the light drawing inverted: its faces are the panel
/// lifted a few steps toward the text, the top lightest, and its lines are the faint text color, so nothing in it
/// glows against the surfaces around it.
pub(crate) fn recolor(svg: &str, tokens: &Tokens) -> String {
    let accent = hex(tokens.accent);
    let light = |from: &'static str, to: String| (from, to);
    let pairs: Vec<(&str, String)> = if tokens.dark {
        let lift = |amount: f32| hex(toward(tokens.panel, tokens.text, amount));
        vec![
            ("#0A0A0A", hex(tokens.text_faint)),
            ("#FFFFFF", lift(0.06)),
            ("fill=\"#fff\"", format!("fill=\"{}\"", lift(0.06))),
            ("#F6F6F6", lift(0.03)),
            ("#ECECEC", lift(0.005)),
            ("#F4F4F4", lift(0.1)),
            ("#EAEAEA", lift(0.03)),
            ("#DEDEDE", lift(0.005)),
            ("#E6E6E6", lift(0.07)),
            ("#D0D0D0", lift(0.25)),
            ("#C8C8C8", lift(0.25)),
            ("#A1A1A1", lift(0.25)),
            ("#B5B5B5", lift(0.3)),
            ("#8F8F8F", lift(0.3)),
            ("#666", hex(tokens.text_muted)),
            ("#6E64E6", accent.clone()),
            ("#3A2FB4", accent.clone()),
            ("#4D41D2", accent),
        ]
    } else {
        vec![
            light("#6E64E6", hex(tokens.accent)),
            light("#3A2FB4", hex(tokens.accent_hover)),
            light("#4D41D2", accent),
            light("#666", hex(tokens.text_muted)),
        ]
    };
    pairs
        .into_iter()
        .fold(svg.to_string(), |text, (from, to)| text.replace(from, &to))
}

thread_local! {
    static DRAWN: RefCell<HashMap<(Illustration, String, bool), Arc<gpui::RenderImage>>> =
        RefCell::new(HashMap::new());
}

/// The drawing of `illustration` in the colors of `tokens`, kept per accent and mode.
fn drawing(illustration: Illustration, tokens: &Tokens) -> Option<Arc<gpui::RenderImage>> {
    let key = (illustration, hex(tokens.accent), tokens.dark);
    if let Some(image) = DRAWN.with(|drawn| drawn.borrow().get(&key).cloned()) {
        return Some(image);
    }
    let image = rasterize(&recolor(illustration.svg(), tokens), 2.0)?;
    DRAWN.with(|drawn| drawn.borrow_mut().insert(key, image.clone()));
    Some(image)
}

/// A centered illustration, a title and an optional action, for a destination with nothing in it.
pub(crate) fn empty(
    tokens: &Tokens,
    illustration: Illustration,
    title: impl Into<SharedString>,
    action: Option<AnyElement>,
) -> AnyElement {
    empty_inset(tokens, illustration, title, action, space::REGION)
}

/// An [`empty`] state `inset` from the top and bottom of where it is placed: none inside a dialog, whose frame
/// already has its inset.
pub(crate) fn empty_inset(
    tokens: &Tokens,
    illustration: Illustration,
    title: impl Into<SharedString>,
    action: Option<AnyElement>,
    inset: f32,
) -> AnyElement {
    div()
        .w_full()
        .py(px(inset))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(space::RELATED))
        .children(drawing(illustration, tokens).map(|image| {
            img(ImageSource::Render(image))
                .w(px(240.0))
                .h(px(180.0))
                .flex_none()
        }))
        .child(
            div()
                .text_size(ui::text_size(ui::TextRole::Title))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tokens.text)
                .text_center()
                .child(title.into()),
        )
        .children(action.map(|action| div().mt(px(space::ROWS)).child(action)))
        .into_any_element()
}

/// The empty state of a search that found nothing, with a button that clears it.
pub(super) fn no_result(
    tokens: &Tokens,
    query: &str,
    clear: impl IntoElement + 'static,
) -> AnyElement {
    empty(
        tokens,
        Illustration::NoResult,
        tr!("start.no_results", query = query),
        Some(clear.into_any_element()),
    )
}

/// A section heading: its title, how many it holds, and an optional action at the far end.
pub(super) fn heading(
    tokens: &Tokens,
    title: impl Into<SharedString>,
    count: Option<String>,
    action: Option<AnyElement>,
) -> AnyElement {
    div()
        .mb(px(space::ROWS))
        .flex()
        .items_center()
        .gap(px(space::ROWS))
        .h(ui::height(ui::Control::Button))
        .child(
            div()
                .text_size(ui::text_size(ui::TextRole::Title))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
        .children(count.map(|count| {
            div()
                .text_size(ui::text_size(ui::TextRole::Control))
                .text_color(tokens.text_muted)
                .child(SharedString::from(count))
        }))
        .child(div().flex_1())
        .children(action)
        .into_any_element()
}

/// A block of the start screen: `heading` over `body`, with room below.
pub(super) fn section(heading: AnyElement, body: impl IntoElement) -> AnyElement {
    div()
        .w_full()
        .mb(px(space::SECTIONS))
        .child(heading)
        .child(body)
        .into_any_element()
}

/// `items` in `columns` equal columns.
pub(super) fn grid(columns: u16, gap_x: f32, gap_y: f32, items: Vec<AnyElement>) -> Div {
    div()
        .w_full()
        .grid()
        .grid_cols(columns)
        .gap_x(px(gap_x))
        .gap_y(px(gap_y))
        .children(items)
}

/// The column a card button holds: the kit lays a button's children out in a row, so a card puts one of these inside.
pub(super) fn stack(gap: f32) -> Div {
    div()
        .w_full()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .items_start()
        .gap(px(gap))
}

/// A text-only button for the end of a heading or a list: quiet until it is hovered.
pub(super) fn link(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
) -> gpui_component::button::Button {
    ui::plain_button(id)
        .h(ui::height(ui::Control::Button))
        .px(px(inset::CONTROL))
        .caption(label)
}

/// The short monospace tag of a file format or kind.
pub(super) fn tag(tokens: &Tokens, text: impl Into<SharedString>) -> Div {
    ui::chip(tokens, text, false)
}

/// The picture box of a card: `art` on the panel color with a hairline, `aspect` wide per high.
pub(super) fn thumb(tokens: &Tokens, aspect: f32, pad: f32, art: AnyElement) -> Div {
    ui::pick_edge(
        div()
            .w_full()
            .aspect_ratio(aspect)
            .p(px(pad))
            .rounded(ui::radius(ui::Component::Control))
            .bg(tokens.panel)
            .border_1()
            .overflow_hidden()
            .child(art),
        tokens,
        CARD,
        false,
    )
}

/// The group every start-screen card button joins, so its picture's edge answers the pointer anywhere on the card.
pub(super) const CARD: &str = "start-card";

/// One filter chip; the active one is filled.
pub(super) fn chip(
    tokens: &Tokens,
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    count: usize,
    on: bool,
) -> gpui_component::button::Button {
    gpui_component::Selectable::selected(ui::plain_button(id), on)
        .h(ui::height(ui::Control::Button))
        .px(px(inset::BUTTON))
        .rounded(ui::radius(ui::Component::Control))
        .flex()
        .items_center()
        .gap(px(space::INSIDE))
        .text_size(ui::text_size(ui::TextRole::Control))
        .font_weight(FontWeight::MEDIUM)
        .border_1()
        .border_color(if on {
            tokens.text
        } else {
            tokens.hairline_strong
        })
        .when(on, |b| b.bg(tokens.text).text_color(tokens.on_primary))
        .child(label.into())
        .child(
            div()
                .opacity(0.7)
                .child(SharedString::from(count.to_string())),
        )
}

/// `text` cut in the middle to at most `max` characters, so the start and the end of a path both stay readable.
pub(super) fn middle(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max || max < 3 {
        return text.to_string();
    }
    let keep = max - 1;
    let head = (keep * 45).div_ceil(100);
    let tail = keep - head;
    let start: String = chars.iter().take(head).collect();
    let end: String = chars.iter().skip(chars.len() - tail).collect();
    format!("{start}…{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_text_is_cut_in_the_middle_and_short_text_is_kept() {
        assert_eq!(middle("Contratos 2024", 30), "Contratos 2024");
        let cut = middle("C:\\Users\\Ana Beatriz\\Documents\\Projetos\\Loja", 20);
        assert_eq!(cut.chars().count(), 20);
        assert!(cut.starts_with("C:\\Users") && cut.ends_with("Loja") && cut.contains('…'));
    }

    #[test]
    fn the_drawings_take_the_greys_and_accent_of_the_theme() {
        for tokens in [Tokens::light(), Tokens::dark()] {
            for illustration in [
                Illustration::Recents,
                Illustration::Templates,
                Illustration::NoResult,
            ] {
                let svg = recolor(illustration.svg(), &tokens);
                assert!(!svg.contains("#4D41D2"));
                assert_eq!(svg.contains("#0A0A0A"), !tokens.dark);
            }
        }
    }
}
