//! Reads brModelo XML elements into [`Item`](crate::item::Item)s.
//!
//! Properties live in child nodes of the form `<Name Valor="..."/>`, which [`XmlProps`] exposes through [`Props`]. [`item_of`] adds the structure that is not a plain property: line ends and vertices, table fields and constraints, legend entries and nested labels. [`read_root`] splits the `<DIAGRAMA>` node into metadata and items.

use cardinal_core::*;

use crate::item::{is_line_class, Item, Props, RawConstraint};
use cardinal_readers::xml::XmlNode;

/// [`Props`] over an XML element node.
pub struct XmlProps<'a>(pub &'a XmlNode);

fn num(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    trimmed
        .parse::<i64>()
        .ok()
        .or_else(|| trimmed.parse::<f64>().ok().map(|f| f as i64))
}

impl Props for XmlProps<'_> {
    fn str(&self, name: &str) -> Option<String> {
        let node = self.0.child(name)?;
        Some(
            node.attr("Valor")
                .map(str::to_string)
                .unwrap_or_else(|| node.text.clone()),
        )
    }
    fn bool(&self, name: &str) -> Option<bool> {
        self.0
            .child(name)?
            .attr("Valor")
            .map(|v| v.eq_ignore_ascii_case("true"))
    }
    fn int(&self, name: &str) -> Option<i64> {
        num(self.0.child(name)?.attr("Valor")?)
    }
    fn color(&self, name: &str) -> Option<Color> {
        Color::parse_brmodelo(self.0.child(name)?.attr("Valor")?)
    }
    fn font(&self) -> Option<(String, i32, f32)> {
        let node = self.0.child("Fonte")?;
        Some((
            node.attr("Nome").unwrap_or("Arial").to_string(),
            node.attr("Estilo").and_then(num).unwrap_or(0) as i32,
            node.attr("Tamanho").and_then(num).unwrap_or(12) as f32,
        ))
    }
    fn bounds(&self) -> Option<Rect> {
        let node = self.0.child("Bounds")?;
        let value_of = |k| node.attr(k).and_then(num).unwrap_or(0) as f32;
        Some(Rect::new(
            value_of("Left"),
            value_of("Top"),
            value_of("Width"),
            value_of("Height"),
        ))
    }
    fn card(&self) -> Option<i64> {
        self.int("Card")
    }
}

// Line vertices are stored as the top-left of a 6px handle.
const HANDLE_HALF: f32 = 3.0;

fn index_list(text: Option<&str>) -> Vec<i64> {
    text.unwrap_or("")
        .trim_matches(|c| c == '[' || c == ']')
        .split(',')
        .filter_map(|p| p.trim().parse::<i64>().ok())
        .collect()
}

/// Builds the [`Item`] for one XML element and, recursively, its nested labels.
///
/// Line vertices are stored by brModelo 3 as the top-left corner of a 6 px handle, so the center is returned. A `Tag/@LinhaMestre` on a `Texto` binds the text to a line.
pub fn item_of(node: &XmlNode) -> Item<'_> {
    let id = node.attr("ID").and_then(num).unwrap_or(-1);
    let mut it = Item::new(node.name.clone(), id, Box::new(XmlProps(node)));

    if is_line_class(&node.name) {
        if let Some(links) = node.child("Ligacoes") {
            it.ends = Some((
                links.attr("PontaA").and_then(num).unwrap_or(-1),
                links.attr("PontaB").and_then(num).unwrap_or(-1),
            ));
        }
        if let Some(pts) = node.child("Pontos") {
            it.points = pts
                .children_named("Ponto")
                .map(|vertex| {
                    let value_of = |k| vertex.attr(k).and_then(num).unwrap_or(0) as f32;
                    Point::new(
                        value_of("Left") + HANDLE_HALF,
                        value_of("Top") + HANDLE_HALF,
                    )
                })
                .collect();
        }
    }

    if let Some(tag) = node
        .child("Tag")
        .and_then(|t| t.attr("LinhaMestre"))
        .and_then(num)
    {
        if tag > 0 && node.name == "Texto" {
            it.bound_line = Some(tag);
        }
    }

    if node.name == "Especializacao" || node.name == "Uniao" {
        it.apex = node
            .child("Ocupado01")
            .and_then(|o| o.attr("ID"))
            .and_then(num)
            .filter(|&v| v > 0);
    }

    for child in &node.children {
        let nested = matches!(
            child.name.as_str(),
            "Cardinalidade"
                | "LogicoCardinalidade"
                | "FluxTexto"
                | "TextoAtividade"
                | "LivreTextoApenso"
                | "Relacionamento"
        );
        if nested && child.attr("ID").is_some() {
            it.children.push(item_of(child));
        }
    }

    if node.name == "Tabela" {
        if let Some(cs) = node.child("Campos") {
            it.fields = cs
                .children_named("Campo")
                .map(|field_node| {
                    let props = XmlProps(field_node);
                    Field {
                        name: props.str("Texto").unwrap_or_default(),
                        data_type: props.str("Tipo").unwrap_or_default(),
                        complement: props.str("Complemento").unwrap_or_default(),
                        primary_key: props.bool("Key").unwrap_or(false),
                        foreign_key: props.bool("Fkey").unwrap_or(false),
                        unique: props.bool("Unique").unwrap_or(false),
                        separator: field_node.child("Separador").is_some(),
                        notes: props.str("Observacao").unwrap_or_default(),
                        dictionary: props.str("Dicionario").unwrap_or_default(),
                        depth: 0,
                        collapsed: false,
                    }
                })
                .collect();
        }
        if let Some(cs) = node.child("Constraints") {
            it.constraints = cs
                .children_named("Constraint")
                .map(|constraint_node| {
                    let xml_props = XmlProps(constraint_node);
                    let kind = xml_props.int("Tipo").unwrap_or(0);
                    let orig = constraint_node.child("ConstraintOrigem");
                    let source = index_list(orig.and_then(|o| o.attr("CamposOrigem")));
                    let target = index_list(orig.and_then(|o| o.attr("CamposDestino")));
                    let ref_table = orig
                        .and_then(|o| o.attr("ID"))
                        .and_then(|s| s.split(',').next())
                        .and_then(num)
                        .filter(|&t| t > 0);
                    let (local, refs) = if kind == 2 {
                        (target, source)
                    } else {
                        (source, Vec::new())
                    };
                    RawConstraint {
                        kind,
                        name: xml_props.str("Nome").unwrap_or_default(),
                        named: xml_props.bool("Nomeada").unwrap_or(false),
                        local_fields: local,
                        ref_table: if kind == 2 { ref_table } else { None },
                        ref_fields: refs,
                        line: constraint_node
                            .child("LigacaoParaOrigem")
                            .and_then(|l| l.attr("ID"))
                            .and_then(num)
                            .filter(|&v| v > 0),
                        on_update: xml_props.str("DdlOnUpdate").unwrap_or_default(),
                        on_delete: xml_props.str("DdlOnDelete").unwrap_or_default(),
                    }
                })
                .collect();
        }
    }

    if node.name == "Legenda" {
        if let Some(items) = node.child("Itens") {
            it.legend = items
                .children_named("ItemLegenda")
                .map(|entry| LegendItem {
                    text: entry.attr("Texto").unwrap_or("").to_string(),
                    color: entry.attr("Cor").and_then(Color::parse_brmodelo),
                    ..LegendItem::default()
                })
                .collect();
        }
    }
    it
}

/// Diagram-level metadata from the `<InfoDiagrama>` node and the root `TIPO` attribute.
pub struct XmlDiagram {
    /// `None` when `TIPO` is missing or unknown.
    pub kind: Option<DiagramKind>,
    pub author: String,
    pub notes: String,
    /// SQL statement separator; only present in logical models.
    pub sql_separator: Option<String>,
    /// Schema prefix for generated SQL; only present in logical models.
    pub sql_prefix: Option<String>,
}

/// Splits a `<DIAGRAMA>` node into its metadata and its elements. `InfoDiagrama` is metadata, every other child is an item.
pub fn read_root(root: &XmlNode) -> (XmlDiagram, Vec<Item<'_>>) {
    let kind = root.attr("TIPO").and_then(DiagramKind::from_brmodelo);
    let mut info = XmlDiagram {
        kind,
        author: String::new(),
        notes: String::new(),
        sql_separator: None,
        sql_prefix: None,
    };
    let mut items = Vec::new();
    for child in &root.children {
        if child.name == "InfoDiagrama" {
            let xml_props = XmlProps(child);
            info.author = xml_props.str("Autores").unwrap_or_default();
            info.notes = xml_props.str("Observacao").unwrap_or_default();
            info.sql_separator = xml_props.str("SeparatorSQL");
            info.sql_prefix = xml_props.str("Prefixo");
            continue;
        }
        items.push(item_of(child));
    }
    (info, items)
}
