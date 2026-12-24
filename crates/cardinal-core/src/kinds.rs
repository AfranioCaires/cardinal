use cardinal_i18n::tr;

use crate::edit;
use crate::model::{Diagram, DiagramKind, ElementId};
use crate::uml::Relation;

/// What a diagram kind is for, which decides its tools, conversions and exports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// Data models: entities and relationships, tables, collections.
    Data,
    /// Drawn with the shape catalogue.
    Shapes,
    /// Drawn with the shape catalogue, with UML relationship presets and line labels.
    Uml,
}

/// How a line drawn between two shapes starts out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewLine {
    /// A closed arrowhead at the end it was dropped on.
    Arrow,
    /// No arrowheads.
    Plain,
    /// No arrowheads, with right-angle bends.
    Orthogonal,
    /// No arrowheads, with right-angle bends drawn as curves.
    Curved,
}

/// Which lines the router lays out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Routing {
    /// Lines keep their own points.
    None,
    /// Straight lines between two tables go around the tables in their way.
    Tables,
    /// Elbow lines go around the shapes in their way.
    AroundShapes,
}

/// The axis the branches of a self-arranging tree leave their nodes along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeAxis {
    /// Lines keep the usual elbows.
    None,
    /// Branches always leave by the sides.
    Sideways,
    /// Branches leave by the sides, or downwards when the diagram grows top to bottom.
    ByDirection,
}

/// How a diagram kind gets laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Placement is left to the user.
    ByHand,
    /// The automatic layout runs when asked to.
    OnRequest,
    /// The diagram lays itself out after every edit, until nodes are placed by hand.
    Itself,
}

/// Everything the core knows about one [`DiagramKind`], in one row of [`DiagramKind::spec`].
#[derive(Clone, Copy, Debug)]
pub struct KindSpec {
    pub family: Family,
    /// Localized display name.
    pub label: fn() -> &'static str,
    /// Name of the kind in brModelo 3 files. brModelo has no other kinds, so the rest are saved as free-form.
    pub brmodelo: &'static str,
    /// UML relationship presets offered for lines, the first being what a new line gets.
    pub relations: &'static [Relation],
    pub new_line: NewLine,
    pub routing: Routing,
    pub tree_axis: TreeAxis,
    pub layout: Layout,
    /// Draws with arrows and plain lines that need no shapes at their ends, instead of links between shapes.
    pub free_lines: bool,
    /// Offers the pen, the eraser and the lasso.
    pub pen: bool,
    /// An Excalidraw whiteboard: drawn by hand, with bare text and curved lines, and no notes or comments.
    pub whiteboard: bool,
    /// Links element `a` to `b`, returning the ids it created, or why the two can't be linked.
    pub connect: fn(&mut Diagram, ElementId, ElementId) -> Result<Vec<ElementId>, String>,
}

const SHAPES: KindSpec = KindSpec {
    family: Family::Shapes,
    label: || "",
    brmodelo: "tpLivre",
    relations: &[],
    new_line: NewLine::Arrow,
    routing: Routing::None,
    tree_axis: TreeAxis::None,
    layout: Layout::ByHand,
    free_lines: false,
    pen: false,
    whiteboard: false,
    connect: edit::link_shapes,
};

impl DiagramKind {
    pub fn spec(self) -> KindSpec {
        use DiagramKind as K;
        match self {
            K::Conceptual => KindSpec {
                family: Family::Data,
                label: || tr!("core.diagram_kind.conceptual"),
                brmodelo: "tpConceitual",
                layout: Layout::OnRequest,
                connect: edit::connect_conceptual,
                ..SHAPES
            },
            K::Logical => KindSpec {
                family: Family::Data,
                label: || tr!("core.diagram_kind.logical"),
                brmodelo: "tpLogico",
                routing: Routing::Tables,
                layout: Layout::OnRequest,
                connect: edit::connect_tables,
                ..SHAPES
            },
            K::Document => KindSpec {
                family: Family::Data,
                label: || tr!("core.diagram_kind.document"),
                brmodelo: "tpLogico",
                layout: Layout::OnRequest,
                connect: edit::connect_collections,
                ..SHAPES
            },
            K::Flowchart => KindSpec {
                label: || tr!("core.diagram_kind.flowchart"),
                brmodelo: "tpFluxo",
                routing: Routing::AroundShapes,
                layout: Layout::OnRequest,
                ..SHAPES
            },
            K::Activity => KindSpec {
                label: || tr!("core.diagram_kind.activity"),
                brmodelo: "tpAtividade",
                routing: Routing::AroundShapes,
                ..SHAPES
            },
            K::Wbs => KindSpec {
                label: || tr!("core.diagram_kind.wbs"),
                brmodelo: "tpEap",
                new_line: NewLine::Plain,
                connect: edit::connect_wbs,
                ..SHAPES
            },
            K::Free => KindSpec {
                label: || tr!("core.diagram_kind.free"),
                routing: Routing::AroundShapes,
                free_lines: true,
                pen: true,
                ..SHAPES
            },
            K::Excalidraw => KindSpec {
                label: || tr!("core.diagram_kind.excalidraw"),
                routing: Routing::AroundShapes,
                free_lines: true,
                pen: true,
                whiteboard: true,
                ..SHAPES
            },
            K::SystemDesign => KindSpec {
                label: || tr!("core.diagram_kind.system_design"),
                routing: Routing::AroundShapes,
                pen: true,
                ..SHAPES
            },
            K::Wireframe => KindSpec {
                label: || tr!("core.diagram_kind.wireframe"),
                ..SHAPES
            },
            K::OrgChart => KindSpec {
                label: || tr!("core.diagram_kind.org_chart"),
                new_line: NewLine::Orthogonal,
                tree_axis: TreeAxis::ByDirection,
                layout: Layout::Itself,
                ..SHAPES
            },
            K::Tree => KindSpec {
                label: || tr!("core.diagram_kind.tree"),
                new_line: NewLine::Plain,
                layout: Layout::Itself,
                connect: edit::connect_tree,
                ..SHAPES
            },
            K::MindMap => KindSpec {
                label: || tr!("core.diagram_kind.mind_map"),
                new_line: NewLine::Curved,
                tree_axis: TreeAxis::Sideways,
                layout: Layout::Itself,
                ..SHAPES
            },
            // Cables leave devices by their sides, keeping clear of the names drawn below them.
            K::Network => KindSpec {
                label: || tr!("core.diagram_kind.network"),
                new_line: NewLine::Plain,
                routing: Routing::AroundShapes,
                tree_axis: TreeAxis::Sideways,
                layout: Layout::OnRequest,
                ..SHAPES
            },
            K::C4 => KindSpec {
                label: || tr!("core.diagram_kind.c4"),
                layout: Layout::OnRequest,
                ..SHAPES
            },
            K::Dfd => KindSpec {
                label: || tr!("core.diagram_kind.dfd"),
                routing: Routing::AroundShapes,
                layout: Layout::OnRequest,
                ..SHAPES
            },
            K::EventStorming => KindSpec {
                label: || tr!("core.diagram_kind.event_storming"),
                ..SHAPES
            },
            K::Bpmn => KindSpec {
                label: || tr!("core.diagram_kind.bpmn"),
                connect: crate::bpmn::connect,
                layout: Layout::OnRequest,
                ..SHAPES
            },
            K::Class => KindSpec {
                family: Family::Uml,
                label: || tr!("core.diagram_kind.class"),
                relations: &[
                    Relation::Association,
                    Relation::DirectedAssociation,
                    Relation::Generalization,
                    Relation::Realization,
                    Relation::Dependency,
                    Relation::Aggregation,
                    Relation::Composition,
                ],
                routing: Routing::AroundShapes,
                ..SHAPES
            },
            K::UseCase => KindSpec {
                family: Family::Uml,
                label: || tr!("core.diagram_kind.use_case"),
                relations: &[
                    Relation::Association,
                    Relation::Generalization,
                    Relation::Include,
                    Relation::Extend,
                ],
                ..SHAPES
            },
            K::Sequence => KindSpec {
                family: Family::Uml,
                label: || tr!("core.diagram_kind.sequence"),
                relations: &[
                    Relation::SyncMessage,
                    Relation::AsyncMessage,
                    Relation::Reply,
                ],
                ..SHAPES
            },
            K::State => KindSpec {
                family: Family::Uml,
                label: || tr!("core.diagram_kind.state"),
                relations: &[Relation::Transition],
                routing: Routing::AroundShapes,
                ..SHAPES
            },
        }
    }

    /// Localized display name.
    pub fn label(self) -> &'static str {
        (self.spec().label)()
    }

    pub fn is_uml(self) -> bool {
        self.spec().family == Family::Uml
    }

    /// Whether this kind holds an entity-relationship or relational model, which can be checked, converted, edited
    /// as text and migrated.
    pub fn is_relational(self) -> bool {
        matches!(self, DiagramKind::Conceptual | DiagramKind::Logical)
    }

    /// Whether the model check has rules for this kind.
    pub fn is_checked(self) -> bool {
        self.is_relational()
            || matches!(
                self,
                DiagramKind::Flowchart | DiagramKind::Bpmn | DiagramKind::Dfd | DiagramKind::State
            )
    }

    /// The side panels that apply to this kind, in the order the panel rail lists them.
    pub fn side_panels(self) -> impl Iterator<Item = SidePanel> {
        SidePanel::ALL.into_iter().filter(move |panel| match panel {
            SidePanel::Sql => self.is_relational(),
            SidePanel::Check => self.is_checked(),
            _ => true,
        })
    }

    /// Whether this kind holds a data model (entities or tables) rather than shapes.
    pub fn is_data(self) -> bool {
        self.spec().family == Family::Data
    }

    /// The kinds drawn with the shape catalogue rather than the data-modeling tools, in menu order.
    pub fn shape_kinds() -> impl Iterator<Item = DiagramKind> {
        Self::ALL.into_iter().filter(|k| !k.is_data())
    }

    /// Name of the kind in brModelo 3 files, such as `tpConceitual`.
    pub fn brmodelo_name(self) -> &'static str {
        self.spec().brmodelo
    }

    /// Parses a brModelo 3 kind name, ignoring ASCII case. Names several kinds share read as the first of them
    /// in [`DiagramKind::ALL`]: `tpLogico` as logical, `tpLivre` as free-form.
    pub fn from_brmodelo(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|k| k.brmodelo_name().eq_ignore_ascii_case(text))
    }
}

/// A panel of the side area, named by what it shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidePanel {
    #[default]
    Inspector,
    Layers,
    Comments,
    Sql,
    Check,
    Text,
}

impl SidePanel {
    /// Every panel, in the order the rail lists them.
    pub const ALL: [SidePanel; 6] = [
        SidePanel::Inspector,
        SidePanel::Layers,
        SidePanel::Comments,
        SidePanel::Sql,
        SidePanel::Check,
        SidePanel::Text,
    ];

    /// The panels a paper offers, in rail order: its properties, comments and markup.
    pub const PAPER: [SidePanel; 2] = [SidePanel::Inspector, SidePanel::Comments];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sql_is_hidden_for_a_flowchart_and_check_is_not() {
        let panels: Vec<_> = DiagramKind::Flowchart.side_panels().collect();
        assert_eq!(
            panels,
            [
                SidePanel::Inspector,
                SidePanel::Layers,
                SidePanel::Comments,
                SidePanel::Check,
                SidePanel::Text
            ]
        );
    }

    #[test]
    fn check_is_shown_for_a_logical_model_and_the_rail_order_is_fixed() {
        let panels: Vec<_> = DiagramKind::Logical.side_panels().collect();
        assert_eq!(panels, SidePanel::ALL);
    }

    #[test]
    fn a_paper_offers_properties_and_comments_only() {
        assert_eq!(
            SidePanel::PAPER,
            [SidePanel::Inspector, SidePanel::Comments]
        );
    }

    #[test]
    fn every_kind_keeps_the_inspector_first() {
        for kind in DiagramKind::ALL {
            assert_eq!(
                kind.side_panels().next(),
                Some(SidePanel::Inspector),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn shared_brmodelo_names_read_as_the_kind_brmodelo_meant() {
        assert_eq!(
            DiagramKind::from_brmodelo("tplogico"),
            Some(DiagramKind::Logical)
        );
        assert_eq!(
            DiagramKind::from_brmodelo("tpLivre"),
            Some(DiagramKind::Free)
        );
    }

    #[test]
    fn every_kind_has_a_name() {
        for k in DiagramKind::ALL {
            assert!(!k.label().is_empty(), "{k:?}");
        }
    }
}
