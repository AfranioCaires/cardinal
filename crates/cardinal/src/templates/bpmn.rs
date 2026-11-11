use cardinal_core::bpmn::set_extra;
use cardinal_core::extra::{BPMN_TASK, BPMN_TRIGGER};
use cardinal_core::{Diagram, DiagramKind, ElementId, Rect};
use cardinal_i18n::tr;

use super::{boxed, link};

/// Adds BPMN shape `id` with `text`, its top left at (`x`, `y`) and its default size, with extra `key` set to
/// `value` when that is not empty.
fn add(d: &mut Diagram, id: &str, x: f32, y: f32, text: &str, key: &str, value: &str) -> ElementId {
    let (w, h) = cardinal_core::shapes::def(id).map_or((120.0, 80.0), |def| def.size);
    let e = boxed(d, id, Rect::new(x, y, w, h), text);
    if let Some(el) = d.get_mut(e) {
        set_extra(el, key, value, "");
    }
    e
}

/// Adds container shape `id` named `name` filling `r`.
fn frame(d: &mut Diagram, id: &str, name: &str, r: Rect) -> ElementId {
    let f = boxed(d, id, r, name);
    if let Some(e) = d.get_mut(f) {
        e.container = true;
    }
    f
}

/// Order fulfillment in a shop with sales and warehouse lanes: an order message starts it, a stock check splits
/// it, the card is charged, and the warehouse packs and ships after the courier's pickup time.
pub fn bpmn() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Bpmn, "");
    frame(
        &mut d,
        "bpmn_pool",
        tr!("templates.bpmn.shop"),
        Rect::new(20.0, 20.0, 1010.0, 400.0),
    );
    let sales = frame(
        &mut d,
        "bpmn_lane",
        tr!("templates.bpmn.sales"),
        Rect::new(50.0, 20.0, 980.0, 220.0),
    );
    let stock = frame(
        &mut d,
        "bpmn_lane",
        tr!("templates.bpmn.warehouse"),
        Rect::new(50.0, 240.0, 980.0, 180.0),
    );
    let start = add(
        &mut d,
        "bpmn_start",
        100.0,
        82.0,
        tr!("templates.bpmn.received"),
        BPMN_TRIGGER,
        "message",
    );
    let check = add(
        &mut d,
        "bpmn_task",
        180.0,
        60.0,
        tr!("templates.bpmn.check"),
        BPMN_TASK,
        "user",
    );
    let order = add(
        &mut d,
        "bpmn_data_object",
        220.0,
        165.0,
        tr!("templates.bpmn.order"),
        "",
        "",
    );
    let in_stock = add(
        &mut d,
        "bpmn_gateway",
        355.0,
        75.0,
        tr!("templates.bpmn.in_stock"),
        "",
        "",
    );
    let charge = add(
        &mut d,
        "bpmn_task",
        470.0,
        60.0,
        tr!("templates.bpmn.charge"),
        BPMN_TASK,
        "service",
    );
    let missing = add(
        &mut d,
        "bpmn_end",
        362.0,
        172.0,
        tr!("templates.bpmn.out_of_stock"),
        BPMN_TRIGGER,
        "error",
    );
    let pack = add(
        &mut d,
        "bpmn_task",
        620.0,
        290.0,
        tr!("templates.bpmn.pack"),
        BPMN_TASK,
        "manual",
    );
    let pickup = add(
        &mut d,
        "bpmn_intermediate",
        800.0,
        312.0,
        tr!("templates.bpmn.pickup"),
        BPMN_TRIGGER,
        "timer",
    );
    let shipped = add(
        &mut d,
        "bpmn_end",
        920.0,
        312.0,
        tr!("templates.bpmn.shipped"),
        "",
        "",
    );
    d.adopt(&[sales, stock]);
    d.adopt(&[start, check, order, in_stock, charge, missing]);
    d.adopt(&[pack, pickup, shipped]);
    link(&mut d, start, check, "");
    link(&mut d, check, order, "");
    link(&mut d, check, in_stock, "");
    link(&mut d, in_stock, charge, tr!("templates.bpmn.yes"));
    link(&mut d, in_stock, missing, tr!("templates.bpmn.no"));
    link(&mut d, charge, pack, "");
    link(&mut d, pack, pickup, "");
    link(&mut d, pickup, shipped, "");
    d
}
