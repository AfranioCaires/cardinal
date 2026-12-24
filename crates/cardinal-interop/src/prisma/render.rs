//! Prints Prisma schema text from the resolved models and relations.

use cardinal_core::*;
use cardinal_i18n::tr;

use super::naming::{doc_lines, quote};
use super::schema::{Model, Rel};
use super::{PrismaProvider, PrismaVersion};
use crate::graph;

/// Prints the finished schema: header, `datasource`, `generator` and one `model` block per [`Model`].
///
/// Columns are aligned. Version 6 writes `url` in the datasource and the `prisma-client-js` generator; version 7 omits `url` and uses `prisma-client`.
pub(super) fn render(
    diagram: &Diagram,
    provider: PrismaProvider,
    version: PrismaVersion,
    models: &[Model],
    rels: &[Rel],
    skipped: &[String],
) -> String {
    let mut out = tr!(
        "interop.generated_prisma",
        name = diagram.name.replace('\n', " ")
    );
    for name in skipped {
        out.push_str(&tr!("interop.prisma_skipped_table", name = name));
    }
    let (url, generator) = match version {
        PrismaVersion::V6 => (
            "  url      = env(\"DATABASE_URL\")\n",
            "  provider = \"prisma-client-js\"\n",
        ),
        PrismaVersion::V7 => (
            "",
            "  provider = \"prisma-client\"\n  output   = \"../generated/prisma\"\n",
        ),
    };
    if version == PrismaVersion::V7 {
        out.push_str(tr!("interop.prisma_v7_url"));
    }
    out.push_str(&format!(
        "\ndatasource db {{\n  provider = \"{}\"\n{url}}}\n\ngenerator client {{\n{generator}}}\n",
        provider.name()
    ));
    for (mi, model) in models.iter().enumerate() {
        out.push('\n');
        doc_lines(
            &mut out,
            "",
            &graph::describe(&model.el.dictionary, &model.el.notes),
        );
        out.push_str(&format!("model {} {{\n", model.name));
        let mut rows: Vec<(String, String, String, String)> = Vec::new();
        for scalar in &model.scalars {
            let mut attrs = scalar.attrs.clone();
            if let Some(native) = &scalar.ty.native {
                attrs.push(format!("@db.{native}"));
            }
            if scalar.name != scalar.column {
                attrs.push(format!("@map({})", quote(&scalar.column)));
            }
            let ty = format!(
                "{}{}",
                scalar.ty.base,
                if scalar.optional { "?" } else { "" }
            );
            let mut doc = scalar.doc.clone();
            if !scalar.comment.is_empty() {
                doc = if doc.is_empty() {
                    scalar.comment.clone()
                } else {
                    format!("{doc}\n{}", scalar.comment)
                };
            }
            rows.push((scalar.name.clone(), ty, attrs.join(" "), doc));
        }
        relation_rows(&mut rows, mi, models, rels);
        push_rows(&mut out, rows);
        let mut block = model.block.clone();
        if model.name != model.el.text {
            block.push(format!("@@map({})", quote(&model.el.text)));
        }
        if model.ignored {
            out.push_str(tr!("interop.prisma_ignored"));
            block.push("@@ignore".into());
        }
        if !block.is_empty() {
            out.push('\n');
            for attribute in block {
                out.push_str(&format!("  {attribute}\n"));
            }
        }
        out.push_str("}\n");
    }
    out
}

/// Name, type, attributes and docs of one printed field.
pub(super) type Row = (String, String, String, String);

/// Appends the relation fields of the model at `mi`: those holding its foreign keys, then the back references.
pub(super) fn relation_rows(rows: &mut Vec<Row>, mi: usize, models: &[Model], rels: &[Rel]) {
    let Some(model) = models.get(mi) else { return };
    for rel in rels.iter().filter(|r| r.child == mi) {
        let pm = &models[rel.parent];
        let names = |m: &Model, idx: &[usize]| {
            idx.iter()
                .map(|&i| m.scalars[i].name.clone())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let mut args = Vec::new();
        if let Some(name) = &rel.name {
            args.push(quote(name));
        }
        args.push(format!("fields: [{}]", names(model, &rel.fields)));
        args.push(format!("references: [{}]", names(pm, &rel.refs)));
        if let Some(action) = rel.on_delete {
            args.push(format!("onDelete: {action}"));
        }
        if let Some(text) = rel.on_update {
            args.push(format!("onUpdate: {text}"));
        }
        if let Some(mp) = &rel.map {
            args.push(format!("map: {}", quote(mp)));
        }
        let ignore = if pm.ignored && !model.ignored {
            " @ignore"
        } else {
            ""
        };
        rows.push((
            rel.child_field.clone(),
            format!("{}{}", pm.name, if rel.optional { "?" } else { "" }),
            format!("@relation({}){ignore}", args.join(", ")),
            String::new(),
        ));
    }
    for rel in rels.iter().filter(|r| r.parent == mi) {
        let cm = &models[rel.child];
        let ty = if rel.one_to_one {
            format!("{}?", cm.name)
        } else {
            format!("{}[]", cm.name)
        };
        let mut attrs = rel
            .name
            .as_ref()
            .map(|n| format!("@relation({})", quote(n)))
            .unwrap_or_default();
        if cm.ignored && !model.ignored {
            attrs = format!("{attrs} @ignore").trim().to_string();
        }
        rows.push((rel.parent_field.clone(), ty, attrs, String::new()));
    }
}

/// Prints the fields of a model with aligned columns, each under its docs.
pub(super) fn push_rows(out: &mut String, rows: Vec<Row>) {
    let wn = rows.iter().map(|r| r.0.len()).max().unwrap_or(0);
    let wt = rows.iter().map(|r| r.1.len()).max().unwrap_or(0);
    for (name, ty, attrs, doc) in rows {
        doc_lines(out, "  ", &doc);
        let line = format!("  {name:<wn$} {ty:<wt$} {attrs}");
        out.push_str(line.trim_end());
        out.push('\n');
    }
}
