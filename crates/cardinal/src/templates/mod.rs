use cardinal_core::uml::Relation;
use cardinal_core::{edit, shapes, Diagram, DiagramKind, ElementId, LinePath, Point, Rect};
use cardinal_i18n::tr;

/// The system design architecture and the kanban board on the free canvas.
mod boards;
/// Conceptual, logical and document database starters, written in the text format or as sample documents.
mod data;
/// Flowchart, state machine and work breakdown starters.
mod flows;
/// The org chart starter.
mod org;
/// The C4 context starter.
mod c4;
/// The data flow starter.
mod dfd;
/// The Event Storming starter.
mod storm;
/// The BPMN order fulfillment starter.
mod bpmn;
/// The office network starter.
mod network;
/// The wireframe starter.
mod screens;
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
}

impl Template {
    /// Every template, in start screen order.
    pub const ALL: [Template; 21] = [
        Template::Conceptual,
        Template::Logical,
        Template::Document,
        Template::Flowchart,
        Template::Bpmn,
        Template::Dfd,
        Template::EventStorming,
        Template::Architecture,
        Template::Network,
        Template::C4,
        Template::Wireframe,
        Template::OrgChart,
        Template::DecisionTree,
        Template::FeatureTree,
        Template::MindMap,
        Template::Kanban,
        Template::Class,
        Template::UseCase,
        Template::Sequence,
        Template::State,
        Template::Wbs,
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
            let wired = lines >= 2 || t == Template::Kanban;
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
