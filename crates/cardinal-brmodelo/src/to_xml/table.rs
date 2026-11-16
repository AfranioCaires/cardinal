//! XML for logical tables, fields and constraints.
//!
//! Foreign keys are the delicate part: the brModelo format stores them as `ConstraintOrigem` with source and destination field index lists and a `table,constraint` code that names the referenced key. [`table_el`] reconstructs that code by looking for a non-FK constraint of the parent table with the same field set, falling back to its primary key.

use cardinal_core::*;

use super::shape_content;
use super::writer::{esc_attr, W};

/// Formats field indexes as the brModelo list syntax, for example `[0, 1]`.
pub(super) fn idx_list(v: &[i64]) -> String {
    format!(
        "[{}]",
        v.iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Writes a `Tabela` element with its fields (separator rows only carry a flag) and constraints.
pub(super) fn table_el(w: &mut W, diagram: &Diagram, element: &Element, table: &Table) {
    w.open("Tabela", &[("ID", element.id.0.to_string())]);
    shape_content(w, element, true, true);
    let drawer = |w: &mut W| {
        w.val("Gradiente", true);
        w.val("GradienteStartColor", "0,0,0,255");
        w.val("GradienteEndColor", "204,204,204,255");
    };
    w.val("Delimite", true);
    w.val("Roundrect", 22);
    drawer(w);
    w.val("CorBorda", "0,0,0,255");
    w.val("GDirecao", 0);
    w.val("Alfa", 25);
    w.val("Autosize", true);
    drawer(w);
    w.val("GDirecao", 0);
    w.val("Alfa", 25);
    w.val("ShowDDL", false);
    w.val("ShowInPlain", false);
    w.val("MostrarConstraints", table.show_constraints);
    w.val("PlainIR", false);
    w.open("Campos", &[]);
    for f in &table.fields {
        w.open("Campo", &[]);
        if f.separator {
            w.val("Separador", true);
        } else {
            w.text("Texto", &f.name);
            w.text("Tipo", &f.data_type);
            w.text("Complemento", &f.complement);
            w.text("Dicionario", &f.dictionary);
            w.text("Observacao", &f.notes);
            w.val("Key", f.primary_key);
            w.val("Fkey", f.foreign_key);
            w.val("Unique", f.unique);
        }
        w.close("Campo");
    }
    w.close("Campos");
    w.open("Constraints", &[]);
    for c in &table.constraints {
        w.open("Constraint", &[]);
        w.val("Nome", &c.name);
        w.val("Nomeada", !c.name.is_empty());
        w.val("Tipo", c.kind.brmodelo());
        w.text("Dicionario", "");
        w.text("Observacao", "");
        w.text("DdlOnUpdate", &c.on_update);
        w.text("DdlOnDelete", &c.on_delete);
        let line = c
            .line
            .filter(|l| diagram.get(*l).is_some_and(|x| x.line().is_some()))
            .map(|l| l.0 as i64)
            .unwrap_or(-1);
        w.empty("LigacaoParaOrigem", &[("ID", line.to_string())]);
        let local: Vec<i64> = c.fields.iter().map(|&i| i as i64).collect();
        let (source, target, code) = if c.kind == ConstraintKind::ForeignKey {
            let n = local.len().max(c.referenced_fields.len());
            let mut refs: Vec<i64> = c.referenced_fields.iter().map(|&i| i as i64).collect();
            let mut loc = local.clone();
            refs.resize(n, -1);
            loc.resize(n, -1);
            let code = match c
                .references
                .and_then(|r| diagram.get(r))
                .and_then(|p| p.table().map(|pt| (p.id, pt)))
            {
                Some((pid, pt)) => {
                    let mut want = c.referenced_fields.clone();
                    want.sort_unstable();
                    let same = |k: &Constraint| {
                        let mut f = k.fields.clone();
                        f.sort_unstable();
                        f == want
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
        w.pad();
        w.text.push_str(&format!(
            "<ConstraintOrigem CamposDestino=\"{}\" CamposOrigem=\"{}\" ID=\"{}\"/>",
            esc_attr(&idx_list(&target)),
            esc_attr(&idx_list(&source)),
            esc_attr(&code)
        ));
        w.close("Constraint");
    }
    w.close("Constraints");
    w.close("Tabela");
}
