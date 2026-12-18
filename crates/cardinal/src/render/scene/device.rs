use cardinal_core::extra::{CIDR, IP};
use cardinal_core::network::address_problem;
use cardinal_core::shapes::Device;
use cardinal_core::{Element, Rect};

use super::*;
use crate::render::devices;

/// Color of an address that is unreadable or outside its zone's subnet.
const BAD_ADDRESS: u32 = 0xe03131;

/// Draws network device `e`: its picture, then its name and, below that, its address, in red when the address
/// is unreadable or outside the subnet of the zone holding the device.
pub(super) fn device(cx: &mut Ctx, element: &Element, device: Device, style: &Style) {
    cx.parts(
        devices::parts(device, style.bounds),
        Some(style.fill),
        style.ink,
        true,
    );
    let rect = devices::device_label(style.bounds);
    let name = element.text.lines().next().unwrap_or("");
    cx.label(
        element,
        Rect::new(rect.x, rect.y, rect.w, 16.0),
        name,
        style.tc,
        12.0,
        false,
        Align::Center,
    );
    let Some(ip) = element.extra.get(IP).filter(|v| !v.trim().is_empty()) else {
        return;
    };
    let muted = super::table::muted(cx, element, style);
    let color =
        [muted, gpui::rgb(BAD_ADDRESS)][address_problem(cx.diagram, element).is_some() as usize];
    cx.text(
        Rect::new(rect.x, rect.y + 15.0, rect.w, 14.0),
        ip.trim().to_string(),
        10.5,
        color,
        Align::Center,
        false,
        false,
    );
}

/// Draws network zone `e`: the dashed frame, its name in bold and its address block after it.
pub(super) fn zone(cx: &mut Ctx, element: &Element, style: &Style) {
    cx.out.push(Prim::Rect {
        r: style.bounds,
        fill: Some(style.fill),
        stroke: cx.outline(style.ink).map(|st| Stroke {
            dash: Some(DASH),
            ..st
        }),
        radius: 8.0,
    });
    let rect = devices::zone_label(style.bounds);
    let name = element.text.lines().next().unwrap_or("");
    let cidr = element.extra.get(CIDR).map_or("", |c| c.trim());
    let muted = super::table::muted(cx, element, style);
    if cidr.is_empty() {
        cx.label(element, rect, name, style.tc, 12.0, true, Align::Left);
        return;
    }
    let block = format!(" · {cidr}");
    cx.out.push(Prim::Text(TextPrim {
        rect,
        text: format!("{name}{block}"),
        size: 12.0,
        bold: false,
        italic: false,
        mono: false,
        family: None,
        color: muted,
        align: Align::Left,
        runs: vec![
            Run {
                len: name.len(),
                bold: Some(true),
                color: Some(style.tc),
                ..Run::default()
            },
            Run {
                len: block.len(),
                ..Run::default()
            },
        ],
    }));
}
