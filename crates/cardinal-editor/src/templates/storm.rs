use cardinal_core::{Diagram, DiagramKind, ElementId, Rect};
use cardinal_i18n::tr;

use super::{boxed, link};

/// Adds a bounded context lane named `name` filling `rect`.
fn context(diagram: &mut Diagram, name: &str, rect: Rect) -> ElementId {
    let lane = boxed(diagram, "es_context", rect, name);
    if let Some(element) = diagram.get_mut(lane) {
        element.container = true;
    }
    lane
}

/// Adds sticky note `id` with `text`, its top left at (`x`, `y`) and its default size.
fn sticky(diagram: &mut Diagram, id: &str, x: f32, y: f32, text: &str) -> ElementId {
    let (w, h) = cardinal_core::shapes::def(id).map_or((120.0, 120.0), |def| def.size);
    boxed(diagram, id, Rect::new(x, y, w, h), text)
}

/// A story told left to right across two bounded contexts: an actor gives a command to an aggregate, its event
/// sets off a policy that commands an external system in the second context, and that event updates a read
/// model, with a hotspot left open. `texts` holds the two contexts, the actor, command, aggregate, event, policy,
/// read model, second command, external system, second event and hotspot.
fn two_contexts(texts: [&str; 12]) -> Diagram {
    let [first, second, actor, command, aggregate, event, policy, read, command2, external, event2, hotspot] =
        texts;
    let mut diagram = Diagram::new(DiagramKind::EventStorming, "");
    context(&mut diagram, first, Rect::new(20.0, 20.0, 1480.0, 230.0));
    context(&mut diagram, second, Rect::new(20.0, 270.0, 1480.0, 230.0));
    let actor = sticky(&mut diagram, "es_actor", 50.0, 100.0, actor);
    let command = sticky(&mut diagram, "es_command", 190.0, 80.0, command);
    let aggregate = sticky(&mut diagram, "es_aggregate", 360.0, 80.0, aggregate);
    let event = sticky(&mut diagram, "es_event", 580.0, 80.0, event);
    let policy = sticky(&mut diagram, "es_policy", 750.0, 80.0, policy);
    let read = sticky(&mut diagram, "es_read_model", 1340.0, 80.0, read);
    let command2 = sticky(&mut diagram, "es_command", 750.0, 330.0, command2);
    let external = sticky(&mut diagram, "es_external", 920.0, 330.0, external);
    let event2 = sticky(&mut diagram, "es_event", 1140.0, 330.0, event2);
    sticky(&mut diagram, "es_hotspot", 1340.0, 335.0, hotspot);
    let placed: Vec<ElementId> = diagram
        .elements
        .iter()
        .filter(|e| !e.kind.is_line())
        .map(|e| e.id)
        .collect();
    diagram.adopt(&placed);
    link(&mut diagram, actor, command, "");
    link(&mut diagram, command, aggregate, "");
    link(&mut diagram, aggregate, event, "");
    link(&mut diagram, event, policy, "");
    link(&mut diagram, policy, command2, "");
    link(&mut diagram, command2, external, "");
    link(&mut diagram, external, event2, "");
    link(&mut diagram, event2, read, "");
    diagram
}

/// A checkout across ordering and payments: a customer places an order, a policy charges the card through the
/// payment provider, and the order status shows the outcome, with a hotspot on declined cards.
pub fn storm() -> Diagram {
    two_contexts([
        tr!("templates.storm.ordering"),
        tr!("templates.storm.payments"),
        tr!("templates.storm.customer"),
        tr!("templates.storm.place"),
        tr!("templates.storm.order"),
        tr!("templates.storm.placed"),
        tr!("templates.storm.policy"),
        tr!("templates.storm.status"),
        tr!("templates.storm.charge"),
        tr!("templates.storm.provider"),
        tr!("templates.storm.captured"),
        tr!("templates.storm.declined"),
    ])
}

/// Booking at a clinic: a patient books an appointment, a policy sends a reminder through an SMS gateway, and
/// the doctor's agenda shows it, with a hotspot on patients who do not show up.
pub fn clinic() -> Diagram {
    two_contexts([
        tr!("templates.clinic.scheduling"),
        tr!("templates.clinic.reminders"),
        tr!("templates.clinic.patient"),
        tr!("templates.clinic.book"),
        tr!("templates.clinic.agenda"),
        tr!("templates.clinic.booked"),
        tr!("templates.clinic.policy"),
        tr!("templates.clinic.doctor_agenda"),
        tr!("templates.clinic.remind"),
        tr!("templates.clinic.sms"),
        tr!("templates.clinic.sent"),
        tr!("templates.clinic.no_show"),
    ])
}
