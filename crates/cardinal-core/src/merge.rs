//! Three-way merge of two versions of a project that grew from the same base.
//!
//! [`merge3`] takes the `base` both sides started from, `mine` (what is open in the app, with unsaved edits) and
//! `theirs` (what another program wrote to the file), and returns one project that carries both sets of changes
//! plus the [`Conflict`]s it could not settle. It is pure: no file system, no UI, no clock.
//!
//! The merge works on the serialized form (`serde_json::Value`), so a new field of the model is merged without
//! touching this module. The rules:
//!
//! - **Identity.** Models, papers and presentations match by [`ModelId`], elements by [`ElementId`], layers, views, blocks, comments
//!   and snapshots by their `id`, links by the pair (`from`, `to`).
//! - **One side changed** a value: that side wins. **Both changed it to the same value:** no conflict.
//! - **Both changed the same field to different values:** a conflict; the provisional value is mine.
//! - **Fields.** An element is merged field by field on its top-level keys (`bounds`, `text`, the points of a line
//!   inside `line`…), and the `extra` map of an element, a diagram and the project `settings` key by key. Two
//!   sides touching different fields both stay. Diagram and project properties follow the same rule.
//! - **Added** on one side only: it enters. **Removed** on one side while the other left it untouched: removed.
//!   **Removed** on one side and **changed** on the other: a conflict, and the edit wins over the removal so nothing
//!   is lost, whichever side removed it. [`Prefer::Theirs`] is the one exception: it removes what theirs removed.
//! - **Same id, different kind** (one side deleted the element and drew another that was given the freed id): a
//!   conflict of the whole element, with no field-by-field mix; the preferred side's element is kept.
//! - **Added on both sides with the same id** (both allocated the next free id): theirs is given a new id, with
//!   every reference inside theirs rewritten, so neither is lost. Other lists (models, layers…) report a conflict.
//! - **Order.** The merged order starts from mine; an element new in theirs goes right after the element that
//!   precedes it in theirs (at the front when none does). When mine did not reorder anything, theirs' order is the
//!   starting point instead, so a reorder made only on disk is kept.
//! - **References.** `parent`, `owner`, the ends of a line and the table constraints that name an element must
//!   point to one that exists. When the merge would leave one dangling, the missing element is restored from the
//!   side that still has it and the referring element is reported as a conflict.
//!
//! Limits: layer lists, view members and comment targets are not rewritten when ids collide, and a comment is not
//! dropped when its element goes away.

use std::collections::{BTreeSet, HashMap, HashSet};

use cardinal_i18n::tr;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::model::{Element, ElementId};
use crate::project::{Comment, ModelId, Project};

/// Which side keeps its value where both changed the same thing.
///
/// It does not decide an element one side removed and the other changed: the changed element stays in both modes, so
/// an edit is never silently thrown away, and the conflict is reported so the removal can be redone. The one
/// exception is `Theirs` when theirs removed it, which takes the removal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prefer {
    Mine,
    Theirs,
}

/// Why a place could not be merged on its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictKind {
    /// Both sides changed the same field, or both added an item with the same key.
    BothChanged,
    /// One side removed the item and the other changed it.
    DeletedVsChanged,
    /// The merge would have left a reference to an element that no longer exists; the element was restored.
    DanglingReference,
}

/// Where in the project a conflict is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// Name, author, notes or settings of the project.
    Project,
    /// A whole model.
    Model,
    /// Name, notes, kind or settings of a diagram.
    Diagram,
    Element(ElementId),
    /// An item of a list that is not elements: `layers`, `views`, `papers`, `presentations`, `blocks`, `links`,
    /// `comments` or `snapshots`.
    Item(&'static str),
}

/// One thing the merge could not settle; the merged project holds a provisional value there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// The model it is in; `None` for the project itself and its lists.
    pub model: Option<ModelId>,
    pub place: Place,
    pub kind: ConflictKind,
    /// The fields in conflict, as paths such as `bounds` or `extra.color`; `*` for a whole item.
    pub fields: Vec<String>,
}

/// The merged project and what is left to the user.
#[derive(Clone, Debug, PartialEq)]
pub struct MergeOutcome {
    pub merged: Project,
    pub conflicts: Vec<Conflict>,
}

impl MergeOutcome {
    /// The elements of `model` that are in conflict, in the order found.
    pub fn conflicting_elements(&self, model: &ModelId) -> Vec<ElementId> {
        let mut ids = Vec::new();
        for conflict in &self.conflicts {
            if let Place::Element(id) = conflict.place {
                if conflict.model.as_ref() == Some(model) && !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        ids
    }
}

/// Longest value of the other side quoted in a conflict comment.
const QUOTE_CHARS: usize = 200;

impl MergeOutcome {
    /// Writes each conflict into the merged project as an open comment by `author` on the place it is about, so
    /// the file still says what has to be checked after the merge leaves this process. For elements it quotes the
    /// values `theirs` had, which the provisional result does not keep.
    pub fn record_conflicts(&mut self, theirs: &Project, author: &str) {
        let fallback = self
            .merged
            .models
            .first()
            .map(|model| model.id.clone())
            .or_else(|| self.merged.papers.first().map(|paper| paper.id.clone()));
        for conflict in &self.conflicts {
            let Some(model) = conflict.model.clone().or_else(|| fallback.clone()) else {
                continue;
            };
            let element = match conflict.place {
                Place::Element(id) => Some(id),
                _ => None,
            };
            let text = conflict_text(conflict, theirs);
            self.merged.comments.push(Comment {
                id: self.merged.next_comment_id(),
                model,
                element,
                block: None,
                author: author.to_string(),
                text,
                created: String::new(),
                resolved: false,
                reply_to: None,
                at: None,
            });
        }
    }
}

/// A conflict in one translated sentence, followed by what `theirs` had there.
fn conflict_text(conflict: &Conflict, theirs: &Project) -> String {
    let fields = conflict.fields.join(", ");
    let place = match conflict.place {
        Place::Project => tr!("core.merge.project").to_string(),
        Place::Model => tr!("core.merge.model").to_string(),
        Place::Diagram => tr!("core.merge.diagram").to_string(),
        Place::Element(id) => tr!("core.merge.element", id = id.0),
        Place::Item(list) => tr!("core.merge.item", list = list),
    };
    let mut text = match conflict.kind {
        ConflictKind::BothChanged => {
            tr!("core.merge.both_changed", place = place, fields = fields)
        }
        ConflictKind::DeletedVsChanged => tr!("core.merge.deleted_vs_changed", place = place),
        ConflictKind::DanglingReference => tr!("core.merge.dangling", place = place),
    };
    let (Place::Element(id), Some(model)) = (&conflict.place, &conflict.model) else {
        return text;
    };
    let Some(element) = theirs.model(model).and_then(|m| m.diagram.get(*id)) else {
        return text;
    };
    // An element that does not serialize only loses the quote.
    let Ok(value) = serde_json::to_value(element) else {
        return text;
    };
    for field in &conflict.fields {
        let pointer = format!("/{}", field.replace('.', "/"));
        let Some(found) = value.pointer(&pointer) else {
            continue;
        };
        let quoted: String = found.to_string().chars().take(QUOTE_CHARS).collect();
        text.push('\n');
        text.push_str(&tr!("core.merge.theirs", field = field, value = quoted));
    }
    text
}

/// The projects could not be merged: the combined result is not a valid project, so neither side may be replaced by it.
#[derive(Debug, thiserror::Error)]
#[error("the merged project is not valid: {0}")]
pub struct MergeError(#[from] serde_json::Error);

/// Merges `mine` and `theirs`, which both descend from `base`, keeping mine where they cannot be told apart.
pub fn merge3(
    base: &Project,
    mine: &Project,
    theirs: &Project,
) -> Result<MergeOutcome, MergeError> {
    merge3_preferring(base, mine, theirs, Prefer::Mine)
}

/// Like [`merge3`], with `prefer` choosing the value kept where both sides changed the same thing. Choosing
/// [`Prefer::Theirs`] is how the user takes the disk's side of the conflicts. An element removed on one side and
/// changed on the other stays with its changes (see [`Prefer`]), and a dangling reference is always repaired by
/// restoring its target.
///
/// Fails when the combination cannot be read back as a project; the caller then keeps both sides as they were.
pub fn merge3_preferring(
    base: &Project,
    mine: &Project,
    theirs: &Project,
    prefer: Prefer,
) -> Result<MergeOutcome, MergeError> {
    let unchanged = |merged: &Project| {
        Ok(MergeOutcome {
            merged: merged.clone(),
            conflicts: Vec::new(),
        })
    };
    if mine == theirs || theirs == base {
        return unchanged(mine);
    }
    if mine == base {
        return unchanged(theirs);
    }
    let base_value = serde_json::to_value(base)?;
    let mine_value = serde_json::to_value(mine)?;
    let theirs_value = serde_json::to_value(theirs)?;
    let mut ctx = Ctx {
        prefer,
        model: None,
        conflicts: Vec::new(),
    };
    let merged = merge_project(&mut ctx, &base_value, &mine_value, &theirs_value);
    Ok(MergeOutcome {
        merged: Project::deserialize(&merged)?,
        conflicts: ctx.conflicts,
    })
}

struct Ctx {
    prefer: Prefer,
    model: Option<ModelId>,
    conflicts: Vec<Conflict>,
}

impl Ctx {
    fn record(&mut self, place: Place, kind: ConflictKind, fields: Vec<String>) {
        let found = self
            .conflicts
            .iter_mut()
            .find(|c| c.model == self.model && c.place == place && c.kind == kind);
        match found {
            Some(conflict) => {
                for field in fields {
                    if !conflict.fields.contains(&field) {
                        conflict.fields.push(field);
                    }
                }
            }
            None => self.conflicts.push(Conflict {
                model: self.model.clone(),
                place,
                kind,
                fields,
            }),
        }
    }

    fn pick<T>(&self, mine: T, theirs: T) -> T {
        match self.prefer {
            Prefer::Mine => mine,
            Prefer::Theirs => theirs,
        }
    }
}

fn empty_map() -> &'static Map<String, Value> {
    static EMPTY: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
    EMPTY.get_or_init(Map::new)
}

fn object(value: &Value) -> &Map<String, Value> {
    value.as_object().unwrap_or_else(|| empty_map())
}

fn map_or_empty(value: Option<&Value>) -> &Map<String, Value> {
    value
        .and_then(Value::as_object)
        .unwrap_or_else(|| empty_map())
}

fn array(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn merge_project(ctx: &mut Ctx, base: &Value, mine: &Value, theirs: &Value) -> Value {
    let lists = [
        "models",
        "papers",
        "presentations",
        "links",
        "comments",
        "snapshots",
    ];
    let mut fields = Vec::new();
    let mut out = merge_objects(
        ctx.prefer,
        Some(object(base)),
        object(mine),
        object(theirs),
        &lists,
        &["settings"],
        "",
        &mut fields,
    );
    if !fields.is_empty() {
        ctx.record(Place::Project, ConflictKind::BothChanged, fields);
    }

    let models = merge_list(
        ctx,
        &|_| Place::Model,
        (
            array(base.get("models")),
            array(mine.get("models")),
            array(theirs.get("models")),
        ),
        &|v| text_key(v, "id"),
        None,
        &mut merge_model,
    );
    let papers = merge_list(
        ctx,
        &|_| Place::Item("papers"),
        (
            array(base.get("papers")),
            array(mine.get("papers")),
            array(theirs.get("papers")),
        ),
        &|v| text_key(v, "id"),
        None,
        &mut merge_paper,
    );
    let presentations = merge_list(
        ctx,
        &|_| Place::Item("presentations"),
        (
            array(base.get("presentations")),
            array(mine.get("presentations")),
            array(theirs.get("presentations")),
        ),
        &|v| text_key(v, "id"),
        None,
        &mut |ctx, _, b, m, t| merge_plain(ctx, Place::Item("presentations"), b, m, t),
    );
    let model_ids: HashSet<String> = models
        .iter()
        .chain(&papers)
        .chain(&presentations)
        .map(|m| text_key(m, "id"))
        .collect();
    for (name, items) in [("papers", papers), ("presentations", presentations)] {
        if !items.is_empty() {
            out.insert(name.to_string(), Value::Array(items));
        }
    }

    for (name, key) in [
        ("links", &link_key as &dyn Fn(&Value) -> String),
        ("comments", &|v| text_key(v, "id")),
        ("snapshots", &|v| text_key(v, "id")),
    ] {
        let place: &'static str = name;
        let mut items = merge_list(
            ctx,
            &|_| Place::Item(place),
            (
                array(base.get(name)),
                array(mine.get(name)),
                array(theirs.get(name)),
            ),
            key,
            None,
            &mut |ctx, _, b, m, t| merge_plain(ctx, Place::Item(place), b, m, t),
        );
        items.retain(|item| match name {
            "links" => ["from", "to"]
                .iter()
                .all(|f| model_ids.contains(&text_key(item, f))),
            _ => model_ids.contains(&text_key(item, "model")),
        });
        if !items.is_empty() {
            out.insert(name.to_string(), Value::Array(items));
        }
    }
    out.insert("models".to_string(), Value::Array(models));
    Value::Object(out)
}

/// Merges a paper's properties field by field and its blocks by id.
fn merge_paper(
    ctx: &mut Ctx,
    key: &str,
    base: Option<&Value>,
    mine: &Value,
    theirs: &Value,
) -> Value {
    let outer = ctx.model.replace(ModelId(key.to_string()));
    let mut fields = Vec::new();
    let mut out = merge_objects(
        ctx.prefer,
        base.map(object),
        object(mine),
        object(theirs),
        &["blocks"],
        &["props"],
        "",
        &mut fields,
    );
    if !fields.is_empty() {
        ctx.record(Place::Item("papers"), ConflictKind::BothChanged, fields);
    }
    let blocks = merge_list(
        ctx,
        &|_| Place::Item("blocks"),
        (
            array(base.and_then(|b| b.get("blocks"))),
            array(mine.get("blocks")),
            array(theirs.get("blocks")),
        ),
        &|v| text_key(v, "id"),
        None,
        &mut |ctx, _, b, m, t| merge_plain(ctx, Place::Item("blocks"), b, m, t),
    );
    out.insert("blocks".to_string(), Value::Array(blocks));
    ctx.model = outer;
    Value::Object(out)
}

fn link_key(value: &Value) -> String {
    format!("{}->{}", text_key(value, "from"), text_key(value, "to"))
}

fn merge_model(
    ctx: &mut Ctx,
    key: &str,
    base: Option<&Value>,
    mine: &Value,
    theirs: &Value,
) -> Value {
    let outer = ctx.model.replace(ModelId(key.to_string()));
    let (base_object, no_diagram) = (base.map(object), Value::Null);
    let mut fields = Vec::new();
    let mut out = merge_objects(
        ctx.prefer,
        base_object,
        object(mine),
        object(theirs),
        &["diagram", "views"],
        &[],
        "",
        &mut fields,
    );
    if !fields.is_empty() {
        ctx.record(Place::Model, ConflictKind::BothChanged, fields);
    }
    let diagram = merge_diagram(
        ctx,
        base.and_then(|b| b.get("diagram")).unwrap_or(&no_diagram),
        mine.get("diagram").unwrap_or(&no_diagram),
        theirs.get("diagram").unwrap_or(&no_diagram),
    );
    out.insert("diagram".to_string(), diagram);
    let views = merge_list(
        ctx,
        &|_| Place::Item("views"),
        (
            array(base.and_then(|b| b.get("views"))),
            array(mine.get("views")),
            array(theirs.get("views")),
        ),
        &|v| text_key(v, "id"),
        None,
        &mut |ctx, _, b, m, t| merge_plain(ctx, Place::Item("views"), b, m, t),
    );
    if !views.is_empty() {
        out.insert("views".to_string(), Value::Array(views));
    }
    ctx.model = outer;
    Value::Object(out)
}

fn merge_diagram(ctx: &mut Ctx, base: &Value, mine: &Value, theirs: &Value) -> Value {
    let mut fields = Vec::new();
    let mut out = merge_objects(
        ctx.prefer,
        Some(object(base)),
        object(mine),
        object(theirs),
        &["elements", "layers"],
        &["extra"],
        "",
        &mut fields,
    );
    if !fields.is_empty() {
        ctx.record(Place::Diagram, ConflictKind::BothChanged, fields);
    }

    let theirs_elements = renumber_collisions(
        array(base.get("elements")),
        array(mine.get("elements")),
        array(theirs.get("elements")),
    );
    let elements = merge_list(
        ctx,
        &|key| Place::Element(ElementId(key.parse().unwrap_or_default())),
        (
            array(base.get("elements")),
            array(mine.get("elements")),
            &theirs_elements,
        ),
        &|v| text_key(v, "id"),
        Some(&element_refs),
        &mut merge_element,
    );
    out.insert("elements".to_string(), Value::Array(elements));

    let layers = merge_list(
        ctx,
        &|_| Place::Item("layers"),
        (
            array(base.get("layers")),
            array(mine.get("layers")),
            array(theirs.get("layers")),
        ),
        &|v| text_key(v, "id"),
        None,
        &mut |ctx, _, b, m, t| merge_plain(ctx, Place::Item("layers"), b, m, t),
    );
    if !layers.is_empty() {
        out.insert("layers".to_string(), Value::Array(layers));
    }
    Value::Object(out)
}

fn merge_element(
    ctx: &mut Ctx,
    key: &str,
    base: Option<&Value>,
    mine: &Value,
    theirs: &Value,
) -> Value {
    let place = Place::Element(ElementId(key.parse().unwrap_or_default()));
    if mine.get("type") != theirs.get("type") {
        ctx.record(place, ConflictKind::BothChanged, vec!["*".to_string()]);
        return ctx.pick(mine, theirs).clone();
    }
    let mut fields = Vec::new();
    let merged = Value::Object(merge_objects(
        ctx.prefer,
        base.map(object),
        object(mine),
        object(theirs),
        &[],
        &["extra"],
        "",
        &mut fields,
    ));
    if Element::deserialize(&merged).is_err() {
        ctx.record(place, ConflictKind::BothChanged, vec!["*".to_string()]);
        return ctx.pick(mine, theirs).clone();
    }
    if !fields.is_empty() {
        ctx.record(place, ConflictKind::BothChanged, fields);
    }
    merged
}

fn merge_plain(
    ctx: &mut Ctx,
    place: Place,
    base: Option<&Value>,
    mine: &Value,
    theirs: &Value,
) -> Value {
    let mut fields = Vec::new();
    let merged = merge_objects(
        ctx.prefer,
        base.map(object),
        object(mine),
        object(theirs),
        &[],
        &["extra"],
        "",
        &mut fields,
    );
    if !fields.is_empty() {
        ctx.record(place, ConflictKind::BothChanged, fields);
    }
    Value::Object(merged)
}

/// The value of one field after the merge, and whether it is a conflict.
fn pick3(
    prefer: Prefer,
    base: Option<&Value>,
    mine: Option<&Value>,
    theirs: Option<&Value>,
) -> (Option<Value>, bool) {
    if mine == theirs || theirs == base {
        return (mine.cloned(), false);
    }
    if mine == base {
        return (theirs.cloned(), false);
    }
    let chosen = match prefer {
        Prefer::Mine => mine,
        Prefer::Theirs => theirs,
    };
    (chosen.cloned(), true)
}

/// Merges the top-level keys of three objects. Keys in `nested` hold maps that are merged key by key; `skip` keys
/// are left to the caller. Conflicting keys are pushed to `conflicts` as paths under `prefix`.
fn merge_objects(
    prefer: Prefer,
    base: Option<&Map<String, Value>>,
    mine: &Map<String, Value>,
    theirs: &Map<String, Value>,
    skip: &[&str],
    nested: &[&str],
    prefix: &str,
    conflicts: &mut Vec<String>,
) -> Map<String, Value> {
    let keys: BTreeSet<&String> = mine
        .keys()
        .chain(theirs.keys())
        .chain(base.into_iter().flat_map(Map::keys))
        .collect();
    let is_map_or_none = |v: Option<&Value>| v.is_none_or(Value::is_object);
    let mut out = Map::new();
    for key in keys {
        if skip.contains(&key.as_str()) {
            continue;
        }
        let (b, m, t) = (
            base.and_then(|x| x.get(key)),
            mine.get(key),
            theirs.get(key),
        );
        let path = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        if m != t && nested.contains(&key.as_str()) && [b, m, t].into_iter().all(is_map_or_none) {
            let inner = merge_objects(
                prefer,
                Some(map_or_empty(b)),
                map_or_empty(m),
                map_or_empty(t),
                &[],
                &[],
                &path,
                conflicts,
            );
            if !inner.is_empty() {
                out.insert(key.clone(), Value::Object(inner));
            }
            continue;
        }
        let (value, conflict) = pick3(prefer, b, m, t);
        if conflict {
            conflicts.push(path);
        }
        if let Some(value) = value {
            out.insert(key.clone(), value);
        }
    }
    out
}

type MergeItem<'a> = dyn FnMut(&mut Ctx, &str, Option<&Value>, &Value, &Value) -> Value + 'a;

/// Merges three lists of items matched by `key`; `merge_item` settles an item changed on both sides. `refs` names the
/// keys an item points to, which must exist in the result.
fn merge_list(
    ctx: &mut Ctx,
    place: &dyn Fn(&str) -> Place,
    (base, mine, theirs): (&[Value], &[Value], &[Value]),
    key: &dyn Fn(&Value) -> String,
    refs: Option<&dyn Fn(&Value) -> Vec<String>>,
    merge_item: &mut MergeItem<'_>,
) -> Vec<Value> {
    let index = |items: &[Value]| -> HashMap<String, Value> {
        items.iter().map(|v| (key(v), v.clone())).collect()
    };
    let (base_by, mine_by, theirs_by) = (index(base), index(mine), index(theirs));
    let order = |items: &[Value]| -> Vec<String> { items.iter().map(key).collect() };
    let (base_keys, mine_keys, theirs_keys) = (order(base), order(mine), order(theirs));

    let mut present: HashMap<String, Value> = HashMap::new();
    let all_keys: BTreeSet<&String> = base_keys
        .iter()
        .chain(&mine_keys)
        .chain(&theirs_keys)
        .collect();
    for k in all_keys {
        let (b, m, t) = (base_by.get(k), mine_by.get(k), theirs_by.get(k));
        let kept = match (b, m, t) {
            (_, Some(m), Some(t)) => Some(if m == t {
                m.clone()
            } else if b == Some(m) {
                t.clone()
            } else if b == Some(t) {
                m.clone()
            } else if b.is_none() {
                ctx.record(place(k), ConflictKind::BothChanged, vec!["*".to_string()]);
                ctx.pick(m, t).clone()
            } else {
                merge_item(ctx, k, b, m, t)
            }),
            (Some(b), Some(m), None) if m == b => None,
            (Some(_), Some(m), None) => {
                ctx.record(
                    place(k),
                    ConflictKind::DeletedVsChanged,
                    vec!["*".to_string()],
                );
                (ctx.prefer == Prefer::Mine).then(|| m.clone())
            }
            (Some(b), None, Some(t)) if t == b => None,
            (Some(_), None, Some(t)) => {
                ctx.record(
                    place(k),
                    ConflictKind::DeletedVsChanged,
                    vec!["*".to_string()],
                );
                Some(t.clone())
            }
            (None, Some(item), None) | (None, None, Some(item)) => Some(item.clone()),
            (_, None, None) => None,
        };
        if let Some(item) = kept {
            present.insert(k.clone(), item);
        }
    }

    if let Some(refs) = refs {
        restore_dangling(
            ctx,
            place,
            refs,
            &mut present,
            [&mine_by, &theirs_by, &base_by],
        );
    }

    let keys: HashSet<String> = present.keys().cloned().collect();
    let base_in_mine: Vec<&String> = base_keys
        .iter()
        .filter(|k| mine_by.contains_key(*k))
        .collect();
    let mine_in_base: Vec<&String> = mine_keys
        .iter()
        .filter(|k| base_by.contains_key(*k))
        .collect();
    let mine_reordered = base_in_mine != mine_in_base;
    let mut ordered = if mine_reordered {
        weave(&mine_keys, &theirs_keys, &keys)
    } else {
        weave(&theirs_keys, &mine_keys, &keys)
    };
    let placed: HashSet<String> = ordered.iter().cloned().collect();
    ordered.extend(
        base_keys
            .iter()
            .filter(|k| keys.contains(*k) && !placed.contains(*k))
            .cloned(),
    );
    ordered
        .iter()
        .filter_map(|k| present.get(k).cloned())
        .collect()
}

/// Brings back the items that a kept item points to but the merge dropped, taking each from a side that has it.
fn restore_dangling(
    ctx: &mut Ctx,
    place: &dyn Fn(&str) -> Place,
    refs: &dyn Fn(&Value) -> Vec<String>,
    present: &mut HashMap<String, Value>,
    sources: [&HashMap<String, Value>; 3],
) {
    loop {
        let mut missing: Vec<(String, String)> = present
            .iter()
            .flat_map(|(referrer, item)| {
                refs(item)
                    .into_iter()
                    .filter(|target| !present.contains_key(target))
                    .map(|target| (referrer.clone(), target))
                    .collect::<Vec<_>>()
            })
            .collect();
        missing.sort();
        let mut grew = false;
        for (referrer, target) in missing {
            if present.contains_key(&target) {
                continue;
            }
            if let Some(item) = sources.iter().find_map(|s| s.get(&target)) {
                present.insert(target, item.clone());
                ctx.record(
                    place(&referrer),
                    ConflictKind::DanglingReference,
                    vec!["*".to_string()],
                );
                grew = true;
            }
        }
        if !grew {
            return;
        }
    }
}

/// The keys of `primary` that are `present`, in its order, with the ones only `other` has inserted right after the
/// key that precedes them in `other`, or at the front when none does.
fn weave(primary: &[String], other: &[String], present: &HashSet<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut placed: HashSet<&String> = HashSet::new();
    for k in primary {
        if present.contains(k) && placed.insert(k) {
            out.push(k.clone());
        }
    }
    let mut previous: Option<&String> = None;
    for k in other {
        if !present.contains(k) {
            continue;
        }
        if !placed.insert(k) {
            previous = Some(k);
            continue;
        }
        let at = previous
            .and_then(|p| out.iter().position(|x| x == p))
            .map_or(0, |i| i + 1);
        out.insert(at, k.clone());
        previous = Some(k);
    }
    out
}

/// Gives the elements that `theirs` added under an id that `mine` also added, for a different element, a new id, and
/// rewrites the references to them inside `theirs`.
fn renumber_collisions(base: &[Value], mine: &[Value], theirs: &[Value]) -> Vec<Value> {
    let id_of = |v: &Value| v.get("id").and_then(Value::as_u64);
    let base_ids: HashSet<u64> = base.iter().filter_map(id_of).collect();
    let mine_by: HashMap<u64, &Value> = mine
        .iter()
        .filter_map(|v| id_of(v).map(|id| (id, v)))
        .collect();
    let collides = |v: &Value| {
        id_of(v).is_some_and(|id| {
            !base_ids.contains(&id) && mine_by.get(&id).is_some_and(|other| *other != v)
        })
    };
    if !theirs.iter().any(collides) {
        return theirs.to_vec();
    }
    let mut next = base
        .iter()
        .chain(mine)
        .chain(theirs)
        .filter_map(id_of)
        .max()
        .unwrap_or(0);
    let mut renamed: HashMap<u64, u64> = HashMap::new();
    for item in theirs.iter().filter(|v| collides(v)) {
        if let Some(old) = id_of(item) {
            next += 1;
            renamed.insert(old, next);
        }
    }
    let mut out = theirs.to_vec();
    for item in &mut out {
        let was_renamed = collides(item);
        let old = id_of(item);
        rewrite_refs(item, &renamed);
        if let (true, Some(new)) = (was_renamed, old.and_then(|o| renamed.get(&o))) {
            if let Some(object) = item.as_object_mut() {
                object.insert("id".to_string(), Value::from(*new));
            }
        }
    }
    out
}

fn rewrite_refs(element: &mut Value, renamed: &HashMap<u64, u64>) {
    let remap = |slot: Option<&mut Value>| {
        if let Some(slot) = slot {
            if let Some(new) = slot.as_u64().and_then(|n| renamed.get(&n)) {
                *slot = Value::from(*new);
            }
        }
    };
    let Some(object) = element.as_object_mut() else {
        return;
    };
    remap(object.get_mut("parent"));
    remap(object.get_mut("owner"));
    for end in ["a", "line_end"] {
        if let Some(Value::Object(end)) = object.get_mut(end) {
            remap(end.get_mut("element"));
        }
    }
    if let Some(Value::Array(constraints)) = object.get_mut("constraints") {
        for constraint in constraints {
            if let Some(constraint) = constraint.as_object_mut() {
                remap(constraint.get_mut("references"));
                remap(constraint.get_mut("line"));
            }
        }
    }
}

/// The element ids that `element` points to through `parent`, `owner`, the ends of a line and table constraints.
fn element_refs(element: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let mut push = |slot: Option<&Value>| {
        if let Some(id) = slot.and_then(Value::as_u64) {
            out.push(id.to_string());
        }
    };
    push(element.get("parent"));
    push(element.get("owner"));
    for end in ["a", "line_end"] {
        push(element.get(end).and_then(|e| e.get("element")));
    }
    for constraint in array(element.get("constraints")) {
        push(constraint.get("references"));
        push(constraint.get("line"));
    }
    out
}

fn text_key(value: &Value, field: &str) -> String {
    match value.get(field) {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests;
