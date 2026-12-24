//! Catalogue of the symbols for flowchart, activity, WBS, free-form and UML diagrams.
//!
//! [`SHAPES`] lists every [`ShapeDef`]. A shape element stores only its `id`; size,
//! drawing style and default text come from here. Each definition also remembers the
//! class name brModelo 3 used, so [`def`] and [`current_id`] accept both when reading brModelo 3 files.
//! UML shapes have no brModelo 3 counterpart and no brModelo class.

use crate::model::DiagramKind;

/// How a shape is drawn. Several shapes may share a glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Rect,
    Rounded,
    Stadium,
    Ellipse,
    Diamond,
    Triangle,
    Document,
    Documents,
    Note,
    Dot,
    Bullseye,
    Bar,
    Lane,
    /// An Excalidraw frame: a named area, its name above the top edge, that clips what it holds.
    Frame,
    /// Text only, with no outline.
    Bare,
    /// UML classifier box, split into compartments by [`crate::uml::compartments`].
    Class,
    /// UML stick figure, with its name below the figure.
    Actor,
    /// UML package: a folder with a tab on the top-left corner.
    Package,
    /// UML system boundary: a rectangle with its name at the top.
    Boundary,
    /// UML lifeline: a head box with a dashed line down the middle.
    Lifeline,
    /// UML combined fragment: a frame whose operator (`alt`, `loop`...) sits in a tag on the top-left corner.
    Fragment,
    /// Database cylinder: an upright drum with an elliptic top.
    Cylinder,
    /// Six-sided shape with pointed left and right ends.
    Hexagon,
    /// Four sides with the top edge shifted right of the bottom one: input and output in flowcharts.
    Parallelogram,
    /// Four sides with a shorter top edge than the bottom one: a manual operation in flowcharts.
    Trapezoid,
    /// Five-pointed star.
    Star,
    /// Cloud outline with rounded bumps.
    Cloud,
    /// UML component: a box with two small tabs straddling its left side.
    Component,
    /// A box drawn in depth, with its top and right faces showing.
    Cube,
    /// A horizontal line through the middle, with no outline or fill.
    Line,
    /// A rounded card with an icon above its label, for the parts of a system design.
    Tile(Icon),
    /// A bundled service icon, named by the element's [`crate::extra::ICON`], with its label below it.
    Service,
    /// A piece of a screen sketch, drawn by its own rules so it keeps its proportions at any size.
    Ui(Widget),
    /// An org chart card: a round avatar with the person's initials, then the name and, below it, the role.
    Person,
    /// A feature tree node: a rounded box with a status dot before its name.
    Feature,
    /// A network device drawn as a small picture of it, with its name and address below.
    Device(Device),
    /// A VLAN or subnet: a dashed frame holding devices, named at its top left with its address block.
    Zone,
    /// A C4 element: its name in bold, its type and technology in brackets and its description.
    C4(C4),
    /// A data flow diagram element, drawn in the notation its diagram uses.
    Dfd(Dfd),
    /// An Event Storming sticky note, in its kind's color.
    Sticky(Sticky),
    /// A BPMN 2.0 element; events, gateways and tasks take their variant from extras.
    Bpmn(Bpmn),
}

/// The elements of BPMN 2.0 process diagrams.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bpmn {
    /// Where a process starts: a thin circle.
    Start,
    /// Something that happens along the way: a double circle.
    Intermediate,
    /// Where a path of the process ends: a thick circle.
    End,
    /// A unit of work: a rounded box.
    Task,
    /// A task made of its own process, collapsed: a rounded box with a plus.
    Subprocess,
    /// Where the flow splits or joins: a diamond.
    Gateway,
    /// Information the process reads or writes: a page with a folded corner.
    DataObject,
    /// A participant holding its own process, named on a band at its left.
    Pool,
    /// A role or department inside a pool, named on a band at its left.
    Lane,
}

/// The sticky notes of Event Storming.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sticky {
    /// Something that happened in the domain, in the past tense.
    Event,
    /// An intention that makes something happen.
    Command,
    /// The person who issues a command.
    Actor,
    /// The thing that takes commands and decides which events follow.
    Aggregate,
    /// A rule reacting to an event with a command: whenever this, then that.
    Policy,
    /// The data someone looks at to decide.
    ReadModel,
    /// A system outside the domain.
    External,
    /// A question, problem or disagreement to come back to.
    Hotspot,
}

impl Sticky {
    /// Every sticky kind, in palette order.
    pub const ALL: [Sticky; 8] = [
        Sticky::Event,
        Sticky::Command,
        Sticky::Actor,
        Sticky::Aggregate,
        Sticky::Policy,
        Sticky::ReadModel,
        Sticky::External,
        Sticky::Hotspot,
    ];
}

/// The elements of data flow diagrams.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dfd {
    /// A person, organization or system outside the one described, that data comes from or goes to.
    Entity,
    /// A numbered process that transforms data, drawn as a rounded box under Gane and Sarson.
    Process,
    /// A process drawn as a circle, under Yourdon and DeMarco.
    Bubble,
    /// A numbered place where data rests.
    Store,
}

/// The elements of C4 diagrams.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum C4 {
    /// A user or role, drawn with a head above the box.
    Person,
    /// A software system being described.
    System,
    /// A software system outside the one being described, drawn greyed.
    External,
    /// An application or data store inside a system.
    Container,
    /// A container that stores data, drawn as a drum.
    Database,
    /// A part of a container.
    Component,
    /// The dashed frame of the system or container a diagram zooms into.
    Boundary,
}

/// The kinds of network device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    /// A flat drum with crossing arrows on top.
    Router,
    /// A flat box with a row of ports.
    Switch,
    /// A brick wall.
    Firewall,
    /// A tower with drive bays.
    Server,
    /// A cabinet of stacked units.
    Rack,
    /// A small box sending out radio waves.
    AccessPoint,
    /// A desktop screen on a stand.
    Workstation,
    /// A printer with a sheet coming out.
    Printer,
}

/// The pieces of wireframes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Widget {
    /// A desktop window with a title bar; its text is the title.
    Window,
    /// A browser window; its text is the address.
    Browser,
    /// A phone screen.
    Phone,
    /// A plain card or section grouping other pieces; its text is a heading.
    Panel,
    /// A push button; its text is the caption.
    Button,
    /// A one-line text field; its text is the value or placeholder.
    Input,
    /// A drop-down list, with a chevron at its right end.
    Select,
    /// A ticked check box followed by its label.
    Checkbox,
    /// A chosen radio button followed by its label.
    Radio,
    /// An on/off switch followed by its label.
    Toggle,
    /// A tab strip over a panel; the text names the tabs, separated by `|`, and the first one is open.
    Tabs,
    /// A grid; each text line is a row whose cells are separated by `|`, the first line being the header.
    Table,
    /// A picture placeholder: a box crossed corner to corner.
    Image,
    /// A small symbol, named by the element's [`crate::extra::UI_ICON`].
    Icon,
}

/// The symbols a wireframe icon can show, in picker order; the first is the default.
pub const UI_ICONS: [&str; 8] = [
    "search", "menu", "user", "home", "settings", "close", "plus", "heart",
];

/// The picture on a [`Glyph::Tile`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// A desktop screen: a web or desktop client.
    Monitor,
    /// A phone: a mobile app.
    Phone,
    /// A gate with traffic passing through: an API gateway.
    Gateway,
    /// One node fanning out to three: a load balancer.
    Balancer,
    /// A gear: a service or background worker.
    Gear,
    /// A lightning bolt: a cache.
    Bolt,
    /// A pipe split into slots: a message queue or stream.
    Queue,
    /// A bucket: object storage.
    Bucket,
    /// A globe: a CDN or DNS.
    Globe,
    /// A shield with a check: authentication.
    Shield,
}

/// Definition of one catalogue symbol.
#[derive(Clone, Copy, Debug)]
pub struct ShapeDef {
    // Persisted in saved files as `ElementKind::Shape::shape`; renaming one breaks round-trips.
    pub id: &'static str,
    /// Class name in brModelo 3 files, accepted when reading, or `None` for shapes brModelo 3 lacks.
    pub brmodelo_class: Option<&'static str>,
    /// Translation key of the name shown in palettes and the inspector.
    pub label_key: &'static str,
    pub glyph: Glyph,
    /// Default width and height in diagram units.
    pub size: (f32, f32),
    /// Translation key of the default text of a new element, or empty for none.
    pub text_key: &'static str,
    /// The only diagram kind whose palette offers this shape.
    pub kind: DiagramKind,
}

impl Glyph {
    /// The box of the caption a device or a service writes under its icon, for an icon filling `bounds`: wider than
    /// the icon on both sides.
    pub fn caption(self, bounds: crate::Rect) -> Option<crate::Rect> {
        let height = match self {
            Glyph::Device(_) => 30.0,
            Glyph::Service => 18.0,
            _ => return None,
        };
        Some(crate::Rect::new(
            bounds.x - 40.0,
            bounds.bottom() + 4.0,
            bounds.w + 80.0,
            height,
        ))
    }

    /// Whether the glyph's label is a bold title: the name of a lane, package, fragment, boundary or class.
    pub fn bold_label(self) -> bool {
        matches!(
            self,
            Glyph::Lane | Glyph::Package | Glyph::Fragment | Glyph::Boundary | Glyph::Class
        )
    }

    /// Whether the glyph frames other shapes: swimlanes, system boundaries, packages and combined fragments.
    ///
    /// Containers are painted behind lines and hit only where no other element is, so the shapes and links
    /// inside them stay visible and clickable.
    pub fn is_container(self) -> bool {
        matches!(
            self,
            Glyph::Lane
                | Glyph::Frame
                | Glyph::Boundary
                | Glyph::Package
                | Glyph::Fragment
                | Glyph::Ui(Widget::Window | Widget::Browser | Widget::Phone | Widget::Panel)
                | Glyph::Zone
                | Glyph::C4(C4::Boundary)
                | Glyph::Bpmn(Bpmn::Pool | Bpmn::Lane)
        )
    }
}

impl ShapeDef {
    /// Localized name in the active language.
    pub fn label(&self) -> &'static str {
        cardinal_i18n::get(self.label_key)
    }

    /// Localized default text for a new element, or `""` when the shape starts empty.
    pub fn text(&self) -> &'static str {
        match self.text_key {
            "" => "",
            key => cardinal_i18n::get(key),
        }
    }
}

const fn s(
    kind: DiagramKind,
    id: &'static str,
    brmodelo_class: &'static str,
    label_key: &'static str,
    glyph: Glyph,
    w: f32,
    h: f32,
    text_key: &'static str,
) -> ShapeDef {
    ShapeDef {
        id,
        brmodelo_class: if brmodelo_class.is_empty() {
            None
        } else {
            Some(brmodelo_class)
        },
        label_key,
        glyph,
        size: (w, h),
        text_key,
        kind,
    }
}

use DiagramKind::{
    Activity as A, Bpmn as B, Class as C, Dfd as D, EventStorming as G, Excalidraw as X,
    Flowchart as F, Free as L, MindMap as N, Network as K, OrgChart as O, Sequence as Q,
    State as T, SystemDesign as Y, Tree as R, UseCase as U, Wbs as E, Wireframe as W, C4 as V,
};
use Glyph::*;
use Icon::*;

/// Id of the shape that shows the element's [`crate::Element::picture`], with its label below it, in any diagram.
pub const IMAGE: &str = "image";

/// Every shape, grouped by diagram kind in palette order.
pub const SHAPES: &[ShapeDef] = &[
    s(
        F,
        "flow_terminator",
        "FluxIniFim",
        "shapes.label.flow_terminator",
        Stadium,
        80.0,
        30.0,
        "shapes.text.flow_terminator",
    ),
    s(
        F,
        "flow_process",
        "FluxProcesso",
        "shapes.label.flow_process",
        Rect,
        120.0,
        58.0,
        "shapes.text.flow_process",
    ),
    s(
        F,
        "flow_decision",
        "FluxDecisao",
        "shapes.label.flow_decision",
        Diamond,
        100.0,
        40.0,
        "shapes.text.flow_decision",
    ),
    s(
        F,
        "flow_document",
        "FluxDocumento",
        "shapes.label.flow_document",
        Document,
        120.0,
        58.0,
        "shapes.text.flow_document",
    ),
    s(
        F,
        "flow_documents",
        "FluxVDocumentos",
        "shapes.label.flow_documents",
        Documents,
        120.0,
        58.0,
        "shapes.text.flow_documents",
    ),
    s(
        F,
        "flow_note",
        "FluxNota",
        "shapes.label.flow_note",
        Note,
        120.0,
        80.0,
        "shapes.text.flow_note",
    ),
    s(
        F,
        "flow_connector",
        "FluxConector",
        "shapes.label.flow_connector",
        Ellipse,
        30.0,
        30.0,
        "shapes.text.flow_connector",
    ),
    s(
        F,
        "flow_parallelogram",
        "",
        "shapes.label.flow_parallelogram",
        Parallelogram,
        120.0,
        58.0,
        "",
    ),
    s(
        F,
        "flow_trapezoid",
        "",
        "shapes.label.flow_trapezoid",
        Trapezoid,
        120.0,
        58.0,
        "",
    ),
    s(
        F,
        "flow_star",
        "",
        "shapes.label.flow_star",
        Star,
        90.0,
        86.0,
        "",
    ),
    s(
        F,
        "flow_ellipse",
        "",
        "shapes.label.flow_ellipse",
        Ellipse,
        120.0,
        58.0,
        "",
    ),
    s(
        F,
        "flow_triangle",
        "",
        "shapes.label.flow_triangle",
        Triangle,
        90.0,
        78.0,
        "",
    ),
    s(
        A,
        "activity_initial",
        "InicioAtividade",
        "shapes.label.activity_initial",
        Dot,
        20.0,
        20.0,
        "",
    ),
    s(
        A,
        "activity_action",
        "EstadoAtividade",
        "shapes.label.activity_action",
        Rounded,
        120.0,
        58.0,
        "shapes.text.activity_action",
    ),
    s(
        A,
        "activity_decision",
        "DecisaoAtividade",
        "shapes.label.activity_decision",
        Diamond,
        100.0,
        40.0,
        "",
    ),
    s(
        A,
        "activity_fork_join",
        "ForkJoinAtividade",
        "shapes.label.activity_fork_join",
        Bar,
        60.0,
        10.0,
        "",
    ),
    s(
        A,
        "activity_final",
        "FimAtividade",
        "shapes.label.activity_final",
        Bullseye,
        20.0,
        20.0,
        "",
    ),
    s(
        A,
        "activity_lane",
        "RaiaAtividade",
        "shapes.label.activity_lane",
        Lane,
        600.0,
        580.0,
        "shapes.text.activity_lane",
    ),
    s(
        E,
        "wbs_package",
        "EapProcesso",
        "shapes.label.wbs_package",
        Rect,
        120.0,
        58.0,
        "shapes.text.wbs_package",
    ),
    s(
        E,
        "wbs_bar",
        "EapBarraLigacao",
        "shapes.label.wbs_bar",
        Bar,
        120.0,
        10.0,
        "",
    ),
    s(
        L,
        IMAGE,
        "",
        "shapes.label.image",
        Service,
        160.0,
        120.0,
        "",
    ),
    s(
        L,
        "free_rectangle",
        "LivreRetangulo",
        "shapes.label.free_rectangle",
        Rect,
        120.0,
        58.0,
        "",
    ),
    s(
        L,
        "free_rounded_rectangle",
        "LivreRetanguloArr",
        "shapes.label.free_rounded_rectangle",
        Rounded,
        120.0,
        58.0,
        "",
    ),
    s(
        L,
        "free_circle",
        "LivreCirculo",
        "shapes.label.free_circle",
        Ellipse,
        60.0,
        60.0,
        "",
    ),
    s(
        L,
        "free_diamond",
        "LivreLosango",
        "shapes.label.free_diamond",
        Diamond,
        100.0,
        40.0,
        "",
    ),
    s(
        L,
        "free_triangle",
        "LivreTriangulo",
        "shapes.label.free_triangle",
        Triangle,
        30.0,
        30.0,
        "",
    ),
    s(
        L,
        "free_document",
        "LivreDocumento",
        "shapes.label.free_document",
        Document,
        120.0,
        58.0,
        "",
    ),
    s(
        L,
        "free_documents",
        "LivreVariosDocumentos",
        "shapes.label.free_documents",
        Documents,
        120.0,
        58.0,
        "",
    ),
    s(
        L,
        "free_note",
        "LivreNota",
        "shapes.label.free_note",
        Note,
        120.0,
        80.0,
        "",
    ),
    s(
        L,
        "free_comment",
        "LivreComentario",
        "shapes.label.free_comment",
        Note,
        120.0,
        58.0,
        "",
    ),
    s(
        L,
        "free_text",
        "LivreSuperTexto",
        "shapes.label.free_text",
        Bare,
        120.0,
        20.0,
        "shapes.text.free_text",
    ),
    s(
        L,
        "free_cylinder",
        "",
        "shapes.label.free_cylinder",
        Cylinder,
        80.0,
        90.0,
        "",
    ),
    s(
        L,
        "free_hexagon",
        "",
        "shapes.label.free_hexagon",
        Hexagon,
        120.0,
        70.0,
        "",
    ),
    s(
        L,
        "free_cloud",
        "",
        "shapes.label.free_cloud",
        Cloud,
        140.0,
        90.0,
        "",
    ),
    s(
        L,
        "free_component",
        "",
        "shapes.label.free_component",
        Component,
        140.0,
        70.0,
        "",
    ),
    s(
        L,
        "free_cube",
        "",
        "shapes.label.free_cube",
        Cube,
        120.0,
        80.0,
        "",
    ),
    s(
        L,
        "free_line",
        "",
        "shapes.label.free_line",
        Line,
        160.0,
        10.0,
        "",
    ),
    s(
        L,
        "free_junction",
        "LivreJuncao",
        "shapes.label.free_junction",
        Dot,
        30.0,
        30.0,
        "",
    ),
    s(
        L,
        "free_container",
        "LivreDrawer",
        "shapes.label.free_container",
        Lane,
        250.0,
        150.0,
        "",
    ),
    s(
        C,
        "uml_class",
        "",
        "shapes.label.uml_class",
        Class,
        180.0,
        96.0,
        "shapes.text.uml_class",
    ),
    s(
        C,
        "uml_interface",
        "",
        "shapes.label.uml_interface",
        Class,
        180.0,
        72.0,
        "shapes.text.uml_interface",
    ),
    s(
        C,
        "uml_abstract_class",
        "",
        "shapes.label.uml_abstract_class",
        Class,
        180.0,
        112.0,
        "shapes.text.uml_abstract_class",
    ),
    s(
        C,
        "uml_enumeration",
        "",
        "shapes.label.uml_enumeration",
        Class,
        160.0,
        96.0,
        "shapes.text.uml_enumeration",
    ),
    s(
        C,
        "uml_package",
        "",
        "shapes.label.uml_package",
        Package,
        220.0,
        140.0,
        "shapes.text.uml_package",
    ),
    s(
        C,
        "uml_class_note",
        "",
        "shapes.label.uml_class_note",
        Note,
        150.0,
        60.0,
        "shapes.text.uml_note",
    ),
    s(
        U,
        "uml_actor",
        "",
        "shapes.label.uml_actor",
        Actor,
        36.0,
        72.0,
        "shapes.text.uml_actor",
    ),
    s(
        U,
        "uml_use_case",
        "",
        "shapes.label.uml_use_case",
        Ellipse,
        150.0,
        64.0,
        "shapes.text.uml_use_case",
    ),
    s(
        U,
        "uml_system",
        "",
        "shapes.label.uml_system",
        Boundary,
        320.0,
        380.0,
        "shapes.text.uml_system",
    ),
    s(
        U,
        "uml_use_case_note",
        "",
        "shapes.label.uml_use_case_note",
        Note,
        150.0,
        60.0,
        "shapes.text.uml_note",
    ),
    s(
        Q,
        "uml_lifeline",
        "",
        "shapes.label.uml_lifeline",
        Lifeline,
        120.0,
        320.0,
        "shapes.text.uml_lifeline",
    ),
    s(
        Q,
        "uml_activation",
        "",
        "shapes.label.uml_activation",
        Rect,
        14.0,
        80.0,
        "",
    ),
    s(
        Q,
        "uml_fragment",
        "",
        "shapes.label.uml_fragment",
        Fragment,
        320.0,
        180.0,
        "shapes.text.uml_fragment",
    ),
    s(
        Q,
        "uml_sequence_note",
        "",
        "shapes.label.uml_sequence_note",
        Note,
        150.0,
        60.0,
        "shapes.text.uml_note",
    ),
    s(
        T,
        "uml_initial_state",
        "",
        "shapes.label.uml_initial_state",
        Dot,
        20.0,
        20.0,
        "",
    ),
    s(
        T,
        "uml_state",
        "",
        "shapes.label.uml_state",
        Rounded,
        120.0,
        50.0,
        "shapes.text.uml_state",
    ),
    s(
        T,
        "uml_choice",
        "",
        "shapes.label.uml_choice",
        Diamond,
        36.0,
        36.0,
        "",
    ),
    s(
        T,
        "uml_fork_join",
        "",
        "shapes.label.uml_fork_join",
        Bar,
        80.0,
        8.0,
        "",
    ),
    s(
        T,
        "uml_final_state",
        "",
        "shapes.label.uml_final_state",
        Bullseye,
        22.0,
        22.0,
        "",
    ),
    s(
        T,
        "uml_state_note",
        "",
        "shapes.label.uml_state_note",
        Note,
        150.0,
        60.0,
        "shapes.text.uml_note",
    ),
    s(
        X,
        "sketch_rectangle",
        "",
        "shapes.label.sketch_rectangle",
        Rect,
        120.0,
        80.0,
        "",
    ),
    s(
        X,
        "sketch_diamond",
        "",
        "shapes.label.sketch_diamond",
        Diamond,
        120.0,
        80.0,
        "",
    ),
    s(
        X,
        "sketch_ellipse",
        "",
        "shapes.label.sketch_ellipse",
        Ellipse,
        120.0,
        80.0,
        "",
    ),
    s(
        X,
        "sketch_frame",
        "",
        "shapes.label.sketch_frame",
        Frame,
        360.0,
        240.0,
        "shapes.text.sketch_frame",
    ),
    s(
        Y,
        "sys_user",
        "",
        "shapes.label.sys_user",
        Actor,
        44.0,
        80.0,
        "shapes.text.sys_user",
    ),
    s(
        Y,
        "sys_client",
        "",
        "shapes.label.sys_client",
        Tile(Monitor),
        130.0,
        84.0,
        "shapes.text.sys_client",
    ),
    s(
        Y,
        "sys_mobile",
        "",
        "shapes.label.sys_mobile",
        Tile(Phone),
        130.0,
        84.0,
        "shapes.text.sys_mobile",
    ),
    s(
        Y,
        "sys_cdn",
        "",
        "shapes.label.sys_cdn",
        Tile(Globe),
        130.0,
        84.0,
        "shapes.text.sys_cdn",
    ),
    s(
        Y,
        "sys_load_balancer",
        "",
        "shapes.label.sys_load_balancer",
        Tile(Balancer),
        130.0,
        84.0,
        "shapes.text.sys_load_balancer",
    ),
    s(
        Y,
        "sys_gateway",
        "",
        "shapes.label.sys_gateway",
        Tile(Gateway),
        130.0,
        84.0,
        "shapes.text.sys_gateway",
    ),
    s(
        Y,
        "sys_auth",
        "",
        "shapes.label.sys_auth",
        Tile(Shield),
        130.0,
        84.0,
        "shapes.text.sys_auth",
    ),
    s(
        Y,
        "sys_service",
        "",
        "shapes.label.sys_service",
        Tile(Gear),
        130.0,
        84.0,
        "shapes.text.sys_service",
    ),
    s(
        Y,
        "sys_worker",
        "",
        "shapes.label.sys_worker",
        Cube,
        130.0,
        70.0,
        "shapes.text.sys_worker",
    ),
    s(
        Y,
        "sys_cache",
        "",
        "shapes.label.sys_cache",
        Tile(Bolt),
        130.0,
        84.0,
        "shapes.text.sys_cache",
    ),
    s(
        Y,
        "sys_queue",
        "",
        "shapes.label.sys_queue",
        Tile(Queue),
        130.0,
        84.0,
        "shapes.text.sys_queue",
    ),
    s(
        Y,
        "sys_database",
        "",
        "shapes.label.sys_database",
        Cylinder,
        100.0,
        96.0,
        "shapes.text.sys_database",
    ),
    s(
        Y,
        "sys_bucket",
        "",
        "shapes.label.sys_bucket",
        Tile(Bucket),
        130.0,
        84.0,
        "shapes.text.sys_bucket",
    ),
    s(
        Y,
        "sys_external",
        "",
        "shapes.label.sys_external",
        Cloud,
        150.0,
        90.0,
        "shapes.text.sys_external",
    ),
    s(
        Y,
        "sys_icon",
        "",
        "shapes.label.sys_icon",
        Service,
        64.0,
        64.0,
        "",
    ),
    s(
        Y,
        "sys_zone",
        "",
        "shapes.label.sys_zone",
        Boundary,
        360.0,
        240.0,
        "shapes.text.sys_zone",
    ),
    s(
        W,
        "ui_window",
        "",
        "shapes.label.ui_window",
        Ui(Widget::Window),
        360.0,
        260.0,
        "shapes.text.ui_window",
    ),
    s(
        W,
        "ui_browser",
        "",
        "shapes.label.ui_browser",
        Ui(Widget::Browser),
        420.0,
        300.0,
        "shapes.text.ui_browser",
    ),
    s(
        W,
        "ui_phone",
        "",
        "shapes.label.ui_phone",
        Ui(Widget::Phone),
        200.0,
        380.0,
        "",
    ),
    s(
        W,
        "ui_panel",
        "",
        "shapes.label.ui_panel",
        Ui(Widget::Panel),
        240.0,
        160.0,
        "shapes.text.ui_panel",
    ),
    s(
        W,
        "ui_button",
        "",
        "shapes.label.ui_button",
        Ui(Widget::Button),
        96.0,
        32.0,
        "shapes.text.ui_button",
    ),
    s(
        W,
        "ui_input",
        "",
        "shapes.label.ui_input",
        Ui(Widget::Input),
        200.0,
        32.0,
        "shapes.text.ui_input",
    ),
    s(
        W,
        "ui_select",
        "",
        "shapes.label.ui_select",
        Ui(Widget::Select),
        200.0,
        32.0,
        "shapes.text.ui_select",
    ),
    s(
        W,
        "ui_checkbox",
        "",
        "shapes.label.ui_checkbox",
        Ui(Widget::Checkbox),
        140.0,
        20.0,
        "shapes.text.ui_checkbox",
    ),
    s(
        W,
        "ui_radio",
        "",
        "shapes.label.ui_radio",
        Ui(Widget::Radio),
        140.0,
        20.0,
        "shapes.text.ui_radio",
    ),
    s(
        W,
        "ui_toggle",
        "",
        "shapes.label.ui_toggle",
        Ui(Widget::Toggle),
        160.0,
        20.0,
        "shapes.text.ui_toggle",
    ),
    s(
        W,
        "ui_tabs",
        "",
        "shapes.label.ui_tabs",
        Ui(Widget::Tabs),
        320.0,
        200.0,
        "shapes.text.ui_tabs",
    ),
    s(
        W,
        "ui_table",
        "",
        "shapes.label.ui_table",
        Ui(Widget::Table),
        320.0,
        120.0,
        "shapes.text.ui_table",
    ),
    s(
        W,
        "ui_image",
        "",
        "shapes.label.ui_image",
        Ui(Widget::Image),
        160.0,
        110.0,
        "",
    ),
    s(
        W,
        "ui_icon",
        "",
        "shapes.label.ui_icon",
        Ui(Widget::Icon),
        24.0,
        24.0,
        "",
    ),
    s(
        O,
        "org_person",
        "",
        "shapes.label.org_person",
        Person,
        180.0,
        56.0,
        "shapes.text.org_person",
    ),
    s(
        O,
        "org_unit",
        "",
        "shapes.label.org_unit",
        Rounded,
        160.0,
        44.0,
        "shapes.text.org_unit",
    ),
    s(
        R,
        "tree_question",
        "",
        "shapes.label.tree_question",
        Diamond,
        150.0,
        70.0,
        "shapes.text.tree_question",
    ),
    s(
        R,
        "tree_result",
        "",
        "shapes.label.tree_result",
        Rounded,
        130.0,
        44.0,
        "shapes.text.tree_result",
    ),
    s(
        R,
        "tree_feature",
        "",
        "shapes.label.tree_feature",
        Feature,
        160.0,
        40.0,
        "shapes.text.tree_feature",
    ),
    s(
        N,
        "mind_root",
        "",
        "shapes.label.mind_root",
        Ellipse,
        180.0,
        70.0,
        "shapes.text.mind_root",
    ),
    s(
        N,
        "mind_topic",
        "",
        "shapes.label.mind_topic",
        Rounded,
        130.0,
        36.0,
        "shapes.text.mind_topic",
    ),
    s(
        K,
        "net_router",
        "",
        "shapes.label.net_router",
        Device(Device::Router),
        64.0,
        40.0,
        "shapes.text.net_router",
    ),
    s(
        K,
        "net_switch",
        "",
        "shapes.label.net_switch",
        Device(Device::Switch),
        80.0,
        30.0,
        "shapes.text.net_switch",
    ),
    s(
        K,
        "net_firewall",
        "",
        "shapes.label.net_firewall",
        Device(Device::Firewall),
        60.0,
        44.0,
        "shapes.text.net_firewall",
    ),
    s(
        K,
        "net_server",
        "",
        "shapes.label.net_server",
        Device(Device::Server),
        40.0,
        56.0,
        "shapes.text.net_server",
    ),
    s(
        K,
        "net_rack",
        "",
        "shapes.label.net_rack",
        Device(Device::Rack),
        48.0,
        80.0,
        "shapes.text.net_rack",
    ),
    s(
        K,
        "net_ap",
        "",
        "shapes.label.net_ap",
        Device(Device::AccessPoint),
        56.0,
        44.0,
        "shapes.text.net_ap",
    ),
    s(
        K,
        "net_workstation",
        "",
        "shapes.label.net_workstation",
        Device(Device::Workstation),
        56.0,
        48.0,
        "shapes.text.net_workstation",
    ),
    s(
        K,
        "net_printer",
        "",
        "shapes.label.net_printer",
        Device(Device::Printer),
        56.0,
        48.0,
        "shapes.text.net_printer",
    ),
    s(
        K,
        "net_cloud",
        "",
        "shapes.label.net_cloud",
        Cloud,
        120.0,
        70.0,
        "shapes.text.net_cloud",
    ),
    s(
        K,
        "net_zone",
        "",
        "shapes.label.net_zone",
        Zone,
        320.0,
        180.0,
        "shapes.text.net_zone",
    ),
    s(
        V,
        "c4_person",
        "",
        "shapes.label.c4_person",
        C4(C4::Person),
        170.0,
        150.0,
        "shapes.text.c4_person",
    ),
    s(
        V,
        "c4_system",
        "",
        "shapes.label.c4_system",
        C4(C4::System),
        210.0,
        110.0,
        "shapes.text.c4_system",
    ),
    s(
        V,
        "c4_external",
        "",
        "shapes.label.c4_external",
        C4(C4::External),
        210.0,
        110.0,
        "shapes.text.c4_external",
    ),
    s(
        V,
        "c4_container",
        "",
        "shapes.label.c4_container",
        C4(C4::Container),
        210.0,
        110.0,
        "shapes.text.c4_container",
    ),
    s(
        V,
        "c4_database",
        "",
        "shapes.label.c4_database",
        C4(C4::Database),
        210.0,
        120.0,
        "shapes.text.c4_database",
    ),
    s(
        V,
        "c4_component",
        "",
        "shapes.label.c4_component",
        C4(C4::Component),
        190.0,
        100.0,
        "shapes.text.c4_component",
    ),
    s(
        V,
        "c4_boundary",
        "",
        "shapes.label.c4_boundary",
        C4(C4::Boundary),
        520.0,
        340.0,
        "shapes.text.c4_boundary",
    ),
    s(
        D,
        "dfd_entity",
        "",
        "shapes.label.dfd_entity",
        Dfd(Dfd::Entity),
        150.0,
        80.0,
        "shapes.text.dfd_entity",
    ),
    s(
        D,
        "dfd_process",
        "",
        "shapes.label.dfd_process",
        Dfd(Dfd::Process),
        150.0,
        110.0,
        "shapes.text.dfd_process",
    ),
    s(
        D,
        "dfd_store",
        "",
        "shapes.label.dfd_store",
        Dfd(Dfd::Store),
        190.0,
        50.0,
        "shapes.text.dfd_store",
    ),
    s(
        D,
        "dfd_bubble",
        "",
        "shapes.label.dfd_bubble",
        Dfd(Dfd::Bubble),
        120.0,
        120.0,
        "shapes.text.dfd_bubble",
    ),
    s(
        G,
        "es_event",
        "",
        "shapes.label.es_event",
        Sticky(Sticky::Event),
        120.0,
        120.0,
        "shapes.text.es_event",
    ),
    s(
        G,
        "es_command",
        "",
        "shapes.label.es_command",
        Sticky(Sticky::Command),
        120.0,
        120.0,
        "shapes.text.es_command",
    ),
    s(
        G,
        "es_actor",
        "",
        "shapes.label.es_actor",
        Sticky(Sticky::Actor),
        100.0,
        80.0,
        "shapes.text.es_actor",
    ),
    s(
        G,
        "es_aggregate",
        "",
        "shapes.label.es_aggregate",
        Sticky(Sticky::Aggregate),
        180.0,
        120.0,
        "shapes.text.es_aggregate",
    ),
    s(
        G,
        "es_policy",
        "",
        "shapes.label.es_policy",
        Sticky(Sticky::Policy),
        120.0,
        120.0,
        "shapes.text.es_policy",
    ),
    s(
        G,
        "es_read_model",
        "",
        "shapes.label.es_read_model",
        Sticky(Sticky::ReadModel),
        120.0,
        120.0,
        "shapes.text.es_read_model",
    ),
    s(
        G,
        "es_external",
        "",
        "shapes.label.es_external",
        Sticky(Sticky::External),
        180.0,
        110.0,
        "shapes.text.es_external",
    ),
    s(
        G,
        "es_hotspot",
        "",
        "shapes.label.es_hotspot",
        Sticky(Sticky::Hotspot),
        110.0,
        110.0,
        "shapes.text.es_hotspot",
    ),
    s(
        G,
        "es_context",
        "",
        "shapes.label.es_context",
        Lane,
        1200.0,
        230.0,
        "shapes.text.es_context",
    ),
    s(
        B,
        "bpmn_start",
        "",
        "shapes.label.bpmn_start",
        Bpmn(Bpmn::Start),
        36.0,
        36.0,
        "shapes.text.bpmn_start",
    ),
    s(
        B,
        "bpmn_task",
        "",
        "shapes.label.bpmn_task",
        Bpmn(Bpmn::Task),
        120.0,
        80.0,
        "shapes.text.bpmn_task",
    ),
    s(
        B,
        "bpmn_gateway",
        "",
        "shapes.label.bpmn_gateway",
        Bpmn(Bpmn::Gateway),
        50.0,
        50.0,
        "shapes.text.bpmn_gateway",
    ),
    s(
        B,
        "bpmn_intermediate",
        "",
        "shapes.label.bpmn_intermediate",
        Bpmn(Bpmn::Intermediate),
        36.0,
        36.0,
        "shapes.text.bpmn_intermediate",
    ),
    s(
        B,
        "bpmn_end",
        "",
        "shapes.label.bpmn_end",
        Bpmn(Bpmn::End),
        36.0,
        36.0,
        "shapes.text.bpmn_end",
    ),
    s(
        B,
        "bpmn_subprocess",
        "",
        "shapes.label.bpmn_subprocess",
        Bpmn(Bpmn::Subprocess),
        140.0,
        90.0,
        "shapes.text.bpmn_subprocess",
    ),
    s(
        B,
        "bpmn_data_object",
        "",
        "shapes.label.bpmn_data_object",
        Bpmn(Bpmn::DataObject),
        40.0,
        50.0,
        "shapes.text.bpmn_data_object",
    ),
    s(
        B,
        "bpmn_pool",
        "",
        "shapes.label.bpmn_pool",
        Bpmn(Bpmn::Pool),
        900.0,
        250.0,
        "shapes.text.bpmn_pool",
    ),
    s(
        B,
        "bpmn_lane",
        "",
        "shapes.label.bpmn_lane",
        Bpmn(Bpmn::Lane),
        870.0,
        125.0,
        "shapes.text.bpmn_lane",
    ),
];

/// Finds a shape by current id or brModelo 3 class name.
pub fn def(id: &str) -> Option<&'static ShapeDef> {
    SHAPES
        .iter()
        .find(|d| d.id == id || d.brmodelo_class == Some(id))
}

/// Normalizes a shape id: brModelo 3 class names map to the current id, unknown strings pass through.
///
/// # Examples
///
/// ```
/// use cardinal_core::shapes::current_id;
///
/// assert_eq!(current_id("FluxDecisao"), "flow_decision");
/// assert_eq!(current_id("flow_decision"), "flow_decision");
/// ```
pub fn current_id(id: &str) -> &str {
    def(id).map_or(id, |d| d.id)
}

/// The shapes a diagram kind offers, in palette order. The image shape is left out: it is added from a file.
pub fn for_kind(kind: DiagramKind) -> impl Iterator<Item = &'static ShapeDef> {
    SHAPES
        .iter()
        .filter(move |d| d.kind == kind && d.id != IMAGE)
}

/// Class name to write for this shape in a brModelo 3 file.
///
/// Shapes brModelo 3 lacks are written as the free-form shape with the same glyph, or as a free rectangle;
/// unknown ids pass through unchanged.
pub fn brmodelo_class(id: &str) -> &str {
    let Some(shape) = def(id) else { return id };
    shape.brmodelo_class.unwrap_or_else(|| {
        for_kind(DiagramKind::Free)
            .find(|f| f.glyph == shape.glyph)
            .and_then(|f| f.brmodelo_class)
            .unwrap_or("LivreRetangulo")
    })
}

/// Id of the bare service icon: a service drawn in its own colors, with no shape around it.
pub const ICON_SHAPE: &str = "sys_icon";

/// Whether the shape `id` can stand for a cloud service and show its icon: the system design shapes, but the zone.
pub fn takes_service(id: &str) -> bool {
    def(id).is_some_and(|d| d.kind == DiagramKind::SystemDesign && d.id != "sys_zone")
}

/// Whether `e` is an Excalidraw frame.
pub fn is_frame(element: &crate::Element) -> bool {
    element.glyph() == Some(Glyph::Frame)
}

/// Whether `e` is a shape whose glyph [is a container](Glyph::is_container).
pub fn is_container(element: &crate::Element) -> bool {
    element.glyph().is_some_and(Glyph::is_container)
}

/// Whether `e` holds the elements placed on it: marked as a container, or drawn as one.
pub fn holds_others(element: &crate::Element) -> bool {
    element.container || is_container(element)
}

/// Glyph of the shape with this id, defaulting to a plain rectangle for unknown ids.
pub fn glyph(id: &str) -> Glyph {
    def(id).map_or(Glyph::Rect, |d| d.glyph)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_every_brmodelo_kind_has_symbols() {
        let mut seen = std::collections::HashSet::new();
        assert!(SHAPES
            .iter()
            .all(|d| seen.insert(d.id) && d.brmodelo_class.is_none_or(|c| seen.insert(c))));
        for k in DiagramKind::shape_kinds() {
            assert!(for_kind(k).count() >= 2, "{k:?}");
        }
    }

    #[test]
    fn brmodelo_class_names_resolve_to_english_ids() {
        assert_eq!(current_id("FluxDecisao"), "flow_decision");
        assert_eq!(current_id("flow_decision"), "flow_decision");
        assert_eq!(current_id("Unknown"), "Unknown");
    }
}
