use cardinal_core::uml::Relation;
use cardinal_core::{edit, shapes, Diagram, DiagramKind, ElementId, LinePath, Point, Rect};
use cardinal_i18n::tr;

/// The system design architectures and the boards of cards on the free canvas.
mod boards;
/// The BPMN starters: order fulfillment and refund.
mod bpmn;
/// The C4 context starters.
mod c4;
/// Conceptual, logical and document database starters, written in the text format or as sample documents.
mod data;
/// The data flow starters.
mod dfd;
/// Flowchart, state machine and work breakdown starters, two of each.
mod flows;
/// Templates the user saved from their own diagrams.
pub mod mine;
/// The office and home network starters.
mod network;
/// The org chart starters.
mod org;
/// The wireframe starter.
mod screens;
/// The Event Storming starters.
mod storm;
/// The decision tree, feature tree and mind map starters.
mod trees;
/// Class, use case and sequence diagram starters.
mod uml;

/// A ready-made diagram offered on the start screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Template {
    Flowchart,
    Conceptual,
    Logical,
    Document,
    Class,
    UseCase,
    Sequence,
    State,
    Wbs,
    Architecture,
    Wireframe,
    OrgChart,
    DecisionTree,
    FeatureTree,
    MindMap,
    Network,
    C4,
    Dfd,
    EventStorming,
    Bpmn,
    Kanban,
    Library,
    School,
    Blog,
    PasswordReset,
    Refund,
    Payroll,
    Clinic,
    Delivery,
    HomeNetwork,
    Banking,
    SchoolOrg,
    StudyPlan,
    Retro,
    Bank,
    Atm,
    Login,
    Ticket,
    OfficeMove,
}

impl Template {
    /// Every template, in start screen order.
    pub const ALL: [Template; 39] = [
        Template::Conceptual,
        Template::Library,
        Template::Logical,
        Template::School,
        Template::Document,
        Template::Blog,
        Template::Flowchart,
        Template::PasswordReset,
        Template::Bpmn,
        Template::Refund,
        Template::Dfd,
        Template::Payroll,
        Template::EventStorming,
        Template::Clinic,
        Template::Architecture,
        Template::Delivery,
        Template::Network,
        Template::HomeNetwork,
        Template::C4,
        Template::Banking,
        Template::Wireframe,
        Template::OrgChart,
        Template::SchoolOrg,
        Template::DecisionTree,
        Template::FeatureTree,
        Template::MindMap,
        Template::StudyPlan,
        Template::Kanban,
        Template::Retro,
        Template::Class,
        Template::Bank,
        Template::UseCase,
        Template::Atm,
        Template::Sequence,
        Template::Login,
        Template::State,
        Template::Ticket,
        Template::Wbs,
        Template::OfficeMove,
    ];

    pub fn kind(self) -> DiagramKind {
        match self {
            Template::Flowchart => DiagramKind::Flowchart,
            Template::Conceptual => DiagramKind::Conceptual,
            Template::Logical => DiagramKind::Logical,
            Template::Document => DiagramKind::Document,
            Template::Class => DiagramKind::Class,
            Template::UseCase => DiagramKind::UseCase,
            Template::Sequence => DiagramKind::Sequence,
            Template::State => DiagramKind::State,
            Template::Wbs => DiagramKind::Wbs,
            Template::Architecture => DiagramKind::SystemDesign,
            Template::Wireframe => DiagramKind::Wireframe,
            Template::OrgChart => DiagramKind::OrgChart,
            Template::DecisionTree | Template::FeatureTree => DiagramKind::Tree,
            Template::MindMap => DiagramKind::MindMap,
            Template::Network => DiagramKind::Network,
            Template::C4 => DiagramKind::C4,
            Template::Dfd => DiagramKind::Dfd,
            Template::EventStorming => DiagramKind::EventStorming,
            Template::Bpmn => DiagramKind::Bpmn,
            Template::Kanban => DiagramKind::Free,
            Template::Library => DiagramKind::Conceptual,
            Template::School => DiagramKind::Logical,
            Template::Blog => DiagramKind::Document,
            Template::PasswordReset => DiagramKind::Flowchart,
            Template::Refund => DiagramKind::Bpmn,
            Template::Payroll => DiagramKind::Dfd,
            Template::Clinic => DiagramKind::EventStorming,
            Template::Delivery => DiagramKind::SystemDesign,
            Template::HomeNetwork => DiagramKind::Network,
            Template::Banking => DiagramKind::C4,
            Template::SchoolOrg => DiagramKind::OrgChart,
            Template::StudyPlan => DiagramKind::MindMap,
            Template::Retro => DiagramKind::Free,
            Template::Bank => DiagramKind::Class,
            Template::Atm => DiagramKind::UseCase,
            Template::Login => DiagramKind::Sequence,
            Template::Ticket => DiagramKind::State,
            Template::OfficeMove => DiagramKind::Wbs,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Template::Flowchart => tr!("templates.flowchart.name"),
            Template::Conceptual => tr!("templates.conceptual.name"),
            Template::Logical => tr!("templates.logical.name"),
            Template::Document => tr!("templates.document.name"),
            Template::Class => tr!("templates.class.name"),
            Template::UseCase => tr!("templates.use_case.name"),
            Template::Sequence => tr!("templates.sequence.name"),
            Template::State => tr!("templates.state.name"),
            Template::Wbs => tr!("templates.wbs.name"),
            Template::Architecture => tr!("templates.architecture.name"),
            Template::Wireframe => tr!("templates.wireframe.name"),
            Template::OrgChart => tr!("templates.org_chart.name"),
            Template::DecisionTree => tr!("templates.decision_tree.name"),
            Template::FeatureTree => tr!("templates.feature_tree.name"),
            Template::MindMap => tr!("templates.mind_map.name"),
            Template::Network => tr!("templates.network.name"),
            Template::C4 => tr!("templates.c4.name"),
            Template::Dfd => tr!("templates.dfd.name"),
            Template::EventStorming => tr!("templates.storm.name"),
            Template::Bpmn => tr!("templates.bpmn.name"),
            Template::Kanban => tr!("templates.kanban.name"),
            Template::Library => tr!("templates.library.name"),
            Template::School => tr!("templates.school.name"),
            Template::Blog => tr!("templates.blog.name"),
            Template::PasswordReset => tr!("templates.password_reset.name"),
            Template::Refund => tr!("templates.refund.name"),
            Template::Payroll => tr!("templates.payroll.name"),
            Template::Clinic => tr!("templates.clinic.name"),
            Template::Delivery => tr!("templates.delivery.name"),
            Template::HomeNetwork => tr!("templates.home_network.name"),
            Template::Banking => tr!("templates.banking.name"),
            Template::SchoolOrg => tr!("templates.school_org.name"),
            Template::StudyPlan => tr!("templates.study_plan.name"),
            Template::Retro => tr!("templates.retro.name"),
            Template::Bank => tr!("templates.bank.name"),
            Template::Atm => tr!("templates.atm.name"),
            Template::Login => tr!("templates.login.name"),
            Template::Ticket => tr!("templates.ticket.name"),
            Template::OfficeMove => tr!("templates.office_move.name"),
        }
    }

    /// One line telling what the template shows.
    pub fn detail(self) -> &'static str {
        match self {
            Template::Flowchart => tr!("templates.flowchart.detail"),
            Template::Conceptual => tr!("templates.conceptual.detail"),
            Template::Logical => tr!("templates.logical.detail"),
            Template::Document => tr!("templates.document.detail"),
            Template::Class => tr!("templates.class.detail"),
            Template::UseCase => tr!("templates.use_case.detail"),
            Template::Sequence => tr!("templates.sequence.detail"),
            Template::State => tr!("templates.state.detail"),
            Template::Wbs => tr!("templates.wbs.detail"),
            Template::Architecture => tr!("templates.architecture.detail"),
            Template::Wireframe => tr!("templates.wireframe.detail"),
            Template::OrgChart => tr!("templates.org_chart.detail"),
            Template::DecisionTree => tr!("templates.decision_tree.detail"),
            Template::FeatureTree => tr!("templates.feature_tree.detail"),
            Template::MindMap => tr!("templates.mind_map.detail"),
            Template::Network => tr!("templates.network.detail"),
            Template::C4 => tr!("templates.c4.detail"),
            Template::Dfd => tr!("templates.dfd.detail"),
            Template::EventStorming => tr!("templates.storm.detail"),
            Template::Bpmn => tr!("templates.bpmn.detail"),
            Template::Kanban => tr!("templates.kanban.detail"),
            Template::Library => tr!("templates.library.detail"),
            Template::School => tr!("templates.school.detail"),
            Template::Blog => tr!("templates.blog.detail"),
            Template::PasswordReset => tr!("templates.password_reset.detail"),
            Template::Refund => tr!("templates.refund.detail"),
            Template::Payroll => tr!("templates.payroll.detail"),
            Template::Clinic => tr!("templates.clinic.detail"),
            Template::Delivery => tr!("templates.delivery.detail"),
            Template::HomeNetwork => tr!("templates.home_network.detail"),
            Template::Banking => tr!("templates.banking.detail"),
            Template::SchoolOrg => tr!("templates.school_org.detail"),
            Template::StudyPlan => tr!("templates.study_plan.detail"),
            Template::Retro => tr!("templates.retro.detail"),
            Template::Bank => tr!("templates.bank.detail"),
            Template::Atm => tr!("templates.atm.detail"),
            Template::Login => tr!("templates.login.detail"),
            Template::Ticket => tr!("templates.ticket.detail"),
            Template::OfficeMove => tr!("templates.office_move.detail"),
        }
    }

    /// A fresh copy of the template's diagram, named after it, in the current language.
    pub fn build(self) -> Diagram {
        let mut d = match self {
            Template::Flowchart => flows::flowchart(),
            Template::Conceptual => data::conceptual(),
            Template::Logical => data::logical(),
            Template::Document => data::document(),
            Template::Class => uml::class(),
            Template::UseCase => uml::use_case(),
            Template::Sequence => uml::sequence(),
            Template::State => flows::state(),
            Template::Wbs => flows::wbs(),
            Template::Architecture => boards::architecture(),
            Template::Wireframe => screens::wireframe(),
            Template::OrgChart => org::org_chart(),
            Template::DecisionTree => trees::decision(),
            Template::FeatureTree => trees::features(),
            Template::MindMap => trees::mind_map(),
            Template::Network => network::network(),
            Template::C4 => c4::c4(),
            Template::Dfd => dfd::dfd(),
            Template::EventStorming => storm::storm(),
            Template::Bpmn => bpmn::bpmn(),
            Template::Kanban => boards::kanban(),
            Template::Library => data::library(),
            Template::School => data::school(),
            Template::Blog => data::blog(),
            Template::PasswordReset => flows::password_reset(),
            Template::Refund => bpmn::refund(),
            Template::Payroll => dfd::payroll(),
            Template::Clinic => storm::clinic(),
            Template::Delivery => boards::delivery(),
            Template::HomeNetwork => network::home_network(),
            Template::Banking => c4::banking(),
            Template::SchoolOrg => org::school_org(),
            Template::StudyPlan => trees::study_plan(),
            Template::Retro => boards::retro(),
            Template::Bank => uml::bank(),
            Template::Atm => uml::atm(),
            Template::Login => uml::login(),
            Template::Ticket => flows::ticket(),
            Template::OfficeMove => flows::office_move(),
        };
        d.name = self.label().to_string();
        d
    }
}

/// Adds catalogue shape `id` centered on (`x`, `y`) with `text`.
fn shape(d: &mut Diagram, id: &str, x: f32, y: f32, text: &str) -> ElementId {
    let def = shapes::def(id).unwrap_or_else(|| panic!("shape {id} is in the catalogue"));
    let e = edit::create_shape(d, def, Point::new(x, y));
    if let Some(el) = d.get_mut(e) {
        el.text = text.to_string();
        cardinal_core::uml::fit_class_box(el);
    }
    e
}

/// Adds catalogue shape `id` filling `r`.
fn boxed(d: &mut Diagram, id: &str, r: Rect, text: &str) -> ElementId {
    let e = shape(d, id, r.center().x, r.center().y, text);
    if let Some(el) = d.get_mut(e) {
        el.bounds = r;
    }
    e
}

/// Links `a` to `b` the way the canvas would, labelled `text`, and returns the line.
fn link(d: &mut Diagram, a: ElementId, b: ElementId, text: &str) -> ElementId {
    let made = edit::connect_shapes(d, a, b).expect("template shapes can be linked");
    let line = *made.last().expect("a link makes a line");
    if let Some(e) = d.get_mut(line) {
        e.text = text.to_string();
    }
    line
}

/// Like [`link`], then gives the line `relation`.
fn relate(d: &mut Diagram, a: ElementId, b: ElementId, relation: Relation) -> ElementId {
    let line = link(d, a, b, "");
    if let Some(e) = d.get_mut(line) {
        relation.apply(e);
    }
    line
}

/// Makes `line` orthogonal.
fn square(d: &mut Diagram, line: ElementId) {
    if let Some(l) = d.get_mut(line).and_then(|e| e.line_mut()) {
        l.path = LinePath::Orthogonal;
    }
}

/// Makes `line` orthogonal with a single turn at (`x`, `y`), for a line that has to go around the shapes between its ends.
fn elbow(d: &mut Diagram, line: ElementId, x: f32, y: f32) {
    square(d, line);
    if let Some(l) = d.get_mut(line).and_then(|e| e.line_mut()) {
        let at = l.points.len().min(1);
        l.points.insert(at, Point::new(x, y));
        l.smart = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_come_organized_so_organizing_moves_nothing() {
        for t in Template::ALL {
            let before = t.build();
            let mut after = before.clone();
            cardinal_layout::arrange(&mut after, &cardinal_layout::LayoutOptions::default());
            for (a, b) in before.elements.iter().zip(&after.elements) {
                let (p, q) = (a.bounds, b.bounds);
                assert!(
                    (p.x - q.x).abs() < 1.0 && (p.y - q.y).abs() < 1.0,
                    "{t:?}: organizing moved {:?} from {p:?} to {q:?}",
                    a.text
                );
            }
        }
    }

    #[test]
    fn every_template_builds_a_named_diagram_of_its_kind() {
        for t in Template::ALL {
            let d = t.build();
            assert_eq!(d.kind, t.kind(), "{t:?}");
            assert!(!d.name.is_empty(), "{t:?}");
            let shapes = d.elements.iter().filter(|e| !e.kind.is_line()).count();
            let lines = d.elements.iter().filter(|e| e.kind.is_line()).count();
            let wired = lines >= 2 || matches!(t, Template::Kanban | Template::Retro);
            assert!(
                shapes >= 4 && wired,
                "{t:?}: {shapes} shapes, {lines} lines"
            );
            assert!(
                d.elements
                    .iter()
                    .filter_map(|e| e.line())
                    .all(|l| l.a.element.is_some() && l.b.element.is_some()),
                "{t:?} has a loose line"
            );
        }
    }
}
