//! XML for logical tables, fields and constraints.
//!
//! Foreign keys are the delicate part: the brModelo format stores them as `ConstraintOrigem` with source and destination field index lists and a `table,constraint` code that names the referenced key. [`table_el`] reconstructs that code by looking for a non-FK constraint of the parent table with the same field set, falling back to its primary key.

use cardinal_core::*;

use super::shape_content;
use super::writer::{esc_attr, W};

/// Formats field indexes as the brModelo list syntax, for example `[0, 1]`.
pub(super) fn idx_list(indexes: &[i64]) -> String {
    format!(
        "[{}]",
        indexes
            .iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Writes a `Tabela` element with its fields (separator rows only carry a flag) and constraints.
pub(super) fn table_el(xml: &mut W, diagram: &Diagram, element: &Element, table: &Table) {
    xml.open("Tabela", &[("ID", element.id.0.to_string())]);
    shape_content(xml, element, true, true);
    let drawer = |xml: &mut W| {
        xml.val("Gradiente", true);
        xml.val("GradienteStartColor", "0,0,0,255");
        xml.val("GradienteEndColor", "204,204,204,255");
    };
    xml.val("Delimite", true);
    xml.val("Roundrect", 22);
    drawer(xml);
    xml.val("CorBorda", "0,0,0,255");
    xml.val("GDirecao", 0);
    xml.val("Alfa", 25);
    xml.val("Autosize", true);
    drawer(xml);
    xml.val("GDirecao", 0);
    xml.val("Alfa", 25);
    xml.val("ShowDDL", false);
    xml.val("ShowInPlain", false);
    xml.val("MostrarConstraints", table.show_constraints);
    xml.val("PlainIR", false);
    xml.open("Campos", &[]);
    for field in &table.fields {
        xml.open("Campo", &[]);
        if field.separator {
            xml.val("Separador", true);
        } else {
            xml.text("Texto", &field.name);
            xml.text("Tipo", &field.data_type);
            xml.text("Complemento", &field.complement);
            xml.text("Dicionario", &field.dictionary);
            xml.text("Observacao", &field.notes);
            xml.val("Key", field.primary_key);
            xml.val("Fkey", field.foreign_key);
            xml.val("Unique", field.unique);
        }
        xml.close("Campo");
    }
    xml.close("Campos");
    xml.open("Constraints", &[]);
    for constraint in &table.constraints {
        xml.open("Constraint", &[]);
        xml.val("Nome", &constraint.name);
        xml.val("Nomeada", !constraint.name.is_empty());
        xml.val("Tipo", constraint.kind.brmodelo());
        xml.text("Dicionario", "");
        xml.text("Observacao", "");
        xml.text("DdlOnUpdate", &constraint.on_update);
        xml.text("DdlOnDelete", &constraint.on_delete);
        let line = constraint
            .line
            .filter(|l| diagram.get(*l).is_some_and(|x| x.line().is_some()))
            .map(|l| l.0 as i64)
            .unwrap_or(-1);
        xml.empty("LigacaoParaOrigem", &[("ID", line.to_string())]);
        let local: Vec<i64> = constraint.fields.iter().map(|&i| i as i64).collect();
        let (source, target, code) = if constraint.kind == ConstraintKind::ForeignKey {
            let len = local.len().max(constraint.referenced_fields.len());
            let mut refs: Vec<i64> = constraint
                .referenced_fields
                .iter()
                .map(|&i| i as i64)
                .collect();
            let mut loc = local;
            refs.resize(len, -1);
            loc.resize(len, -1);
            let code = match constraint
                .references
                .and_then(|r| diagram.get(r))
                .and_then(|p| p.table().map(|pt| (p.id, pt)))
            {
                Some((pid, pt)) => {
                    let mut want = constraint.referenced_fields.clone();
                    want.sort_unstable();
                    let same = |candidate: &Constraint| {
                        let mut fields = candidate.fields.clone();
                        fields.sort_unstable();
                        fields == want
                    };
                    let idx = pt
                        .constraints
                        .iter()
                        .position(|k| k.kind != ConstraintKind::ForeignKey && same(k))
                        .or_else(|| {
                            pt.constraints
                                .iter()
                                .position(|k| k.kind == ConstraintKind::PrimaryKey)
                        })
                        .map(|i| i as i64)
                        .unwrap_or(-1);
                    format!("{},{idx}", pid.0)
                }
                None => "-1,-1".into(),
            };
            (refs, loc, code)
        } else {
            (local.clone(), vec![-1; local.len().max(1)], "-1,-1".into())
        };
        xml.pad();
        xml.text.push_str(&format!(
            "<ConstraintOrigem CamposDestino=\"{}\" CamposOrigem=\"{}\" ID=\"{}\"/>",
            esc_attr(&idx_list(&target)),
            esc_attr(&idx_list(&source)),
            esc_attr(&code)
        ));
        xml.close("Constraint");
    }
    xml.close("Constraints");
    xml.close("Tabela");
}
