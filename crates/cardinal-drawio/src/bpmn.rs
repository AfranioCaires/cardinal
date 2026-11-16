use cardinal_core::bpmn::{gateway, task_type, trigger, Gateway, TaskType, Trigger};
use cardinal_core::shapes::Bpmn;
use cardinal_core::Element;

/// Reading `.bpmn` files into BPMN diagrams.
mod read;
/// Writing BPMN diagrams as `.bpmn` files.
mod write;

pub use read::read_bpmn;
pub use write::write_bpmn;

/// Namespace of the BPMN 2.0 model elements.
const MODEL: &str = "http://www.omg.org/spec/BPMN/20100524/MODEL";

/// BPMN 2.0 tags (without namespace prefix) of the kinds that have no variant. The first tag of each kind is
/// written; the others are read as the nearest kind. Intermediate events that catch a trigger are written with
/// the second tag.
const NODES: &[(Bpmn, &[&str])] = &[
    (Bpmn::Pool, &["participant"]),
    (Bpmn::Lane, &["lane"]),
    (Bpmn::Start, &["startEvent"]),
    (Bpmn::End, &["endEvent"]),
    (
        Bpmn::Intermediate,
        &[
            "intermediateThrowEvent",
            "intermediateCatchEvent",
            "boundaryEvent",
        ],
    ),
    (
        Bpmn::Subprocess,
        &[
            "subProcess",
            "callActivity",
            "transaction",
            "adHocSubProcess",
        ],
    ),
    (
        Bpmn::DataObject,
        &["dataObjectReference", "dataStoreReference"],
    ),
];

/// Task tags by task type, read and written like [`NODES`].
const TASKS: &[(TaskType, &[&str])] = &[
    (TaskType::None, &["task"]),
    (TaskType::User, &["userTask"]),
    (TaskType::Service, &["serviceTask", "businessRuleTask"]),
    (TaskType::Manual, &["manualTask"]),
    (TaskType::Script, &["scriptTask"]),
    (TaskType::Send, &["sendTask"]),
    (TaskType::Receive, &["receiveTask"]),
];

/// Gateway tags by gateway kind, read and written like [`NODES`].
const GATEWAYS: &[(Gateway, &[&str])] = &[
    (
        Gateway::Exclusive,
        &["exclusiveGateway", "eventBasedGateway", "complexGateway"],
    ),
    (Gateway::Parallel, &["parallelGateway"]),
    (Gateway::Inclusive, &["inclusiveGateway"]),
];

/// The event definition tag of each trigger; a plain event has none.
const TRIGGERS: &[(Trigger, &str)] = &[
    (Trigger::Message, "messageEventDefinition"),
    (Trigger::Timer, "timerEventDefinition"),
    (Trigger::Error, "errorEventDefinition"),
];

/// The tags of `value` in `table`.
fn tags_of<T: PartialEq>(
    table: &[(T, &'static [&'static str])],
    value: T,
) -> &'static [&'static str] {
    table
        .iter()
        .find(|(t, _)| *t == value)
        .map_or(&[], |(_, tags)| tags)
}

/// The BPMN 2.0 tag written for element `element` of kind `bpmn`.
fn tag(element: &Element, bpmn: Bpmn) -> &'static str {
    let tags = match bpmn {
        Bpmn::Task => tags_of(TASKS, task_type(element)),
        Bpmn::Gateway => tags_of(GATEWAYS, gateway(element)),
        Bpmn::Intermediate if trigger(element) != Trigger::None => &tags_of(NODES, bpmn)[1..],
        other => tags_of(NODES, other),
    };
    tags[0]
}

/// The tag of a flow node: `None` for pools and lanes, which are written apart.
fn flow_tag(element: &Element, bpmn: Bpmn) -> Option<&'static str> {
    (!matches!(bpmn, Bpmn::Pool | Bpmn::Lane)).then(|| tag(element, bpmn))
}

/// The event definition tag of trigger `trigger`, if it has one.
fn definition(trigger: Trigger) -> Option<&'static str> {
    TRIGGERS
        .iter()
        .find(|(x, _)| *x == trigger)
        .map(|(_, tag)| *tag)
}

/// `name` without its namespace prefix, such as `task` for `bpmn:task`.
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::bpmn::{flow_of, part_of, Flow};
    use cardinal_core::edit::{connect_shapes, create_shape};
    use cardinal_core::extra::{BPMN_TASK, BPMN_TRIGGER};
    use cardinal_core::{shapes, Diagram, DiagramKind, ElementId, Point, Rect};

    fn add(diagram: &mut Diagram, id: &str, x: f32, y: f32, text: &str) -> ElementId {
        let element_id = create_shape(diagram, shapes::def(id).unwrap(), Point::new(x, y));
        diagram.get_mut(element_id).unwrap().text = text.into();
        element_id
    }

    fn sample() -> Diagram {
        let mut diagram = Diagram::new(DiagramKind::Bpmn, "Orders");
        let shop = add(&mut diagram, "bpmn_pool", 450.0, 120.0, "Shop & Co");
        diagram.get_mut(shop).unwrap().bounds = Rect::new(0.0, 0.0, 900.0, 240.0);
        diagram.get_mut(shop).unwrap().container = true;
        let bank = add(&mut diagram, "bpmn_pool", 450.0, 420.0, "Bank");
        diagram.get_mut(bank).unwrap().bounds = Rect::new(0.0, 300.0, 900.0, 240.0);
        diagram.get_mut(bank).unwrap().container = true;
        let start = add(&mut diagram, "bpmn_start", 100.0, 120.0, "Order received");
        diagram
            .get_mut(start)
            .unwrap()
            .extra
            .insert(BPMN_TRIGGER.into(), "message".into());
        let task = add(&mut diagram, "bpmn_task", 300.0, 120.0, "Check order");
        diagram
            .get_mut(task)
            .unwrap()
            .extra
            .insert(BPMN_TASK.into(), "user".into());
        let gate = add(&mut diagram, "bpmn_gateway", 500.0, 120.0, "Paid?");
        let order = add(&mut diagram, "bpmn_data_object", 300.0, 200.0, "Order");
        let charge = add(&mut diagram, "bpmn_task", 300.0, 420.0, "Charge");
        diagram.adopt(&[start, task, gate, order, charge]);
        for (source, target, text) in [
            (start, task, ""),
            (task, gate, "checked"),
            (task, order, ""),
            (task, charge, "charge"),
        ] {
            let line = connect_shapes(&mut diagram, source, target).unwrap()[0];
            diagram.get_mut(line).unwrap().text = text.into();
        }
        diagram
    }

    #[test]
    fn a_process_writes_as_bpmn_and_reads_back() {
        let xml = write_bpmn(&sample());
        assert!(xml.contains("<bpmn:collaboration"));
        assert!(xml.contains("name=\"Shop &amp; Co\""));
        assert!(xml.contains("<bpmn:userTask"));
        assert!(xml.contains("<bpmn:messageEventDefinition"));
        assert!(xml.contains("<bpmn:messageFlow"));
        assert!(xml.contains("<bpmn:dataOutputAssociation"));
        assert!(xml.contains("<bpmndi:BPMNEdge"));

        let back = read_bpmn(&xml, "Orders").unwrap();
        assert_eq!(back.kind, DiagramKind::Bpmn);
        let count = |k: Bpmn| {
            back.elements
                .iter()
                .filter(|e| part_of(e) == Some(k))
                .count()
        };
        assert_eq!(count(Bpmn::Pool), 2);
        assert_eq!(count(Bpmn::Task), 2);
        let task = back
            .elements
            .iter()
            .find(|e| e.text == "Check order")
            .unwrap();
        assert_eq!(task_type(task), TaskType::User);
        let start = back
            .elements
            .iter()
            .find(|e| part_of(e) == Some(Bpmn::Start))
            .unwrap();
        assert_eq!(trigger(start), Trigger::Message);
        let flows: Vec<Flow> = back
            .elements
            .iter()
            .filter_map(|e| e.line())
            .map(|l| flow_of(&back, l))
            .collect();
        assert_eq!(flows.len(), 4);
        assert!(flows.contains(&Flow::Message));
        assert!(flows.contains(&Flow::Data));
        assert!(back.elements.iter().any(|e| e.text == "checked"));
    }

    #[test]
    fn foreign_tags_map_to_the_nearest_shape() {
        let xml = format!(
            r#"<?xml version="1.0"?><definitions xmlns="{MODEL}"><process id="p"><callActivity id="c" name="Bill"/><eventBasedGateway id="g"/></process><BPMNDiagram><BPMNPlane bpmnElement="p"><BPMNShape bpmnElement="c"><Bounds x="10" y="10" width="100" height="80"/></BPMNShape><BPMNShape bpmnElement="g"><Bounds x="200" y="25" width="50" height="50"/></BPMNShape></BPMNPlane></BPMNDiagram></definitions>"#
        );
        let diagram = read_bpmn(&xml, "x").unwrap();
        let kinds: Vec<_> = diagram.elements.iter().filter_map(part_of).collect();
        assert_eq!(kinds, [Bpmn::Subprocess, Bpmn::Gateway]);
        assert_eq!(
            diagram.elements[0].bounds,
            Rect::new(10.0, 10.0, 100.0, 80.0)
        );
        assert!(read_bpmn("<definitions/>", "x").is_err());
    }
}
