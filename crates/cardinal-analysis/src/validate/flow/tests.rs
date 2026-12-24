//! Tests for the flow rules.

use super::*;
use cardinal_core::{edit, Point, Rect};

fn add(diagram: &mut Diagram, shape: &str, x: f32, y: f32) -> ElementId {
    let def = cardinal_core::shapes::def(shape).unwrap();
    edit::create_shape(diagram, def, Point::new(x, y))
}

fn link(diagram: &mut Diagram, source: ElementId, target: ElementId) -> ElementId {
    edit::connect_shapes(diagram, source, target).unwrap()[0]
}

fn chain(diagram: &mut Diagram, ids: &[ElementId]) {
    for pair in ids.windows(2) {
        link(diagram, pair[0], pair[1]);
    }
}

fn check(diagram: &Diagram) -> Vec<Finding> {
    validate(diagram, &Config::default())
}

/// The elements each finding of `rule` points at first.
fn offenders(diagram: &Diagram, rule: RuleId) -> Vec<Option<ElementId>> {
    check(diagram)
        .into_iter()
        .filter(|f| f.rule == rule)
        .map(|f| f.elements.first().copied())
        .collect()
}

#[test]
fn a_complete_flowchart_is_clean() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
    let start = add(&mut diagram, "flow_terminator", 0.0, 0.0);
    let ask = add(&mut diagram, "flow_decision", 0.0, 100.0);
    let work = add(&mut diagram, "flow_process", 0.0, 200.0);
    let end = add(&mut diagram, "flow_terminator", 0.0, 300.0);
    add(&mut diagram, "flow_note", 300.0, 0.0);
    chain(&mut diagram, &[start, ask, work, end]);
    link(&mut diagram, ask, end);
    let findings = check(&diagram);
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn flowchart_without_terminators_has_no_start_and_no_end() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
    assert!(check(&diagram).is_empty());
    let first = add(&mut diagram, "flow_process", 0.0, 0.0);
    let second = add(&mut diagram, "flow_process", 0.0, 100.0);
    chain(&mut diagram, &[first, second]);
    assert_eq!(offenders(&diagram, RuleId::FlowchartNoStart), [None]);
    assert_eq!(offenders(&diagram, RuleId::FlowchartNoEnd), [None]);
    assert!(offenders(&diagram, RuleId::FlowchartUnreachable).is_empty());
}

#[test]
fn flowchart_dead_ends_decisions_and_unreachable_steps() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
    let start = add(&mut diagram, "flow_terminator", 0.0, 0.0);
    let ask = add(&mut diagram, "flow_decision", 0.0, 100.0);
    let stuck = add(&mut diagram, "flow_process", 0.0, 200.0);
    let orphan = add(&mut diagram, "flow_process", 300.0, 200.0);
    let end = add(&mut diagram, "flow_terminator", 0.0, 300.0);
    chain(&mut diagram, &[start, ask, stuck]);
    chain(&mut diagram, &[orphan, end]);
    assert_eq!(offenders(&diagram, RuleId::FlowchartDeadEnd), [Some(stuck)]);
    assert_eq!(
        offenders(&diagram, RuleId::FlowchartDecisionOneWay),
        [Some(ask)]
    );
    assert_eq!(
        offenders(&diagram, RuleId::FlowchartUnreachable),
        [Some(orphan), Some(end)]
    );
}

#[test]
fn a_line_drawn_backwards_follows_its_arrow() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
    let start = add(&mut diagram, "flow_terminator", 0.0, 0.0);
    let end = add(&mut diagram, "flow_terminator", 0.0, 100.0);
    let line = link(&mut diagram, end, start);
    let drawn = diagram.get_mut(line).unwrap().line_mut().unwrap();
    drawn.a.arrow = true;
    drawn.line_end.arrow = false;
    assert!(check(&diagram).is_empty());
}

#[test]
fn matching_connectors_carry_the_flow_on() {
    let mut diagram = Diagram::new(DiagramKind::Flowchart, "t");
    let start = add(&mut diagram, "flow_terminator", 0.0, 0.0);
    let out = add(&mut diagram, "flow_connector", 0.0, 100.0);
    let back = add(&mut diagram, "flow_connector", 300.0, 0.0);
    let end = add(&mut diagram, "flow_terminator", 300.0, 100.0);
    for id in [out, back] {
        diagram.get_mut(id).unwrap().text = "A".into();
    }
    chain(&mut diagram, &[start, out]);
    chain(&mut diagram, &[back, end]);
    let findings = check(&diagram);
    assert!(findings.is_empty(), "{findings:#?}");
}

fn pool(diagram: &mut Diagram, rect: Rect) -> ElementId {
    let id = add(diagram, "bpmn_pool", rect.center().x, rect.center().y);
    let element = diagram.get_mut(id).unwrap();
    element.bounds = rect;
    element.container = true;
    id
}

#[test]
fn a_complete_bpmn_process_is_clean() {
    let mut diagram = Diagram::new(DiagramKind::Bpmn, "t");
    let start = add(&mut diagram, "bpmn_start", 0.0, 0.0);
    let task = add(&mut diagram, "bpmn_task", 200.0, 0.0);
    let data = add(&mut diagram, "bpmn_data_object", 200.0, 200.0);
    let end = add(&mut diagram, "bpmn_end", 400.0, 0.0);
    chain(&mut diagram, &[start, task, end]);
    link(&mut diagram, task, data);
    let findings = check(&diagram);
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn bpmn_processes_need_start_and_end_events() {
    let mut diagram = Diagram::new(DiagramKind::Bpmn, "t");
    let shop = pool(&mut diagram, Rect::new(0.0, 0.0, 800.0, 200.0));
    pool(&mut diagram, Rect::new(0.0, 600.0, 800.0, 200.0));
    let task = add(&mut diagram, "bpmn_task", 300.0, 100.0);
    diagram.adopt(&[task]);
    assert_eq!(offenders(&diagram, RuleId::BpmnNoStart), [Some(shop)]);
    assert_eq!(offenders(&diagram, RuleId::BpmnNoEnd), [Some(shop)]);
}

#[test]
fn a_solid_line_between_pools_is_reported() {
    let mut diagram = Diagram::new(DiagramKind::Bpmn, "t");
    pool(&mut diagram, Rect::new(0.0, 0.0, 800.0, 200.0));
    pool(&mut diagram, Rect::new(0.0, 300.0, 800.0, 200.0));
    let order = add(&mut diagram, "bpmn_task", 300.0, 100.0);
    let charge = add(&mut diagram, "bpmn_task", 300.0, 400.0);
    diagram.adopt(&[order, charge]);
    let line = link(&mut diagram, order, charge);
    assert!(offenders(&diagram, RuleId::BpmnSequenceAcrossPools).is_empty());
    diagram.get_mut(line).unwrap().line_mut().unwrap().dashed = false;
    assert_eq!(
        offenders(&diagram, RuleId::BpmnSequenceAcrossPools),
        [Some(line)]
    );
}

#[test]
fn bpmn_gateways_and_activities() {
    let mut diagram = Diagram::new(DiagramKind::Bpmn, "t");
    let start = add(&mut diagram, "bpmn_start", 0.0, 0.0);
    let other = add(&mut diagram, "bpmn_start", 0.0, 200.0);
    let gateway = add(&mut diagram, "bpmn_gateway", 200.0, 0.0);
    let pay = add(&mut diagram, "bpmn_task", 400.0, 0.0);
    let ship = add(&mut diagram, "bpmn_subprocess", 400.0, 200.0);
    let alone = add(&mut diagram, "bpmn_task", 600.0, 200.0);
    let end = add(&mut diagram, "bpmn_end", 600.0, 0.0);
    chain(&mut diagram, &[start, gateway, pay, end]);
    chain(&mut diagram, &[other, gateway, ship]);
    assert_eq!(
        offenders(&diagram, RuleId::BpmnGatewaySplitsAndJoins),
        [Some(gateway)]
    );
    assert_eq!(
        offenders(&diagram, RuleId::BpmnDisconnectedActivity),
        [Some(ship), Some(alone)]
    );
}

#[test]
fn dfd_processes_need_inputs_and_outputs() {
    let mut diagram = Diagram::new(DiagramKind::Dfd, "t");
    let customer = add(&mut diagram, "dfd_entity", 0.0, 0.0);
    let hole = add(&mut diagram, "dfd_process", 200.0, 0.0);
    let miracle = add(&mut diagram, "dfd_process", 200.0, 200.0);
    let store = add(&mut diagram, "dfd_store", 400.0, 200.0);
    add(&mut diagram, "dfd_process", 600.0, 0.0);
    link(&mut diagram, customer, hole);
    link(&mut diagram, miracle, store);
    assert_eq!(offenders(&diagram, RuleId::DfdNoOutput), [Some(hole)]);
    assert_eq!(offenders(&diagram, RuleId::DfdNoInput), [Some(miracle)]);
}

#[test]
fn dfd_data_goes_through_a_process() {
    let mut diagram = Diagram::new(DiagramKind::Dfd, "t");
    let customer = add(&mut diagram, "dfd_entity", 0.0, 0.0);
    let bank = add(&mut diagram, "dfd_entity", 0.0, 200.0);
    let orders = add(&mut diagram, "dfd_store", 400.0, 0.0);
    let archive = add(&mut diagram, "dfd_store", 400.0, 200.0);
    let people = link(&mut diagram, customer, bank);
    let copy = link(&mut diagram, orders, archive);
    assert_eq!(
        offenders(&diagram, RuleId::DfdFlowWithoutProcess),
        [Some(people), Some(copy)]
    );
}

#[test]
fn a_complete_state_machine_is_clean_with_nested_states() {
    let mut diagram = Diagram::new(DiagramKind::State, "t");
    let initial = add(&mut diagram, "uml_initial_state", 0.0, 0.0);
    let composite = add(&mut diagram, "uml_state", 400.0, 100.0);
    let inner = add(&mut diagram, "uml_state", 400.0, 100.0);
    let end = add(&mut diagram, "uml_final_state", 800.0, 0.0);
    diagram.get_mut(inner).unwrap().owner = Some(composite);
    chain(&mut diagram, &[initial, inner]);
    chain(&mut diagram, &[composite, end]);
    let findings = check(&diagram);
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn state_machine_rules() {
    let mut diagram = Diagram::new(DiagramKind::State, "t");
    let idle = add(&mut diagram, "uml_state", 0.0, 0.0);
    let end = add(&mut diagram, "uml_final_state", 200.0, 0.0);
    chain(&mut diagram, &[idle, end, idle]);
    assert_eq!(offenders(&diagram, RuleId::StateNoInitial), [None]);
    assert_eq!(offenders(&diagram, RuleId::StateFinalWithExit), [Some(end)]);
    assert!(offenders(&diagram, RuleId::StateUnreachable).is_empty());
    let initial = add(&mut diagram, "uml_initial_state", 0.0, 200.0);
    let lost = add(&mut diagram, "uml_state", 400.0, 200.0);
    link(&mut diagram, initial, idle);
    assert_eq!(offenders(&diagram, RuleId::StateUnreachable), [Some(lost)]);
}

#[test]
fn flow_rules_apply_to_their_kind_alone() {
    for rule in RuleId::all() {
        let kinds: Vec<DiagramKind> = DiagramKind::ALL
            .into_iter()
            .filter(|kind| rule.scope().applies_to(*kind))
            .collect();
        assert!(!kinds.is_empty(), "{rule:?}");
        assert!(kinds.iter().all(|kind| kind.is_checked()), "{rule:?}");
    }
}
