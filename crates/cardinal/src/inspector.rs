//! The properties panel for the current selection.
//!
//! The inspector shows and edits whatever is selected: nothing (the diagram itself), one element, a table
//! field inside a selected table, or a group. Its text boxes are long-lived GPUI entities owned by [`Inspector`] and
//! keyed by [`Key`] or [`Area`], so focus and cursor survive redraws. The data flows both ways: [`Inspector::sync`]
//! copies the model into the boxes when the selection changes, and every `Change` event goes back through
//! [`apply`] as a coalesced edit of the document. `panels` renders the layout, `fields` the table field list.
//!
//! Because the boxes are shared across selections, `sync` only rewrites them when the bound [`Target`] changes; code that edits the model
//! behind the inspector's back must call [`Inspector::invalidate`] or the boxes keep stale text.

pub mod apply;
/// The color palette and the color edits of the selection, shared by the inspector and the context menu.
pub mod colors;
pub mod fields;
/// The nesting and BSON type tools of a collection's fields.
mod nested;
pub mod panels;
/// The suggestions under SQL type and foreign-key action boxes.
mod suggest;

use cardinal_i18n::tr;
use std::collections::HashMap;

use cardinal_core::{ElementId, ElementKind};
use gpui::{prelude::*, App, Context, Entity, Focusable, Subscription, Window};
use gpui_component::color_picker::{ColorPickerEvent, ColorPickerState};
use gpui_component::input::{InputEvent, InputState, MaskPattern, TextareaState};
use gpui_component::list::ListState;

use crate::doc::Document;
use crate::workspace::Workspace;

/// Identifies one single-line text box of the inspector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// Name of the selected element, or of the diagram when nothing is selected.
    Name,
    Author,
    /// Domain or data type of a conceptual attribute.
    DataType,
    CardMin,
    CardMax,
    Role,
    /// Name of the relationship an associative entity stands for.
    RelName,
    /// Statement separator written between generated SQL statements; the diagram setting is removed when left empty.
    SqlSep,
    /// Schema prefix added to table names in the generated SQL; the setting is removed when left empty.
    SqlPrefix,
    /// Name of the selected table field (as opposed to the table).
    FieldName,
    FieldType,
    /// Extra column constraints appended to the field definition, such as `NOT NULL DEFAULT 0`.
    FieldComp,
    OnDelete,
    OnUpdate,
    /// Quick entry that adds an attribute to the selected element on Enter; a leading `*` makes it an identifier.
    NewAttr,
    SqlDefault,
    /// Label at end `a` of the selected line, such as a UML multiplicity.
    EndA,
    /// Label at end `b` of the selected line.
    EndB,
    /// Web address or diagram the element links to.
    Link,
    /// Area of an org chart person.
    Area,
    /// IPv4 address of a network device.
    Ip,
    /// IPv4 block of a network zone.
    Cidr,
    /// Technology of a C4 system, container or component.
    Tech,
    /// Number of a data flow process or store.
    Number,
    /// File name of a code block.
    CodeFile,
    /// Language of a code block.
    CodeLang,
}

/// Identifies one multi-line text box of the inspector.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Area {
    Notes,
    /// The data dictionary text of the element or table field.
    Dict,
    /// Attributes of an entity that are kept as text and not drawn on the canvas.
    Hidden,
    /// Whole content of a UML class box: name block and compartments separated by `--` lines.
    Body,
}

/// What the inspector boxes are currently showing: document, selection and selected field. Compared against the live state to decide whether a re-sync is needed.
#[derive(Clone, Debug, PartialEq)]
struct Target {
    doc: u64,
    sel: Vec<ElementId>,
    field: Option<(ElementId, usize)>,
    /// Whether the theme was dark, since the pickers show the theme's colors for the slots the element leaves unset.
    dark: bool,
}

/// A text box of the inspector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Editing {
    Key(Key),
    Area(Area),
    Rotation,
}

/// Text boxes and binding state of the properties panel. It is created once with the workspace.
pub struct Inspector {
    inputs: HashMap<Key, Entity<InputState>>,
    areas: HashMap<Area, Entity<TextareaState>>,
    /// Suggestions under the boxes that take free text with a few usual values.
    lists: HashMap<Key, Entity<ListState<suggest::SuggestDelegate>>>,
    /// The angle of the selected shapes, in degrees.
    rotation: Entity<InputState>,
    /// One picker per color of the appearance section.
    colors: HashMap<colors::Slot, Entity<ColorPickerState>>,
    /// The box being edited and its text when it got focus, which Escape puts back.
    revert: Option<(Editing, String)>,
    bound: Option<Target>,
    /// Box to focus after the next sync, set when a new element is created so the user can type its name immediately.
    pending_focus: Option<Key>,
    /// Language the placeholders were last written in, since the boxes keep the text they were created with.
    language: &'static str,
    _subs: Vec<Subscription>,
}

/// Every [`Key`], used to create one box per key.
pub(crate) const KEYS: [Key; 26] = [
    Key::Name,
    Key::Author,
    Key::DataType,
    Key::CardMin,
    Key::CardMax,
    Key::Role,
    Key::RelName,
    Key::SqlSep,
    Key::SqlPrefix,
    Key::FieldName,
    Key::FieldType,
    Key::FieldComp,
    Key::OnDelete,
    Key::OnUpdate,
    Key::NewAttr,
    Key::SqlDefault,
    Key::EndA,
    Key::EndB,
    Key::Link,
    Key::Area,
    Key::Ip,
    Key::Cidr,
    Key::Tech,
    Key::Number,
    Key::CodeFile,
    Key::CodeLang,
];

/// Placeholder text of the box for `key`. Keys whose content is code, such as SQL fragments, use literal examples that are not translated.
pub(crate) fn placeholder(key: Key) -> &'static str {
    match key {
        Key::Name => tr!("inspector.ph.name"),
        Key::Author => tr!("inspector.ph.author"),
        Key::DataType => tr!("inspector.ph.data_type"),
        Key::CardMin => "1",
        Key::CardMax => "n",
        Key::Role => tr!("inspector.ph.role"),
        Key::RelName => tr!("inspector.ph.rel_name"),
        Key::SqlSep => ";",
        Key::SqlPrefix => tr!("inspector.ph.sql_prefix"),
        Key::FieldName => tr!("inspector.ph.field_name"),
        Key::FieldType => "INTEGER",
        Key::FieldComp => "NOT NULL DEFAULT 0",
        Key::OnDelete => "CASCADE, RESTRICT…",
        Key::OnUpdate => "CASCADE, RESTRICT…",
        Key::NewAttr => tr!("inspector.ph.new_attr"),
        Key::SqlDefault => tr!("inspector.ph.sql_default"),
        Key::EndA | Key::EndB => "0..*",
        Key::Link => "https://…",
        Key::Area => tr!("inspector.ph.area"),
        Key::Ip => "10.0.20.11",
        Key::Cidr => "10.0.20.0/24",
        Key::Tech => tr!("inspector.ph.tech"),
        Key::Number => "1.0",
        Key::CodeFile => tr!("inspector.ph.code_file"),
        Key::CodeLang => tr!("inspector.ph.code_lang"),
    }
}

fn area_placeholder(area: Area) -> &'static str {
    match area {
        Area::Notes => "",
        Area::Dict => tr!("inspector.ph.dict"),
        Area::Hidden => tr!("inspector.ph.hidden"),
        Area::Body => tr!("inspector.ph.body"),
    }
}

impl Inspector {
    /// Creates every text box and wires their events to the workspace: edits go to [`Workspace::apply_input`] and [`Workspace::apply_area`], and Enter in a single-line box returns focus to the canvas (or adds the attribute, for [`Key::NewAttr`]).
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let mut inputs = HashMap::new();
        let mut areas = HashMap::new();
        let mut subs = Vec::new();
        for k in KEYS {
            let st = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder(k)));
            subs.push(cx.subscribe_in(
                &st,
                window,
                move |ws: &mut Workspace, st, ev: &InputEvent, w, cx| match ev {
                    InputEvent::Change => {
                        let v = st.read(cx).value().to_string();
                        ws.apply_input(k, v, cx);
                    }
                    InputEvent::Focus => {
                        let text = st.read(cx).value().to_string();
                        ws.inspector.revert = Some((Editing::Key(k), text));
                    }
                    InputEvent::PressEnter { .. } if k == Key::NewAttr => {
                        ws.add_attribute_from_input(w, cx);
                    }
                    InputEvent::PressEnter { .. } => {
                        if k == Key::Name && ws.add_mind_topic(true, w, cx) {
                            return;
                        }
                        ws.canvas_focus.focus(w, cx);
                        cx.notify();
                    }
                    _ => {}
                },
            ));
            inputs.insert(k, st);
        }
        for area in [Area::Notes, Area::Dict, Area::Hidden, Area::Body] {
            let st =
                cx.new(|cx| TextareaState::new(window, cx).placeholder(area_placeholder(area)));
            subs.push(cx.subscribe_in(
                &st,
                window,
                move |ws: &mut Workspace, st, ev: &InputEvent, _w, cx| match ev {
                    InputEvent::Change => {
                        let text = st.read(cx).value().to_string();
                        ws.apply_area(area, text, cx);
                    }
                    InputEvent::Focus => {
                        let text = st.read(cx).value().to_string();
                        ws.inspector.revert = Some((Editing::Area(area), text));
                    }
                    _ => {}
                },
            ));
            areas.insert(area, st);
        }
        let mut lists = HashMap::new();
        for (key, options) in [
            (Key::FieldType, &suggest::SQL_TYPES[..]),
            (Key::OnDelete, &suggest::FK_ACTIONS[..]),
            (Key::OnUpdate, &suggest::FK_ACTIONS[..]),
        ] {
            let input = inputs[&key].clone();
            let list = cx.new(|cx| {
                ListState::new(suggest::SuggestDelegate::new(input, options), window, cx)
            });
            lists.insert(key, list);
        }
        let rotation = cx.new(|cx| {
            InputState::new(window, cx)
                .mask_pattern(MaskPattern::number(None))
                .step(15.0)
                .min(0.0)
                .max(360.0)
        });
        subs.push(cx.subscribe_in(
            &rotation,
            window,
            |ws: &mut Workspace, st, ev: &InputEvent, w, cx| match ev {
                InputEvent::Change => {
                    let text = st.read(cx).value().to_string();
                    ws.apply_rotation(&text, cx);
                }
                InputEvent::Focus => {
                    let text = st.read(cx).value().to_string();
                    ws.inspector.revert = Some((Editing::Rotation, text));
                }
                InputEvent::PressEnter { .. } => {
                    ws.canvas_focus.focus(w, cx);
                    cx.notify();
                }
                InputEvent::Blur => {}
            },
        ));
        let mut pickers = HashMap::new();
        for slot in [colors::Slot::Fill, colors::Slot::Border, colors::Slot::Text] {
            let picker = cx.new(|cx| ColorPickerState::new(window, cx));
            subs.push(cx.subscribe_in(
                &picker,
                window,
                move |ws: &mut Workspace, _, ev: &ColorPickerEvent, _w, cx| {
                    if let ColorPickerEvent::Change(Some(color)) = ev {
                        ws.pick_color(slot, colors::from_hsla(*color), cx);
                    }
                },
            ));
            pickers.insert(slot, picker);
        }
        Self {
            inputs,
            areas,
            lists,
            rotation,
            colors: pickers,
            revert: None,
            bound: None,
            pending_focus: None,
            language: cardinal_i18n::language(),
            _subs: subs,
        }
    }

    /// Drops a pending focus request, for example when the user clicks elsewhere first.
    pub fn cancel_focus(&mut self) {
        self.pending_focus = None;
    }

    /// Opens the fill colour's picker, as a click on it does.
    #[cfg(feature = "perf")]
    pub fn open_color_picker(&self, cx: &mut App) {
        if let Some(state) = self.colors.get(&colors::Slot::Fill) {
            state.update(cx, |state, cx| state.set_open(true, cx));
        }
    }

    /// Forces the next [`Inspector::sync`] to reload the boxes from the model.
    pub fn invalidate(&mut self) {
        self.bound = None;
    }

    /// The stretch selected in the name box, when the box holds `text` and something in it is selected.
    pub fn name_selection(&self, text: &str, cx: &App) -> Option<std::ops::Range<usize>> {
        let st = self.inputs[&Key::Name].read(cx);
        let range = st.selected_range();
        (st.value().as_ref() == text && !range.is_empty()).then_some(range)
    }

    /// Focuses and selects the name box (the field name box when `field` is true) immediately rather than on the next frame, so keystrokes already queued behind F2 land in the box and not on the canvas as tool shortcuts.
    pub fn focus_name(&mut self, field: bool, window: &mut Window, cx: &mut App) {
        self.pending_focus = None;
        let key = if field { Key::FieldName } else { Key::Name };
        if let Some(st) = self.inputs.get(&key) {
            st.update(cx, |s, cx| {
                s.focus(window, cx);
                s.select_all(window, cx);
            });
        }
    }

    /// Focuses the quick attribute box, prefilled with `*` when `identifier` is set.
    pub fn focus_new_attr(&mut self, identifier: bool, window: &mut Window, cx: &mut App) {
        self.pending_focus = None;
        if let Some(st) = self.inputs.get(&Key::NewAttr) {
            st.update(cx, |s, cx| {
                s.set_value(if identifier { "*" } else { "" }, window, cx);
                s.focus(window, cx);
            });
        }
    }

    /// Asks the next sync to focus the name box, which is how a freshly created element or field gets named without an extra click.
    pub fn focus_name_next(&mut self, _window: &mut Window, _cx: &mut App) {
        self.pending_focus = Some(Key::Name);
    }

    /// Puts the text the focused box had when it got focus back in it and returns the box with that text, or `None`
    /// when no inspector box is focused or its text is unchanged.
    fn restore_focused(&mut self, window: &mut Window, cx: &mut App) -> Option<(Editing, String)> {
        let (target, original) = self.revert.clone()?;
        let (focused, current) = match target {
            Editing::Key(key) => {
                let input = self.inputs.get(&key)?;
                (
                    input.focus_handle(cx).is_focused(window),
                    input.read(cx).value().to_string(),
                )
            }
            Editing::Area(area) => {
                let input = self.areas.get(&area)?;
                (
                    input.focus_handle(cx).is_focused(window),
                    input.read(cx).value().to_string(),
                )
            }
            Editing::Rotation => (
                self.rotation.focus_handle(cx).is_focused(window),
                self.rotation.read(cx).value().to_string(),
            ),
        };
        if !focused || current == original {
            return None;
        }
        match target {
            Editing::Key(key) => self.set(key, &original, window, cx),
            Editing::Area(area) => self.set_area(area, &original, window, cx),
            Editing::Rotation => {
                let text = original.clone();
                self.rotation
                    .update(cx, |s, cx| s.set_value(text, window, cx));
            }
        }
        Some((target, original))
    }

    fn set(&self, key: Key, v: &str, window: &mut Window, cx: &mut App) {
        let st = &self.inputs[&key];
        if st.read(cx).value().as_ref() != v {
            let text = v.to_string();
            st.update(cx, |s, cx| s.set_value(text, window, cx));
        }
    }

    fn set_area(&self, area: Area, v: &str, window: &mut Window, cx: &mut App) {
        let st = &self.areas[&area];
        if st.read(cx).value().as_ref() != v {
            let text = v.to_string();
            st.update(cx, |s, cx| s.set_value(text, window, cx));
        }
    }

    /// Rewrites every placeholder when the interface language changed since the boxes were created.
    fn refresh_placeholders(&mut self, window: &mut Window, cx: &mut App) {
        let language = cardinal_i18n::language();
        if self.language == language {
            return;
        }
        self.language = language;
        for (key, input) in &self.inputs {
            input.update(cx, |state, cx| {
                state.set_placeholder(placeholder(*key), window, cx)
            });
        }
        for (area, input) in &self.areas {
            input.update(cx, |state, cx| {
                state.set_placeholder(area_placeholder(*area), window, cx)
            });
        }
    }

    /// Loads the selected object's properties into the text boxes, if the selection changed since the last call.
    ///
    /// With no selection, or with several, the diagram's own properties are loaded; with one element its text, notes, and the
    /// fields specific to its kind (for a table, the selected field's).
    /// Also performs the pending focus, redirecting a name request to the field box when a field is selected.
    pub fn sync(
        &mut self,
        doc: Option<&Document>,
        tokens: &crate::theme::Tokens,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(doc) = doc else {
            self.bound = None;
            return;
        };
        self.refresh_placeholders(window, cx);
        if let Some(list) = self.lists.get(&Key::FieldType) {
            let options: &[&'static str] =
                if doc.diagram.kind == cardinal_core::DiagramKind::Document {
                    &cardinal_core::edit::DOCUMENT_TYPES
                } else {
                    &suggest::SQL_TYPES
                };
            list.update(cx, |state, _| state.delegate_mut().set_options(options));
        }
        let target = Target {
            doc: doc.id,
            sel: doc.selection.clone(),
            field: doc.field,
            dark: tokens.dark,
        };
        if self.bound.as_ref() == Some(&target) {
            return;
        }
        let diagram = &doc.diagram;
        let first = doc.selection.first().and_then(|id| diagram.get(*id));
        // An unset slot shows the color the element is drawn with. A picker without a value grows a row when a swatch
        // is hovered, and a picker opened above its field then moves its swatches under the pointer, which flips the
        // hover again on every frame: the window never settles and the swatches cannot be clicked.
        for (slot, picker) in &self.colors {
            let line = first.is_some_and(|e| e.line().is_some());
            let color = first
                .and_then(|e| slot.get(&e.style))
                .unwrap_or_else(|| slot.drawn(line, tokens));
            picker.update(cx, |state, cx| {
                state.set_value(colors::hsla(color), window, cx)
            });
        }
        let angle = first.map_or(0.0, |e| e.rotation);
        let text = format!("{}", angle.round() as i32);
        self.rotation.update(cx, |state, cx| {
            if state.value().as_ref() != text {
                state.set_value(text, window, cx);
            }
        });
        let one = (doc.selection.len() == 1)
            .then(|| diagram.get(doc.selection[0]))
            .flatten();
        match one {
            None => {
                self.set(Key::Name, &diagram.name, window, cx);
                self.set(Key::Author, &diagram.author, window, cx);
                self.set(
                    Key::SqlSep,
                    diagram
                        .extra
                        .get(cardinal_core::extra::STATEMENT_SEPARATOR)
                        .map(String::as_str)
                        .unwrap_or(""),
                    window,
                    cx,
                );
                self.set(
                    Key::SqlPrefix,
                    cardinal_core::extra::schema_prefix(&diagram.extra),
                    window,
                    cx,
                );
                self.set_area(Area::Notes, &diagram.notes, window, cx);
            }
            Some(element) => {
                self.set(Key::Name, &element.text, window, cx);
                // A link into the project is picked from the list, so its spelling stays out of the address box.
                let address = Some(element.link.as_str())
                    .filter(|link| !cardinal_core::refs::is_project_link(link));
                self.set(Key::Link, address.unwrap_or_default(), window, cx);
                let area = element.extra.get(cardinal_core::extra::AREA);
                self.set(Key::Area, area.map_or("", String::as_str), window, cx);
                let ip = element.extra.get(cardinal_core::extra::IP);
                self.set(Key::Ip, ip.map_or("", String::as_str), window, cx);
                let cidr = element.extra.get(cardinal_core::extra::CIDR);
                self.set(Key::Cidr, cidr.map_or("", String::as_str), window, cx);
                let tech = element.extra.get(cardinal_core::extra::TECH);
                self.set(Key::Tech, tech.map_or("", String::as_str), window, cx);
                let number = element.extra.get(cardinal_core::extra::NUMBER);
                self.set(Key::Number, number.map_or("", String::as_str), window, cx);
                let file = element.extra.get(cardinal_core::extra::CODE_FILE);
                self.set(Key::CodeFile, file.map_or("", String::as_str), window, cx);
                let lang = element.extra.get(cardinal_core::extra::CODE_LANG);
                self.set(Key::CodeLang, lang.map_or("", String::as_str), window, cx);
                self.set_area(Area::Body, &element.text, window, cx);
                self.set_area(Area::Notes, &element.notes, window, cx);
                self.set_area(Area::Dict, &element.dictionary, window, cx);
                self.set_area(
                    Area::Hidden,
                    element
                        .extra
                        .get(cardinal_core::extra::HIDDEN_ATTRIBUTES)
                        .map(String::as_str)
                        .unwrap_or(""),
                    window,
                    cx,
                );
                self.set(
                    Key::RelName,
                    element
                        .extra
                        .get(cardinal_core::extra::RELATIONSHIP)
                        .map(String::as_str)
                        .unwrap_or(""),
                    window,
                    cx,
                );
                match &element.kind {
                    ElementKind::Attribute(attribute) => {
                        self.set(Key::DataType, &attribute.data_type, window, cx);
                        self.set(Key::SqlDefault, &attribute.sql.default, window, cx);
                        self.set(Key::CardMin, &attribute.card_min, window, cx);
                        self.set(Key::CardMax, &attribute.card_max, window, cx);
                    }
                    ElementKind::Cardinality(cardinality) => {
                        self.set(Key::Role, &cardinality.role, window, cx)
                    }
                    ElementKind::Table(table) => {
                        if let Some(field) = doc
                            .field
                            .filter(|(id, _)| *id == element.id)
                            .and_then(|(_, i)| table.fields.get(i))
                        {
                            self.set(Key::FieldName, &field.name, window, cx);
                            self.set(Key::FieldType, &field.data_type, window, cx);
                            self.set(Key::FieldComp, &field.complement, window, cx);
                            self.set_area(Area::Dict, &field.dictionary, window, cx);
                            self.set_area(Area::Notes, &field.notes, window, cx);
                        }
                    }
                    ElementKind::Legend { items } => {
                        if let Some(item) = doc
                            .field
                            .filter(|(id, _)| *id == element.id)
                            .and_then(|(_, i)| items.get(i))
                        {
                            self.set(Key::FieldName, &item.text, window, cx);
                        }
                    }
                    ElementKind::Line(line) => {
                        self.set(Key::EndA, &line.a.label, window, cx);
                        self.set(Key::EndB, &line.line_end.label, window, cx);
                        if let Some((constraint, _)) = fk_of_line(diagram, element.id) {
                            self.set(Key::OnDelete, &constraint.on_delete, window, cx);
                            self.set(Key::OnUpdate, &constraint.on_update, window, cx);
                        }
                    }
                    _ => {}
                }
            }
        }
        self.bound = Some(target);
        if let Some(k) = self.pending_focus.take() {
            let class_box = one.is_some_and(cardinal_core::uml::is_class_box);
            if class_box && k == Key::Name {
                if let Some(st) = self.areas.get(&Area::Body) {
                    st.update(cx, |s, cx| s.focus(window, cx));
                }
                return;
            }
            let key = if doc.field.is_some() && k == Key::Name {
                Key::FieldName
            } else {
                k
            };
            if let Some(st) = self.inputs.get(&key) {
                st.update(cx, |s, cx| {
                    s.focus(window, cx);
                    s.select_all(window, cx);
                });
            }
        }
    }
}

/// The foreign-key constraint drawn by `line`, together with the table that owns it, or `None` when the line is not a foreign key.
pub(crate) fn fk_of_line(
    diagram: &cardinal_core::Diagram,
    line: ElementId,
) -> Option<(cardinal_core::Constraint, ElementId)> {
    diagram.elements.iter().find_map(|e| {
        e.table()?
            .constraints
            .iter()
            .find(|c| c.line == Some(line))
            .map(|c| (c.clone(), e.id))
    })
}

#[cfg(test)]
mod tests;
