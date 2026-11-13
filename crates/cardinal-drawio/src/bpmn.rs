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

/// The BPMN 2.0 tag of flow node `e` of kind `k`, without a namespace prefix; `None` for pools and lanes, which
/// are written apart.
fn tag(e: &Element, k: Bpmn) -> Option<&'static str> {
    Some(match k {
        Bpmn::Start => "startEvent",
        Bpmn::End => "endEvent",
        Bpmn::Intermediate if trigger(e) == Trigger::None => "intermediateThrowEvent",
        Bpmn::Intermediate => "intermediateCatchEvent",
        Bpmn::Task => match task_type(e) {
            TaskType::None => "task",
            TaskType::User => "userTask",
            TaskType::Service => "serviceTask",
            TaskType::Manual => "manualTask",
            TaskType::Script => "scriptTask",
            TaskType::Send => "sendTask",
            TaskType::Receive => "receiveTask",
        },
        Bpmn::Subprocess => "subProcess",
        Bpmn::Gateway => match gateway(e) {
            Gateway::Exclusive => "exclusiveGateway",
            Gateway::Parallel => "parallelGateway",
            Gateway::Inclusive => "inclusiveGateway",
        },
        Bpmn::DataObject => "dataObjectReference",
        Bpmn::Pool | Bpmn::Lane => return None,
    })
}

/// The event definition tag of trigger `t`, if it has one.
fn definition(t: Trigger) -> Option<&'static str> {
    match t {
        Trigger::None => None,
        Trigger::Message => Some("messageEventDefinition"),
        Trigger::Timer => Some("timerEventDefinition"),
        Trigger::Error => Some("errorEventDefinition"),
    }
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

    fn add(d: &mut Diagram, id: &str, x: f32, y: f32, text: &str) -> ElementId {
        let e = create_shape(d, shapes::def(id).unwrap(), Point::new(x, y));
        d.get_mut(e).unwrap().text = text.into();
        e
    }

    fn sample() -> Diagram {
        let mut d = Diagram::new(DiagramKind::Bpmn, "Orders");
        let shop = add(&mut d, "bpmn_pool", 450.0, 120.0, "Shop & Co");
        d.get_mut(shop).unwrap().bounds = Rect::new(0.0, 0.0, 900.0, 240.0);
        d.get_mut(shop).unwrap().container = true;
        let bank = add(&mut d, "bpmn_pool", 450.0, 420.0, "Bank");
        d.get_mut(bank).unwrap().bounds = Rect::new(0.0, 300.0, 900.0, 240.0);
        d.get_mut(bank).unwrap().container = true;
        let start = add(&mut d, "bpmn_start", 100.0, 120.0, "Order received");
        d.get_mut(start)
            .unwrap()
            .extra
            .insert(BPMN_TRIGGER.into(), "message".into());
        let task = add(&mut d, "bpmn_task", 300.0, 120.0, "Check order");
        d.get_mut(task)
            .unwrap()
            .extra
            .insert(BPMN_TASK.into(), "user".into());
        let gate = add(&mut d, "bpmn_gateway", 500.0, 120.0, "Paid?");
        let order = add(&mut d, "bpmn_data_object", 300.0, 200.0, "Order");
        let charge = add(&mut d, "bpmn_task", 300.0, 420.0, "Charge");
        d.adopt(&[start, task, gate, order, charge]);
        for (a, b, text) in [
            (start, task, ""),
            (task, gate, "checked"),
            (task, order, ""),
            (task, charge, "charge"),
        ] {
            let l = connect_shapes(&mut d, a, b).unwrap()[0];
            d.get_mut(l).unwrap().text = text.into();
        }
        d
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
        let d = read_bpmn(&xml, "x").unwrap();
        let kinds: Vec<_> = d.elements.iter().filter_map(part_of).collect();
        assert_eq!(kinds, [Bpmn::Subprocess, Bpmn::Gateway]);
        assert_eq!(d.elements[0].bounds, Rect::new(10.0, 10.0, 100.0, 80.0));
        assert!(read_bpmn("<definitions/>", "x").is_err());
    }
}
