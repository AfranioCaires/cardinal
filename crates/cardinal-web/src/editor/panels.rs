//! The panels of the desktop editor's right strip past the properties: layers, comments, the model check, SQL and
//! the diagram as text.

use cardinal_analysis::{group_by_severity, repair, validate, Finding, RuleId, Severity};
use cardinal_core::kinds::SidePanel;
use cardinal_core::DiagramKind;
use cardinal_core::{ElementId, LayerId};
use cardinal_editor::comments::{self, rfc3339, when};
use cardinal_editor::sql::{
    self, last_snapshot, prisma_options, script, target_of, Target, DIALECT_KEY,
    PRISMA_PROVIDER_KEY, PRISMA_VERSION_KEY,
};
use cardinal_editor::text_form::{self, lacks_text_form, languages, writable, TextLanguage};
use cardinal_editor::{check, normalize};
use cardinal_i18n::{tr, tr_n};
use cardinal_interop::{PrismaProvider, PrismaVersion};
use serde::Serialize;

use super::desk::Tone;
use super::Board;

/// One layer of the Layers panel, front first.
#[derive(Serialize, Debug)]
pub struct LayerRow {
    id: u32,
    name: String,
    hidden: bool,
    locked: bool,
    count: usize,
    active: bool,
}

/// One comment, or one reply of a thread.
#[derive(Serialize, Debug)]
pub struct Note {
    id: u32,
    author: String,
    when: String,
    text: String,
}

/// A thread of the Comments panel.
#[derive(Serialize, Debug)]
pub struct Thread {
    #[serde(flatten)]
    first: Note,
    resolved: bool,
    /// What it is pinned to, when the list shows the whole model.
    on: Option<String>,
    replies: Vec<Note>,
}

/// What the Comments panel shows.
#[derive(Serialize, Debug)]
pub struct Comments {
    scope: String,
    /// What a new comment is pinned to: the one selected element, or the model.
    target: String,
    resolved: usize,
    empty: Option<&'static str>,
    threads: Vec<Thread>,
}

/// A finding of the Check panel.
#[derive(Serialize, Debug)]
pub struct CheckRow {
    index: usize,
    message: String,
    why: String,
    /// The label of its one-click repair.
    fix: Option<&'static str>,
    /// Whether the repair asks for a data type.
    types: bool,
}

/// A group of findings of one severity.
#[derive(Serialize, Debug)]
pub struct CheckGroup {
    severity: &'static str,
    title: &'static str,
    findings: Vec<CheckRow>,
}

/// A rule the Check panel can switch on and off.
#[derive(Serialize, Debug)]
pub struct RuleRow {
    id: &'static str,
    title: &'static str,
    on: bool,
}

/// What the Check panel shows.
#[derive(Serialize, Debug)]
pub struct CheckPanel {
    /// Whether the normalization workbench is offered, for relational models.
    relational: bool,
    summary: Option<String>,
    groups: Vec<CheckGroup>,
    rules: Vec<RuleRow>,
    types: [&'static str; 4],
}

/// What the SQL panel shows.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SqlPanel {
    /// The name and label of every target.
    targets: Vec<(&'static str, &'static str)>,
    target: &'static str,
    /// The extension of a file the script is saved to.
    ext: &'static str,
    text: String,
    problems: Vec<SqlProblem>,
    /// How many problems there are, as the panel heads them.
    heading: Option<String>,
    /// Whether any problem is an error, which opens the list at first.
    errors: bool,
    /// Whether problems offer fixes, which only a logical model takes.
    fixable: bool,
    /// The label of the version a migration starts from, when the target is SQL and one was marked.
    version: Option<String>,
    /// Whether the script is the migration from that version.
    migration: bool,
    /// Prisma's version (`6` or `7`) and provider, with the providers offered, for the Prisma 7 target.
    prisma: Option<PrismaChoice>,
}

/// One problem of the SQL panel and the fixes it offers, as `(fix, label)`.
#[derive(Serialize, Debug)]
pub struct SqlProblem {
    message: String,
    /// `error`, `warning` or `info`.
    severity: &'static str,
    fixes: Vec<(String, String)>,
}

/// The Prisma options of the SQL panel.
#[derive(Serialize, Debug)]
pub struct PrismaChoice {
    version: &'static str,
    provider: usize,
    providers: Vec<&'static str>,
}

/// What the normalization workbench shows for a typed schema.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FdPanel {
    /// Why the text could not be analysed; the rest is empty then.
    error: Option<String>,
    /// The highest normal form, such as `2NF`.
    form: String,
    /// The candidate keys, as a line.
    keys: String,
    /// Each violation: its chain, the rule it breaks and how to fix it.
    problems: Vec<(String, String, String)>,
    /// The proposed 3NF relations, each as its key and its other columns; empty when the schema is in 3NF.
    relations: Vec<(String, String)>,
    /// The label of the button that splits the table, when there is one to split.
    apply: Option<String>,
}

/// The table the normalization workbench starts from, and its dependency text.
#[derive(Serialize, Debug)]
pub struct FdStart {
    table: u32,
    text: String,
}

/// The data types a column without one is offered.
const FIX_TYPES: [&str; 4] = ["INTEGER", "VARCHAR(100)", "DATE", "DECIMAL(10,2)"];

/// What the Text panel shows.
#[derive(Serialize, Debug)]
pub struct TextPanel {
    languages: Vec<&'static str>,
    language: &'static str,
    text: String,
    writable: bool,
    hint: Option<&'static str>,
}

fn panel_name(panel: SidePanel) -> &'static str {
    match panel {
        SidePanel::Inspector => "properties",
        SidePanel::Layers => "layers",
        SidePanel::Comments => "comments",
        SidePanel::Sql => "sql",
        SidePanel::Check => "check",
        SidePanel::Text => "text",
    }
}

fn language_name(language: TextLanguage) -> &'static str {
    match language {
        TextLanguage::Model => "Cardinal",
        TextLanguage::Mermaid => "Mermaid",
        TextLanguage::Eraser => "Eraser",
    }
}

fn severity_name(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Hint => "hint",
    }
}

impl Board {
    /// The panels the right strip offers for this diagram, in its order.
    pub fn side_panels(&self) -> Vec<&'static str> {
        self.doc
            .diagram
            .kind
            .side_panels()
            .map(panel_name)
            .collect()
    }

    /// The layers, front first, with how many shapes each holds.
    pub fn layers(&self) -> Vec<LayerRow> {
        let diagram = &self.doc.diagram;
        let active = self
            .doc
            .layer
            .filter(|c| diagram.layers.iter().any(|l| l.id == *c))
            .or_else(|| diagram.layers.first().map(|l| l.id));
        let count = |index: usize| {
            diagram
                .elements
                .iter()
                .filter(|e| e.kind.is_box() && diagram.layer_index(e) == index)
                .count()
        };
        diagram
            .layers
            .iter()
            .enumerate()
            .rev()
            .map(|(index, layer)| LayerRow {
                id: layer.id.0,
                name: layer.name.clone(),
                hidden: layer.hidden,
                locked: layer.locked,
                count: count(index),
                active: Some(layer.id) == active,
            })
            .collect()
    }

    /// Runs `op` of the Layers panel on layer `id`: `add`, `visible`, `lock`, `rename` to `value`, `up`, `down`,
    /// `delete`, `activate` or `moveHere` for the selection. Returns whether it changed anything.
    pub fn layer(&mut self, op: &str, id: u32, value: &str) -> bool {
        let id = LayerId(id);
        let known = self.doc.diagram.layers.iter().any(|l| l.id == id);
        match op {
            "add" => {
                let number = self.doc.diagram.layers.len().max(1) + 1;
                let name = tr!("side.layer_n", n = number);
                let mut made = None;
                self.edit_layers(tr!("side.edit.add_layer"), |diagram| {
                    made = Some(diagram.add_layer(&name, tr!("side.layer_base")))
                });
                self.doc.layer = made;
                true
            }
            _ if !known => false,
            "visible" | "lock" => {
                let label = if op == "visible" {
                    tr!("side.edit.layer_visibility")
                } else {
                    tr!("side.edit.layer_lock")
                };
                self.edit_layers(label, |diagram| {
                    if let Some(layer) = diagram.layers.iter_mut().find(|l| l.id == id) {
                        if op == "visible" {
                            layer.hidden = !layer.hidden;
                        } else {
                            layer.locked = !layer.locked;
                        }
                    }
                });
                true
            }
            "rename" => {
                let name = value.trim().to_string();
                if name.is_empty() {
                    return false;
                }
                self.edit_layers(tr!("side.edit.rename_layer"), |diagram| {
                    if let Some(layer) = diagram.layers.iter_mut().find(|l| l.id == id) {
                        layer.name = name;
                    }
                });
                true
            }
            "up" | "down" => {
                self.edit_layers(tr!("side.edit.move_layer"), |diagram| {
                    diagram.shift_layer(id, op == "down")
                });
                true
            }
            "delete" => {
                self.edit_layers(tr!("side.edit.delete_layer"), |diagram| {
                    diagram.remove_layer(id)
                });
                true
            }
            "activate" => {
                self.doc.layer = Some(id);
                true
            }
            "moveHere" => {
                let ids = self.doc.selection.clone();
                if ids.is_empty() {
                    return false;
                }
                self.edit_layers(tr!("side.edit.move_to_layer"), |diagram| {
                    diagram.move_to_layer(&ids, id)
                });
                true
            }
            _ => false,
        }
    }

    /// Runs `change` as one undo step named `label`, then drops from the selection what can no longer be picked.
    fn edit_layers(&mut self, label: &str, change: impl FnOnce(&mut cardinal_core::Diagram)) {
        self.doc.edit(label, change);
        let diagram = &self.doc.diagram;
        let kept: Vec<ElementId> = self
            .doc
            .selection
            .iter()
            .copied()
            .filter(|id| diagram.get(*id).is_some_and(|e| diagram.pickable(e)))
            .collect();
        self.doc.select(kept);
    }

    /// What the Comments panel shows at Unix second `now`.
    pub fn comments(&self, show_resolved: bool, now: u64) -> Comments {
        let doc = &self.doc;
        let threads = comments::threads(doc, show_resolved);
        let name = |id: Option<ElementId>| {
            id.and_then(|id| doc.diagram.get(id))
                .map(|e| match e.text.trim() {
                    "" => e.kind.label().to_string(),
                    text => text.replace('\n', " "),
                })
        };
        let focus = name(threads.focus);
        let note = |c: &cardinal_core::project::Comment| Note {
            id: c.id,
            author: if c.author.is_empty() {
                tr!("comments.anonymous").to_string()
            } else {
                c.author.clone()
            },
            when: when(&c.created, now),
            text: c.text.clone(),
        };
        let all = &doc.project_ref().comments;
        Comments {
            scope: match &focus {
                Some(name) => tr!("comments.scope_element", name = name),
                None => tr!("comments.scope_model").to_string(),
            },
            target: match &focus {
                Some(name) => tr!("comments.comment_on", name = name),
                None => tr!("comments.comment_model").to_string(),
            },
            resolved: threads.resolved,
            empty: threads
                .shown
                .is_empty()
                .then(|| match (threads.focus, threads.resolved) {
                    (_, 1..) => tr!("comments.empty_open"),
                    (Some(_), _) => tr!("comments.empty_element"),
                    (None, _) => tr!("comments.empty_model"),
                }),
            threads: threads
                .shown
                .iter()
                .filter_map(|id| all.iter().find(|c| c.id == *id))
                .map(|c| Thread {
                    first: note(c),
                    resolved: c.resolved,
                    on: threads
                        .focus
                        .is_none()
                        .then(|| {
                            name(c.element)
                                .map(|n| tr!("comments.on_element", name = n))
                                .or(c.at.map(|_| tr!("comments.on_diagram").to_string()))
                        })
                        .flatten(),
                    replies: comments::replies(doc, c.id).into_iter().map(note).collect(),
                })
                .collect(),
        }
    }

    /// Runs `op` of the Comments panel: `post` `text` by `author` (as a reply to `id` when it is not zero),
    /// `resolve` or reopen thread `id`, or `delete` it with its replies. `now` is the Unix second it happens at.
    pub fn comment(&mut self, op: &str, id: u32, text: &str, author: &str, now: u64) -> bool {
        match op {
            "post" => {
                if text.trim().is_empty() {
                    return false;
                }
                let element = match self.doc.selection.as_slice() {
                    [one] => Some(*one),
                    _ => None,
                };
                let reply_to = (id != 0).then_some(id);
                comments::post(&mut self.doc, text, author, reply_to, element, rfc3339(now));
                true
            }
            "resolve" => {
                comments::edit(&mut self.doc, id, |c| c.resolved = !c.resolved);
                true
            }
            "delete" => {
                comments::delete(&mut self.doc, id);
                self.say(tr!("comments.deleted"), Tone::Info);
                true
            }
            _ => false,
        }
    }

    fn findings(&self) -> Vec<Finding> {
        let config = check::config(&self.doc.project_ref().settings);
        validate(&self.doc.diagram, &config)
    }

    /// What the Check panel shows: the findings by severity and the rules that apply to this kind of diagram.
    pub fn check(&self) -> CheckPanel {
        let findings = self.findings();
        let config = check::config(&self.doc.project_ref().settings);
        let count = |wanted: Severity| findings.iter().filter(|f| f.severity == wanted).count();
        let mut index = 0;
        let groups = group_by_severity(&findings)
            .into_iter()
            .map(|(severity, group)| CheckGroup {
                severity: severity_name(severity),
                title: match severity {
                    Severity::Error => tr!("check.group_errors"),
                    Severity::Warning => tr!("check.group_warnings"),
                    Severity::Hint => tr!("check.group_hints"),
                },
                findings: group
                    .into_iter()
                    .map(|finding| {
                        let at = findings
                            .iter()
                            .position(|f| std::ptr::eq(f, finding))
                            .unwrap_or(index);
                        index += 1;
                        CheckRow {
                            index: at,
                            message: finding.message.clone(),
                            why: finding.why.clone(),
                            fix: finding
                                .fix
                                .filter(|_| !finding.elements.is_empty())
                                .map(|fix| fix.label()),
                            types: matches!(
                                finding.fix,
                                Some(cardinal_analysis::Fix::SetFieldType { .. })
                            ),
                        }
                    })
                    .collect(),
            })
            .collect();
        let kind = self.doc.diagram.kind;
        CheckPanel {
            relational: self.doc.diagram.kind.is_relational(),
            summary: (!findings.is_empty()).then(|| {
                tr!(
                    "check.summary",
                    errors = count(Severity::Error),
                    warnings = count(Severity::Warning),
                    hints = count(Severity::Hint)
                )
            }),
            groups,
            rules: RuleId::all()
                .iter()
                .copied()
                .filter(|rule| rule.scope().applies_to(kind))
                .map(|rule| RuleRow {
                    id: rule.as_str(),
                    title: rule.title(),
                    on: config.enabled(rule),
                })
                .collect(),
            types: cardinal_analysis::FIELD_TYPES,
        }
    }

    /// Selects what finding `index` is about and shows it.
    pub fn check_select(&mut self, index: usize) {
        let Some(finding) = self.findings().into_iter().nth(index) else {
            return;
        };
        let ids: Vec<ElementId> = finding
            .elements
            .into_iter()
            .filter(|id| self.doc.diagram.get(*id).is_some())
            .collect();
        if ids.is_empty() {
            return;
        }
        self.doc.select(ids);
        self.reveal_selection();
    }

    /// Repairs finding `index` in one step; a field without a type gets `data_type`.
    pub fn check_fix(&mut self, index: usize, data_type: &str) -> bool {
        let Some(finding) = self.findings().into_iter().nth(index) else {
            return false;
        };
        let (Some(fix), Some(target)) = (finding.fix, finding.elements.first().copied()) else {
            return false;
        };
        self.doc.edit(fix.label(), |diagram| {
            repair(diagram, target, fix, data_type)
        });
        true
    }

    /// Switches rule `id` of the Check panel off or back on.
    pub fn check_rule(&mut self, id: &str) -> bool {
        let Some(rule) = RuleId::from_str_id(id) else {
            return false;
        };
        check::toggle_rule(&mut self.doc, rule);
        true
    }

    /// What the SQL panel shows: the script for the project's target, or with `migration` the changes since the
    /// version last marked, and what is wrong with the model.
    pub fn sql(&self, migration: bool) -> SqlPanel {
        let target = target_of(&self.doc);
        let version = last_snapshot(&self.doc)
            .filter(|_| matches!(target, Target::Sql(_)))
            .map(|s| s.label.clone());
        let migration = migration && version.is_some();
        let ddl = script(&self.doc, migration);
        let fixable = self.doc.diagram.kind == DiagramKind::Logical;
        let errors = ddl
            .problems
            .iter()
            .filter(|p| p.severity == cardinal_sql::Severity::Error)
            .count();
        let count = ddl.problems.len();
        let prisma = (target == Target::Prisma).then(|| {
            let (provider, version) = prisma_options(&self.doc);
            PrismaChoice {
                version: if version == PrismaVersion::V6 {
                    "6"
                } else {
                    "7"
                },
                provider: PrismaProvider::ALL
                    .iter()
                    .position(|p| *p == provider)
                    .unwrap_or(0),
                providers: PrismaProvider::ALL.iter().map(|p| p.label()).collect(),
            }
        });
        SqlPanel {
            targets: Target::all().map(|t| (t.name(), t.label())).collect(),
            target: target.name(),
            ext: target.ext(),
            heading: match (errors, count) {
                (_, 0) => None,
                (0, count) => Some(tr_n!("sql_panel.warnings", count)),
                (e, count) if e == count => Some(tr!("sql_panel.to_fix", n = count)),
                (e, count) => Some(tr!(
                    "sql_panel.to_fix_and_warnings",
                    errors = e,
                    warnings = count - e
                )),
            },
            errors: errors > 0,
            fixable,
            version,
            migration,
            prisma,
            problems: ddl
                .problems
                .into_iter()
                .map(|problem| SqlProblem {
                    severity: match problem.severity {
                        cardinal_sql::Severity::Error => "error",
                        cardinal_sql::Severity::Warning => "warning",
                        cardinal_sql::Severity::Info => "info",
                    },
                    fixes: sql_fixes(problem.fix.filter(|_| fixable)),
                    message: problem.message,
                })
                .collect(),
            text: ddl.text,
        }
    }

    /// Runs fix `fix` of problem `index` of the SQL panel as it shows with `migration`: `show` selects the table,
    /// `type:<type>` gives the column that type, `other` picks the column to type one, `key` adds a key and `field`
    /// a first field. Returns whether it did anything.
    pub fn sql_fix(&mut self, index: usize, migration: bool, fix: &str) -> bool {
        let migration = migration && last_snapshot(&self.doc).is_some();
        let Some(problem) = script(&self.doc, migration).problems.into_iter().nth(index) else {
            return false;
        };
        let table = problem.element;
        let field = match &problem.fix {
            Some(cardinal_sql::Fix::SetType { field }) => Some(field.as_str()),
            _ => None,
        };
        match (fix, field) {
            ("show", _) => self.doc.select(vec![table]),
            ("other", Some(field)) => sql::show_field(&mut self.doc, table, field),
            ("key", _) => sql::add_key(&mut self.doc, table),
            ("field", _) => sql::add_first_field(&mut self.doc, table),
            (fix, Some(field)) => {
                let Some(data_type) = fix.strip_prefix("type:") else {
                    return false;
                };
                sql::set_field_type(&mut self.doc, table, field, data_type);
            }
            _ => return false,
        }
        true
    }

    /// Marks the model as it is now as the version the SQL panel's migrations start from.
    pub fn sql_mark(&mut self) {
        let label = sql::mark_version(&mut self.doc);
        self.say(tr!("sql_panel.version_marked", label = label), Tone::Ok);
    }

    /// Sets Prisma's `version` (`6` or `7`) or `provider` (its index) for the SQL panel.
    pub fn set_prisma(&mut self, option: &str, value: &str) -> bool {
        let (key, value) = match option {
            "version" if matches!(value, "6" | "7") => (PRISMA_VERSION_KEY, value),
            "provider" => {
                let Some(provider) = value
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| PrismaProvider::ALL.get(i))
                else {
                    return false;
                };
                (PRISMA_PROVIDER_KEY, provider.name())
            }
            _ => return false,
        };
        self.doc.edit_project(|project| {
            project.settings.insert(key.into(), value.into());
        });
        true
    }

    /// The dependency text of the one selected table, for the normalization workbench, or nothing.
    pub fn fds_start(&self) -> Option<FdStart> {
        let [id] = self.doc.selection.as_slice() else {
            return None;
        };
        normalize::table_fds(&self.doc.diagram, *id).map(|text| FdStart { table: id.0, text })
    }

    /// Analyses dependency text `text`; with `table` set, keeps the text for that table and offers to split it.
    pub fn fds(&mut self, text: &str, table: Option<u32>) -> FdPanel {
        let table = table.map(ElementId).filter(|id| {
            self.doc
                .diagram
                .get(*id)
                .is_some_and(|e| e.table().is_some())
        });
        if let Some(id) = table {
            normalize::save(&mut self.doc, id, text);
        }
        let report = match normalize::analyse(text) {
            Ok(report) => report,
            Err(error) => {
                return FdPanel {
                    error: Some(error),
                    form: String::new(),
                    keys: String::new(),
                    problems: Vec::new(),
                    relations: Vec::new(),
                    apply: None,
                }
            }
        };
        let keys = report
            .keys
            .iter()
            .map(|k| k.join(", "))
            .collect::<Vec<_>>()
            .join(tr!("check.or_sep"));
        let relations: Vec<(String, String)> = report
            .rels
            .iter()
            .flatten()
            .map(|rel| {
                let rest: Vec<String> = report
                    .ordered(&rel.attrs)
                    .into_iter()
                    .filter(|a| !rel.key.contains(a))
                    .collect();
                (report.ordered(&rel.key).join(", "), rest.join(", "))
            })
            .collect();
        let apply = table
            .and_then(|id| self.doc.diagram.get(id))
            .filter(|_| !relations.is_empty())
            .map(|element| {
                tr!(
                    "check.apply_to",
                    name = element.text,
                    count = relations.len()
                )
            });
        FdPanel {
            error: None,
            form: report.form.label().to_string(),
            keys: tr!("check.key_line", keys = keys),
            problems: report
                .problems
                .iter()
                .map(|p| (p.chain.clone(), p.kind.to_string(), p.hint.clone()))
                .collect(),
            relations,
            apply,
        }
    }

    /// Splits table `table` into the 3NF relations of dependency text `text`. Returns whether it did.
    pub fn fds_apply(&mut self, table: u32, text: &str) -> bool {
        let Some(rels) = normalize::analyse(text).ok().and_then(|report| report.rels) else {
            return false;
        };
        match normalize::apply(&mut self.doc, ElementId(table), &rels) {
            Ok(count) => {
                self.say(tr!("check.decomposed", count = count), Tone::Ok);
                true
            }
            Err(error) => {
                self.say(error, Tone::Error);
                false
            }
        }
    }

    /// Makes `name` the target the SQL panel generates for, saved in the project.
    pub fn set_sql_target(&mut self, name: &str) -> bool {
        let Some(target) = Target::from_name(name) else {
            return false;
        };
        self.doc.edit_project(|project| {
            project
                .settings
                .insert(DIALECT_KEY.into(), target.name().into());
        });
        true
    }

    fn language(&self, name: &str) -> TextLanguage {
        let offered = languages(self.doc.diagram.kind);
        offered
            .iter()
            .copied()
            .find(|l| language_name(*l) == name)
            .or_else(|| offered.first().copied())
            .unwrap_or(TextLanguage::Model)
    }

    /// What the Text panel shows, the diagram written in `language` or the first language it offers.
    pub fn text_form(&self, language: &str) -> TextPanel {
        let kind = self.doc.diagram.kind;
        let language = self.language(language);
        let writable = language == TextLanguage::Eraser || writable(kind);
        TextPanel {
            languages: languages(kind).into_iter().map(language_name).collect(),
            language: language_name(language),
            text: text_form::print(&self.doc.diagram, language),
            writable,
            hint: (!writable).then(|| {
                if lacks_text_form(kind) {
                    tr!("text_panel.no_text_form")
                } else {
                    tr!("text_panel.read_only_hint")
                }
            }),
        }
    }

    /// Reads `text` in `language` back into the diagram as one undo step. Returns the reasons it cannot, one per
    /// line, or nothing when it applied.
    pub fn apply_text(&mut self, language: &str, text: &str) -> Vec<String> {
        let language = self.language(language);
        match text_form::apply(text, &self.doc.diagram, language) {
            Some(Ok(new)) => {
                self.doc.edit(tr!("text_panel.edit_label"), |d| *d = new);
                self.say(tr!("text_panel.applied"), Tone::Ok);
                Vec::new()
            }
            Some(Err(errors)) => errors,
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;

/// The fixes of a problem whose repair is `fix`, as `(fix, label)`: showing the table always comes first.
fn sql_fixes(fix: Option<cardinal_sql::Fix>) -> Vec<(String, String)> {
    let mut fixes = vec![("show".to_string(), tr!("sql_panel.show").to_string())];
    match fix {
        Some(cardinal_sql::Fix::SetType { .. }) => {
            fixes.extend(
                FIX_TYPES
                    .iter()
                    .map(|t| (format!("type:{t}"), (*t).to_string())),
            );
            fixes.push(("other".into(), tr!("sql_panel.other").into()));
        }
        Some(cardinal_sql::Fix::AddPrimaryKey) => {
            fixes.push(("key".into(), tr!("sql_panel.create_id_key").into()));
        }
        Some(cardinal_sql::Fix::AddField) => {
            fixes.push(("field".into(), tr!("sql_panel.add_field").into()));
        }
        None => {}
    }
    fixes
}
