use crate::extra::{BPMN_GATEWAY, BPMN_TASK, BPMN_TRIGGER};
use crate::model::*;
use crate::shapes::{Bpmn, Glyph};

/// What sets off or results from a BPMN event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trigger {
    /// A plain event.
    #[default]
    None,
    /// A message arriving or being sent.
    Message,
    /// A date, time or delay.
    Timer,
    /// An error being caught or thrown.
    Error,
}

impl Trigger {
    /// Every trigger, in picker order.
    pub const ALL: [Trigger; 4] = [
        Trigger::None,
        Trigger::Message,
        Trigger::Timer,
        Trigger::Error,
    ];

    /// Stable name stored in files; empty for a plain event.
    pub fn name(self) -> &'static str {
        match self {
            Trigger::None => "",
            Trigger::Message => "message",
            Trigger::Timer => "timer",
            Trigger::Error => "error",
        }
    }
}

/// How a BPMN gateway splits or joins the flow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gateway {
    /// Exactly one way out, drawn with an X.
    #[default]
    Exclusive,
    /// Every way out at once, drawn with a plus.
    Parallel,
    /// One or more ways out, drawn with a circle.
    Inclusive,
}

impl Gateway {
    /// Every gateway, in picker order.
    pub const ALL: [Gateway; 3] = [Gateway::Exclusive, Gateway::Parallel, Gateway::Inclusive];

    /// Stable name stored in files.
    pub fn name(self) -> &'static str {
        match self {
            Gateway::Exclusive => "exclusive",
            Gateway::Parallel => "parallel",
            Gateway::Inclusive => "inclusive",
        }
    }
}

/// Who or what does a BPMN task.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TaskType {
    /// A task of no particular type.
    #[default]
    None,
    /// A person, through software.
    User,
    /// A system, automatically.
    Service,
    /// A person, by hand.
    Manual,
    /// A script run by the process engine.
    Script,
    /// Sending a message.
    Send,
    /// Waiting for a message.
    Receive,
}

impl TaskType {
    /// Every task type, in picker order.
    pub const ALL: [TaskType; 7] = [
        TaskType::None,
        TaskType::User,
        TaskType::Service,
        TaskType::Manual,
        TaskType::Script,
        TaskType::Send,
        TaskType::Receive,
    ];

    /// Stable name stored in files; empty for a plain task.
    pub fn name(self) -> &'static str {
        match self {
            TaskType::None => "",
            TaskType::User => "user",
            TaskType::Service => "service",
            TaskType::Manual => "manual",
            TaskType::Script => "script",
            TaskType::Send => "send",
            TaskType::Receive => "receive",
        }
    }
}

/// The BPMN element `e` is, when it is one.
pub fn part_of(e: &Element) -> Option<Bpmn> {
    match e.glyph()? {
        Glyph::Bpmn(k) => Some(k),
        _ => None,
    }
}

/// The item of `all` whose name extra `key` of `e` holds, or the first when it holds none.
fn read<T: Copy>(e: &Element, key: &str, all: &[T], name: fn(T) -> &'static str) -> T {
    let v = e.extra.get(key).map_or("", |v| v.trim());
    all.iter()
        .copied()
        .find(|t| name(*t) == v)
        .unwrap_or(all[0])
}

pub fn trigger(e: &Element) -> Trigger {
    read(e, BPMN_TRIGGER, &Trigger::ALL, Trigger::name)
}

pub fn gateway(e: &Element) -> Gateway {
    read(e, BPMN_GATEWAY, &Gateway::ALL, Gateway::name)
}

pub fn task_type(e: &Element) -> TaskType {
    read(e, BPMN_TASK, &TaskType::ALL, TaskType::name)
}

/// Stores `name` under extra `key` of `e`, removing the extra when the name is empty or the default.
pub fn set_extra(e: &mut Element, key: &str, name: &str, default: &str) {
    if name.is_empty() || name == default {
        e.extra.remove(key);
        return;
    }
    e.extra.insert(key.into(), name.into());
}

/// Whether `e` is an event of any position.
pub fn is_event(e: &Element) -> bool {
    matches!(
        part_of(e),
        Some(Bpmn::Start | Bpmn::Intermediate | Bpmn::End)
    )
}

/// The pool holding element `id` of `d`, if any.
pub fn pool_of(d: &Diagram, id: ElementId) -> Option<ElementId> {
    d.owner_path(id)
        .into_iter()
        .skip(1)
        .find(|o| d.get(*o).and_then(part_of) == Some(Bpmn::Pool))
}

/// How a BPMN line between two elements is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// The order of steps inside one pool: solid with a filled arrow.
    Sequence,
    /// A message between pools: dashed with an open arrow.
    Message,
    /// Data read or written by a step: dotted with an open arrow.
    Data,
}

/// What line `line` of `d` stands for, judged by what it joins: data objects make a data association, ends in
/// different pools a message flow, anything else a sequence flow.
pub fn flow_of(d: &Diagram, line: &Line) -> Flow {
    let (a, b) = (line.a.element, line.b.element);
    let data = [a, b]
        .into_iter()
        .flatten()
        .any(|id| d.get(id).and_then(part_of) == Some(Bpmn::DataObject));
    if data {
        return Flow::Data;
    }
    let (Some(a), Some(b)) = (a, b) else {
        return Flow::Sequence;
    };
    let pools = (pool_of(d, a), pool_of(d, b));
    if pools.0.is_some() && pools.1.is_some() && pools.0 != pools.1 {
        return Flow::Message;
    }
    Flow::Sequence
}

/// Connects two BPMN shapes as [`crate::edit::link_shapes`] does, styling the line as the flow it stands for.
pub fn connect(d: &mut Diagram, a: ElementId, b: ElementId) -> Result<Vec<ElementId>, String> {
    let ids = crate::edit::link_shapes(d, a, b)?;
    style_flow(d, ids[0]);
    Ok(ids)
}

/// Gives line `id` of `d` the look of the flow it stands for, routed at right angles.
pub fn style_flow(d: &mut Diagram, id: ElementId) {
    let Some(flow) = d.get(id).and_then(|e| e.line()).map(|l| flow_of(d, l)) else {
        return;
    };
    let Some(l) = d.get_mut(id).and_then(|e| e.line_mut()) else {
        return;
    };
    l.path = LinePath::Orthogonal;
    l.b.arrow = true;
    l.dashed = flow != Flow::Sequence;
    l.open_arrow = flow != Flow::Sequence;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{connect_shapes, create_shape};
    use crate::geom::{Point, Rect};

    fn add(d: &mut Diagram, id: &str, x: f32, y: f32) -> ElementId {
        create_shape(d, crate::shapes::def(id).unwrap(), Point::new(x, y))
    }

    fn pool(d: &mut Diagram, r: Rect) -> ElementId {
        let p = add(d, "bpmn_pool", r.center().x, r.center().y);
        let e = d.get_mut(p).unwrap();
        e.bounds = r;
        e.container = true;
        p
    }

    #[test]
    fn flows_take_the_look_of_what_they_join() {
        let mut d = Diagram::new(DiagramKind::Bpmn, "t");
        let shop = pool(&mut d, Rect::new(0.0, 0.0, 800.0, 200.0));
        let bank = pool(&mut d, Rect::new(0.0, 300.0, 800.0, 200.0));
        let start = add(&mut d, "bpmn_start", 100.0, 100.0);
        let task = add(&mut d, "bpmn_task", 300.0, 100.0);
        let charge = add(&mut d, "bpmn_task", 300.0, 400.0);
        let order = add(&mut d, "bpmn_data_object", 500.0, 100.0);
        d.adopt(&[start, task, order, charge]);
        assert_eq!(pool_of(&d, task), Some(shop));
        assert_eq!(pool_of(&d, charge), Some(bank));
        let line = |d: &mut Diagram, a, b| {
            let l = connect_shapes(d, a, b).unwrap()[0];
            d.get(l).unwrap().line().unwrap().clone()
        };
        let seq = line(&mut d, start, task);
        assert_eq!(flow_of(&d, &seq), Flow::Sequence);
        assert!(!seq.dashed && !seq.open_arrow && seq.path == LinePath::Orthogonal);
        let msg = line(&mut d, task, charge);
        assert_eq!(flow_of(&d, &msg), Flow::Message);
        assert!(msg.dashed);
        let data = line(&mut d, task, order);
        assert_eq!(flow_of(&d, &data), Flow::Data);
    }

    #[test]
    fn variants_read_back_from_extras_with_defaults() {
        let mut d = Diagram::new(DiagramKind::Bpmn, "t");
        let ev = add(&mut d, "bpmn_end", 0.0, 0.0);
        assert_eq!(trigger(d.get(ev).unwrap()), Trigger::None);
        set_extra(d.get_mut(ev).unwrap(), BPMN_TRIGGER, "error", "");
        assert_eq!(trigger(d.get(ev).unwrap()), Trigger::Error);
        set_extra(d.get_mut(ev).unwrap(), BPMN_TRIGGER, "", "");
        assert!(d.get(ev).unwrap().extra.is_empty());
        let g = add(&mut d, "bpmn_gateway", 0.0, 0.0);
        assert_eq!(gateway(d.get(g).unwrap()), Gateway::Exclusive);
        let t = add(&mut d, "bpmn_task", 0.0, 0.0);
        set_extra(d.get_mut(t).unwrap(), BPMN_TASK, "user", "");
        assert_eq!(task_type(d.get(t).unwrap()), TaskType::User);
    }
}
