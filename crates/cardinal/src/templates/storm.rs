use cardinal_core::{Diagram, DiagramKind, ElementId, Rect};
use cardinal_i18n::tr;

use super::{boxed, link};

/// Adds a bounded context lane named `name` filling `r`.
fn context(d: &mut Diagram, name: &str, r: Rect) -> ElementId {
    let lane = boxed(d, "es_context", r, name);
    if let Some(e) = d.get_mut(lane) {
        e.container = true;
    }
    lane
}

/// Adds sticky note `id` with `text`, its top left at (`x`, `y`) and its default size.
fn sticky(d: &mut Diagram, id: &str, x: f32, y: f32, text: &str) -> ElementId {
    let (w, h) = cardinal_core::shapes::def(id).map_or((120.0, 120.0), |def| def.size);
    boxed(d, id, Rect::new(x, y, w, h), text)
}

/// A checkout told left to right across two bounded contexts: a customer places an order, a policy charges the
/// card through the payment provider, and the order status shows the outcome, with a hotspot on declined cards.
pub fn storm() -> Diagram {
    let mut d = Diagram::new(DiagramKind::EventStorming, "");
    context(
        &mut d,
        tr!("templates.storm.ordering"),
        Rect::new(20.0, 20.0, 1480.0, 230.0),
    );
    context(
        &mut d,
        tr!("templates.storm.payments"),
        Rect::new(20.0, 270.0, 1480.0, 230.0),
    );
    let customer = sticky(
        &mut d,
        "es_actor",
        50.0,
        100.0,
        tr!("templates.storm.customer"),
    );
    let place = sticky(
        &mut d,
        "es_command",
        190.0,
        80.0,
        tr!("templates.storm.place"),
    );
    let order = sticky(
        &mut d,
        "es_aggregate",
        360.0,
        80.0,
        tr!("templates.storm.order"),
    );
    let placed = sticky(
        &mut d,
        "es_event",
        580.0,
        80.0,
        tr!("templates.storm.placed"),
    );
    let policy = sticky(
        &mut d,
        "es_policy",
        750.0,
        80.0,
        tr!("templates.storm.policy"),
    );
    let status = sticky(
        &mut d,
        "es_read_model",
        1340.0,
        80.0,
        tr!("templates.storm.status"),
    );
    let charge = sticky(
        &mut d,
        "es_command",
        750.0,
        330.0,
        tr!("templates.storm.charge"),
    );
    let provider = sticky(
        &mut d,
        "es_external",
        920.0,
        330.0,
        tr!("templates.storm.provider"),
    );
    let captured = sticky(
        &mut d,
        "es_event",
        1140.0,
        330.0,
        tr!("templates.storm.captured"),
    );
    sticky(
        &mut d,
        "es_hotspot",
        1340.0,
        335.0,
        tr!("templates.storm.declined"),
    );
    let placed_shapes: Vec<ElementId> = d
        .elements
        .iter()
        .filter(|e| !e.kind.is_line())
        .map(|e| e.id)
        .collect();
    d.adopt(&placed_shapes);
    link(&mut d, customer, place, "");
    link(&mut d, place, order, "");
    link(&mut d, order, placed, "");
    link(&mut d, placed, policy, "");
    link(&mut d, policy, charge, "");
    link(&mut d, charge, provider, "");
    link(&mut d, provider, captured, "");
    link(&mut d, captured, status, "");
    d
}
