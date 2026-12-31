use cardinal_core::uml::Relation;
use cardinal_core::{edit, shapes, Diagram, DiagramKind, ElementId, LinePath, Point, Rect};
use cardinal_i18n::tr;

/// The system design architectures, the boards of cards on the free canvas and the hand-drawn whiteboards.
mod boards;
/// The BPMN starters: order fulfillment and refund.
mod bpmn;
/// The C4 context starters.
mod c4;
/// Conceptual, logical and document database starters, written in the text format or as sample documents.
mod data;
/// The data flow starters.
mod dfd;
/// Flowchart, activity, state machine and work breakdown starters, two of each.
mod flows;
/// Templates the user saved from their own diagrams.
pub mod mine;
/// The office and home network starters.
mod network;
/// The org chart starters.
mod org;
/// The wireframe starters.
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
    /// The template whose stable name is `id`.
    pub(crate) fn named(id: &str) -> Option<Template> {
        Self::ALL.into_iter().find(|template| template.id == id)
    }

    /// Every template, in start screen order.
    pub const ALL: [Template; 45] = [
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
            id: "OrderToDelivery",
            kind: DiagramKind::Activity,
            name: || tr!("templates.order_delivery.name"),
            detail: || tr!("templates.order_delivery.detail"),
            make: flows::order_to_delivery,
        },
        Template {
            id: "SignInLockout",
            kind: DiagramKind::Activity,
            name: || tr!("templates.lockout.name"),
            detail: || tr!("templates.lockout.detail"),
            make: flows::sign_in_lockout,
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
            id: "AccountSettings",
            kind: DiagramKind::Wireframe,
            name: || tr!("templates.settings_screen.name"),
            detail: || tr!("templates.settings_screen.detail"),
            make: screens::account_settings,
        },
        Template {
            id: "MobileSignUp",
            kind: DiagramKind::Wireframe,
            name: || tr!("templates.sign_up.name"),
            detail: || tr!("templates.sign_up.detail"),
            make: screens::mobile_sign_up,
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
            id: "Brainstorm",
            kind: DiagramKind::Excalidraw,
            name: || tr!("templates.brainstorm.name"),
            detail: || tr!("templates.brainstorm.detail"),
            make: boards::brainstorm,
        },
        Template {
            id: "SketchRetro",
            kind: DiagramKind::Excalidraw,
            name: || tr!("templates.sketch_retro.name"),
            detail: || tr!("templates.sketch_retro.detail"),
            make: boards::sketch_retro,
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
    /// The template's diagram, organized when its kind is laid out on request, so organizing it moves nothing.
    pub fn build(self) -> Diagram {
        let mut diagram = (self.make)();
        diagram.name = self.label().to_string();
        if diagram.kind.spec().layout == cardinal_core::kinds::Layout::OnRequest {
            cardinal_layout::arrange(&mut diagram, &cardinal_layout::LayoutOptions::default());
        }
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
    use crate::render::scene::{build, Paint, Prim};
    use crate::theme::Tokens;

    #[test]
    fn a_breakdown_hangs_every_deliverable_from_one_bus_under_the_root() {
        for make in [flows::wbs, flows::office_move] {
            let diagram = make();
            let root = diagram.elements[0].id;
            let rails: Vec<f32> = diagram
                .elements
                .iter()
                .filter(|e| e.line().is_some_and(|line| line.a.element == Some(root)))
                .map(|e| {
                    let points = cardinal_core::layout::route(&diagram, e);
                    assert!(points.len() >= 3, "{points:?}");
                    assert!(
                        points[1].y > points[0].y,
                        "leaves the root downwards: {points:?}"
                    );
                    points[1].y
                })
                .collect();
            assert_eq!(rails.len(), 4);
            assert!(
                rails.iter().all(|y| (y - rails[0]).abs() < 0.5),
                "{rails:?}"
            );
        }
    }

    #[test]
    fn templates_come_organized_so_organizing_moves_nothing() {
        use cardinal_core::kinds::Layout;
        // Kinds placed by hand keep the template's own drawing, which arranging is free to change.
        for template in Template::ALL
            .into_iter()
            .filter(|t| t.kind.spec().layout != Layout::ByHand)
        {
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

    #[test]
    fn the_newest_templates_stack_no_shapes() {
        let newest = [
            "OrderToDelivery",
            "SignInLockout",
            "Brainstorm",
            "SketchRetro",
            "AccountSettings",
            "MobileSignUp",
        ];
        for template in Template::ALL.into_iter().filter(|t| newest.contains(&t.id)) {
            let diagram = template.build();
            let shapes: Vec<_> = diagram
                .elements
                .iter()
                .filter(|e| !e.kind.is_line())
                .collect();
            for (i, first) in shapes.iter().enumerate() {
                for second in &shapes[i + 1..] {
                    let (a, b) = (first.bounds, second.bounds);
                    let apart = a.right() <= b.x
                        || b.right() <= a.x
                        || a.bottom() <= b.y
                        || b.bottom() <= a.y;
                    let inside = |outer: &cardinal_core::Element, inner: Rect| {
                        outer.container && outer.bounds.contains(inner.center())
                    };
                    assert!(
                        apart || inside(first, b) || inside(second, a),
                        "{template:?}: {:?} overlaps {:?}",
                        first.text,
                        second.text
                    );
                }
            }
            let loaded = cardinal_core::format::to_string(&diagram)
                .and_then(|text| cardinal_core::format::from_str(&text));
            assert!(
                loaded.is_ok_and(|loaded| loaded.elements.len() == diagram.elements.len()),
                "{template:?} does not load back"
            );
        }
    }

    /// `color` laid over `back`.
    fn over(color: cardinal_scene::Rgba, back: cardinal_scene::Rgba) -> cardinal_scene::Rgba {
        let mix = |top: f32, bottom: f32| top * color.a + bottom * (1.0 - color.a);
        cardinal_scene::Rgba {
            r: mix(color.r, back.r),
            g: mix(color.g, back.g),
            b: mix(color.b, back.b),
            a: 1.0,
        }
    }

    fn ratio(a: cardinal_scene::Rgba, b: cardinal_scene::Rgba) -> f32 {
        let color = |c: cardinal_scene::Rgba| {
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
            cardinal_core::Color(byte(c.r), byte(c.g), byte(c.b), 255)
        };
        cardinal_core::palette::contrast_ratio(color(a), color(b))
    }

    /// What is painted under `at` before primitive `upto`: the last opaque filled shape there, or the sheet.
    fn backdrop(
        prims: &[Prim],
        upto: usize,
        at: Point,
        sheet: cardinal_scene::Rgba,
    ) -> cardinal_scene::Rgba {
        let filled = |prim: &Prim| match prim {
            Prim::Rect { r, fill, .. } | Prim::Ellipse { r, fill, .. } => {
                fill.filter(|f| f.a >= 0.5 && r.contains(at))
            }
            Prim::Path {
                pts,
                closed: true,
                fill,
                ..
            } => {
                let (min, max) = pts.iter().fold(
                    (
                        Point::new(f32::MAX, f32::MAX),
                        Point::new(f32::MIN, f32::MIN),
                    ),
                    |(min, max), p| {
                        (
                            Point::new(min.x.min(p.x), min.y.min(p.y)),
                            Point::new(max.x.max(p.x), max.y.max(p.y)),
                        )
                    },
                );
                fill.filter(|f| f.a >= 0.5 && Rect::from_points(min, max).contains(at))
            }
            _ => None,
        };
        prims
            .get(..upto)
            .unwrap_or_default()
            .iter()
            .rev()
            .find_map(filled)
            .map_or(sheet, |fill| over(fill, sheet))
    }

    fn center(prim: &Prim) -> Option<Point> {
        match prim {
            Prim::Rect { r, .. } | Prim::Ellipse { r, .. } => Some(r.center()),
            Prim::Path { pts, .. } => {
                let n = pts.len().max(1) as f32;
                let sum = pts.iter().fold(Point::new(0.0, 0.0), |s, p| {
                    Point::new(s.x + p.x, s.y + p.y)
                });
                Some(Point::new(sum.x / n, sum.y / n))
            }
            Prim::Text(text) => Some(text.rect.center()),
            _ => None,
        }
    }

    /// Every outline of every template stands 3:1 against what is behind it, and every label 4.5:1, on the canvas
    /// in the light and the dark theme (WCAG 2.2, 1.4.11 and 1.4.3).
    #[test]
    fn every_template_reads_on_the_canvas_in_both_themes() {
        let mut failures = Vec::new();
        for tokens in [Tokens::light(), Tokens::dark()] {
            let paint = Paint::plain(tokens.palette())
                .for_screen(1.0, cardinal_core::palette::ColorVision::Standard);
            for template in Template::ALL {
                let prims = build(&template.build(), &paint);
                for (i, prim) in prims.iter().enumerate() {
                    let Some(at) = center(prim) else { continue };
                    let back = backdrop(&prims, i, at, tokens.palette().sheet);
                    let (color, least) = match prim {
                        Prim::Text(text) if !text.text.trim().is_empty() => (text.color, 4.5),
                        Prim::Rect {
                            stroke: Some(stroke),
                            ..
                        }
                        | Prim::Ellipse {
                            stroke: Some(stroke),
                            ..
                        }
                        | Prim::Path {
                            stroke: Some(stroke),
                            ..
                        } if stroke.color.a > 0.0 => (stroke.color, 3.0),
                        _ => continue,
                    };
                    let found = ratio(over(color, back), back);
                    // A mark outlined in its own fill color, like an arrowhead, has nothing to stand against.
                    let own_fill = found == 1.0 && least < 4.5;
                    if found < least && !own_fill {
                        let hex = |c: cardinal_scene::Rgba| {
                            format!(
                                "#{:02X}{:02X}{:02X}/{:.2}",
                                (c.r * 255.0) as u8,
                                (c.g * 255.0) as u8,
                                (c.b * 255.0) as u8,
                                c.a
                            )
                        };
                        let what = match prim {
                            Prim::Text(text) => format!("text {:?}", text.text),
                            Prim::Rect { .. } => "rect".to_string(),
                            Prim::Ellipse { .. } => "ellipse".to_string(),
                            _ => "path".to_string(),
                        };
                        failures.push(format!(
                            "{} {template:?} #{i} {what} {} on {}: {found:.2} < {least}",
                            if tokens.dark { "dark" } else { "light" },
                            hex(color),
                            hex(back)
                        ));
                    }
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
}
