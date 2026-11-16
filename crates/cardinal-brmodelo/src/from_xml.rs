//! Reads brModelo XML elements into [`Item`](crate::item::Item)s.
//!
//! Properties live in child nodes of the form `<Name Valor="..."/>`, which [`XmlProps`] exposes through [`Props`]. [`item_of`] adds the structure that is not a plain property: line ends and vertices, table fields and constraints, legend entries and nested labels. [`read_root`] splits the `<DIAGRAMA>` node into metadata and items.

use cardinal_core::*;

use crate::item::{is_line_class, Item, Props, RawConstraint};
use cardinal_readers::xml::XmlNode;

/// [`Props`] over an XML element node.
pub struct XmlProps<'a>(pub &'a XmlNode);

fn num(s: &str) -> Option<i64> {
    let text = s.trim();
    text.parse::<i64>()
        .ok()
        .or_else(|| text.parse::<f64>().ok().map(|f| f as i64))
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
        let g = |k| node.attr(k).and_then(num).unwrap_or(0) as f32;
        Some(Rect::new(g("Left"), g("Top"), g("Width"), g("Height")))
    }
    fn card(&self) -> Option<i64> {
        self.int("Card")
    }
}

// Line vertices are stored as the top-left of a 6px handle.
const HANDLE_HALF: f32 = 3.0;

fn index_list(s: Option<&str>) -> Vec<i64> {
    s.unwrap_or("")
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
        if let Some(l) = node.child("Ligacoes") {
            it.ends = Some((
                l.attr("PontaA").and_then(num).unwrap_or(-1),
                l.attr("PontaB").and_then(num).unwrap_or(-1),
            ));
        }
        if let Some(pts) = node.child("Pontos") {
            it.points = pts
                .children_named("Ponto")
                .map(|p| {
                    let g = |k| p.attr(k).and_then(num).unwrap_or(0) as f32;
                    Point::new(g("Left") + HANDLE_HALF, g("Top") + HANDLE_HALF)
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

    for c in &node.children {
        let nested = matches!(
            c.name.as_str(),
            "Cardinalidade"
                | "LogicoCardinalidade"
                | "FluxTexto"
                | "TextoAtividade"
                | "LivreTextoApenso"
                | "Relacionamento"
        );
        if nested && c.attr("ID").is_some() {
            it.children.push(item_of(c));
        }
    }

    if node.name == "Tabela" {
        if let Some(cs) = node.child("Campos") {
            it.fields = cs
                .children_named("Campo")
                .map(|c| {
                    let p = XmlProps(c);
                    Field {
                        name: p.str("Texto").unwrap_or_default(),
                        data_type: p.str("Tipo").unwrap_or_default(),
                        complement: p.str("Complemento").unwrap_or_default(),
                        primary_key: p.bool("Key").unwrap_or(false),
                        foreign_key: p.bool("Fkey").unwrap_or(false),
                        unique: p.bool("Unique").unwrap_or(false),
                        separator: c.child("Separador").is_some(),
                        notes: p.str("Observacao").unwrap_or_default(),
                        dictionary: p.str("Dicionario").unwrap_or_default(),
                        depth: 0,
                        collapsed: false,
                    }
                })
                .collect();
        }
        if let Some(cs) = node.child("Constraints") {
            it.constraints = cs
                .children_named("Constraint")
                .map(|c| {
                    let xml_props = XmlProps(c);
                    let kind = xml_props.int("Tipo").unwrap_or(0);
                    let orig = c.child("ConstraintOrigem");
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
                        line: c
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
                .map(|i| LegendItem {
                    text: i.attr("Texto").unwrap_or("").to_string(),
                    color: i.attr("Cor").and_then(Color::parse_brmodelo),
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
    for c in &root.children {
        if c.name == "InfoDiagrama" {
            let xml_props = XmlProps(c);
            info.author = xml_props.str("Autores").unwrap_or_default();
            info.notes = xml_props.str("Observacao").unwrap_or_default();
            info.sql_separator = xml_props.str("SeparatorSQL");
            info.sql_prefix = xml_props.str("Prefixo");
            continue;
        }
        items.push(item_of(c));
    }
    (info, items)
}
