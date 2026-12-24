//! Blocks that read the project's models when the document is laid out: the data dictionary, the DDL, the model
//! check, the entity list and the ADR table.
//!
//! [`resolve`] turns one into neutral [`Part`]s, so the Typst writer and the Markdown writer draw the same content.
//! A block that cannot be drawn (no model yet, a removed model, a model of another kind) resolves to a lone
//! [`Part::Placeholder`].

use std::collections::BTreeSet;

use cardinal_analysis::{validate, Config, RuleId};
use cardinal_core::model::{
    Complement, Constraint, ConstraintKind, Diagram, DiagramKind, ElementKind,
};
use cardinal_core::paper::{linked, BlockKind, Linked, Paper};
use cardinal_core::project::{ModelId, Project};
use cardinal_sql::{Dialect, Options};

use crate::markup::{string, typst_table};
use crate::Labels;

/// The project setting that holds the SQL dialect a model is exported to.
pub const SQL_TARGET_SETTING: &str = "sql_target";

/// The project setting that holds the model check rules switched off.
pub const DISABLED_RULES_SETTING: &str = "disabled_rules";

const ADR_PREFIX: &str = "ADR-";

/// Words the live blocks print, in the reader's language.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveLabels {
    /// Placeholders of a block that links to no model yet (or, for decisions, finds none).
    pub dictionary: String,
    pub ddl: String,
    pub check: String,
    pub entities: String,
    pub decisions: String,
    /// Placeholder of a block whose model was removed.
    pub missing_model: String,
    /// Placeholder of a block whose model is of a kind it cannot read.
    pub wrong_model: String,
    /// Said when the model check finds nothing.
    pub no_issues: String,
    pub column: String,
    pub data_type: String,
    pub nullability: String,
    pub key: String,
    pub default: String,
    pub comment: String,
    pub entity: String,
    pub description: String,
    pub columns: String,
    pub attributes: String,
    pub severity: String,
    pub element: String,
    pub issue: String,
    pub decision: String,
    pub summary: String,
}

/// What a live block shows, before it is written as Typst or Markdown.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Part {
    Placeholder(String),
    Title(String),
    Text(String),
    Table {
        header: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Code {
        lang: &'static str,
        text: String,
    },
}

/// The parts of a live block, or `None` when `kind` is not one.
pub(crate) fn resolve(
    kind: &BlockKind,
    paper: &Paper,
    project: &Project,
    labels: &Labels,
) -> Option<Vec<Part>> {
    let words = &labels.live;
    let parts = match kind {
        BlockKind::Adr => decisions(paper, words),
        BlockKind::Dictionary { model } => on_model(
            project,
            model,
            &words.dictionary,
            words,
            &[DiagramKind::Logical],
            |diagram| dictionary(diagram, words),
        ),
        BlockKind::Ddl { model, dialect } => on_model(
            project,
            model,
            &words.ddl,
            words,
            &[DiagramKind::Logical],
            |diagram| ddl(project, diagram, dialect),
        ),
        BlockKind::Check { model } => on_model(
            project,
            model,
            &words.check,
            words,
            &[DiagramKind::Conceptual, DiagramKind::Logical],
            |diagram| check(project, diagram, words),
        ),
        BlockKind::Entities { model } => on_model(
            project,
            model,
            &words.entities,
            words,
            &[DiagramKind::Conceptual, DiagramKind::Logical],
            |diagram| entities(diagram, words),
        ),
        _ => return None,
    };
    Some(parts)
}

/// Runs `build` on the model `model` points at when it is one of `kinds`; otherwise a placeholder says why not.
fn on_model(
    project: &Project,
    model: &ModelId,
    empty: &str,
    words: &LiveLabels,
    kinds: &[DiagramKind],
    build: impl FnOnce(&Diagram) -> Vec<Part>,
) -> Vec<Part> {
    if model.0.is_empty() {
        return placeholder(empty);
    }
    let Linked::Found(found) = linked(project, model) else {
        return placeholder(&words.missing_model);
    };
    if !kinds.contains(&found.diagram.kind) {
        return placeholder(&words.wrong_model);
    }
    let parts = build(&found.diagram);
    if parts.is_empty() {
        return placeholder(empty);
    }
    parts
}

fn placeholder(label: &str) -> Vec<Part> {
    vec![Part::Placeholder(label.to_string())]
}

fn describe(texts: &[&str]) -> String {
    let texts: Vec<&str> = texts
        .iter()
        .map(|text| text.trim())
        .filter(|text| !text.is_empty())
        .collect();
    texts.join(" ")
}

fn dictionary(diagram: &Diagram, words: &LiveLabels) -> Vec<Part> {
    let mut parts = Vec::new();
    for element in &diagram.elements {
        let ElementKind::Table(table) = &element.kind else {
            continue;
        };
        parts.push(Part::Title(element.text.clone()));
        let description = describe(&[&element.dictionary, &element.notes]);
        if !description.is_empty() {
            parts.push(Part::Text(description));
        }
        let primary = table.primary_key();
        let rows = table
            .columns()
            .map(|(i, field)| {
                let complement = Complement::parse(&field.complement);
                vec![
                    field.name.clone(),
                    field.data_type.trim().to_string(),
                    if field.not_null() { "NOT NULL" } else { "NULL" }.to_string(),
                    keys(
                        diagram,
                        &table.constraints,
                        &primary,
                        i,
                        field.foreign_key,
                        field.unique,
                    ),
                    complement.default.unwrap_or_default(),
                    describe(&[&field.dictionary, &field.notes]),
                ]
            })
            .collect();
        parts.push(Part::Table {
            header: vec![
                words.column.clone(),
                words.data_type.clone(),
                words.nullability.clone(),
                words.key.clone(),
                words.default.clone(),
                words.comment.clone(),
            ],
            rows,
        });
    }
    parts
}

/// The key markers of column `column`: `PK`, `FK → table.column` for each foreign key it is part of, and `UQ`.
fn keys(
    diagram: &Diagram,
    constraints: &[Constraint],
    primary: &BTreeSet<usize>,
    column: usize,
    flagged_foreign: bool,
    unique: bool,
) -> String {
    let mut keys = Vec::new();
    if primary.contains(&column) {
        keys.push("PK".to_string());
    }
    let targets: Vec<String> = constraints
        .iter()
        .filter(|c| c.kind == ConstraintKind::ForeignKey)
        .filter_map(|constraint| {
            let at = constraint.fields.iter().position(|&f| f == column)?;
            Some(target(diagram, constraint, at))
        })
        .collect();
    if targets.is_empty() && flagged_foreign {
        keys.push("FK".to_string());
    }
    keys.extend(targets.into_iter().map(|target| format!("FK → {target}")));
    if unique {
        keys.push("UQ".to_string());
    }
    keys.join(", ")
}

/// `table.column` that position `at` of foreign key `constraint` points at.
fn target(diagram: &Diagram, constraint: &Constraint, at: usize) -> String {
    let Some(parent) = constraint.references.and_then(|id| diagram.get(id)) else {
        return "?".to_string();
    };
    let column = constraint
        .referenced_fields
        .get(at)
        .and_then(|&j| parent.table()?.fields.get(j));
    match column {
        Some(field) => format!("{}.{}", parent.text, field.name),
        None => parent.text.clone(),
    }
}

fn ddl(project: &Project, diagram: &Diagram, dialect: &str) -> Vec<Part> {
    let own = project
        .settings
        .get(SQL_TARGET_SETTING)
        .and_then(|value| value.as_str())
        .and_then(Dialect::from_name);
    let dialect = Dialect::from_name(dialect)
        .or(own)
        .unwrap_or(Dialect::PostgreSql);
    let script = cardinal_sql::generate(diagram, dialect, &Options::default());
    vec![Part::Code {
        lang: "sql",
        text: script.text.trim_end().to_string(),
    }]
}

fn check(project: &Project, diagram: &Diagram, words: &LiveLabels) -> Vec<Part> {
    let disabled = project
        .settings
        .get(DISABLED_RULES_SETTING)
        .and_then(|value| value.as_array())
        .into_iter()
        .flatten()
        .filter_map(|value| value.as_str())
        .filter_map(RuleId::from_str_id)
        .collect();
    let findings = validate(diagram, &Config { disabled });
    if findings.is_empty() {
        return vec![Part::Text(words.no_issues.clone())];
    }
    let rows = findings
        .iter()
        .map(|finding| {
            let names: Vec<&str> = finding
                .elements
                .iter()
                .filter_map(|id| diagram.get(*id))
                .map(|element| element.text.trim())
                .filter(|name| !name.is_empty())
                .collect();
            vec![
                finding.severity.label().to_string(),
                names.join(", "),
                finding.message.clone(),
            ]
        })
        .collect();
    vec![Part::Table {
        header: vec![
            words.severity.clone(),
            words.element.clone(),
            words.issue.clone(),
        ],
        rows,
    }]
}

fn entities(diagram: &Diagram, words: &LiveLabels) -> Vec<Part> {
    let rows: Vec<Vec<String>> = diagram
        .elements
        .iter()
        .filter_map(|element| {
            let count = match &element.kind {
                ElementKind::Table(table) => table.columns().count(),
                kind if kind.is_entity() => diagram
                    .elements
                    .iter()
                    .filter(|other| matches!(other.kind, ElementKind::Attribute(_)))
                    .filter(|other| diagram.attribute_root(other.id) == Some(element.id))
                    .count(),
                _ => return None,
            };
            Some(vec![
                element.text.clone(),
                describe(&[&element.dictionary, &element.notes]),
                count.to_string(),
            ])
        })
        .collect();
    if rows.is_empty() {
        return Vec::new();
    }
    let count = match diagram.kind {
        DiagramKind::Logical => &words.columns,
        _ => &words.attributes,
    };
    vec![Part::Table {
        header: vec![
            words.entity.clone(),
            words.description.clone(),
            count.clone(),
        ],
        rows,
    }]
}

/// The table of the paper's `> *ADR-007 · Title.* Summary` quotes: code, title and summary.
fn decisions(paper: &Paper, words: &LiveLabels) -> Vec<Part> {
    let rows: Vec<Vec<String>> = paper
        .blocks
        .iter()
        .filter_map(|block| decision(&block.kind))
        .collect();
    if rows.is_empty() {
        return placeholder(&words.decisions);
    }
    vec![Part::Table {
        header: vec![
            ADR_PREFIX.trim_end_matches('-').to_string(),
            words.decision.clone(),
            words.summary.clone(),
        ],
        rows,
    }]
}

fn decision(kind: &BlockKind) -> Option<Vec<String>> {
    let BlockKind::Quote { text } = kind else {
        return None;
    };
    let lead = text
        .spans
        .iter()
        .find(|span| span.start == 0 && span.italic == Some(true))?;
    let heading = text.text.get(..lead.end)?.trim_end_matches('.');
    if !heading.starts_with(ADR_PREFIX) {
        return None;
    }
    let (code, title) = heading
        .split_once('·')
        .map_or((heading, ""), |(code, title)| (code.trim(), title.trim()));
    let plain = text.without_notes();
    let summary = plain.get(lead.end..)?.trim();
    Some(vec![
        code.to_string(),
        title.to_string(),
        summary.to_string(),
    ])
}

/// The Typst of `parts`, one paragraph or figure after another.
pub(crate) fn typst(parts: &[Part]) -> String {
    let content = |text: &str| format!("#{}", string(text));
    let blocks: Vec<String> = parts
        .iter()
        .map(|part| match part {
            Part::Placeholder(label) => format!("#placeholder({})", string(label)),
            Part::Title(text) => format!(
                "#block(sticky: true)[#text(weight: \"semibold\")[{}]]",
                content(text)
            ),
            Part::Text(text) => content(text),
            Part::Table { header, rows } => typst_table(
                header.len(),
                std::iter::once(header)
                    .chain(rows)
                    .map(|row| row.iter().map(|cell| content(cell)).collect())
                    .collect(),
            ),
            Part::Code { lang, text } => {
                format!(
                    "#raw(block: true, lang: {}, {})",
                    string(lang),
                    string(text)
                )
            }
        })
        .collect();
    blocks.join("\n\n")
}

/// The Markdown lines of a live block: its content, or the directive that stands for it when it has none.
pub(crate) fn markdown(
    kind: &BlockKind,
    paper: &Paper,
    project: &Project,
    labels: &Labels,
) -> Vec<String> {
    let parts = resolve(kind, paper, project, labels).unwrap_or_default();
    if matches!(parts.as_slice(), [Part::Placeholder(_)]) {
        return vec![directive(kind, project)];
    }
    let mut lines = Vec::new();
    for part in &parts {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        match part {
            Part::Placeholder(label) => lines.push(label.clone()),
            Part::Title(text) => lines.push(format!("**{text}**")),
            Part::Text(text) => lines.extend(text.lines().map(str::to_string)),
            Part::Table { header, rows } => lines.extend(crate::markdown_out::pipe_table(
                std::iter::once(header).chain(rows).cloned().collect(),
            )),
            Part::Code { lang, text } => {
                lines.push(format!("```{lang}"));
                lines.extend(text.split('\n').map(str::to_string));
                lines.push("```".to_string());
            }
        }
    }
    lines
}

/// `::dictionary Model`, the line that stands for a live block in Markdown.
fn directive(kind: &BlockKind, project: &Project) -> String {
    let name = match kind {
        BlockKind::Dictionary { .. } => "::dictionary",
        BlockKind::Ddl { .. } => "::ddl",
        BlockKind::Check { .. } => "::check",
        BlockKind::Entities { .. } => "::entities",
        _ => "::adr",
    };
    let mut line = name.to_string();
    let found = kind
        .linked_model()
        .filter(|model| !model.0.is_empty())
        .and_then(|model| match linked(project, model) {
            Linked::Found(found) => Some(found),
            Linked::Missing => None,
        });
    if let Some(found) = found {
        line.push(' ');
        line.push_str(&found.diagram.name);
    }
    if let BlockKind::Ddl { dialect, .. } = kind {
        if !dialect.is_empty() {
            line.push(' ');
            line.push_str(dialect);
        }
    }
    line
}
