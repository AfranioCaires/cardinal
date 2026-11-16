//! Format-independent description of a brModelo element and its mapping to [`cardinal_core::Element`].
//!
//! Both readers ([`crate::from_xml`], [`crate::from_serialized`]) flatten their input into
//! [`Item`] trees. An item carries the brModelo class name, the brModelo numeric id, a [`Props`]
//! accessor for scalar properties, and pre-extracted structure (line ends and vertices,
//! table fields and constraints, legend entries). [`Mapper`] then converts the trees into
//! elements in two passes: the first reserves ids and records aliases, the second builds the
//! elements, so references to elements that appear later in the file resolve.
//!
//! brModelo class names (`Entidade`, `Ligacao`, ...) are kept in `Element::extra[BRMODELO_CLASS]`
//! so [`crate::to_xml`] can write the same class back.

use std::collections::{BTreeMap, HashMap};

use cardinal_core::*;

/// Scalar property access over one brModelo element, hiding whether it came from XML or from a serialized object.
///
/// Names are the brModelo XML property names; the `.brM3` reader translates them to Java field names. Every getter returns `None` when the property is absent, so callers choose the default.
pub trait Props {
    /// String value; numeric fields are rendered as text.
    fn str(&self, name: &str) -> Option<String>;
    fn bool(&self, name: &str) -> Option<bool>;
    fn int(&self, name: &str) -> Option<i64>;
    /// Color of the property `name`, or `None` when absent or unparsable.
    fn color(&self, name: &str) -> Option<Color>;
    /// Font as `(family, brModelo style bits, point size)`.
    fn font(&self) -> Option<(String, i32, f32)>;
    /// Element rectangle in diagram units.
    fn bounds(&self) -> Option<Rect>;
    /// Cardinality as the `TiposCard` ordinal: 0 is 1:1, 1 is 0:1, 2 is 1:N and 3 is 0:N.
    fn card(&self) -> Option<i64>;
}

/// A table constraint as stored by brModelo 3, before field indexes and element ids are resolved by [`Mapper`].
pub struct RawConstraint {
    /// brModelo `TiposConstraint` ordinal, converted with `ConstraintKind::from_brmodelo`.
    pub kind: i64,
    pub name: String,
    /// Whether the user typed a name. When false the stored `name` is auto-generated and is dropped.
    pub named: bool,
    /// Indexes into the owning table's field list. Entries below zero mark fields that could not be found.
    pub local_fields: Vec<i64>,
    /// brModelo id of the referenced table. Only set for foreign keys.
    pub ref_table: Option<i64>,
    /// Indexes into the referenced table's field list. Only set for foreign keys.
    pub ref_fields: Vec<i64>,
    /// brModelo id of the relationship line this foreign key was derived from.
    pub line: Option<i64>,
    pub on_update: String,
    pub on_delete: String,
}

/// One brModelo element plus the structure its readers extracted, ready for [`Mapper::map_all`].
pub struct Item<'a> {
    /// brModelo simple class name, such as `Entidade` or `LogicoLinha`.
    pub class: String,
    /// brModelo element id. Zero or negative when the file has none.
    pub id: i64,
    pub props: Box<dyn Props + 'a>,
    /// Nested elements owned by this one: cardinality labels and text of lines, or the hidden relationship inside an associative entity.
    pub children: Vec<Item<'a>>,
    /// brModelo ids of the elements at the first and last vertex of a line. Negative when unattached.
    pub ends: Option<(i64, i64)>,
    /// Line vertices in diagram units, already converted to the vertex center.
    pub points: Vec<Point>,
    pub fields: Vec<Field>,
    pub constraints: Vec<RawConstraint>,
    pub legend: Vec<LegendItem>,
    /// brModelo id of the line a text label is attached to.
    pub bound_line: Option<i64>,
    /// brModelo id of the general entity of a specialization or union.
    pub apex: Option<i64>,
}

impl<'a> Item<'a> {
    pub fn new(class: impl Into<String>, id: i64, props: Box<dyn Props + 'a>) -> Self {
        Self {
            class: class.into(),
            id,
            props,
            children: Vec::new(),
            ends: None,
            points: Vec::new(),
            fields: Vec::new(),
            constraints: Vec::new(),
            legend: Vec::new(),
            bound_line: None,
            apex: None,
        }
    }
}

/// Maps a `TiposCard` ordinal to a [`Card`]. Out-of-range values become 0:N, the brModelo default.
pub fn card_from_ordinal(ordinal: i64) -> Card {
    match ordinal {
        0 => Card::OneOne,
        1 => Card::ZeroOne,
        2 => Card::OneMany,
        _ => Card::ZeroMany,
    }
}

/// Maps a serialized `TiposCard` constant name (`C11`, `C01`, `C1N`, anything else) to its ordinal.
pub fn card_from_enum(name: &str) -> i64 {
    match name {
        "C11" => 0,
        "C01" => 1,
        "C1N" => 2,
        _ => 3,
    }
}

const LINE_CLASSES: &[&str] = &[
    "Ligacao",
    "LogicoLinha",
    "FluxLigacao",
    "FluxSeta",
    "LigacaoAtividade",
    "SetaAtividade",
    "EapLigacao",
    "LivreLigacao",
    "LivreLigacaoSimples",
];

/// True for the brModelo classes that connect two elements.
pub fn is_line_class(text: &str) -> bool {
    LINE_CLASSES.contains(&text)
}

/// True for classes that only exist inside a line (cardinality labels and line text). Readers skip them at the top level and attach them as [`Item::children`].
pub fn is_nested_class(text: &str) -> bool {
    matches!(
        text,
        "Cardinalidade"
            | "LogicoCardinalidade"
            | "FluxTexto"
            | "TextoAtividade"
            | "LivreTextoApenso"
    )
}

/// Converts brModelo [`Item`]s into elements, assigning ids and collecting warnings.
///
/// brModelo ids are kept when they are unique and positive. Items without a usable id get fresh ones above the highest brModelo id. Use [`Mapper::map_all`], which consumes the mapper.
#[derive(Default)]
pub struct Mapper {
    /// Mapped elements, in file order with children following their parent.
    pub elements: Vec<Element>,
    /// Localized messages for dropped items.
    pub warnings: Vec<String>,
    alias: HashMap<i64, ElementId>,
    next_free: u32,
    used: std::collections::HashSet<u32>,
}

impl Mapper {
    pub fn new() -> Self {
        Self::default()
    }

    fn reserve(&mut self, items: &[Item]) {
        fn walk(mapper: &mut Mapper, it: &Item) {
            if it.id > 0 {
                mapper.used.insert(it.id as u32);
            }
            it.children.iter().for_each(|c| walk(mapper, c));
        }
        items.iter().for_each(|i| walk(self, i));
        self.next_free = self.used.iter().max().copied().unwrap_or(0) + 1;
    }

    fn id_for(&mut self, old: i64) -> ElementId {
        if let Some(id) = self.alias.get(&old) {
            return *id;
        }
        let id = if old > 0 && !self.alias.values().any(|v| v.0 == old as u32) {
            ElementId(old as u32)
        } else {
            let id = ElementId(self.next_free);
            self.next_free += 1;
            id
        };
        if old > 0 {
            self.alias.insert(old, id);
        }
        id
    }

    fn resolve(&self, old: i64) -> Option<ElementId> {
        if old <= 0 {
            return None;
        }
        self.alias.get(&old).copied()
    }

    /// Maps every item and its children, returning the elements and the warnings.
    ///
    /// An associative entity is one element here but two in the brModelo file (the entity and a hidden relationship). The hidden relationship is not emitted, and lines that point at it are re-pointed at the entity. Lines with fewer than two vertices are dropped with a warning.
    pub fn map_all(mut self, items: Vec<Item>) -> (Vec<Element>, Vec<String>) {
        self.reserve(&items);
        for it in &items {
            let id = self.id_for(it.id);
            for child in &it.children {
                if it.class == "EntidadeAssociativa" && child.class == "Relacionamento" {
                    // The associative entity is one element in the new model, so lines to its hidden relationship alias to it.
                    if child.id > 0 {
                        self.alias.insert(child.id, id);
                    }
                } else {
                    self.id_for(child.id);
                }
            }
        }
        for it in &items {
            self.map_item(it, None);
        }
        (self.elements, self.warnings)
    }

    fn base(&mut self, it: &Item, kind: ElementKind) -> Element {
        let props = &it.props;
        let id = self.id_for(it.id);
        let mut element = Element::new(
            id,
            kind,
            props.bounds().unwrap_or_default(),
            props.str("Texto").unwrap_or_default(),
        );
        element.notes = props.str("Observacao").unwrap_or_default();
        element.dictionary = props.str("Dicionario").unwrap_or_default();
        element.style = style_of(props.as_ref());
        let mut extra = BTreeMap::new();
        extra.insert(crate::BRMODELO_CLASS.to_string(), it.class.clone());
        element.extra = extra;
        element
    }

    fn map_item(&mut self, it: &Item, parent_line: Option<ElementId>) {
        let props = &it.props;
        let text = it.class.as_str();
        let kind = match text {
            "Entidade" => ElementKind::Entity,
            "EntidadeAssociativa" => ElementKind::AssociativeEntity,
            "Relacionamento" => ElementKind::Relationship,
            "Atributo" => ElementKind::Attribute(Attribute {
                identifier: props.bool("Identificador").unwrap_or(false),
                optional: props.bool("Opcional").unwrap_or(false),
                multivalued: props.bool("Multivalorado").unwrap_or(false),
                card_min: props.str("CardMinFromString").unwrap_or_else(|| "1".into()),
                card_max: props.str("CardMaxFromString").unwrap_or_else(|| "n".into()),
                data_type: props.str("TipoAtributo").unwrap_or_default(),
                direction: props.int("DirecaoFromInspector").unwrap_or(0).clamp(0, 5) as u8,
                sql: Default::default(),
            }),
            "Especializacao" | "Uniao" => {
                let sp = Specialization {
                    total: !props.bool("Parcial").unwrap_or(false),
                    exclusive: true,
                    general: it.apex.and_then(|a| self.resolve(a)),
                    direction: props.int("Direcao").unwrap_or(0).clamp(0, 3) as u8,
                };
                if text == "Uniao" {
                    ElementKind::Union(sp)
                } else {
                    ElementKind::Specialization(sp)
                }
            }
            "Cardinalidade" | "LogicoCardinalidade" => ElementKind::Cardinality(CardLabel {
                card: card_from_ordinal(props.card().unwrap_or(3)),
                role: props.str("Papel").unwrap_or_default(),
                line: parent_line,
                manual: props.bool("MovimentacaoManual").unwrap_or(false),
                at_b: false,
            }),
            "Tabela" => ElementKind::Table(Table {
                fields: it.fields.clone(),
                constraints: Vec::new(),
                show_constraints: props.bool("MostrarConstraints").unwrap_or(true),
            }),
            "Texto" | "FluxTexto" | "TextoAtividade" | "LivreTextoApenso" => ElementKind::Text,
            "Legenda" => ElementKind::Legend {
                items: it.legend.clone(),
            },
            "InfoDiagrama" => return,
            _ if is_line_class(text) => ElementKind::Line(Line::default()),
            other => ElementKind::Shape {
                shape: cardinal_core::shapes::current_id(other).to_string(),
            },
        };
        let mut element = self.base(it, kind);
        if let Some(pl) = parent_line {
            element.parent = Some(pl);
        }
        if let Some(element_id) = it.bound_line.and_then(|l| self.resolve(l)) {
            element.parent = Some(element_id);
        }

        if let ElementKind::Line(line) = &mut element.kind {
            if let Some((from, to)) = it.ends {
                line.a.element = self.resolve(from);
                line.line_end.element = self.resolve(to);
            }
            line.points = it.points.clone();
            line.dashed = props.bool("Dashed").unwrap_or(false);
            line.width = props
                .int("Largura")
                .map(|w| w as f32)
                .unwrap_or(1.0)
                .max(1.0);
            line.a.arrow = props.bool("TemSetaPontaA").unwrap_or(false);
            line.line_end.arrow = props.bool("TemSetaPontaB").unwrap_or(false);
            line.open_arrow = props.bool("SetaAberta").unwrap_or(true);
            line.smart = props.bool("Inteligente").unwrap_or(true);
            element.bounds = Rect::default();
            if line.points.len() < 2 {
                self.warnings
                    .push(cardinal_i18n::tr!("brmodelo.line_too_short", id = it.id));
                return;
            }
        }

        match text {
            "Entidade" => put(
                &mut element,
                cardinal_core::extra::HIDDEN_ATTRIBUTES,
                props.str("AtributosOcultos"),
            ),
            "EntidadeAssociativa" => {
                put(
                    &mut element,
                    cardinal_core::extra::HIDDEN_ATTRIBUTES,
                    props.str("AtributosOcultos"),
                );
                let inner = it.children.iter().find(|c| c.class == "Relacionamento");
                put(
                    &mut element,
                    cardinal_core::extra::RELATIONSHIP,
                    inner.and_then(|r| r.props.str("Texto")),
                );
            }
            "Texto" => {
                put(
                    &mut element,
                    cardinal_core::extra::TITLE,
                    props.str("Titulo"),
                );
                put(
                    &mut element,
                    cardinal_core::extra::TEXT_KIND,
                    props.int("Tipo").map(|v| v.to_string()),
                );
            }
            _ => {}
        }

        let id = element.id;
        let is_line = element.line().is_some();
        self.elements.push(element);

        if text == "Tabela" {
            let resolved: Vec<Constraint> = it
                .constraints
                .iter()
                .map(|rc| {
                    let kind = ConstraintKind::from_brmodelo(rc.kind);
                    let idx = |v: &Vec<i64>| {
                        v.iter()
                            .filter(|&&i| i >= 0)
                            .map(|&i| i as usize)
                            .collect::<Vec<_>>()
                    };
                    Constraint {
                        kind,
                        name: if rc.named {
                            rc.name.clone()
                        } else {
                            String::new()
                        },
                        fields: idx(&rc.local_fields),
                        references: rc.ref_table.and_then(|t| self.resolve(t)),
                        referenced_fields: idx(&rc.ref_fields),
                        line: rc.line.and_then(|l| self.resolve(l)),
                        on_update: rc.on_update.clone(),
                        on_delete: rc.on_delete.clone(),
                    }
                })
                .collect();
            if let Some(ElementKind::Table(table)) = self
                .elements
                .iter_mut()
                .find(|x| x.id == id)
                .map(|x| &mut x.kind)
            {
                table.constraints = resolved;
            }
        }

        for (i, child) in it.children.iter().enumerate() {
            if text == "EntidadeAssociativa" && child.class == "Relacionamento" {
                continue;
            }
            let before = self.elements.len();
            self.map_item(child, if is_line { Some(id) } else { None });
            if text == "LogicoLinha" && i == 1 {
                if let Some(ElementKind::Cardinality(cl)) =
                    self.elements.get_mut(before).map(|x| &mut x.kind)
                {
                    cl.at_b = true;
                }
            }
            if !is_line {
                if let Some(element) = self.elements.get_mut(before) {
                    element.parent = Some(id);
                }
            }
        }
    }
}

fn put(element: &mut Element, text: &str, value: Option<String>) {
    if let Some(value) = value.filter(|v| !v.is_empty()) {
        element.extra.insert(text.to_string(), value);
    }
}

/// Reads font and text color. brModelo defaults are left unset so old diagrams follow the current theme.
fn style_of(props: &dyn Props) -> Style {
    let mut element_style = Style::default();
    if let Some((family, style, size)) = props.font() {
        let font = Font::from_brmodelo(&family, size, style);
        if font != Font::default() {
            element_style.font = Some(font);
        }
    }
    if let Some(color) = props.color("ForeColor") {
        if color != Color::BLACK && color.3 > 0 {
            element_style.text_color = Some(color);
        }
    }
    element_style
}
