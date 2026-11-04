//! Catalogue of the symbols for flowchart, activity, WBS and free-form diagrams.
//!
//! [`SHAPES`] lists every [`ShapeDef`]. A shape element stores only its `id`; size,
//! drawing style and default text come from here. Each definition also remembers the
//! class name brModelo 3 used, so [`def`] and [`current_id`] accept both and old files load.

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
    /// Text only, with no outline.
    Bare,
}

/// Definition of one catalogue symbol.
#[derive(Clone, Copy, Debug)]
pub struct ShapeDef {
    // Persisted in saved files as `ElementKind::Shape::shape`; renaming one breaks round-trips.
    pub id: &'static str,
    /// Class name in brModelo 3 files, accepted when reading.
    pub legacy_class: &'static str,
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
    legacy_class: &'static str,
    label_key: &'static str,
    glyph: Glyph,
    w: f32,
    h: f32,
    text_key: &'static str,
) -> ShapeDef {
    ShapeDef {
        id,
        legacy_class,
        label_key,
        glyph,
        size: (w, h),
        text_key,
        kind,
    }
}

use DiagramKind::{Activity as A, Flowchart as F, Free as L, Wbs as E};
use Glyph::*;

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
];

/// Finds a shape by current id or legacy class name.
pub fn def(id: &str) -> Option<&'static ShapeDef> {
    SHAPES.iter().find(|d| d.id == id || d.legacy_class == id)
}

/// Normalizes a shape id: legacy class names map to the current id, unknown strings pass through.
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

/// Serde hook that applies [`current_id`] while loading, so saved files migrate silently.
pub(crate) fn deserialize_id<'de, D>(d: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let id = <String as serde::Deserialize>::deserialize(d)?;
    Ok(current_id(&id).to_string())
}

/// The shapes a diagram kind offers, in palette order.
pub fn for_kind(kind: DiagramKind) -> impl Iterator<Item = &'static ShapeDef> {
    SHAPES.iter().filter(move |d| d.kind == kind)
}

/// Glyph of the shape with this id, defaulting to a plain rectangle for unknown ids.
pub fn glyph(id: &str) -> Glyph {
    def(id).map_or(Glyph::Rect, |d| d.glyph)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_every_legacy_kind_has_symbols() {
        let mut seen = std::collections::HashSet::new();
        assert!(SHAPES
            .iter()
            .all(|d| seen.insert(d.id) && seen.insert(d.legacy_class)));
        for k in [
            DiagramKind::Flowchart,
            DiagramKind::Activity,
            DiagramKind::Wbs,
            DiagramKind::Free,
        ] {
            assert!(for_kind(k).count() >= 2, "{k:?}");
        }
    }

    #[test]
    fn legacy_class_names_resolve_to_english_ids() {
        assert_eq!(current_id("FluxDecisao"), "flow_decision");
        assert_eq!(current_id("flow_decision"), "flow_decision");
        assert_eq!(current_id("Unknown"), "Unknown");
        let k: crate::ElementKind =
            serde_json::from_str(r#"{"type":"shape","shape":"LivreLosango"}"#).unwrap();
        assert_eq!(
            k,
            crate::ElementKind::Shape {
                shape: "free_diamond".into()
            }
        );
    }
}
