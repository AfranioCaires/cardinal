use cardinal_core::extra::AREA;
use cardinal_core::shapes::Glyph;
use cardinal_core::{Element, Rect};

use super::*;
use crate::render::glyphs;

/// Avatar colors, one per area: soft tints that keep dark initials readable in both themes.
const AREA_COLORS: [u32; 8] = [
    0xa5d8ff, 0xb2f2bb, 0xffec99, 0xffc9c9, 0xd0bfff, 0xffd8a8, 0x99e9f2, 0xeebefa,
];
/// Color of the initials on an avatar.
const AVATAR_INK: u32 = 0x1e1e1e;

/// The avatar color of area `area`: the same area always gets the same tint.
pub(crate) fn area_color(area: &str) -> Rgba {
    let h = area
        .trim()
        .to_lowercase()
        .bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    gpui::rgb(AREA_COLORS[h as usize % AREA_COLORS.len()])
}

/// Up to two capital letters from the first words of `name`.
fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

/// Draws an org chart card for element `e`: the card, the avatar tinted by the person's area with their initials,
/// the name in bold and the role below it.
pub(super) fn person(cx: &mut Ctx, element: &Element, style: &Style) {
    let Style {
        ink,
        tc,
        fill,
        bounds: b,
        ..
    } = *style;
    let area = element.extra.get(AREA).map_or("", String::as_str);
    let avatar = glyphs::avatar(b);
    cx.out.push(Prim::Rect {
        r: b,
        fill: Some(fill),
        stroke: cx.outline(ink),
        radius: glyphs::card_radius(b),
    });
    let tint = [area_color(area), cx.paint.tokens.header_fill][area.trim().is_empty() as usize];
    cx.out.push(Prim::Ellipse {
        r: avatar,
        fill: Some(tint),
        stroke: cx.outline(ink),
    });
    let mut lines = element.text.lines();
    let name = lines.next().unwrap_or("");
    let role = lines.collect::<Vec<_>>().join(" ");
    cx.text(
        avatar,
        initials(name),
        avatar.h * 0.36,
        gpui::rgb(AVATAR_INK),
        Align::Center,
        false,
        true,
    );
    let Some(rect) = glyphs::label_rect(Glyph::Person, b) else {
        return;
    };
    let muted = super::table::muted(cx, element, style);
    let mid = rect.center().y;
    let name_at = [
        Rect::new(rect.x, mid - 17.0, rect.w, 17.0),
        Rect::new(rect.x, mid - 9.0, rect.w, 18.0),
    ][role.is_empty() as usize];
    // A name or role longer than the card is cut at the card's inner edge rather than drawn over its border.
    cx.out
        .push(Prim::Clip(Some(Rect::new(rect.x, b.y, rect.w, b.h))));
    cx.label(element, name_at, name, tc, 12.5, true, Align::Left);
    cx.label(
        element,
        Rect::new(rect.x, mid + 1.0, rect.w, 16.0),
        &role,
        muted,
        11.0,
        false,
        Align::Left,
    );
    cx.out.push(Prim::Clip(None));
}
