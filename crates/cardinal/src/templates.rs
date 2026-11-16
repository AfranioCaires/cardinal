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
#[derive(Clone, Copy)]
pub struct Template {
    /// Stable name, used for the reference images.
    id: &'static str,
    pub kind: DiagramKind,
    name: fn() -> &'static str,
    detail: fn() -> &'static str,
    make: fn() -> Diagram,
}

impl PartialEq for Template {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl std::fmt::Debug for Template {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.id)
    }
}

impl Template {
    /// Every template, in start screen order.
    pub const ALL: [Template; 39] = [
        Template {
            id: "Conceptual",
            kind: DiagramKind::Conceptual,
            name: || tr!("templates.conceptual.name"),
            detail: || tr!("templates.conceptual.detail"),
            make: data::conceptual,
        },
        Template {
            id: "Library",
            kind: DiagramKind::Conceptual,
            name: || tr!("templates.library.name"),
            detail: || tr!("templates.library.detail"),
            make: data::library,
        },
        Template {
            id: "Logical",
            kind: DiagramKind::Logical,
            name: || tr!("templates.logical.name"),
            detail: || tr!("templates.logical.detail"),
            make: data::logical,
        },
        Template {
            id: "School",
            kind: DiagramKind::Logical,
            name: || tr!("templates.school.name"),
            detail: || tr!("templates.school.detail"),
            make: data::school,
        },
        Template {
            id: "Document",
            kind: DiagramKind::Document,
            name: || tr!("templates.document.name"),
            detail: || tr!("templates.document.detail"),
            make: data::document,
        },
        Template {
            id: "Blog",
            kind: DiagramKind::Document,
            name: || tr!("templates.blog.name"),
            detail: || tr!("templates.blog.detail"),
            make: data::blog,
        },
        Template {
            id: "Flowchart",
            kind: DiagramKind::Flowchart,
            name: || tr!("templates.flowchart.name"),
            detail: || tr!("templates.flowchart.detail"),
            make: flows::flowchart,
        },
        Template {
            id: "PasswordReset",
            kind: DiagramKind::Flowchart,
            name: || tr!("templates.password_reset.name"),
            detail: || tr!("templates.password_reset.detail"),
            make: flows::password_reset,
        },
        Template {
            id: "Bpmn",
            kind: DiagramKind::Bpmn,
            name: || tr!("templates.bpmn.name"),
            detail: || tr!("templates.bpmn.detail"),
            make: bpmn::bpmn,
        },
        Template {
            id: "Refund",
            kind: DiagramKind::Bpmn,
            name: || tr!("templates.refund.name"),
            detail: || tr!("templates.refund.detail"),
            make: bpmn::refund,
        },
        Template {
            id: "Dfd",
            kind: DiagramKind::Dfd,
            name: || tr!("templates.dfd.name"),
            detail: || tr!("templates.dfd.detail"),
            make: dfd::dfd,
        },
        Template {
            id: "Payroll",
            kind: DiagramKind::Dfd,
            name: || tr!("templates.payroll.name"),
            detail: || tr!("templates.payroll.detail"),
            make: dfd::payroll,
        },
        Template {
            id: "EventStorming",
            kind: DiagramKind::EventStorming,
            name: || tr!("templates.storm.name"),
            detail: || tr!("templates.storm.detail"),
            make: storm::storm,
        },
        Template {
            id: "Clinic",
            kind: DiagramKind::EventStorming,
            name: || tr!("templates.clinic.name"),
            detail: || tr!("templates.clinic.detail"),
            make: storm::clinic,
        },
        Template {
            id: "Architecture",
            kind: DiagramKind::SystemDesign,
            name: || tr!("templates.architecture.name"),
            detail: || tr!("templates.architecture.detail"),
            make: boards::architecture,
        },
        Template {
            id: "Delivery",
            kind: DiagramKind::SystemDesign,
            name: || tr!("templates.delivery.name"),
            detail: || tr!("templates.delivery.detail"),
            make: boards::delivery,
        },
        Template {
            id: "Network",
            kind: DiagramKind::Network,
            name: || tr!("templates.network.name"),
            detail: || tr!("templates.network.detail"),
            make: network::network,
        },
        Template {
            id: "HomeNetwork",
            kind: DiagramKind::Network,
            name: || tr!("templates.home_network.name"),
            detail: || tr!("templates.home_network.detail"),
            make: network::home_network,
        },
        Template {
            id: "C4",
            kind: DiagramKind::C4,
            name: || tr!("templates.c4.name"),
            detail: || tr!("templates.c4.detail"),
            make: c4::c4,
        },
        Template {
            id: "Banking",
            kind: DiagramKind::C4,
            name: || tr!("templates.banking.name"),
            detail: || tr!("templates.banking.detail"),
            make: c4::banking,
        },
        Template {
            id: "Wireframe",
            kind: DiagramKind::Wireframe,
            name: || tr!("templates.wireframe.name"),
            detail: || tr!("templates.wireframe.detail"),
            make: screens::wireframe,
        },
        Template {
            id: "OrgChart",
            kind: DiagramKind::OrgChart,
            name: || tr!("templates.org_chart.name"),
            detail: || tr!("templates.org_chart.detail"),
            make: org::org_chart,
        },
        Template {
            id: "SchoolOrg",
            kind: DiagramKind::OrgChart,
            name: || tr!("templates.school_org.name"),
            detail: || tr!("templates.school_org.detail"),
            make: org::school_org,
        },
        Template {
            id: "DecisionTree",
            kind: DiagramKind::Tree,
            name: || tr!("templates.decision_tree.name"),
            detail: || tr!("templates.decision_tree.detail"),
            make: trees::decision,
        },
        Template {
            id: "FeatureTree",
            kind: DiagramKind::Tree,
            name: || tr!("templates.feature_tree.name"),
            detail: || tr!("templates.feature_tree.detail"),
            make: trees::features,
        },
        Template {
            id: "MindMap",
            kind: DiagramKind::MindMap,
            name: || tr!("templates.mind_map.name"),
            detail: || tr!("templates.mind_map.detail"),
            make: trees::mind_map,
        },
        Template {
            id: "StudyPlan",
            kind: DiagramKind::MindMap,
            name: || tr!("templates.study_plan.name"),
            detail: || tr!("templates.study_plan.detail"),
            make: trees::study_plan,
        },
        Template {
            id: "Kanban",
            kind: DiagramKind::Free,
            name: || tr!("templates.kanban.name"),
            detail: || tr!("templates.kanban.detail"),
            make: boards::kanban,
        },
        Template {
            id: "Retro",
            kind: DiagramKind::Free,
            name: || tr!("templates.retro.name"),
            detail: || tr!("templates.retro.detail"),
            make: boards::retro,
        },
        Template {
            id: "Class",
            kind: DiagramKind::Class,
            name: || tr!("templates.class.name"),
            detail: || tr!("templates.class.detail"),
            make: uml::class,
        },
        Template {
            id: "Bank",
            kind: DiagramKind::Class,
            name: || tr!("templates.bank.name"),
            detail: || tr!("templates.bank.detail"),
            make: uml::bank,
        },
        Template {
            id: "UseCase",
            kind: DiagramKind::UseCase,
            name: || tr!("templates.use_case.name"),
            detail: || tr!("templates.use_case.detail"),
            make: uml::use_case,
        },
        Template {
            id: "Atm",
            kind: DiagramKind::UseCase,
            name: || tr!("templates.atm.name"),
            detail: || tr!("templates.atm.detail"),
            make: uml::atm,
        },
        Template {
            id: "Sequence",
            kind: DiagramKind::Sequence,
            name: || tr!("templates.sequence.name"),
            detail: || tr!("templates.sequence.detail"),
            make: uml::sequence,
        },
        Template {
            id: "Login",
            kind: DiagramKind::Sequence,
            name: || tr!("templates.login.name"),
            detail: || tr!("templates.login.detail"),
            make: uml::login,
        },
        Template {
            id: "State",
            kind: DiagramKind::State,
            name: || tr!("templates.state.name"),
            detail: || tr!("templates.state.detail"),
            make: flows::state,
        },
        Template {
            id: "Ticket",
            kind: DiagramKind::State,
            name: || tr!("templates.ticket.name"),
            detail: || tr!("templates.ticket.detail"),
            make: flows::ticket,
        },
        Template {
            id: "Wbs",
            kind: DiagramKind::Wbs,
            name: || tr!("templates.wbs.name"),
            detail: || tr!("templates.wbs.detail"),
            make: flows::wbs,
        },
        Template {
            id: "OfficeMove",
            kind: DiagramKind::Wbs,
            name: || tr!("templates.office_move.name"),
            detail: || tr!("templates.office_move.detail"),
            make: flows::office_move,
        },
    ];

    pub fn label(self) -> &'static str {
        (self.name)()
    }

    /// One line telling what the template shows.
    pub fn detail(self) -> &'static str {
        (self.detail)()
    }

    /// A fresh copy of the template's diagram, named after it, in the current language.
    pub fn build(self) -> Diagram {
        let mut diagram = (self.make)();
        diagram.name = self.label().to_string();
        diagram
    }
}

/// Adds catalogue shape `id` centered on (`x`, `y`) with `text`.
fn shape(diagram: &mut Diagram, id: &str, x: f32, y: f32, text: &str) -> ElementId {
    let def = shapes::def(id).unwrap_or_else(|| panic!("shape {id} is in the catalogue"));
    let element_id = edit::create_shape(diagram, def, Point::new(x, y));
    if let Some(el) = diagram.get_mut(element_id) {
        el.text = text.to_string();
        cardinal_core::uml::fit_class_box(el);
    }
    element_id
}

/// Adds catalogue shape `id` filling `rect`.
fn boxed(diagram: &mut Diagram, id: &str, rect: Rect, text: &str) -> ElementId {
    let element_id = shape(diagram, id, rect.center().x, rect.center().y, text);
    if let Some(el) = diagram.get_mut(element_id) {
        el.bounds = rect;
    }
    element_id
}

/// Links `from` to `to` the way the canvas would, labelled `text`, and returns the line, if they can be linked.
fn link(diagram: &mut Diagram, from: ElementId, to: ElementId, text: &str) -> Option<ElementId> {
    let line = *edit::connect_shapes(diagram, from, to).ok()?.last()?;
    if let Some(element) = diagram.get_mut(line) {
        element.text = text.to_string();
    }
    Some(line)
}

/// Like [`link`], then gives the line `relation`.
fn relate(diagram: &mut Diagram, from: ElementId, to: ElementId, relation: Relation) {
    if let Some(element) = link(diagram, from, to, "").and_then(|line| diagram.get_mut(line)) {
        relation.apply(element);
    }
}

/// Makes `line` orthogonal.
fn square(diagram: &mut Diagram, line: ElementId) {
    if let Some(line) = diagram.get_mut(line).and_then(|e| e.line_mut()) {
        line.path = LinePath::Orthogonal;
    }
}

/// Makes `line` orthogonal with a single turn at (`x`, `y`), for a line that has to go around the shapes between its ends.
fn elbow(diagram: &mut Diagram, line: ElementId, x: f32, y: f32) {
    square(diagram, line);
    if let Some(line) = diagram.get_mut(line).and_then(|e| e.line_mut()) {
        let at = line.points.len().min(1);
        line.points.insert(at, Point::new(x, y));
        line.smart = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_come_organized_so_organizing_moves_nothing() {
        for template in Template::ALL {
            let before = template.build();
            let mut after = before.clone();
            cardinal_layout::arrange(&mut after, &cardinal_layout::LayoutOptions::default());
            for (before_element, element) in before.elements.iter().zip(&after.elements) {
                let (before_bounds, after_bounds) = (before_element.bounds, element.bounds);
                assert!(
                    (before_bounds.x - after_bounds.x).abs() < 1.0 && (before_bounds.y - after_bounds.y).abs() < 1.0,
                    "{template:?}: organizing moved {:?} from {before_bounds:?} to {after_bounds:?}",
                    before_element.text
                );
            }
        }
    }

    #[test]
    fn every_template_builds_a_named_diagram_of_its_kind() {
        for template in Template::ALL {
            let diagram = template.build();
            assert_eq!(diagram.kind, template.kind, "{template:?}");
            assert!(!diagram.name.is_empty(), "{template:?}");
            let shapes = diagram
                .elements
                .iter()
                .filter(|e| !e.kind.is_line())
                .count();
            let lines = diagram.elements.iter().filter(|e| e.kind.is_line()).count();
            // Boards of cards hold no lines.
            let wired = lines >= 2 || template.kind == DiagramKind::Free;
            assert!(
                shapes >= 4 && wired,
                "{template:?}: {shapes} shapes, {lines} lines"
            );
            assert!(
                diagram
                    .elements
                    .iter()
                    .filter_map(|e| e.line())
                    .all(|l| l.a.element.is_some() && l.line_end.element.is_some()),
                "{template:?} has a loose line"
            );
        }
    }
}
