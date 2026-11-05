//! Format-independent description of a legacy element and its mapping to [`cardinal_core::Element`].
//!
//! Both readers ([`crate::from_xml`], [`crate::from_serialized`]) flatten their input into
//! [`Item`] trees. An item carries the legacy class name, the legacy numeric id, a [`Props`]
//! accessor for scalar properties, and pre-extracted structure (line ends and vertices,
//! table fields and constraints, legend entries). [`Mapper`] then converts the trees into
//! elements in two passes: the first reserves ids and records aliases, the second builds the
//! elements, so references to elements that appear later in the file resolve.
//!
//! Legacy class names (`Entidade`, `Ligacao`, ...) are kept in `Element::extra["legacy_class"]`
//! so [`crate::to_xml`] can write the same class back.

use std::collections::{BTreeMap, HashMap};

use cardinal_core::*;

/// Scalar property access over one legacy element, hiding whether it came from XML or from a serialized object.
///
/// Names are the legacy XML property names; the `.brM3` reader translates them to Java field names. Every getter returns `None` when the property is absent, so callers choose the default.
///
/// Props names are legacy XML property names; the .brM3 reader translates them to Java field names.
pub trait Props {
    /// String value; numeric fields are rendered as text.
    fn str(&self, name: &str) -> Option<String>;
    fn bool(&self, name: &str) -> Option<bool>;
    fn int(&self, name: &str) -> Option<i64>;
    /// Color of the property `name`, or `None` when absent or unparsable.
    fn color(&self, name: &str) -> Option<Color>;
    /// Font as `(family, legacy style bits, point size)`.
    fn font(&self) -> Option<(String, i32, f32)>;
    /// Element rectangle in diagram units.
    fn bounds(&self) -> Option<Rect>;
    /// Opacity in `0.0..=1.0`.
    ///
    /// Alpha in 0..=1 (XML stores a percentage, .brM3 a float).
    fn alpha(&self) -> Option<f32>;
    /// Cardinality as the `TiposCard` ordinal: 0 is 1:1, 1 is 0:1, 2 is 1:N and 3 is 0:N.
    ///
    /// `TiposCard` ordinal: 0 C11, 1 C01, 2 C1N, 3 C0N.
    fn card(&self) -> Option<i64>;
}

/// A table constraint as stored by the legacy app, before field indexes and element ids are resolved by [`Mapper`].
pub struct RawConstraint {
    /// Legacy `TiposConstraint` ordinal, converted with `ConstraintKind::from_legacy`.
    pub kind: i64,
    pub name: String,
    /// Whether the user typed a name. When false the stored `name` is auto-generated and is dropped.
    pub named: bool,
    /// Indexes into the owning table's field list. Entries below zero mark fields that could not be found.
    pub local_fields: Vec<i64>,
    /// Legacy id of the referenced table. Only set for foreign keys.
    pub ref_table: Option<i64>,
    /// Indexes into the referenced table's field list. Only set for foreign keys.
    pub ref_fields: Vec<i64>,
    /// Legacy id of the relationship line this foreign key was derived from.
    pub line: Option<i64>,
    pub on_update: String,
    pub on_delete: String,
}

/// One legacy element plus the structure its readers extracted, ready for [`Mapper::map_all`].
pub struct Item<'a> {
    /// Legacy simple class name, such as `Entidade` or `LogicoLinha`.
    pub class: String,
    /// Legacy element id. Zero or negative when the file has none.
    pub id: i64,
    pub props: Box<dyn Props + 'a>,
    /// Nested elements owned by this one: cardinality labels and text of lines, or the hidden relationship inside an associative entity.
    pub children: Vec<Item<'a>>,
    /// Legacy ids of the elements at the first and last vertex of a line. Negative when unattached.
    pub ends: Option<(i64, i64)>,
    /// Line vertices in diagram units, already converted to the vertex center.
    pub points: Vec<Point>,
    pub fields: Vec<Field>,
    pub constraints: Vec<RawConstraint>,
    pub legend: Vec<LegendItem>,
    /// Legacy id of the line a text label is attached to.
    pub bound_line: Option<i64>,
    /// Legacy id of the general entity of a specialization or union.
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

/// Maps a `TiposCard` ordinal to a [`Card`]. Out-of-range values become 0:N, the legacy default.
pub fn card_from_ordinal(v: i64) -> Card {
    match v {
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

/// True for the legacy classes that connect two elements.
pub fn is_line_class(c: &str) -> bool {
    LINE_CLASSES.contains(&c)
}

/// True for classes that only exist inside a line (cardinality labels and line text). Readers skip them at the top level and attach them as [`Item::children`].
pub fn is_nested_class(c: &str) -> bool {
    matches!(
        c,
        "Cardinalidade"
            | "LogicoCardinalidade"
            | "FluxTexto"
            | "TextoAtividade"
            | "LivreTextoApenso"
    )
}

/// Converts legacy [`Item`]s into elements, assigning ids and collecting warnings.
///
/// Legacy ids are kept when they are unique and positive. Items without a usable id get fresh ones above the highest legacy id. Use [`Mapper::map_all`], which consumes the mapper.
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
        fn walk(m: &mut Mapper, it: &Item) {
            if it.id > 0 {
                m.used.insert(it.id as u32);
            }
            it.children.iter().for_each(|c| walk(m, c));
        }
        items.iter().for_each(|i| walk(self, i));
        self.next_free = self.used.iter().max().copied().unwrap_or(0) + 1;
    }

    fn id_for(&mut self, legacy: i64) -> ElementId {
        if let Some(id) = self.alias.get(&legacy) {
            return *id;
        }
        let id = if legacy > 0 && !self.alias.values().any(|v| v.0 == legacy as u32) {
            ElementId(legacy as u32)
        } else {
            let id = ElementId(self.next_free);
            self.next_free += 1;
            id
        };
        if legacy > 0 {
            self.alias.insert(legacy, id);
        }
        id
    }

    fn resolve(&self, legacy: i64) -> Option<ElementId> {
        if legacy <= 0 {
            return None;
        }
        self.alias.get(&legacy).copied()
    }

    /// Maps every item and its children, returning the elements and the warnings.
    ///
    /// An associative entity is one element here but two in the legacy file (the entity and a hidden relationship). The hidden relationship is not emitted, and lines that point at it are re-pointed at the entity. Lines with fewer than two vertices are dropped with a warning.
    pub fn map_all(mut self, items: Vec<Item>) -> (Vec<Element>, Vec<String>) {
        self.reserve(&items);
        for it in &items {
            let id = self.id_for(it.id);
            for c in &it.children {
                if it.class == "EntidadeAssociativa" && c.class == "Relacionamento" {
                    // The associative entity is one element in the new model, so lines to its hidden relationship alias to it.
                    if c.id > 0 {
                        self.alias.insert(c.id, id);
                    }
                } else {
                    self.id_for(c.id);
                }
            }
        }
        for it in &items {
            self.map_item(it, None);
        }
        (self.elements, self.warnings)
    }

    fn base(&mut self, it: &Item, kind: ElementKind) -> Element {
        let p = &it.props;
        let id = self.id_for(it.id);
        let mut e = Element::new(
            id,
            kind,
            p.bounds().unwrap_or_default(),
            p.str("Texto").unwrap_or_default(),
        );
        e.notes = p.str("Observacao").unwrap_or_default();
        e.dictionary = p.str("Dicionario").unwrap_or_default();
        e.style = style_of(p.as_ref());
        let mut extra = BTreeMap::new();
        extra.insert("legacy_class".to_string(), it.class.clone());
        e.extra = extra;
        e
    }

    fn map_item(&mut self, it: &Item, parent_line: Option<ElementId>) {
        let p = &it.props;
        let c = it.class.as_str();
        let kind = match c {
            "Entidade" => ElementKind::Entity,
            "EntidadeAssociativa" => ElementKind::AssociativeEntity,
            "Relacionamento" => ElementKind::Relationship,
            "Atributo" => ElementKind::Attribute(Attribute {
                identifier: p.bool("Identificador").unwrap_or(false),
                optional: p.bool("Opcional").unwrap_or(false),
                multivalued: p.bool("Multivalorado").unwrap_or(false),
                card_min: p.str("CardMinFromString").unwrap_or_else(|| "1".into()),
                card_max: p.str("CardMaxFromString").unwrap_or_else(|| "n".into()),
                data_type: p.str("TipoAtributo").unwrap_or_default(),
                direction: p.int("DirecaoFromInspector").unwrap_or(0).clamp(0, 5) as u8,
                sql: Default::default(),
            }),
            "Especializacao" | "Uniao" => {
                let sp = Specialization {
                    total: !p.bool("Parcial").unwrap_or(false),
                    exclusive: true,
                    general: it.apex.and_then(|a| self.resolve(a)),
                    direction: p.int("Direcao").unwrap_or(0).clamp(0, 3) as u8,
                };
                if c == "Uniao" {
                    ElementKind::Union(sp)
                } else {
                    ElementKind::Specialization(sp)
                }
            }
            "Cardinalidade" | "LogicoCardinalidade" => ElementKind::Cardinality(CardLabel {
                card: card_from_ordinal(p.card().unwrap_or(3)),
                role: p.str("Papel").unwrap_or_default(),
                line: parent_line,
                manual: p.bool("MovimentacaoManual").unwrap_or(false),
                at_b: false,
            }),
            "Tabela" => ElementKind::Table(Table {
                fields: it.fields.clone(),
                constraints: Vec::new(),
                show_constraints: p.bool("MostrarConstraints").unwrap_or(true),
            }),
            "Texto" | "FluxTexto" | "TextoAtividade" | "LivreTextoApenso" => ElementKind::Text,
            "Legenda" => ElementKind::Legend {
                items: it.legend.clone(),
            },
            "InfoDiagrama" => return,
            _ if is_line_class(c) => ElementKind::Line(Line::default()),
            other => ElementKind::Shape {
                shape: cardinal_core::shapes::current_id(other).to_string(),
            },
        };
        let mut e = self.base(it, kind);
        if let Some(pl) = parent_line {
            e.parent = Some(pl);
        }
        if let Some(l) = it.bound_line.and_then(|l| self.resolve(l)) {
            e.parent = Some(l);
        }

        if let ElementKind::Line(line) = &mut e.kind {
            if let Some((a, b)) = it.ends {
                line.a.element = self.resolve(a);
                line.b.element = self.resolve(b);
            }
            line.points = it.points.clone();
            line.dashed = p.bool("Dashed").unwrap_or(false);
            line.width = p.int("Largura").map(|w| w as f32).unwrap_or(1.0).max(1.0);
            line.a.arrow = p.bool("TemSetaPontaA").unwrap_or(false);
            line.b.arrow = p.bool("TemSetaPontaB").unwrap_or(false);
            line.open_arrow = p.bool("SetaAberta").unwrap_or(true);
            line.smart = p.bool("Inteligente").unwrap_or(true);
            e.bounds = Rect::default();
            if line.points.len() < 2 {
                self.warnings
                    .push(cardinal_i18n::tr!("legacy.line_too_short", id = it.id));
                return;
            }
        }

        match c {
            "Entidade" => put(
                &mut e,
                cardinal_core::extra::HIDDEN_ATTRIBUTES,
                p.str("AtributosOcultos"),
            ),
            "EntidadeAssociativa" => {
                put(
                    &mut e,
                    cardinal_core::extra::HIDDEN_ATTRIBUTES,
                    p.str("AtributosOcultos"),
                );
                let inner = it.children.iter().find(|c| c.class == "Relacionamento");
                put(
                    &mut e,
                    cardinal_core::extra::RELATIONSHIP,
                    inner.and_then(|r| r.props.str("Texto")),
                );
            }
            "Texto" => {
                put(&mut e, cardinal_core::extra::TITLE, p.str("Titulo"));
                put(
                    &mut e,
                    cardinal_core::extra::TEXT_KIND,
                    p.int("Tipo").map(|v| v.to_string()),
                );
            }
            _ => {}
        }

        let id = e.id;
        let is_line = e.line().is_some();
        self.elements.push(e);

        if c == "Tabela" {
            let resolved: Vec<Constraint> = it
                .constraints
                .iter()
                .map(|rc| {
                    let kind = ConstraintKind::from_legacy(rc.kind);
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
            if let Some(ElementKind::Table(t)) = self
                .elements
                .iter_mut()
                .find(|x| x.id == id)
                .map(|x| &mut x.kind)
            {
                t.constraints = resolved;
            }
        }

        for (i, child) in it.children.iter().enumerate() {
            if c == "EntidadeAssociativa" && child.class == "Relacionamento" {
                continue;
            }
            let before = self.elements.len();
            self.map_item(child, if is_line { Some(id) } else { None });
            if c == "LogicoLinha" && i == 1 {
                if let Some(ElementKind::Cardinality(cl)) =
                    self.elements.get_mut(before).map(|x| &mut x.kind)
                {
                    cl.at_b = true;
                }
            }
            if !is_line {
                if let Some(x) = self.elements.get_mut(before) {
                    x.parent = Some(id);
                }
            }
        }
    }
}

fn put(e: &mut Element, k: &str, v: Option<String>) {
    if let Some(v) = v.filter(|v| !v.is_empty()) {
        e.extra.insert(k.to_string(), v);
    }
}

/// Reads font and text color. Legacy defaults are left unset so old diagrams follow the current theme.
///
/// Legacy default decoration is left to the theme so old diagrams render in light and dark.
fn style_of(p: &dyn Props) -> Style {
    let mut s = Style::default();
    if let Some((family, style, size)) = p.font() {
        let f = Font::from_legacy(&family, size, style);
        if f != Font::default() {
            s.font = Some(f);
        }
    }
    if let Some(c) = p.color("ForeColor") {
        if c != Color::BLACK && c.3 > 0 {
            s.text_color = Some(c);
        }
    }
    s
}
