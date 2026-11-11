use cardinal_core::extra::{CIDR, IP};
use cardinal_core::network::address_problem;
use cardinal_core::shapes::Device;
use cardinal_core::{Element, Rect};

use super::*;
use crate::render::devices;

/// Color of an address that is unreadable or outside its zone's subnet.
const BAD_ADDRESS: u32 = 0xe03131;

/// Paints `parts` the way glyph shapes are painted: closed parts filled, dots in the ink, all stroked.
fn paint(cx: &mut Ctx, parts: Vec<crate::render::glyphs::Part>, s: &Style) {
    for part in parts {
        let fill = [(part.closed).then_some(s.fill), Some(s.ink)][part.solid as usize];
        cx.out.push(Prim::Path {
            pts: part.pts,
            closed: part.closed,
            fill,
            stroke: cx.stroke(s.ink).map(|st| Stroke {
                dash: part.dashed.then_some(DASH),
                ..st
            }),
        });
    }
}

/// Draws network device `e`: its picture, then its name and, below that, its address, in red when the address
/// is unreadable or outside the subnet of the zone holding the device.
pub(super) fn device(cx: &mut Ctx, e: &Element, d: Device, s: &Style) {
    paint(cx, devices::parts(d, s.b), s);
    let r = devices::device_label(s.b);
    let name = e.text.lines().next().unwrap_or("");
    cx.label(
        e,
        Rect::new(r.x, r.y, r.w, 16.0),
        name,
        s.tc,
        12.0,
        false,
        Align::Center,
    );
    let Some(ip) = e.extra.get(IP).filter(|v| !v.trim().is_empty()) else {
        return;
    };
    let muted = super::table::muted(cx, e, s);
    let color = [muted, gpui::rgb(BAD_ADDRESS)][address_problem(cx.d, e).is_some() as usize];
    cx.text(
        Rect::new(r.x, r.y + 15.0, r.w, 14.0),
        ip.trim().to_string(),
        10.5,
        color,
        Align::Center,
        false,
        false,
    );
}

/// Draws network zone `e`: the dashed frame, its name in bold and its address block after it.
pub(super) fn zone(cx: &mut Ctx, e: &Element, s: &Style) {
    cx.out.push(Prim::Rect {
        r: s.b,
        fill: Some(s.fill),
        stroke: cx.stroke(s.ink).map(|st| Stroke {
            dash: Some(DASH),
            ..st
        }),
        radius: 8.0,
    });
    let r = devices::zone_label(s.b);
    let name = e.text.lines().next().unwrap_or("");
    let cidr = e.extra.get(CIDR).map_or("", |c| c.trim());
    let name_w = (name.chars().count() as f32 * 12.0 * 0.5 + 6.0).min(r.w);
    cx.label(
        e,
        Rect::new(r.x, r.y, name_w, r.h),
        name,
        s.tc,
        12.0,
        true,
        Align::Left,
    );
    let muted = super::table::muted(cx, e, s);
    let block = format!("· {cidr}");
    if cidr.is_empty() {
        return;
    }
    cx.text(
        Rect::new(r.x + name_w, r.y, (r.w - name_w).max(0.0), r.h),
        block,
        11.0,
        muted,
        Align::Left,
        false,
        false,
    );
}
