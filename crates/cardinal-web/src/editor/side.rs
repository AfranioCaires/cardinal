//! What the desktop editor shows around the canvas besides the rail: the format bar over the selection, the
//! inspector's sections, the canvas menu's commands, the minimap and the status bar's switches.

use cardinal_core::edit::{apply_style, same_kind, style_of};
use cardinal_core::extra::{style_preset, StylePreset};
use cardinal_core::layout::guides::Arrange;
use cardinal_core::refs::{is_project_link, LinkTarget};
use cardinal_core::{edit, extra, layout, Color, DiagramKind, ElementId, ElementKind, Flag, Rect};
use cardinal_core::{Element, TextAlign};
use cardinal_editor::drag::Drag;
use cardinal_editor::format::{self, Format, TextLook};
use cardinal_editor::library::{suggest_name, Item};
use cardinal_editor::links::{element_name, paper_targets, set_link};
use cardinal_editor::offer::{
    Offer, HIGHLIGHTS, INKS, LINE_WIDTHS, LOOKS, LOOK_FILLS, TEXT_COLORS,
};
use cardinal_editor::services;
use cardinal_editor::{clip, fields, selection};
use cardinal_i18n::{tr, tr_n};
use cardinal_scene::notation::Notation;
use cardinal_scene::Rgba;
use serde::Serialize;

use super::desk::Tone;
use super::Board;
use crate::palette;

/// The colours the format bar and the inspector offer, the same every time.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Palettes {
    fills: Vec<String>,
    inks: Vec<String>,
    text_colors: Vec<String>,
    highlights: Vec<String>,
    /// Fill, border and text of each ready-made look.
    looks: Vec<[String; 3]>,
    widths: Vec<f32>,
}

/// What every selected element takes from the format bar's style buttons.
#[derive(Serialize, Debug, Clone, Copy)]
pub struct Offered {
    fill: bool,
    border: bool,
    looks: bool,
    line: bool,
    corners: Option<bool>,
    /// The shape whose service the bar offers to pick.
    service: Option<ElementId>,
}

/// The look of the text the formatting controls would change.
#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    color: Option<String>,
    size: f32,
    /// Left, centre or right, when the text can be aligned.
    align: Option<usize>,
    wrap: bool,
    alignable: bool,
}

/// The format bar over the selection: where the selection is on the canvas and what the bar offers it.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Bar {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    offer: Offered,
    look: Option<Look>,
    /// The first element's fill, border and text colours as kept: `#rrggbb`, or nothing for the theme's.
    fill: Option<String>,
    border: Option<String>,
    /// The first line's width among [`LINE_WIDTHS`], whether it is dashed and whether it ends in an arrow.
    line_width: Option<usize>,
    dashed: bool,
    arrow: bool,
}

/// A map of the whole diagram: its extent, the shapes in it and the part in view, in diagram units.
#[derive(Serialize, Debug)]
pub struct Minimap {
    world: [f32; 4],
    shapes: Vec<[f32; 4]>,
    view: [f32; 4],
}

/// What the canvas menu offers for the selection.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Menu {
    selected: usize,
    /// Whether the selection or the element under the pointer is locked.
    locked: bool,
    any_locked: bool,
    turns: bool,
    style_copied: bool,
    quick: bool,
    /// `attribute` or `field` when the one selected element owns them.
    adds: Option<&'static str>,
    has_link: bool,
    /// The other diagrams and documents the one element can link to, each with its choice in the inspector's list.
    links: Vec<(String, usize)>,
    groups: bool,
}

/// One colour of the selection in the inspector.
#[derive(Serialize, Debug)]
pub struct Slot {
    /// `fill`, `border` or `textColor`, the name [`Board::set`] takes.
    name: &'static str,
    label: &'static str,
    /// `#rrggbb` as kept, or nothing for the theme's.
    value: Option<String>,
    /// What it is drawn with now.
    shown: String,
}

/// An element the selected one is linked to.
#[derive(Serialize, Debug)]
pub struct Linked {
    id: u32,
    label: String,
}

/// The inspector's sections that come after the phone sheet's.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Sections {
    look: Option<Look>,
    linked: Vec<Linked>,
    container: Option<bool>,
    /// What the element can link to; the first choice is no link.
    link_targets: Vec<String>,
    link_chosen: usize,
    /// The elements of the linked diagram; the first choice is the whole diagram.
    link_parts: Vec<String>,
    link_part: usize,
    colors: Vec<Slot>,
    /// The fields of the one selected table.
    fields: Option<Fields>,
    /// The service of the one selected shape, when it can stand for one.
    service: Option<Service>,
}

/// The cloud service a system design shape stands for, as the inspector shows it.
#[derive(Serialize, Debug)]
pub struct Service {
    /// The product's name, or the translated "none".
    name: String,
    /// It stands for a service and is drawn as the shape that plays its part: it can be unbound or shown bare.
    bound: bool,
    /// It is the bare icon of a service that has a shape of its own to go back to.
    card: bool,
}

/// The field list of the one selected table, and its picked field.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Fields {
    rows: Vec<FieldRow>,
    picked: Option<usize>,
    /// Whether the model is a document (NoSQL) one, whose fields take no keys or constraints.
    documents: bool,
    name: String,
    data_type: String,
    complement: String,
    dictionary: String,
    key: bool,
    unique: bool,
}

/// One row of the field list.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FieldRow {
    /// `PK`, `FK`, `PK FK`, `UQ` or nothing.
    tag: &'static str,
    name: String,
    data_type: String,
    depth: u8,
    key: bool,
}

/// What the rail offers past the tools: organizing, and the style presets with the one in use.
#[derive(Serialize, Debug)]
pub struct RailExtras {
    organize: bool,
    presets: Vec<(&'static str, &'static str)>,
    preset: &'static str,
}

/// The inspector when nothing is selected: the diagram's own properties.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DiagramProps {
    title: String,
    name: String,
    author: String,
    notations: Vec<&'static str>,
    notation: usize,
    /// Whether it is drawn hand-drawn; left out for whiteboards, which always are.
    sketch: Option<bool>,
    /// Whether a tree grows down rather than right, for the kinds that lay themselves out.
    tree_down: Option<bool>,
    /// Whether a mind map grows only to the right of its central topic, for mind maps.
    mind_right: Option<bool>,
    /// Whether the nodes keep where they were put by hand, for the kinds that lay themselves out.
    manual: Option<bool>,
    /// Whether a data flow diagram uses Yourdon's notation rather than Gane and Sarson's.
    yourdon: Option<bool>,
    /// The statement separator and the name prefix of a logical model's SQL.
    sql: Option<[String; 2]>,
    notes: String,
    content: Vec<(String, usize)>,
}

fn hex(color: Color) -> String {
    color.to_hex()
}

fn rgba_hex(color: Rgba) -> String {
    let channel = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
    format!(
        "#{:02X}{:02X}{:02X}",
        channel(color.r),
        channel(color.g),
        channel(color.b)
    )
}

/// The colours the format bar and the inspector offer.
pub fn palettes() -> Palettes {
    let all = |colors: &[Color]| colors.iter().copied().map(hex).collect();
    Palettes {
        fills: all(&LOOK_FILLS),
        inks: all(&INKS),
        text_colors: all(&TEXT_COLORS),
        highlights: all(&HIGHLIGHTS),
        looks: LOOKS
            .iter()
            .map(|(fill, border, text)| [hex(*fill), hex(*border), hex(*text)])
            .collect(),
        widths: LINE_WIDTHS.to_vec(),
    }
}

fn look_of(look: TextLook) -> Look {
    Look {
        bold: look.bold,
        italic: look.italic,
        underline: look.underline,
        strike: look.strike,
        color: look.color.map(hex),
        size: look.size,
        align: look
            .alignable
            .then(|| look.align.unwrap_or(TextAlign::Center) as usize),
        wrap: look.wrap,
        alignable: look.alignable,
    }
}

const ALIGNS: [TextAlign; 3] = [TextAlign::Left, TextAlign::Center, TextAlign::Right];

fn flag(name: &str) -> Option<Flag> {
    match name {
        "bold" => Some(Flag::Bold),
        "italic" => Some(Flag::Italic),
        "underline" => Some(Flag::Underline),
        "strike" => Some(Flag::Strike),
        _ => None,
    }
}

impl Board {
    fn text_look(&self) -> Option<Look> {
        let targets = format::targets(&self.doc.diagram, &self.doc.selection, None);
        format::look(&self.doc.diagram, &targets).map(look_of)
    }

    fn offer(&self) -> Option<Offer> {
        Offer::of_all(&self.doc.diagram, &self.doc.selection, |element, kind| {
            services::bindable_shape(element, kind).is_some()
        })
    }

    /// The format bar over the selection, or nothing when nothing is selected or a gesture or typing is under way.
    pub(super) fn bar(&self) -> Option<Bar> {
        if self.writing.is_some() || !matches!(self.desk.drag, Drag::None) {
            return None;
        }
        let offer = self.offer()?;
        let rect = layout::guides::drawn_extent(&self.doc.diagram, &self.doc.selection)?;
        let on = self.on_canvas_rect(rect);
        let first = self.first()?;
        let line = self
            .doc
            .selection
            .iter()
            .find_map(|id| self.doc.diagram.get(*id)?.line());
        Some(Bar {
            x: on.x,
            y: on.y,
            w: on.w,
            h: on.h,
            offer: Offered {
                fill: offer.fill,
                border: offer.border,
                looks: offer.looks,
                line: offer.line,
                corners: offer.corners,
                service: offer.service,
            },
            look: self.text_look(),
            fill: first.style.fill.map(hex),
            border: first.style.border.map(hex),
            line_width: line.and_then(|line| {
                LINE_WIDTHS
                    .iter()
                    .position(|w| (w - line.width).abs() < 0.01)
            }),
            dashed: line.is_some_and(|line| line.dashed),
            arrow: line.is_some_and(|line| line.line_end.arrow),
        })
    }

    /// The map of the diagram, or nothing when it is empty.
    pub(super) fn minimap(&self) -> Option<Minimap> {
        let extent = layout::extent(&self.doc.diagram)?;
        let zoom = self.doc.zoom;
        let view = Rect::new(
            -self.doc.ox / zoom,
            -self.doc.oy / zoom,
            self.size.0 / zoom,
            self.size.1 / zoom,
        );
        let world = extent.union(&view);
        let rect = |r: Rect| [r.x, r.y, r.w, r.h];
        Some(Minimap {
            world: rect(world),
            shapes: self
                .doc
                .diagram
                .elements
                .iter()
                .filter(|e| {
                    !matches!(
                        e.kind,
                        ElementKind::Line(_)
                            | ElementKind::Attribute(_)
                            | ElementKind::Cardinality(_)
                    )
                })
                .map(|e| rect(layout::drawn_bounds(e)))
                .collect(),
            view: rect(view),
        })
    }

    /// Says the minimap is hidden, as the desktop does when its menu hides it.
    pub fn minimap_hidden(&mut self) {
        self.say(tr!("canvas.minimap_hidden"), super::desk::Tone::Info);
    }

    /// Moves the view so diagram point (`x`, `y`) is in its middle, as a click on the minimap does.
    pub fn center_on(&mut self, x: f32, y: f32) {
        let zoom = self.doc.zoom;
        self.doc.ox = self.size.0 / 2.0 - x * zoom;
        self.doc.oy = self.size.1 / 2.0 - y * zoom;
    }

    /// Adds what tool `tool` makes at canvas point (`x`, `y`), as a click with it there does.
    pub fn insert_at(&mut self, tool: &str, x: f32, y: f32) -> bool {
        if !self.set_tool(tool) {
            return false;
        }
        let keys = super::Keys::default();
        self.press(x, y, 0, keys, 1);
        self.let_go(x, y, keys);
        true
    }

    /// Whether moving snaps to the grid and the other shapes.
    pub fn snaps(&self) -> bool {
        !self.desk.snap_off
    }

    pub fn toggle_snap(&mut self) {
        self.desk.snap_off = !self.desk.snap_off;
    }

    /// What the canvas menu offers for the selection.
    pub fn menu(&self) -> Menu {
        let doc = &self.doc;
        let picked: Vec<&Element> = doc
            .selection
            .iter()
            .filter_map(|id| doc.diagram.get(*id))
            .collect();
        let one = match picked.as_slice() {
            [one] => Some(*one),
            _ => None,
        };
        let adds = one.and_then(|element| match element.kind {
            ElementKind::Table(_) => Some("field"),
            _ if element.kind.takes_attributes() => Some("attribute"),
            _ => None,
        });
        Menu {
            selected: picked.len(),
            locked: !picked.is_empty() && picked.iter().all(|e| e.locked),
            any_locked: doc.diagram.elements.iter().any(|e| e.locked),
            turns: picked.iter().any(|e| layout::turns(e)),
            style_copied: self.style_clip.is_some(),
            quick: self.offer().is_some_and(|offer| offer.any()),
            adds,
            has_link: one.is_some_and(|e| !e.link.trim().is_empty()),
            links: self
                .link_targets()
                .into_iter()
                .enumerate()
                .filter(|(_, (_, target))| !matches!(target, LinkTarget::Model(model) if *model == doc.active_model))
                .map(|(i, (label, _))| (label, i + 1))
                .collect(),
            groups: picked
                .iter()
                .any(|e| matches!(e.kind, ElementKind::Group) || e.parent.is_some()),
        }
    }

    /// The diagrams, documents and headings of the project an element can link to.
    fn link_targets(&self) -> Vec<(String, LinkTarget)> {
        self.doc
            .models()
            .into_iter()
            .map(|(model, kind, name)| {
                (
                    format!("{} · {name}", kind.label()),
                    LinkTarget::Model(model),
                )
            })
            .chain(paper_targets(&self.doc))
            .collect()
    }

    /// The inspector's sections for the selection past the phone sheet's, or nothing when nothing is selected.
    pub fn sections(&self, dark: bool) -> Option<Sections> {
        let element = self.first()?;
        let one = self.doc.selection.len() == 1;
        let line = element.line().is_some();
        let palette = palette(dark);
        let slot =
            |name: &'static str, label: &'static str, value: Option<Color>, drawn: Rgba| Slot {
                name,
                label,
                value: value
                    .filter(|c| *c != cardinal_editor::props::NO_FILL)
                    .map(hex),
                shown: value.map_or_else(|| rgba_hex(drawn), hex),
            };
        let mut slots = Vec::new();
        if !line {
            slots.push(slot(
                "fill",
                tr!("inspector.color_fill"),
                element.style.fill,
                palette.shape_fill,
            ));
        }
        slots.push(slot(
            "border",
            if line {
                tr!("inspector.color_line")
            } else {
                tr!("inspector.color_border")
            },
            element.style.border,
            if line { palette.edge } else { palette.ink },
        ));
        slots.push(slot(
            "textColor",
            tr!("inspector.color_text"),
            element.style.text_color,
            palette.ink,
        ));
        let mut sections = Sections {
            look: self.text_look(),
            linked: Vec::new(),
            container: None,
            link_targets: Vec::new(),
            link_chosen: 0,
            link_parts: Vec::new(),
            link_part: 0,
            colors: slots,
            fields: self.fields(),
            service: None,
        };
        if !one {
            return Some(sections);
        }
        sections.service = service_of(element, self.doc.diagram.kind);
        sections.linked = selection::linked_to(&self.doc.diagram, element.id)
            .into_iter()
            .map(|(id, label)| Linked { id: id.0, label })
            .collect();
        sections.container = selection::container(&self.doc.diagram, element.id);
        let targets = self.link_targets();
        let current = self.doc.refs().resolve(&element.link);
        let shown = match &current {
            Some(LinkTarget::Element(model, _)) => Some(LinkTarget::Model(model.clone())),
            other => other.clone(),
        };
        sections.link_chosen = shown
            .and_then(|shown| targets.iter().position(|(_, t)| *t == shown))
            .map_or(0, |i| i + 1);
        sections.link_targets = std::iter::once(tr!("inspector.link_none").to_string())
            .chain(targets.into_iter().map(|(label, _)| label))
            .collect();
        let (model, part) = match current {
            Some(LinkTarget::Model(model)) => (model, None),
            Some(LinkTarget::Element(model, part)) => (model, Some(part)),
            _ => return Some(sections),
        };
        let parts = self.link_parts(&model, element.id);
        if parts.is_empty() {
            return Some(sections);
        }
        sections.link_part = part
            .and_then(|part| parts.iter().position(|(e, _)| *e == part))
            .map_or(0, |i| i + 1);
        sections.link_parts = std::iter::once(tr!("inspector.link_whole").to_string())
            .chain(parts.into_iter().map(|(_, label)| label))
            .collect();
        Some(sections)
    }

    fn fields(&self) -> Option<Fields> {
        let (_, table) = fields::table(&self.doc)?;
        let picked = fields::picked(&self.doc);
        let chosen = picked
            .and_then(|i| table.fields.get(i))
            .cloned()
            .unwrap_or_default();
        Some(Fields {
            rows: table
                .fields
                .iter()
                .map(|field| FieldRow {
                    tag: cardinal_scene::scene::key_tag(field),
                    name: field.name.clone(),
                    data_type: field.data_type.clone(),
                    depth: field.depth,
                    key: field.primary_key,
                })
                .collect(),
            picked,
            documents: fields::documents(&self.doc),
            key: chosen.primary_key,
            unique: chosen.unique,
            name: chosen.name,
            data_type: chosen.data_type,
            complement: chosen.complement,
            dictionary: chosen.dictionary,
        })
    }

    /// Runs field operation `op` on the one selected table: `addKey`, `add`, `pick` (index `value`), `up`, `down`,
    /// `delete`, `key` and `unique` (`value` `on` or `off`), or writes `value` as part `op` (`name`, `type`,
    /// `complement`, `dictionary`) of the picked field. Returns whether it did anything.
    pub fn edit_field(&mut self, op: &str, value: &str) -> bool {
        let on = value == "on";
        match op {
            "addKey" => fields::add(&mut self.doc, true).is_some(),
            "add" => fields::add(&mut self.doc, false).is_some(),
            "pick" => value.parse().is_ok_and(|i| fields::pick(&mut self.doc, i)),
            "up" => fields::shift(&mut self.doc, true),
            "down" => fields::shift(&mut self.doc, false),
            "delete" => fields::remove(&mut self.doc),
            "key" => fields::set_key(&mut self.doc, on),
            "unique" => fields::set_unique(&mut self.doc, on),
            part => fields::Part::ALL
                .into_iter()
                .find(|p| p.name() == part)
                .is_some_and(|part| fields::write(&mut self.doc, part, value)),
        }
    }

    /// The named elements of model `model` a link can point at, leaving out `own`.
    fn link_parts(
        &self,
        model: &cardinal_core::project::ModelId,
        own: ElementId,
    ) -> Vec<(ElementId, String)> {
        let Some(diagram) = self.doc.model_diagram(model) else {
            return Vec::new();
        };
        diagram
            .elements
            .iter()
            .filter(|e| !e.kind.is_line() && !e.text.trim().is_empty())
            .filter(|e| !(*model == self.doc.active_model && e.id == own))
            .map(|e| (e.id, element_name(e)))
            .collect()
    }

    /// The rail's Diagram and Add groups for this diagram.
    pub fn rail_extras(&self) -> RailExtras {
        let kind = self.doc.diagram.kind;
        let current = style_preset(&self.doc.diagram.extra);
        RailExtras {
            organize: kind.spec().layout != cardinal_core::kinds::Layout::ByHand,
            presets: StylePreset::ALL
                .into_iter()
                .map(|p| (p.id(), format::preset_label(p)))
                .collect(),
            preset: current.id(),
        }
    }

    /// The diagram's own properties, for the inspector when nothing is selected.
    pub fn diagram_props(&self) -> DiagramProps {
        let diagram = &self.doc.diagram;
        let options = Notation::for_kind(diagram.kind);
        let current = Notation::of(diagram);
        let mind = diagram.kind == DiagramKind::MindMap;
        let arranges = diagram.kind.spec().layout == cardinal_core::kinds::Layout::Itself;
        let itself = arranges && !mind;
        DiagramProps {
            title: tr!(
                "inspector.diagram_title",
                kind = diagram.kind.label().to_lowercase()
            ),
            name: diagram.name.clone(),
            author: diagram.author.clone(),
            notations: if options.len() > 1 {
                options.iter().map(|n| n.label()).collect()
            } else {
                Vec::new()
            },
            notation: options.iter().position(|n| *n == current).unwrap_or(0),
            sketch: (!diagram.kind.spec().whiteboard)
                .then(|| extra::sketch_level(&diagram.extra).is_some()),
            tree_down: itself.then(|| extra::tree_down(&diagram.extra)),
            mind_right: mind.then(|| extra::mind_right(&diagram.extra)),
            manual: arranges.then(|| !cardinal_layout::arranges_itself(diagram)),
            yourdon: (diagram.kind == DiagramKind::Dfd)
                .then(|| cardinal_core::dfd::yourdon(diagram)),
            sql: (diagram.kind == DiagramKind::Logical).then(|| {
                [
                    extra::statement_separator(&diagram.extra).to_string(),
                    extra::schema_prefix(&diagram.extra).to_string(),
                ]
            }),
            notes: diagram.notes.clone(),
            content: selection::count_summary(diagram),
        }
    }

    /// Sets one of the properties the desktop inspector, the format bar and the diagram's panel add to the phone
    /// sheet's. Returns whether it changed anything, or `None` when `name` is none of them.
    pub(super) fn set_desk(&mut self, name: &str, value: &str) -> Option<bool> {
        let on = value == "true";
        let index = value.parse::<usize>().ok();
        let color = || match value {
            "none" | "default" => Some(None),
            hex => Color::from_hex(hex).map(Some),
        };
        let changed = match name {
            "bold" | "italic" | "underline" | "strike" => {
                let flag = flag(name)?;
                self.format_with(Format::Toggle(flag))
            }
            "formatColor" => color().is_some_and(|c| self.format_with(Format::Color(c))),
            "highlight" => color().is_some_and(|c| self.format_with(Format::Highlight(c))),
            "clear" => self.format_with(Format::Clear),
            "formatSize" => self.format_with(Format::Size(value == "up")),
            "formatAlign" => index
                .and_then(|i| ALIGNS.get(i).copied())
                .is_some_and(|align| self.format_with(Format::Align(align))),
            "wrap" => self.format_with(Format::Wrap(on)),
            "container" => {
                let ids = self.doc.selection.clone();
                self.doc.edit(tr!("workspace.edit.container"), |diagram| {
                    selection::set_container(diagram, &ids, on)
                });
                !ids.is_empty()
            }
            "look" => {
                let look = index.and_then(|i| LOOKS.get(i).copied());
                self.restyle(tr!("inspector.edit.colors"), |e| {
                    e.style.fill = look.map(|l| l.0);
                    e.style.border = look.map(|l| l.1);
                    e.style.text_color = look.map(|l| l.2);
                })
            }
            "corners" => self.restyle(tr!("inspector.edit.look"), |e| {
                e.style.corner_radius = None;
                extra::set_rounded(&mut e.extra, on);
            }),
            "lineWidth" => index
                .and_then(|i| LINE_WIDTHS.get(i).copied())
                .is_some_and(|width| self.edit_lines(|line| line.width = width)),
            "dashed" => self.edit_lines(|line| line.dashed = on),
            "arrow" => self.edit_lines(|line| line.line_end.arrow = on),
            "linkTarget" => self.link_to(index.unwrap_or(0)),
            "linkPart" => self.link_to_part(index.unwrap_or(0)),
            "diagramName" => self.rewrite_diagram("name", value, |d| &mut d.name),
            "author" => self.rewrite_diagram("author", value, |d| &mut d.author),
            "diagramNotes" => self.rewrite_diagram("notes", value, |d| &mut d.notes),
            "notation" => {
                let options = Notation::for_kind(self.doc.diagram.kind);
                let Some(notation) = index.and_then(|i| options.get(i).copied()) else {
                    return Some(false);
                };
                self.doc
                    .edit(tr!("inspector.edit.notation"), |d| notation.set(d));
                true
            }
            "sketch" => {
                let level = on.then_some(1);
                if extra::sketch_level(&self.doc.diagram.extra).is_some() == on {
                    return Some(false);
                }
                self.doc.edit(tr!("inspector.edit.stroke_style"), |d| {
                    extra::set_sketch_level(&mut d.extra, level)
                });
                true
            }
            "treeDown" => {
                self.doc.edit(tr!("inspector.tree_direction"), |d| {
                    extra::set_tree_down(&mut d.extra, on);
                    extra::set_manual_layout(&mut d.extra, false);
                    cardinal_layout::keep_arranged(d);
                });
                true
            }
            "mindRight" => {
                self.doc.edit(tr!("inspector.mind_layout"), |d| {
                    extra::set_mind_right(&mut d.extra, on);
                    extra::set_manual_layout(&mut d.extra, false);
                    cardinal_layout::keep_arranged(d);
                });
                true
            }
            "manualLayout" => {
                self.doc.edit(tr!("inspector.layout_mode"), |d| {
                    extra::set_manual_layout(&mut d.extra, on);
                    if !on {
                        cardinal_layout::keep_arranged(d);
                    }
                });
                true
            }
            "yourdon" => {
                self.doc.edit(tr!("inspector.edit.notation"), |d| {
                    cardinal_core::dfd::set_notation(d, on)
                });
                true
            }
            "sqlSeparator" => {
                let text = value.to_string();
                self.doc.edit_coalesced(
                    "desk-sql-separator",
                    tr!("inspector.edit.sql_separator"),
                    |d| extra::set_statement_separator(&mut d.extra, text),
                );
                true
            }
            "sqlPrefix" => {
                let text = value.to_string();
                self.doc
                    .edit_coalesced("desk-sql-prefix", tr!("inspector.edit.sql_prefix"), |d| {
                        extra::set_schema_prefix(&mut d.extra, text)
                    });
                true
            }
            _ => return None,
        };
        Some(changed)
    }

    fn format_with(&mut self, change: Format) -> bool {
        let targets = format::targets(&self.doc.diagram, &self.doc.selection, None);
        if targets.is_empty() {
            return false;
        }
        self.doc.edit(tr!("workspace.edit.format"), |diagram| {
            format::apply(diagram, &targets, change)
        });
        true
    }

    fn edit_lines(&mut self, change: impl Fn(&mut cardinal_core::Line)) -> bool {
        self.restyle(tr!("inspector.edit.colors"), |e| {
            if let Some(line) = e.line_mut() {
                change(line);
            }
        })
    }

    fn rewrite_diagram(
        &mut self,
        field: &str,
        value: &str,
        place: impl Fn(&mut cardinal_core::Diagram) -> &mut String,
    ) -> bool {
        if place(&mut self.doc.diagram) == value {
            return false;
        }
        let label = match field {
            "name" => tr!("inspector.edit.rename_diagram"),
            "author" => tr!("inspector.edit.author"),
            _ => tr!("inspector.edit.edit_property"),
        };
        self.doc
            .edit_coalesced(&format!("desk-diagram-{field}"), label, |diagram| {
                *place(diagram) = value.to_string();
            });
        true
    }

    /// Links the one selected element to choice `index` of the inspector's list, the first being no link.
    fn link_to(&mut self, index: usize) -> bool {
        let [id] = self.doc.selection.as_slice() else {
            return false;
        };
        let id = *id;
        let target = index
            .checked_sub(1)
            .and_then(|i| self.link_targets().into_iter().nth(i))
            .map(|(_, target)| target);
        set_link(&mut self.doc, id, target, tr!("inspector.link"));
        true
    }

    /// Points the link of the one selected element at element choice `index` of the diagram it links to, the first
    /// being the whole diagram.
    fn link_to_part(&mut self, index: usize) -> bool {
        let Some(element) = self.first() else {
            return false;
        };
        let id = element.id;
        let Some(LinkTarget::Model(model) | LinkTarget::Element(model, _)) =
            self.doc.refs().resolve(&element.link)
        else {
            return false;
        };
        let target = match index
            .checked_sub(1)
            .and_then(|i| self.link_parts(&model, id).into_iter().nth(i))
        {
            Some((part, _)) => LinkTarget::Element(model, part),
            None => LinkTarget::Model(model),
        };
        set_link(&mut self.doc, id, Some(target), tr!("inspector.link"));
        true
    }

    /// Runs command `name` of the canvas menu or the inspector with `arg`. Returns the text it puts on the clipboard,
    /// or what the page should open, when it has one.
    pub fn command(&mut self, name: &str, arg: &str) -> Option<String> {
        match name {
            "rotateRight" => self.rotate(Some(90.0)),
            "rotateLeft" => self.rotate(Some(-90.0)),
            "rotateHalf" => self.rotate(Some(180.0)),
            "straighten" => self.rotate(None),
            "copyStyle" => self.copy_style(),
            "pasteStyle" => {
                let ids = self.doc.selection.clone();
                self.paste_style(ids, tr!("workspace.edit.paste_style"));
            }
            "applyStyleKind" => {
                let Some(style) = self.style_clip.clone() else {
                    self.say(tr!("workspace.style_empty"), Tone::Info);
                    return None;
                };
                let ids = same_kind(&self.doc.diagram, &style);
                if ids.is_empty() {
                    self.say(tr!("workspace.style_no_match"), Tone::Info);
                    return None;
                }
                self.paste_style(ids, tr!("workspace.edit.apply_style_kind"));
            }
            "lock" => self.lock_selection(true),
            "unlock" => self.lock_selection(false),
            "unlockAll" => {
                let ids: Vec<ElementId> = self
                    .doc
                    .diagram
                    .elements
                    .iter()
                    .filter(|e| e.locked)
                    .map(|e| e.id)
                    .collect();
                self.doc.edit(tr!("workspace.edit.unlock"), |diagram| {
                    edit::set_locked(diagram, &ids, false)
                });
                self.say(tr_n!("workspace.unlocked_n", ids.len()), Tone::Info);
            }
            "group" => self.group(),
            "ungroup" => self.ungroup(),
            "organize" => self.organize(),
            "serviceUnbind" => {
                let id = self.first()?.id;
                self.doc.edit(tr!("side.edit.unbind_service"), |diagram| {
                    services::unbind(diagram, id);
                });
            }
            "serviceAs" => {
                let id = self.first()?.id;
                self.doc.edit(tr!("side.edit.service_look"), |diagram| {
                    services::show_as(diagram, id, arg == "card");
                });
            }
            "preset" => {
                let preset = StylePreset::ALL.into_iter().find(|p| p.id() == arg)?;
                format::set_preset(&mut self.doc, preset);
            }
            "arrange" => {
                let how = Arrange::ALL
                    .into_iter()
                    .find(|how| arrange_name(*how) == arg)?;
                if let Err(needed) = selection::arrange(&mut self.doc, how) {
                    self.say(tr!("workspace.select_n_shapes", n = needed), Tone::Info);
                }
            }
            "newView" => match selection::add_view(&mut self.doc) {
                Some(name) => {
                    self.prims = None;
                    self.fit();
                    self.say(tr!("shell.view_created", name = name), Tone::Ok);
                }
                None => self.say(tr!("shell.view_select_first"), Tone::Info),
            },
            "copyDrawio" => {
                let (xml, count) = clip::drawio(&self.doc.diagram, &self.doc.selection);
                self.say(tr_n!("workspace.copied_drawio_n", count), Tone::Info);
                return Some(xml);
            }
            "copyExcalidraw" => {
                let (scene, count) = clip::excalidraw(&self.doc.diagram, &self.doc.selection);
                self.say(tr_n!("workspace.copied_excalidraw_n", count), Tone::Info);
                return Some(scene);
            }
            "svg" => return Some(self.svg(&self.doc.selection.clone())),
            "svgAll" => return Some(self.svg(&[])),
            "libraryItem" => return self.library_item(arg.parse().unwrap_or(1)),
            "connect" => self.connect_from_selection(),
            "openLink" => return self.follow_link(),
            "removeLink" => {
                if let [id] = self.doc.selection.as_slice() {
                    let id = *id;
                    set_link(&mut self.doc, id, None, tr!("inspector.link"));
                }
            }
            "select" => {
                if let Some(id) = arg
                    .parse::<u32>()
                    .ok()
                    .map(ElementId)
                    .filter(|id| self.doc.diagram.get(*id).is_some())
                {
                    self.doc.select(vec![id]);
                    self.reveal_selection();
                }
            }
            _ => {}
        }
        None
    }

    fn rotate(&mut self, degrees: Option<f32>) {
        let ids = selection::turnable(&self.doc.diagram, &self.doc.selection);
        if ids.is_empty() {
            self.say(tr!("workspace.rotate_none"), Tone::Info);
            return;
        }
        self.doc.edit(tr!("canvas.edit.rotate"), |diagram| {
            selection::rotate(diagram, &ids, degrees)
        });
    }

    fn copy_style(&mut self) {
        let style = self.first().map(style_of);
        match style {
            Some(style) => {
                self.style_clip = Some(style);
                self.say(tr!("workspace.style_copied"), Tone::Info);
            }
            None => self.say(tr!("workspace.style_nothing"), Tone::Info),
        }
    }

    fn paste_style(&mut self, ids: Vec<ElementId>, label: &str) {
        let Some(style) = self.style_clip.clone() else {
            self.say(tr!("workspace.style_empty"), Tone::Info);
            return;
        };
        if ids.is_empty() {
            return;
        }
        self.doc.edit(label, |diagram| {
            for id in &ids {
                if let Some(element) = diagram.get_mut(*id) {
                    apply_style(element, &style);
                }
            }
        });
        self.say(tr_n!("workspace.style_pasted_n", ids.len()), Tone::Info);
    }

    /// Locks the selection in place and lets go of it, or unlocks it and keeps it selected.
    fn lock_selection(&mut self, on: bool) {
        let ids = self.doc.selection.clone();
        if ids.is_empty() {
            return;
        }
        let label = if on {
            tr!("workspace.edit.lock")
        } else {
            tr!("workspace.edit.unlock")
        };
        self.doc
            .edit(label, |diagram| edit::set_locked(diagram, &ids, on));
        if on {
            self.doc.select(Vec::new());
            self.say(tr_n!("workspace.locked_n", ids.len()), Tone::Info);
        } else {
            self.say(tr_n!("workspace.unlocked_n", ids.len()), Tone::Info);
        }
    }

    fn group(&mut self) {
        let ids = self.doc.selection.clone();
        if ids.len() < 2 {
            return;
        }
        let mut made = None;
        self.doc
            .edit(tr!("workspace.edit.group"), |d| made = d.group(&ids));
        if let Some(group) = made {
            self.doc.select(vec![group]);
        }
    }

    fn ungroup(&mut self) {
        let ids = self.doc.selection.clone();
        let mut freed = Vec::new();
        self.doc
            .edit(tr!("workspace.edit.ungroup"), |d| freed = d.ungroup(&ids));
        let diagram = &self.doc.diagram;
        let kept = ids.into_iter().filter(|id| diagram.get(*id).is_some());
        let picked: Vec<ElementId> = freed.into_iter().chain(kept).collect();
        self.doc.select(picked);
    }

    fn organize(&mut self) {
        let ids = self.doc.selection.clone();
        if selection::top_boxes(&self.doc.diagram, &ids) >= 2 {
            self.doc
                .edit(tr!("workspace.edit.arrange_selection"), |diagram| {
                    selection::organize_part(diagram, &ids)
                });
            self.say(tr!("workspace.arranged_selection"), Tone::Ok);
            return;
        }
        self.doc
            .edit(tr!("workspace.edit.arrange"), selection::organize_all);
        self.say(tr!("workspace.arranged"), Tone::Ok);
        self.fit();
    }

    /// The SVG of `ids` and what is attached to them, or of the whole diagram when `ids` is empty, in the light
    /// theme and see-through, as the desktop copies it.
    fn svg(&mut self, ids: &[ElementId]) -> String {
        let mut part = self.doc.diagram.clone();
        if !ids.is_empty() {
            let keep = layout::closure(&self.doc.diagram, ids);
            part.elements.retain(|e| keep.contains(&e.id));
        }
        self.say(tr!("workspace.svg_copied"), Tone::Ok);
        cardinal_scene::svg::svg(&part, palette(false), None, "", "", None)
    }

    /// The selection as a library item, as JSON, named after its first labelled shape, else item `number`.
    fn library_item(&mut self, number: usize) -> Option<String> {
        let diagram = &self.doc.diagram;
        let ids = &self.doc.selection;
        let name =
            suggest_name(diagram, ids).unwrap_or_else(|| tr!("side.library_item_n", n = number));
        let Some(item) = Item::from_selection(diagram, ids, name) else {
            self.say(tr!("side.library_pick_first"), Tone::Info);
            return None;
        };
        self.say(tr!("side.library_saved", name = item.name), Tone::Ok);
        serde_json::to_string(&item).ok()
    }

    /// Arms a link from the one selected element: the next click on another shape joins the two.
    fn connect_from_selection(&mut self) {
        let Some(element) = self.first() else {
            return;
        };
        let from = element.id;
        let cur = layout::drawn_bounds(element).center();
        self.desk.drag = Drag::Link {
            from,
            cur,
            left: false,
            armed: true,
        };
        self.say(tr!("canvas.link_pick_target"), Tone::Info);
    }

    /// Follows the link of the one selected element: to another diagram of the project or one of its elements,
    /// shown here, or an address, handed to the page to open.
    fn follow_link(&mut self) -> Option<String> {
        let link = self.first()?.link.trim().to_string();
        if link.is_empty() {
            return None;
        }
        if !is_project_link(&link) {
            let schemed = link.contains("://") || link.starts_with("mailto:");
            return Some(if schemed {
                link
            } else {
                format!("https://{link}")
            });
        }
        let (model, element) = match self.doc.refs().resolve(&link) {
            Some(LinkTarget::Model(model)) => (model, None),
            Some(LinkTarget::Element(model, element)) => (model, Some(element)),
            Some(LinkTarget::Paper(paper) | LinkTarget::Heading(paper, _)) => {
                self.opening = Some(paper.0);
                return None;
            }
            None => {
                self.say(tr!("canvas.link_missing_target"), Tone::Error);
                return None;
            }
        };
        if model != self.doc.active_model && self.doc.switch_model(&model) {
            self.fit();
        }
        let element = element?;
        if self.doc.active_model != model || self.doc.diagram.get(element).is_none() {
            self.say(tr!("canvas.link_missing_target"), Tone::Error);
            return None;
        }
        self.doc.select(vec![element]);
        self.reveal_selection();
        None
    }
}
/// The name the page gives arrangement `how` in the `arrange` command.
fn arrange_name(how: Arrange) -> &'static str {
    match how {
        Arrange::Left => "left",
        Arrange::CenterX => "centerX",
        Arrange::Right => "right",
        Arrange::Top => "top",
        Arrange::Middle => "middle",
        Arrange::Bottom => "bottom",
        Arrange::SpreadX => "spreadX",
        Arrange::SpreadY => "spreadY",
    }
}

/// The service row of the inspector for `element`, as the desktop's: none for shapes that can't stand for one.
fn service_of(element: &Element, kind: DiagramKind) -> Option<Service> {
    let shape = services::bindable_shape(element, kind)?;
    let icon = cardinal_scene::services::bound(element);
    let bare = shape == cardinal_core::shapes::ICON_SHAPE;
    Some(Service {
        name: icon.as_ref().map_or_else(
            || tr!("inspector.service_none").to_string(),
            |icon| icon.label().to_string(),
        ),
        bound: icon.is_some() && !bare,
        card: icon.is_some_and(|icon| bare && icon.role() != cardinal_core::shapes::ICON_SHAPE),
    })
}

#[cfg(test)]
mod tests;
