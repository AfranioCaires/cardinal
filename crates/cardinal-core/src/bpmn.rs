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

/// The BPMN element `element` is, when it is one.
pub fn part_of(element: &Element) -> Option<Bpmn> {
    match element.glyph()? {
        Glyph::Bpmn(k) => Some(k),
        _ => None,
    }
}

/// The item of `all` whose name extra `key` of `element` holds, or the first when it holds none.
fn read<T: Copy>(element: &Element, key: &str, all: &[T], name: fn(T) -> &'static str) -> T {
    let text = element.extra.get(key).map_or("", |v| v.trim());
    all.iter()
        .copied()
        .find(|t| name(*t) == text)
        .unwrap_or(all[0])
}

pub fn trigger(element: &Element) -> Trigger {
    read(element, BPMN_TRIGGER, &Trigger::ALL, Trigger::name)
}

pub fn gateway(element: &Element) -> Gateway {
    read(element, BPMN_GATEWAY, &Gateway::ALL, Gateway::name)
}

pub fn task_type(element: &Element) -> TaskType {
    read(element, BPMN_TASK, &TaskType::ALL, TaskType::name)
}

/// Stores `name` under extra `key` of `element`, removing the extra when the name is empty or the default.
pub fn set_extra(element: &mut Element, key: &str, name: &str, default: &str) {
    if name.is_empty() || name == default {
        element.extra.remove(key);
        return;
    }
    element.extra.insert(key.into(), name.into());
}

/// Whether `element` is an event of any position.
pub fn is_event(element: &Element) -> bool {
    matches!(
        part_of(element),
        Some(Bpmn::Start | Bpmn::Intermediate | Bpmn::End)
    )
}

/// The pool holding element `id` of `diagram`, if any.
pub fn pool_of(diagram: &Diagram, id: ElementId) -> Option<ElementId> {
    diagram
        .owner_path(id)
        .into_iter()
        .skip(1)
        .find(|o| diagram.get(*o).and_then(part_of) == Some(Bpmn::Pool))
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

/// What line `line` of `diagram` stands for, judged by what it joins: data objects make a data association, ends in
/// different pools a message flow, anything else a sequence flow.
pub fn flow_of(diagram: &Diagram, line: &Line) -> Flow {
    let (source, target) = (line.a.element, line.line_end.element);
    let data = [source, target]
        .into_iter()
        .flatten()
        .any(|id| diagram.get(id).and_then(part_of) == Some(Bpmn::DataObject));
    if data {
        return Flow::Data;
    }
    let (Some(source), Some(target)) = (source, target) else {
        return Flow::Sequence;
    };
    let pools = (pool_of(diagram, source), pool_of(diagram, target));
    if pools.0.is_some() && pools.1.is_some() && pools.0 != pools.1 {
        return Flow::Message;
    }
    Flow::Sequence
}

/// Connects two BPMN shapes as [`crate::edit::link_shapes`] does, styling the line as the flow it stands for.
pub fn connect(
    diagram: &mut Diagram,
    a: ElementId,
    element_id: ElementId,
) -> Result<Vec<ElementId>, String> {
    let ids = crate::edit::link_shapes(diagram, a, element_id)?;
    style_flow(diagram, ids[0]);
    Ok(ids)
}

/// Gives line `id` of `diagram` the look of the flow it stands for, routed at right angles.
pub fn style_flow(diagram: &mut Diagram, id: ElementId) {
    let Some(flow) = diagram
        .get(id)
        .and_then(|e| e.line())
        .map(|l| flow_of(diagram, l))
    else {
        return;
    };
    let Some(line) = diagram.get_mut(id).and_then(|e| e.line_mut()) else {
        return;
    };
    line.path = LinePath::Orthogonal;
    line.line_end.arrow = true;
    line.dashed = flow != Flow::Sequence;
    line.open_arrow = flow != Flow::Sequence;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::{connect_shapes, create_shape};
    use crate::geom::{Point, Rect};

    fn add(diagram: &mut Diagram, id: &str, x: f32, y: f32) -> ElementId {
        create_shape(diagram, crate::shapes::def(id).unwrap(), Point::new(x, y))
    }

    fn pool(diagram: &mut Diagram, rect: Rect) -> ElementId {
        let element_id = add(diagram, "bpmn_pool", rect.center().x, rect.center().y);
        let element = diagram.get_mut(element_id).unwrap();
        element.bounds = rect;
        element.container = true;
        element_id
    }

    #[test]
    fn flows_take_the_look_of_what_they_join() {
        let mut diagram = Diagram::new(DiagramKind::Bpmn, "t");
        let shop = pool(&mut diagram, Rect::new(0.0, 0.0, 800.0, 200.0));
        let bank = pool(&mut diagram, Rect::new(0.0, 300.0, 800.0, 200.0));
        let start = add(&mut diagram, "bpmn_start", 100.0, 100.0);
        let task = add(&mut diagram, "bpmn_task", 300.0, 100.0);
        let charge = add(&mut diagram, "bpmn_task", 300.0, 400.0);
        let order = add(&mut diagram, "bpmn_data_object", 500.0, 100.0);
        diagram.adopt(&[start, task, order, charge]);
        assert_eq!(pool_of(&diagram, task), Some(shop));
        assert_eq!(pool_of(&diagram, charge), Some(bank));
        let line = |diagram: &mut Diagram, source, target| {
            let element_id = connect_shapes(diagram, source, target).unwrap()[0];
            diagram.get(element_id).unwrap().line().unwrap().clone()
        };
        let seq = line(&mut diagram, start, task);
        assert_eq!(flow_of(&diagram, &seq), Flow::Sequence);
        assert!(!seq.dashed && !seq.open_arrow && seq.path == LinePath::Orthogonal);
        let msg = line(&mut diagram, task, charge);
        assert_eq!(flow_of(&diagram, &msg), Flow::Message);
        assert!(msg.dashed);
        let data = line(&mut diagram, task, order);
        assert_eq!(flow_of(&diagram, &data), Flow::Data);
    }

    #[test]
    fn variants_read_back_from_extras_with_defaults() {
        let mut diagram = Diagram::new(DiagramKind::Bpmn, "t");
        let ev = add(&mut diagram, "bpmn_end", 0.0, 0.0);
        assert_eq!(trigger(diagram.get(ev).unwrap()), Trigger::None);
        set_extra(diagram.get_mut(ev).unwrap(), BPMN_TRIGGER, "error", "");
        assert_eq!(trigger(diagram.get(ev).unwrap()), Trigger::Error);
        set_extra(diagram.get_mut(ev).unwrap(), BPMN_TRIGGER, "", "");
        assert!(diagram.get(ev).unwrap().extra.is_empty());
        let gateway_id = add(&mut diagram, "bpmn_gateway", 0.0, 0.0);
        assert_eq!(
            gateway(diagram.get(gateway_id).unwrap()),
            Gateway::Exclusive
        );
        let element_id = add(&mut diagram, "bpmn_task", 0.0, 0.0);
        set_extra(diagram.get_mut(element_id).unwrap(), BPMN_TASK, "user", "");
        assert_eq!(task_type(diagram.get(element_id).unwrap()), TaskType::User);
    }
}
