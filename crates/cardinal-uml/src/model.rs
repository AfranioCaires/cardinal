//! A UML model independent of the file it came from, and how its diagrams are drawn.
//!
//! The XMI readers fill a [`Model`]: one [`El`] per model element, keyed by the tool's id, with references to
//! other elements kept as ids. A diagram is then a list of [`NodeView`]s and [`EdgeView`]s (where the tool drew
//! each element) that [`draw`] turns into a Cardinal diagram, writing each element with its UML notation.
//! When a file holds no diagrams, [`auto_pages`] lays the model out instead.

use std::collections::HashMap;

use cardinal_core::uml::{self, Relation};
use cardinal_core::{
    Color, Diagram, DiagramKind, Element, ElementId, ElementKind, Line, Point, Rect,
};
use cardinal_i18n::tr;

use crate::build::{self, class_text, visibility};
use crate::metaclass::{self, Group};
use crate::{keys, Error, Import, Page};

/// A model element. `kind` is the UML metaclass without namespace (`Class`, `Association`, `Pseudostate`...).
#[derive(Clone, Debug, Default)]
pub struct El {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub stereotypes: Vec<String>,
    pub is_abstract: bool,
    pub attributes: Vec<Feature>,
    pub operations: Vec<Feature>,
    pub literals: Vec<String>,
    /// Association ends, in order.
    pub ends: Vec<End>,
    /// Directed relations: the child, client, extension or sender; messages: the sending lifeline.
    pub source: Option<String>,
    /// Directed relations: the parent, supplier or base; messages: the receiving lifeline.
    pub target: Option<String>,
    /// Lifelines, objects and parts: the classifier they are an instance of.
    pub classifier: Option<String>,
    /// Message sort (`synchCall`, `reply`...) or pseudostate kind (`initial`, `choice`...).
    pub sort: String,
    pub guard: String,
    pub trigger: String,
    pub effect: String,
    /// Comments: their body. Other elements: documentation.
    pub doc: String,
    /// The element that owns this one (package, class, interaction).
    pub owner: Option<String>,
    /// Slot values of an instance, as `name = value`.
    pub slots: Vec<String>,
    /// Elements a comment is attached to.
    pub annotated: Vec<String>,
}

/// An attribute or operation.
#[derive(Clone, Debug, Default)]
pub struct Feature {
    pub id: String,
    pub visibility: String,
    pub name: String,
    pub type_ref: Option<String>,
    pub type_name: String,
    pub multiplicity: String,
    pub default: String,
    pub is_static: bool,
    pub is_abstract: bool,
    pub params: Vec<Param>,
}

#[derive(Clone, Debug, Default)]
pub struct Param {
    /// `in`, `out`, `inout` or `return`.
    pub direction: String,
    pub name: String,
    pub type_ref: Option<String>,
    pub type_name: String,
}

/// An association end.
#[derive(Clone, Debug, Default)]
pub struct End {
    pub participant: Option<String>,
    pub name: String,
    pub multiplicity: String,
    /// `none`, `shared` or `composite`.
    pub aggregation: String,
    pub navigable: Option<bool>,
}

/// The elements of a model by id, in file order.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub elems: HashMap<String, El>,
    pub order: Vec<String>,
}

impl Model {
    pub fn add(&mut self, el: El) {
        if !self.elems.contains_key(&el.id) {
            self.order.push(el.id.clone());
        }
        self.elems.insert(el.id.clone(), el);
    }

    pub fn get(&self, id: &str) -> Option<&El> {
        self.elems.get(id)
    }

    /// The name of the type `type_ref` refers to, or `name` when it is not in the model.
    pub fn type_text(&self, type_ref: Option<&String>, name: &str) -> String {
        type_ref
            .and_then(|r| self.get(r))
            .map(|e| e.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| name.to_string())
    }

    fn attribute(&self, feature: &Feature) -> String {
        let text = self.type_text(feature.type_ref.as_ref(), &feature.type_name);
        build::attribute_text(&build::Attribute {
            visibility: visibility(&feature.visibility),
            name: &feature.name,
            type_name: &text,
            multiplicity: &feature.multiplicity,
            default: &feature.default,
            is_static: feature.is_static,
            ..build::Attribute::default()
        })
    }

    fn operation(&self, feature: &Feature) -> String {
        let types: Vec<String> = feature
            .params
            .iter()
            .map(|p| self.type_text(p.type_ref.as_ref(), &p.type_name))
            .collect();
        let parameters = feature
            .params
            .iter()
            .zip(&types)
            .filter(|(p, _)| p.direction != "return")
            .map(|(p, t)| build::Parameter {
                direction: &p.direction,
                name: &p.name,
                type_name: t,
            })
            .collect();
        let return_type = feature
            .params
            .iter()
            .zip(&types)
            .find(|(p, _)| p.direction == "return")
            .map_or("", |(_, t)| t.as_str());
        build::operation_text(&build::Operation {
            visibility: visibility(&feature.visibility),
            name: &feature.name,
            parameters,
            return_type,
            is_abstract: feature.is_abstract,
            is_static: feature.is_static,
            ..build::Operation::default()
        })
    }

    /// The class box text of a classifier.
    pub fn classifier_text(&self, el: &El) -> String {
        let meta = metaclass::of(&el.kind);
        let mut stereos: Vec<&str> = Vec::new();
        stereos.extend(meta.stereotype);
        for stereotype in &el.stereotypes {
            if !stereos.iter().any(|x| x.eq_ignore_ascii_case(stereotype)) {
                stereos.push(stereotype);
            }
        }
        let name = if meta.instance {
            self.instance_text(el)
        } else {
            el.name.clone()
        };
        let mut comps = Vec::new();
        if meta.instance {
            if !el.slots.is_empty() {
                comps.push(Some(el.slots.clone()));
            }
            return class_text(&stereos, &name, &comps);
        }
        if el.kind == "Enumeration" {
            comps.push(Some(el.literals.clone()));
        }
        let attrs: Vec<String> = el.attributes.iter().map(|a| self.attribute(a)).collect();
        let ops: Vec<String> = el.operations.iter().map(|o| self.operation(o)).collect();
        if el.kind != "Enumeration" || !attrs.is_empty() || !ops.is_empty() {
            comps.push(Some(attrs));
            comps.push(Some(ops));
        }
        class_text(&stereos, &name, &comps)
    }

    /// The text drawn for element `el` in a node of shape `shape`.
    fn node_text(&self, el: &El, shape: &str) -> String {
        if build::is_unlabelled(shape) {
            return String::new();
        }
        if shape.ends_with("_note") {
            return if el.doc.is_empty() {
                el.name.clone()
            } else {
                el.doc.clone()
            };
        }
        if build::is_class_shape(shape) {
            return self.classifier_text(el);
        }
        if shape == "uml_lifeline" {
            return self.instance_text(el);
        }
        let st = el.stereotypes.join(", ");
        build::with_stereotype(&st, &el.name)
    }

    /// `name : Type` of an instance or lifeline.
    fn instance_text(&self, el: &El) -> String {
        let text = el
            .classifier
            .as_ref()
            .and_then(|c| self.get(c))
            .map(|c| c.name.as_str())
            .unwrap_or_default();
        build::instance_text(&el.name, text)
    }
}

/// The Cardinal shape for model element `el` on a diagram of kind `kind`.
pub fn shape_for(kind: DiagramKind, el: &El) -> &'static str {
    match metaclass::of(&el.kind).node {
        Some(node) => node.shape(kind, el.is_abstract, &el.sort),
        None => match kind {
            DiagramKind::UseCase => "uml_use_case",
            DiagramKind::State => "uml_state",
            DiagramKind::Activity => "activity_action",
            _ => "uml_class",
        },
    }
}

/// The UML relation drawn for a relationship element.
fn relation_of(el: &El) -> Option<Relation> {
    let realize = el
        .stereotypes
        .iter()
        .any(|s| s.eq_ignore_ascii_case("realize"));
    Some(metaclass::of(&el.kind).line?.relation(realize, &el.sort))
}

/// Whether model elements of this kind are drawn as lines.
pub fn is_relation(kind: &str) -> bool {
    metaclass::of(kind).is_line()
}

/// Where a tool drew an element.
#[derive(Clone, Debug, Default)]
pub struct NodeView {
    /// The model element, if the view shows one.
    pub model: Option<String>,
    pub rect: Rect,
    /// Text of a view without a model element (free text, notes kept in the diagram).
    pub text: String,
    /// The shape to use instead of the one the model element suggests.
    pub shape: Option<&'static str>,
    pub fill: Option<Color>,
    pub border: Option<Color>,
    pub text_color: Option<Color>,
}

/// Where a tool drew a line.
#[derive(Clone, Debug, Default)]
pub struct EdgeView {
    pub model: Option<String>,
    /// Indexes into the node views; `None` leaves that end free.
    pub from: Option<usize>,
    pub to: Option<usize>,
    pub points: Vec<Point>,
    pub color: Option<Color>,
    /// A note anchor or other line with no model element.
    pub dashed: bool,
    /// For a message with no model element: its sort (`synchCall`, `reply`...) and text.
    pub sort: Option<&'static str>,
    pub text: String,
}

/// Arrowhead and marker at association end `end`, the other end being `other`.
fn end_look(end: &End, other: &End) -> (bool, cardinal_core::Marker) {
    let nav = |e: &End| e.navigable == Some(true);
    build::end_look(&end.aggregation, nav(end), nav(other))
}

/// Transition text: `trigger [guard] / effect`, with the name standing for a missing trigger.
fn transition_text(el: &El) -> String {
    let event = if el.trigger.is_empty() {
        &el.name
    } else {
        &el.trigger
    };
    build::transition_text(event, &el.guard, &el.effect)
}

/// Draws a diagram from the views a tool stored for it.
pub fn draw(
    model: &Model,
    kind: DiagramKind,
    name: &str,
    nodes: &[NodeView],
    edges: &[EdgeView],
    warnings: &mut Vec<String>,
) -> Diagram {
    let mut diagram = Diagram::new(kind, name);
    let mut ids: Vec<Option<ElementId>> = vec![None; nodes.len()];
    let mut by_model: HashMap<&str, ElementId> = HashMap::new();
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    let shape_of = |v: &NodeView| -> Option<&'static str> {
        v.shape.or_else(|| {
            v.model
                .as_ref()
                .and_then(|id| model.get(id))
                .map(|e| shape_for(kind, e))
        })
    };
    // Containers first, so they are drawn behind what they hold; otherwise file order.
    order.sort_by_key(|&i| !shape_of(&nodes[i]).is_some_and(build::is_container));
    let mut grown = 1.0f32;
    for i in order {
        let node_view = &nodes[i];
        let el = node_view.model.as_ref().and_then(|id| model.get(id));
        let Some(shape) = shape_of(node_view).or(Some("free_text")) else {
            continue;
        };
        let text = match el {
            Some(model_element) => model.node_text(model_element, shape),
            None => node_view.text.clone(),
        };
        let ek = if shape == "free_text" {
            ElementKind::Text
        } else {
            ElementKind::Shape {
                shape: shape.into(),
            }
        };
        if matches!(ek, ElementKind::Text) && text.trim().is_empty() {
            continue;
        }
        let mut rect = node_view.rect;
        if build::is_unlabelled(shape) && !shape.contains("fork_join") {
            let side = rect.w.min(rect.h).max(10.0);
            rect = Rect::new(
                rect.center().x - side / 2.0,
                rect.center().y - side / 2.0,
                side,
                side,
            );
        }
        let id = diagram.add(ek, rect, text);
        let Some(element) = diagram.get_mut(id) else {
            continue;
        };
        let before = element.bounds.h;
        build::fit(element);
        if build::is_class_shape(shape) && before > 0.0 {
            grown = grown.max((element.bounds.h / before).min(2.0));
        }
        if build::is_container(shape) {
            element.container = true;
        }
        element.style.fill = node_view.fill;
        element.style.border = node_view.border;
        element.style.text_color = node_view.text_color;
        if let Some(el) = el {
            element.extra.insert(keys::ID.into(), el.id.clone());
            element
                .extra
                .insert(keys::METACLASS.into(), el.kind.clone());
            if !el.doc.is_empty() && el.kind != "Comment" {
                element.notes = el.doc.clone();
            }
            by_model.entry(el.id.as_str()).or_insert(id);
        }
        ids[i] = Some(id);
    }
    let mut loose = 0;
    for edge_view in edges {
        let synthetic = edge_view.sort.map(|s| El {
            kind: "Message".into(),
            sort: s.into(),
            name: edge_view.text.clone(),
            ..El::default()
        });
        let el = edge_view
            .model
            .as_ref()
            .and_then(|id| model.get(id))
            .or(synthetic.as_ref());
        let mut from = edge_view.from.and_then(|i| ids.get(i).copied().flatten());
        let mut to = edge_view.to.and_then(|i| ids.get(i).copied().flatten());
        let mut points = edge_view.points.clone();
        let lid = diagram.add(ElementKind::Line(Line::default()), Rect::default(), "");
        let mut element =
            Element::new(lid, ElementKind::Line(Line::default()), Rect::default(), "");
        let mut text = String::new();
        let model_of = |x: Option<ElementId>, d: &Diagram| -> Option<String> {
            x.and_then(|x| d.get(x))
                .and_then(|e| e.extra.get(keys::ID))
                .map(|v| v.to_string().trim_matches('"').to_string())
        };
        let rel = el.and_then(relation_of);
        if let Some(relation) = rel {
            relation.apply(&mut element);
            if let Some(st) = relation.stereotype() {
                text = st.to_string();
            }
        }
        let mut line = element.line().cloned().unwrap_or_default();
        match el {
            None => {
                line.dashed = edge_view.dashed;
                line.a.arrow = false;
                line.line_end.arrow = false;
            }
            Some(el) if !el.ends.is_empty() => {
                let (mut ea, mut eb) = (
                    el.ends[0].clone(),
                    el.ends.get(1).cloned().unwrap_or_default(),
                );
                let fm = model_of(from, &diagram);
                if fm.is_some() && eb.participant == fm && ea.participant != fm {
                    std::mem::swap(&mut ea, &mut eb);
                }
                let (aa, am) = end_look(&ea, &eb);
                let (ba, bm) = end_look(&eb, &ea);
                line.a.arrow = aa;
                line.a.marker = am;
                line.line_end.arrow = ba;
                line.line_end.marker = bm;
                line.dashed = false;
                line.open_arrow = true;
                line.a.label = build::end_label("", &ea.name, &ea.multiplicity);
                line.line_end.label = build::end_label("", &eb.name, &eb.multiplicity);
                text = el.name.clone();
            }
            Some(el) => {
                // Directed relations point from source to target, whichever way the tool stored the view.
                let fm = model_of(from, &diagram);
                let tm = model_of(to, &diagram);
                if el.source.is_some()
                    && fm.is_some()
                    && fm == el.target
                    && tm == el.source
                    && el.source != el.target
                {
                    std::mem::swap(&mut from, &mut to);
                    points.reverse();
                }
                match rel {
                    Some(Relation::Transition) => text = transition_text(el),
                    Some(Relation::SyncMessage | Relation::AsyncMessage | Relation::Reply) => {
                        text = el.name.clone();
                    }
                    Some(Relation::Include | Relation::Extend) => {}
                    _ => {
                        let st = el
                            .stereotypes
                            .iter()
                            .filter(|s| !s.eq_ignore_ascii_case("realize"))
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ");
                        text = match (st.is_empty(), el.name.is_empty()) {
                            (true, _) => el.name.clone(),
                            (false, true) => format!("«{st}»"),
                            (false, false) => format!("«{st}» {}", el.name),
                        };
                    }
                }
            }
        }
        line.a.element = from;
        line.line_end.element = to;
        line.smart = points.len() <= 2;
        line.points = points.clone();
        if from.is_none() || to.is_none() {
            loose += 1;
        }
        element.kind = ElementKind::Line(line);
        element.text = text;
        element.style.border = edge_view.color;
        if let Some(el) = el.filter(|el| !el.id.is_empty()) {
            element.extra.insert(keys::ID.into(), el.id.clone());
            element
                .extra
                .insert(keys::METACLASS.into(), el.kind.clone());
        }
        if kind == DiagramKind::Sequence {
            if let Some(y) = points.first().map(|p| p.y) {
                uml::set_message_height(&mut element, y);
            }
        }
        if let Some(slot) = diagram.get_mut(lid) {
            *slot = element;
        }
    }
    if loose > 0 {
        warnings.push(tr!("uml.warn.loose_lines", diagram = name, count = loose));
    }
    build::spread(&mut diagram, grown);
    diagram
}

/// The import of a model: `pages`, or when the file stored no diagram, the model laid out by [`auto_pages`].
pub fn finish(
    model: &Model,
    mut pages: Vec<Page>,
    mut warnings: Vec<String>,
) -> Result<Import, Error> {
    if pages.is_empty() {
        pages = auto_pages(model);
        if !pages.is_empty() {
            warnings.push(tr!("uml.warn.laid_out").into());
        }
    }
    Import::of(pages, warnings)
}

/// Pages for a model with no stored diagrams: its classes, its use cases, and each interaction, state machine
/// and activity, laid out automatically.
pub fn auto_pages(model: &Model) -> Vec<Page> {
    let mut pages = Vec::new();
    let by_kind = |pred: &dyn Fn(&El) -> bool| -> Vec<&El> {
        model
            .order
            .iter()
            .filter_map(|id| model.get(id))
            .filter(|e| pred(e))
            .collect()
    };
    let group = |e: &El| metaclass::of(&e.kind).group;
    // Data types are drawn when they have attributes; the others are library types such as `String`.
    let classes = by_kind(&|e| {
        group(e) == Some(Group::Classes) && (e.kind != "DataType" || !e.attributes.is_empty())
    });
    if !classes.is_empty() {
        pages.push(laid_out(model, DiagramKind::Class, "Classes", &classes));
    }
    let use_cases = by_kind(&|e| group(e) == Some(Group::UseCases));
    if !use_cases.is_empty() {
        pages.push(laid_out(
            model,
            DiagramKind::UseCase,
            "Use cases",
            &use_cases,
        ));
    }
    for owner in model.order.iter().filter_map(|id| model.get(id)) {
        let (kind, members): (DiagramKind, Vec<&El>) = match owner.kind.as_str() {
            "StateMachine" => (
                DiagramKind::State,
                by_kind(&|e| group(e) == Some(Group::State) && owned_by(model, e, &owner.id)),
            ),
            "Activity" => (
                DiagramKind::Activity,
                by_kind(&|e| group(e) == Some(Group::Activity) && owned_by(model, e, &owner.id)),
            ),
            "Interaction" => {
                pages.push(sequence_page(model, owner));
                continue;
            }
            _ => continue,
        };
        if !members.is_empty() {
            pages.push(laid_out(model, kind, &owner.name, &members));
        }
    }
    pages
}

/// One page holding every element of `model` that is drawn as a node, laid out automatically: for text formats
/// where one diagram mixes classes, components, actors and use cases.
pub fn single_page(model: &Model, kind: DiagramKind, name: &str) -> Option<Page> {
    let members: Vec<&El> = model
        .order
        .iter()
        .filter_map(|id| model.get(id))
        .filter(|e| {
            let meta = metaclass::of(&e.kind);
            !meta.is_line()
                && meta.group != Some(Group::Behavior)
                && meta.node != Some(metaclass::Node::Note)
        })
        .collect();
    (!members.is_empty()).then(|| laid_out(model, kind, name, &members))
}

/// Whether `el` is owned, directly or through regions, by `owner`.
fn owned_by(model: &Model, el: &El, owner: &str) -> bool {
    let mut at = el.owner.clone();
    for _ in 0..32 {
        match at {
            Some(ref current) if current == owner => return true,
            Some(ref text) => at = model.get(text).and_then(|x| x.owner.clone()),
            None => return false,
        }
    }
    false
}

/// The nodes `members` and the relations between them, placed by the layered layout.
fn laid_out(model: &Model, kind: DiagramKind, name: &str, members: &[&El]) -> Page {
    let index: HashMap<&str, usize> = members
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.as_str(), i))
        .collect();
    let mut nodes: Vec<NodeView> = members
        .iter()
        .map(|element| {
            let shape = shape_for(kind, element);
            let text = model.node_text(element, shape);
            let (w, h) = match shape {
                other if build::is_class_shape(other) => {
                    let (w, h) = uml::class_size(&text);
                    (w.max(120.0), h)
                }
                "uml_actor" => (40.0, 70.0),
                "uml_use_case" => (
                    (element.name.chars().count() as f32 * 7.5 + 40.0).max(120.0),
                    50.0,
                ),
                other if build::is_unlabelled(other) => (24.0, 24.0),
                _ => (
                    (element.name.chars().count() as f32 * 7.5 + 30.0).max(100.0),
                    50.0,
                ),
            };
            NodeView {
                model: Some(element.id.clone()),
                rect: Rect::new(0.0, 0.0, w, h),
                ..NodeView::default()
            }
        })
        .collect();
    let mut edges = Vec::new();
    let mut graph = Vec::new();
    for relation in model
        .order
        .iter()
        .filter_map(|id| model.get(id))
        .filter(|e| is_relation(&e.kind))
    {
        let (source, target) = if relation.ends.len() >= 2 {
            (
                relation.ends[0].participant.clone(),
                relation.ends[1].participant.clone(),
            )
        } else {
            (relation.source.clone(), relation.target.clone())
        };
        let (Some(source), Some(target)) = (
            source.as_deref().and_then(|x| index.get(x)).copied(),
            target.as_deref().and_then(|x| index.get(x)).copied(),
        ) else {
            continue;
        };
        // Parents above children: generalizations and realizations point up.
        let up = matches!(
            metaclass::of(&relation.kind).line,
            Some(metaclass::Line::Generalization | metaclass::Line::Realization)
        );
        graph.push(if up {
            (target, source)
        } else {
            (source, target)
        });
        edges.push(EdgeView {
            model: Some(relation.id.clone()),
            from: Some(source),
            to: Some(target),
            ..EdgeView::default()
        });
    }
    let sizes: Vec<(f32, f32)> = nodes.iter().map(|n| (n.rect.w, n.rect.h)).collect();
    let pos = cardinal_layout::sugiyama::layout(
        &sizes,
        &graph,
        &cardinal_layout::sugiyama::Params {
            h_gap: 50.0,
            v_gap: 70.0,
            comp_gap: 60.0,
            align_top: true,
            horizontal: false,
            reversed: false,
        },
    );
    for (node_view, point) in nodes.iter_mut().zip(pos) {
        node_view.rect.x = point.x + 40.0;
        node_view.rect.y = point.y + 40.0;
    }
    let mut warnings = Vec::new();
    let diagram = draw(model, kind, name, &nodes, &edges, &mut warnings);
    Page {
        name: name.to_string(),
        diagram,
    }
}

/// An interaction as a sequence diagram: its lifelines side by side and its messages one under another.
fn sequence_page(model: &Model, inter: &El) -> Page {
    let lifelines: Vec<&El> = model
        .order
        .iter()
        .filter_map(|id| model.get(id))
        .filter(|e| {
            metaclass::of(&e.kind)
                .node
                .is_some_and(|n| matches!(n, metaclass::Node::Lifeline | metaclass::Node::Role))
                && e.owner.as_deref() == Some(&inter.id)
        })
        .collect();
    let messages: Vec<&El> = model
        .order
        .iter()
        .filter_map(|id| model.get(id))
        .filter(|e| e.kind == "Message" && e.owner.as_deref() == Some(&inter.id))
        .collect();
    let index: HashMap<&str, usize> = lifelines
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.as_str(), i))
        .collect();
    let height = 120.0 + messages.len() as f32 * 40.0;
    let nodes: Vec<NodeView> = lifelines
        .iter()
        .enumerate()
        .map(|(i, e)| NodeView {
            model: Some(e.id.clone()),
            rect: Rect::new(40.0 + i as f32 * 180.0, 40.0, 140.0, height),
            shape: Some("uml_lifeline"),
            ..NodeView::default()
        })
        .collect();
    let edges: Vec<EdgeView> = messages
        .iter()
        .enumerate()
        .map(|(i, message)| {
            let y = 110.0 + i as f32 * 40.0;
            let from = message
                .source
                .as_deref()
                .and_then(|s| index.get(s))
                .copied();
            let to = message
                .target
                .as_deref()
                .and_then(|s| index.get(s))
                .copied();
            let x = |n: Option<usize>| n.map(|n| nodes[n].rect.center().x).unwrap_or(20.0);
            EdgeView {
                model: Some(message.id.clone()),
                from,
                to,
                points: vec![Point::new(x(from), y), Point::new(x(to), y)],
                ..EdgeView::default()
            }
        })
        .collect();
    let mut warnings = Vec::new();
    Page {
        name: inter.name.clone(),
        diagram: draw(
            model,
            DiagramKind::Sequence,
            &inter.name,
            &nodes,
            &edges,
            &mut warnings,
        ),
    }
}
