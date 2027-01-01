use cardinal_core::bpmn::set_extra;
use cardinal_core::extra::{BPMN_TASK, BPMN_TRIGGER};
use cardinal_core::{Diagram, DiagramKind, ElementId, Rect};
use cardinal_i18n::tr;

use super::{boxed, link};

/// Adds BPMN shape `id` with `text`, its top left at (`x`, `y`) and its default size, with extra `key` set to
/// `value` when that is not empty.
fn add(
    diagram: &mut Diagram,
    id: &str,
    x: f32,
    y: f32,
    text: &str,
    key: &str,
    value: &str,
) -> ElementId {
    let (w, h) = cardinal_core::shapes::def(id).map_or((120.0, 80.0), |def| def.size);
    let element_id = boxed(diagram, id, Rect::new(x, y, w, h), text);
    if let Some(el) = diagram.get_mut(element_id) {
        set_extra(el, key, value, "");
    }
    element_id
}

/// Adds container shape `id` named `name` filling `rect`.
fn frame(diagram: &mut Diagram, id: &str, name: &str, rect: Rect) -> ElementId {
    let element_id = boxed(diagram, id, rect, name);
    if let Some(element) = diagram.get_mut(element_id) {
        element.container = true;
    }
    element_id
}

/// A process in one pool with two lanes: a message starts it, a person does a task that reads a data object, a
/// gateway either ends it with an error or lets a service task run, and the second lane does a manual task and
/// waits for a time before it ends. `texts` holds the pool, the two lanes, the start, the person's task, the data
/// object, the gateway's question, the service task, the error end, the manual task, the wait, the end, and the
/// yes and no answers.
fn two_lanes(texts: [&str; 14]) -> Diagram {
    let [pool, lane1, lane2, start, check, data, question, service, error, manual, wait, end, yes, no] =
        texts;
    let mut diagram = Diagram::new(DiagramKind::Bpmn, "");
    frame(
        &mut diagram,
        "bpmn_pool",
        pool,
        Rect::new(20.0, 20.0, 1010.0, 400.0),
    );
    let lane1 = frame(
        &mut diagram,
        "bpmn_lane",
        lane1,
        Rect::new(50.0, 20.0, 980.0, 220.0),
    );
    let lane2 = frame(
        &mut diagram,
        "bpmn_lane",
        lane2,
        Rect::new(50.0, 240.0, 980.0, 180.0),
    );
    let start = add(
        &mut diagram,
        "bpmn_start",
        100.0,
        82.0,
        start,
        BPMN_TRIGGER,
        "message",
    );
    let check = add(
        &mut diagram,
        "bpmn_task",
        180.0,
        60.0,
        check,
        BPMN_TASK,
        "user",
    );
    let data = add(&mut diagram, "bpmn_data_object", 220.0, 165.0, data, "", "");
    let gateway = add(&mut diagram, "bpmn_gateway", 355.0, 75.0, question, "", "");
    let service = add(
        &mut diagram,
        "bpmn_task",
        470.0,
        60.0,
        service,
        BPMN_TASK,
        "service",
    );
    let error = add(
        &mut diagram,
        "bpmn_end",
        362.0,
        172.0,
        error,
        BPMN_TRIGGER,
        "error",
    );
    let manual = add(
        &mut diagram,
        "bpmn_task",
        620.0,
        290.0,
        manual,
        BPMN_TASK,
        "manual",
    );
    let wait = add(
        &mut diagram,
        "bpmn_intermediate",
        800.0,
        312.0,
        wait,
        BPMN_TRIGGER,
        "timer",
    );
    let end = add(&mut diagram, "bpmn_end", 920.0, 312.0, end, "", "");
    diagram.adopt(&[lane1, lane2]);
    diagram.adopt(&[start, check, data, gateway, service, error]);
    diagram.adopt(&[manual, wait, end]);
    link(&mut diagram, start, check, "");
    link(&mut diagram, check, data, "");
    link(&mut diagram, check, gateway, "");
    link(&mut diagram, gateway, service, yes);
    link(&mut diagram, gateway, error, no);
    link(&mut diagram, service, manual, "");
    link(&mut diagram, manual, wait, "");
    link(&mut diagram, wait, end, "");
    diagram
}

/// Order fulfillment in a shop with sales and warehouse lanes: an order message starts it, a stock check splits
/// it, the card is charged, and the warehouse packs and ships after the courier's pickup time.
pub fn bpmn() -> Diagram {
    two_lanes([
        tr!("templates.bpmn.shop"),
        tr!("templates.bpmn.sales"),
        tr!("templates.bpmn.warehouse"),
        tr!("templates.bpmn.received"),
        tr!("templates.bpmn.check"),
        tr!("templates.bpmn.order"),
        tr!("templates.bpmn.in_stock"),
        tr!("templates.bpmn.charge"),
        tr!("templates.bpmn.out_of_stock"),
        tr!("templates.bpmn.pack"),
        tr!("templates.bpmn.pickup"),
        tr!("templates.bpmn.shipped"),
        tr!("templates.bpmn.yes"),
        tr!("templates.bpmn.no"),
    ])
}

/// A refund with support and finance lanes: a request arrives, support checks the receipt and the deadline,
/// the approval is recorded, and finance pays back and waits for the bank.
pub fn refund() -> Diagram {
    two_lanes([
        tr!("templates.refund.store"),
        tr!("templates.refund.support"),
        tr!("templates.refund.finance"),
        tr!("templates.refund.request"),
        tr!("templates.refund.review"),
        tr!("templates.refund.receipt"),
        tr!("templates.refund.in_time"),
        tr!("templates.refund.record"),
        tr!("templates.refund.refused"),
        tr!("templates.refund.pay_back"),
        tr!("templates.refund.bank"),
        tr!("templates.refund.refunded"),
        tr!("templates.bpmn.yes"),
        tr!("templates.bpmn.no"),
    ])
}
