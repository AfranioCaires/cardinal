//! Rules of the diagrams read as a flow from shape to shape: flowcharts, BPMN processes, data flow diagrams and state machines.
//!
//! A line points from its first end to its last, unless only the first is decorated; decorated at both ends it runs both ways. Lines with a free end join nothing.

use std::collections::{BTreeMap, BTreeSet};

use cardinal_core::shapes::{Bpmn, Dfd};
use cardinal_core::{bpmn, dfd, DiagramKind, Line, LineEnd};

use super::*;

const FLOW_NOTE: &str = "flow_note";
const STATE_NOTE: &str = "uml_state_note";

/// Runs the rules of `cx.diagram`'s kind. Does nothing for the kinds without flow rules.
pub(super) fn flow(cx: &mut Ctx) {
    match cx.diagram.kind {
        DiagramKind::Flowchart => flowchart(cx),
        DiagramKind::Bpmn => bpmn_process(cx),
        DiagramKind::Dfd => data_flow(cx),
        DiagramKind::State => state_machine(cx),
        _ => {}
    }
}

fn shape_of(element: &Element) -> Option<&str> {
    match &element.kind {
        ElementKind::Shape { shape } => Some(shape),
        _ => None,
    }
}

fn name_of(element: &Element) -> String {
    let words: Vec<&str> = element.text.split_whitespace().collect();
    quoted(&words.join(" "))
}

/// The directed connections of a diagram, counted once per line and direction.
#[derive(Default)]
struct Graph {
    next: BTreeMap<ElementId, Vec<ElementId>>,
    incoming: BTreeMap<ElementId, usize>,
}

impl Graph {
    /// The graph of the lines of `diagram` that `keep` accepts, given their two ends.
    fn new(diagram: &Diagram, keep: impl Fn(&Line, &Element, &Element) -> bool) -> Self {
        let mut graph = Graph::default();
        for line in diagram.elements.iter().filter_map(Element::line) {
            let ends = (
                line.a.element.and_then(|id| diagram.get(id)),
                line.line_end.element.and_then(|id| diagram.get(id)),
            );
            let (Some(first), Some(last)) = ends else {
                continue;
            };
            if !keep(line, first, last) {
                continue;
            }
            let decorated = |end: &LineEnd| end.arrow || !end.marker.is_none();
            match (decorated(&line.a), decorated(&line.line_end)) {
                (true, false) => graph.join(last.id, first.id),
                (true, true) => {
                    graph.join(first.id, last.id);
                    graph.join(last.id, first.id);
                }
                _ => graph.join(first.id, last.id),
            }
        }
        graph
    }

    fn join(&mut self, source: ElementId, target: ElementId) {
        self.next.entry(source).or_default().push(target);
        *self.incoming.entry(target).or_default() += 1;
    }

    fn outputs(&self, id: ElementId) -> usize {
        self.next.get(&id).map_or(0, Vec::len)
    }

    fn inputs(&self, id: ElementId) -> usize {
        self.incoming.get(&id).copied().unwrap_or(0)
    }

    /// Everything reached from `starts`, them included. `also` names what is reached along with an element.
    fn reached(
        &self,
        starts: impl IntoIterator<Item = ElementId>,
        also: impl Fn(ElementId) -> Vec<ElementId>,
    ) -> BTreeSet<ElementId> {
        let mut seen = BTreeSet::new();
        let mut queue: Vec<ElementId> = starts.into_iter().collect();
        while let Some(id) = queue.pop() {
            if !seen.insert(id) {
                continue;
            }
            queue.extend(self.next.get(&id).into_iter().flatten());
            queue.extend(also(id));
        }
        seen
    }
}

fn flowchart(cx: &mut Ctx) {
    let diagram = cx.diagram;
    let steps: Vec<(&Element, &str)> = diagram
        .elements
        .iter()
        .filter_map(|e| shape_of(e).map(|shape| (e, shape)))
        .filter(|(_, shape)| shape.starts_with("flow_") && *shape != FLOW_NOTE)
        .collect();
    if steps.is_empty() {
        return;
    }
    let mut graph = Graph::new(diagram, |_, first, last| {
        [first, last].iter().all(|e| shape_of(e) != Some(FLOW_NOTE))
    });

    // On-page connectors that share a label are one point of the flow, drawn twice to avoid a long line.
    let connectors: Vec<(ElementId, &str)> = steps
        .iter()
        .filter(|(e, shape)| *shape == "flow_connector" && !e.text.trim().is_empty())
        .map(|(e, _)| (e.id, e.text.trim()))
        .collect();
    for &(from, label) in &connectors {
        if graph.outputs(from) > 0 {
            continue;
        }
        for &(to, other) in &connectors {
            if to != from && other == label && graph.inputs(to) == 0 {
                graph.join(from, to);
            }
        }
    }

    let terminator = |shape: &str| shape == "flow_terminator";
    let starts: Vec<ElementId> = steps
        .iter()
        .filter(|(e, shape)| {
            terminator(shape) && graph.inputs(e.id) == 0 && graph.outputs(e.id) > 0
        })
        .map(|(e, _)| e.id)
        .collect();
    let ends = steps
        .iter()
        .any(|(e, shape)| terminator(shape) && graph.inputs(e.id) > 0 && graph.outputs(e.id) == 0);
    if starts.is_empty() {
        cx.push(
            RuleId::FlowchartNoStart,
            Vec::new(),
            tr!("analysis.findings.flowchart_no_start").into(),
        );
    }
    if !ends {
        cx.push(
            RuleId::FlowchartNoEnd,
            Vec::new(),
            tr!("analysis.findings.flowchart_no_end").into(),
        );
    }
    let reached = graph.reached(starts.iter().copied(), |_| Vec::new());
    for &(element, shape) in &steps {
        let outputs = graph.outputs(element.id);
        let decision = shape == "flow_decision";
        if decision && outputs < 2 {
            cx.push(
                RuleId::FlowchartDecisionOneWay,
                vec![element.id],
                tr!(
                    "analysis.findings.flowchart_decision_one_way",
                    name = name_of(element)
                ),
            );
        }
        if !decision && !terminator(shape) && outputs == 0 {
            cx.push(
                RuleId::FlowchartDeadEnd,
                vec![element.id],
                tr!(
                    "analysis.findings.flowchart_dead_end",
                    name = name_of(element)
                ),
            );
        }
        if !starts.is_empty() && !reached.contains(&element.id) {
            cx.push(
                RuleId::FlowchartUnreachable,
                vec![element.id],
                tr!(
                    "analysis.findings.flowchart_unreachable",
                    name = name_of(element)
                ),
            );
        }
    }
}

/// Whether `line` is drawn as a sequence flow: solid, and not a data association.
fn is_sequence(line: &Line, first: &Element, last: &Element) -> bool {
    !line.dashed
        && [first, last]
            .iter()
            .all(|e| bpmn::part_of(e) != Some(Bpmn::DataObject))
}

fn bpmn_process(cx: &mut Ctx) {
    let diagram = cx.diagram;
    let nodes: Vec<(&Element, Bpmn)> = diagram
        .elements
        .iter()
        .filter_map(|e| bpmn::part_of(e).map(|part| (e, part)))
        .filter(|(_, part)| !matches!(part, Bpmn::DataObject | Bpmn::Pool | Bpmn::Lane))
        .collect();

    // Each pool holds a process of its own; what is outside every pool makes up one more.
    let mut processes: BTreeMap<Option<ElementId>, Vec<Bpmn>> = BTreeMap::new();
    for &(element, part) in &nodes {
        processes
            .entry(bpmn::pool_of(diagram, element.id))
            .or_default()
            .push(part);
    }
    for (pool, parts) in processes {
        let name = pool.and_then(|id| diagram.get(id)).map(name_of);
        let elements: Vec<ElementId> = pool.into_iter().collect();
        if !parts.contains(&Bpmn::Start) {
            let message = match &name {
                Some(name) => tr!("analysis.findings.bpmn_no_start_pool", name = name),
                None => tr!("analysis.findings.bpmn_no_start").into(),
            };
            cx.push(RuleId::BpmnNoStart, elements.clone(), message);
        }
        if !parts.contains(&Bpmn::End) {
            let message = match &name {
                Some(name) => tr!("analysis.findings.bpmn_no_end_pool", name = name),
                None => tr!("analysis.findings.bpmn_no_end").into(),
            };
            cx.push(RuleId::BpmnNoEnd, elements, message);
        }
    }

    for element in &diagram.elements {
        let Some(line) = element.line() else {
            continue;
        };
        let ends = (
            line.a.element.and_then(|id| diagram.get(id)),
            line.line_end.element.and_then(|id| diagram.get(id)),
        );
        let (Some(first), Some(last)) = ends else {
            continue;
        };
        let pools = (
            bpmn::pool_of(diagram, first.id),
            bpmn::pool_of(diagram, last.id),
        );
        let crosses = matches!(pools, (Some(a), Some(b)) if a != b);
        if crosses && is_sequence(line, first, last) {
            cx.push(
                RuleId::BpmnSequenceAcrossPools,
                vec![element.id, first.id, last.id],
                tr!(
                    "analysis.findings.bpmn_sequence_across_pools",
                    from = name_of(first),
                    to = name_of(last)
                ),
            );
        }
    }

    let graph = Graph::new(diagram, is_sequence);
    for &(element, part) in &nodes {
        let (inputs, outputs) = (graph.inputs(element.id), graph.outputs(element.id));
        if part == Bpmn::Gateway && inputs > 1 && outputs > 1 {
            cx.push(
                RuleId::BpmnGatewaySplitsAndJoins,
                vec![element.id],
                tr!(
                    "analysis.findings.bpmn_gateway_splits_and_joins",
                    name = name_of(element)
                ),
            );
        }
        if !matches!(part, Bpmn::Task | Bpmn::Subprocess) {
            continue;
        }
        let name = name_of(element);
        let message = match (inputs, outputs) {
            (0, 0) => tr!("analysis.findings.bpmn_activity_no_flow", name = name),
            (0, _) => tr!("analysis.findings.bpmn_activity_no_incoming", name = name),
            (_, 0) => tr!("analysis.findings.bpmn_activity_no_outgoing", name = name),
            _ => continue,
        };
        cx.push(RuleId::BpmnDisconnectedActivity, vec![element.id], message);
    }
}

fn data_flow(cx: &mut Ctx) {
    let diagram = cx.diagram;
    let graph = Graph::new(diagram, |_, _, _| true);
    for element in &diagram.elements {
        if !dfd::is_process(element) {
            continue;
        }
        let (inputs, outputs) = (graph.inputs(element.id), graph.outputs(element.id));
        if inputs > 0 && outputs == 0 {
            cx.push(
                RuleId::DfdNoOutput,
                vec![element.id],
                tr!("analysis.findings.dfd_no_output", name = name_of(element)),
            );
        }
        if inputs == 0 && outputs > 0 {
            cx.push(
                RuleId::DfdNoInput,
                vec![element.id],
                tr!("analysis.findings.dfd_no_input", name = name_of(element)),
            );
        }
    }
    for element in &diagram.elements {
        let Some(line) = element.line() else {
            continue;
        };
        let ends = (
            line.a.element.and_then(|id| diagram.get(id)),
            line.line_end.element.and_then(|id| diagram.get(id)),
        );
        let (Some(first), Some(last)) = ends else {
            continue;
        };
        let message = match (dfd::part_of(first), dfd::part_of(last)) {
            (Some(Dfd::Store), Some(Dfd::Store)) => tr!(
                "analysis.findings.dfd_store_to_store",
                from = name_of(first),
                to = name_of(last)
            ),
            (Some(Dfd::Entity), Some(Dfd::Entity)) => tr!(
                "analysis.findings.dfd_entity_to_entity",
                from = name_of(first),
                to = name_of(last)
            ),
            _ => continue,
        };
        cx.push(
            RuleId::DfdFlowWithoutProcess,
            vec![element.id, first.id, last.id],
            message,
        );
    }
}

fn state_machine(cx: &mut Ctx) {
    let diagram = cx.diagram;
    let states: Vec<(&Element, &str)> = diagram
        .elements
        .iter()
        .filter_map(|e| shape_of(e).map(|shape| (e, shape)))
        .filter(|(_, shape)| {
            matches!(
                *shape,
                "uml_initial_state"
                    | "uml_state"
                    | "uml_choice"
                    | "uml_fork_join"
                    | "uml_final_state"
            )
        })
        .collect();
    if states.is_empty() {
        return;
    }
    let graph = Graph::new(diagram, |_, first, last| {
        [first, last]
            .iter()
            .all(|e| shape_of(e) != Some(STATE_NOTE))
    });
    let initial: Vec<ElementId> = states
        .iter()
        .filter(|(_, shape)| *shape == "uml_initial_state")
        .map(|(e, _)| e.id)
        .collect();
    if initial.is_empty() {
        cx.push(
            RuleId::StateNoInitial,
            Vec::new(),
            tr!("analysis.findings.state_no_initial").into(),
        );
    }
    // Entering a state nested in a composite state enters the composite one too.
    let reached = graph.reached(initial.iter().copied(), |id| {
        diagram.owner_path(id).into_iter().skip(1).collect()
    });
    for &(element, shape) in &states {
        if !initial.is_empty() && !reached.contains(&element.id) {
            cx.push(
                RuleId::StateUnreachable,
                vec![element.id],
                tr!(
                    "analysis.findings.state_unreachable",
                    name = name_of(element)
                ),
            );
        }
        if shape == "uml_final_state" && graph.outputs(element.id) > 0 {
            cx.push(
                RuleId::StateFinalWithExit,
                vec![element.id],
                tr!(
                    "analysis.findings.state_final_with_exit",
                    name = name_of(element)
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests;
