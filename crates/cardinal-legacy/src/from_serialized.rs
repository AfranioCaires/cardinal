//! Reads `.brM3` object graphs into [`Item`](crate::item::Item)s.
//!
//! The Java classes of brModelo 3 are walked through [`crate::javaser::Obj`]. [`ObjProps`] implements [`Props`] by translating the legacy XML property names to Java field names, so [`crate::item`] never needs to know which format it came from. Enum-valued fields are stored by constant name in a stream and by ordinal in XML; the `ENUMS` table converts between them.
//!
//! Constraint fields refer to `Campo` objects by identity, so [`Ctx`] first indexes every table's fields to turn those references into `(table id, position)` pairs.

use std::collections::HashMap;

use cardinal_core::*;

use crate::item::{card_from_enum, is_line_class, is_nested_class, Item, Props, RawConstraint};
use crate::javaser::{Handle, Obj, Value};

// Enum constants in ordinal order: the XML stores the ordinal, the stream the name.
const ENUMS: &[&[&str]] = &[
    &["tp4Pontos", "tp3Pontos", "tp2Pontos"],
    &["Up", "Right", "Down", "Left", "Horizontal", "Vertical"],
    &["alCentro", "alEsquerda", "alDireita"],
    &["tpCores", "tpLinhas", "tpObjetos"],
    &["C11", "C01", "C1N", "C0N"],
    &["tpEmBranco", "tpNota", "tpRetangulo", "tpRetanguloArred"],
    &["tpPK", "tpUNIQUE", "tpFK"],
    &[
        "tpTexto",
        "tpRetangulo",
        "tpRetanguloArred",
        "tpCirculo",
        "tpLosango",
        "tpDocSimples",
        "tpNota",
        "tpVariosDocumentos",
        "tpComentario",
    ],
];

fn enum_ordinal(c: &str) -> Option<i64> {
    ENUMS
        .iter()
        .find_map(|e| e.iter().position(|x| *x == c))
        .map(|p| p as i64)
}

fn field_name(xml: &str) -> String {
    match xml {
        "Texto" | "Tipo" | "MovimentacaoManual" | "TamanhoAutmatico" => xml.to_string(),
        "Dicionario" => "textoAdicional".into(),
        "CardMinFromString" => "cardMinima".into(),
        "CardMaxFromString" => "cardMaxima".into(),
        "DirecaoFromInspector" => "direcao".into(),
        "Card" => "Card".into(),
        "Key" => "key".into(),
        "Fkey" => "fkey".into(),
        "Unique" => "Unique".into(),
        _ => {
            let mut c = xml.chars();
            match c.next() {
                Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        }
    }
}

/// [`Props`] over a deserialized Java object.
pub struct ObjProps<'s>(pub Obj<'s>);

impl ObjProps<'_> {
    fn raw(&self, xml: &str) -> Option<&Value> {
        self.0.field(&field_name(xml))
    }
}

impl Props for ObjProps<'_> {
    fn str(&self, name: &str) -> Option<String> {
        let v = self.raw(name)?;
        if let Some(s) = self.0.stream.str(v) {
            return Some(s.to_string());
        }
        match name {
            "CardMinFromString" | "CardMaxFromString" => v.as_i64().map(|n| {
                if n < 0 {
                    "n".to_string()
                } else {
                    n.to_string()
                }
            }),
            _ => v.as_i64().map(|n| n.to_string()),
        }
    }
    fn bool(&self, name: &str) -> Option<bool> {
        self.raw(name)?.as_bool()
    }
    fn int(&self, name: &str) -> Option<i64> {
        let v = self.raw(name)?;
        if name == "DirecaoFromInspector" {
            // Inspector encoding: 0 = left, 1 = right; the stream keeps the Direcao enum.
            return self
                .0
                .stream
                .str(v)
                .map(|d| if d == "Left" { 0 } else { 1 });
        }
        v.as_i64()
            .or_else(|| v.as_f64().map(|f| f.round() as i64))
            .or_else(|| self.0.stream.str(v).and_then(enum_ordinal))
    }
    fn color(&self, name: &str) -> Option<Color> {
        let c = self.0.obj_field(&field_name(name))?;
        c.int_field("value").map(|v| Color::from_argb(v as i32))
    }
    fn font(&self) -> Option<(String, i32, f32)> {
        let f = self.0.obj_field("font")?;
        let size = f
            .f64_field("pointSize")
            .or_else(|| f.f64_field("size"))
            .unwrap_or(12.0) as f32;
        Some((
            f.str_field("name").unwrap_or("Arial").to_string(),
            f.int_field("style").unwrap_or(0) as i32,
            size,
        ))
    }
    fn bounds(&self) -> Option<Rect> {
        let g = |k| self.0.int_field(k).map(|v| v as f32);
        Some(Rect::new(g("left")?, g("top")?, g("width")?, g("height")?))
    }
    fn alpha(&self) -> Option<f32> {
        self.0.f64_field("alfa").map(|v| v as f32)
    }
    fn card(&self) -> Option<i64> {
        let v = self.0.field("Card")?;
        self.0.stream.str(v).map(card_from_enum)
    }
}

fn id_of(o: Option<Obj>) -> i64 {
    o.and_then(|o| o.int_field("ID")).unwrap_or(-1)
}

fn objs<'s>(o: Obj<'s>) -> impl Iterator<Item = Obj<'s>> + 's {
    let s = o.stream;
    o.list()
        .into_iter()
        .filter_map(move |v| v.as_handle().map(|h| s.obj(h)))
}

/// Lookup from a serialized `Campo` object to its table id and position, needed to resolve constraint field references.
pub struct Ctx {
    field_slots: HashMap<Handle, (i64, i64)>,
}

impl Ctx {
    /// Indexes the fields of every `Tabela` in `items`.
    pub fn build(items: &[Obj]) -> Self {
        let mut field_slots = HashMap::new();
        for t in items.iter().filter(|o| o.simple_name() == "Tabela") {
            let tid = t.int_field("ID").unwrap_or(-1);
            if let Some(list) = t.obj_field("Campos") {
                for (i, c) in objs(list).enumerate() {
                    field_slots.insert(c.handle, (tid, i as i64));
                }
            }
        }
        Self { field_slots }
    }

    fn field_indexes(&self, list: Option<Obj>) -> (Vec<i64>, Option<i64>) {
        let mut table = None;
        let idx = list
            .map(|l| {
                l.list()
                    .iter()
                    .map(
                        |v| match v.as_handle().and_then(|h| self.field_slots.get(&h)) {
                            Some((t, i)) => {
                                table = Some(*t);
                                *i
                            }
                            None => -1,
                        },
                    )
                    .collect()
            })
            .unwrap_or_default();
        (idx, table)
    }
}

/// Builds the [`Item`] for one serialized element.
///
/// Line vertices are `Ponto` objects whose `em` field names the element they are attached to; the first and last give the line ends. For a specialization, the apex entity is found through the first occupied point's line, taking the end that is not the specialization itself.
pub fn item_of<'s>(o: Obj<'s>, ctx: &Ctx) -> Item<'s> {
    let class = o.simple_name().to_string();
    let mut it = Item::new(
        class.clone(),
        o.int_field("ID").unwrap_or(-1),
        Box::new(ObjProps(o)),
    );

    if is_line_class(&class) {
        if let Some(pts) = o.obj_field("Pontos") {
            let pts: Vec<Obj> = objs(pts).collect();
            it.points = pts
                .iter()
                .map(|p| {
                    let g = |k| p.int_field(k).unwrap_or(0) as f32;
                    Point::new(g("left") + g("width") / 2.0, g("top") + g("height") / 2.0)
                })
                .collect();
            if let (Some(a), Some(b)) = (pts.first(), pts.last()) {
                it.ends = Some((id_of(a.obj_field("em")), id_of(b.obj_field("em"))));
            }
        }
        for f in ["Card", "CardA", "CardB", "texto"] {
            if let Some(c) = o.obj_field(f) {
                it.children.push(item_of(c, ctx));
            }
        }
    }

    if class == "EntidadeAssociativa" {
        if let Some(r) = o.obj_field("interno") {
            it.children.push(item_of(r, ctx));
        }
    }

    if class == "Especializacao" || class == "Uniao" {
        // ocupados[0] is the line end at the apex; the apex entity is the line's other end.
        let apex_pt = o
            .obj_field("ocupados")
            .and_then(|a| a.array_items().and_then(|i| i.first().cloned()))
            .and_then(|v| v.as_handle())
            .map(|h| o.stream.obj(h));
        if let Some(line) = apex_pt.and_then(|p| p.obj_field("linhaDona")) {
            if let Some(pts) = line.obj_field("Pontos") {
                let ends: Vec<i64> = objs(pts).map(|p| id_of(p.obj_field("em"))).collect();
                let me = it.id;
                it.apex = [ends.first(), ends.last()]
                    .into_iter()
                    .flatten()
                    .copied()
                    .find(|&e| e != me && e > 0);
            }
        }
    }

    if class == "Texto" {
        let l = id_of(o.obj_field("LinhaMestre"));
        if l > 0 {
            it.bound_line = Some(l);
        }
    }

    if class == "Tabela" {
        if let Some(list) = o.obj_field("Campos") {
            it.fields = objs(list)
                .map(|c| Field {
                    name: c.str_field("texto").unwrap_or("").to_string(),
                    data_type: c.str_field("tipo").unwrap_or("").to_string(),
                    complement: c.str_field("complemento").unwrap_or("").to_string(),
                    primary_key: c.bool_field("key").unwrap_or(false),
                    foreign_key: c.bool_field("fkey").unwrap_or(false),
                    unique: c.bool_field("Unique").unwrap_or(false),
                    separator: c.bool_field("separador").unwrap_or(false),
                    notes: c.str_field("observacao").unwrap_or("").to_string(),
                    dictionary: c.str_field("dicionario").unwrap_or("").to_string(),
                    depth: 0,
                    collapsed: false,
                })
                .collect();
        }
        if let Some(list) = o.obj_field("Constraints") {
            it.constraints = objs(list)
                .map(|c| {
                    let kind = c
                        .field("tipo")
                        .and_then(|v| o.stream.str(v))
                        .and_then(enum_ordinal)
                        .unwrap_or(0);
                    let (source, source_table) = ctx.field_indexes(c.obj_field("camposDeOrigem"));
                    let (target, _) = ctx.field_indexes(c.obj_field("camposDeDestino"));
                    let ref_table = c
                        .obj_field("constraintOrigem")
                        .and_then(|co| co.obj_field("tabela"))
                        .and_then(|t| t.int_field("ID"))
                        .or(source_table);
                    let (local, refs) = if kind == 2 {
                        (target, source)
                    } else {
                        (source, Vec::new())
                    };
                    RawConstraint {
                        kind,
                        name: c.str_field("nome").unwrap_or("").to_string(),
                        named: c.bool_field("nomeada").unwrap_or(false),
                        local_fields: local,
                        ref_table: if kind == 2 { ref_table } else { None },
                        ref_fields: refs,
                        line: c.obj_field("ligacao").and_then(|l| l.int_field("ID")),
                        on_update: c.str_field("ddlOnUpdate").unwrap_or("").to_string(),
                        on_delete: c.str_field("ddlOnDelete").unwrap_or("").to_string(),
                    }
                })
                .collect();
        }
    }

    if class == "Legenda" {
        if let Some(list) = o.obj_field("Itens") {
            it.legend = objs(list)
                .map(|i| LegendItem {
                    text: i.str_field("texto").unwrap_or("").to_string(),
                    color: i
                        .obj_field("cor")
                        .and_then(|c| c.int_field("value"))
                        .map(|v| Color::from_argb(v as i32)),
                })
                .collect();
        }
    }
    it
}

/// Diagram-level metadata from the `Diagrama` object and its `InfoDiagrama`.
pub struct Brm3Diagram {
    /// `None` when the `tipo` constant is missing or unknown.
    pub kind: Option<DiagramKind>,
    pub author: String,
    pub notes: String,
    /// SQL statement separator; only meaningful in logical models.
    pub sql_separator: Option<String>,
    /// Schema prefix for generated SQL; only meaningful in logical models.
    pub sql_prefix: Option<String>,
}

/// Reads a `Diagrama` object into its metadata and top-level items.
///
/// `ListaDeItens` is flat: cardinality labels, line text and the relationship inside an associative entity also appear in it. They are filtered out here and picked up as children by [`item_of`].
pub fn read_root<'s>(d: Obj<'s>) -> (Brm3Diagram, Vec<Item<'s>>) {
    let kind = d
        .field("tipo")
        .and_then(|v| d.stream.str(v))
        .and_then(DiagramKind::from_legacy);
    let info = d.obj_field("infoDiagrama");
    let meta = Brm3Diagram {
        kind,
        author: info
            .and_then(|i| i.str_field("autores"))
            .unwrap_or("")
            .to_string(),
        notes: info
            .and_then(|i| i.str_field("observacao"))
            .unwrap_or("")
            .to_string(),
        sql_separator: d.str_field("separatorSQL").map(str::to_string),
        sql_prefix: d.str_field("prefixo").map(str::to_string),
    };
    let all: Vec<Obj> = d
        .obj_field("ListaDeItens")
        .map(|l| objs(l).collect())
        .unwrap_or_default();
    let ctx = Ctx::build(&all);
    let items = all
        .into_iter()
        .filter(|o| {
            let c = o.simple_name();
            c != "InfoDiagrama"
                && !is_nested_class(c)
                && !(c == "Relacionamento" && o.obj_field("principal").is_some())
        })
        .map(|o| item_of(o, &ctx))
        .collect();
    (meta, items)
}
