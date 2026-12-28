//! The bar floating over the bottom of the canvas: select, add a shape, link two shapes, write text; and the sheet of shapes it opens.
//! The properties of the selection open from the row of actions over it, not from this bar.

use cardinal_core::{edit, layout, Diagram, ElementId, ElementKind, Rect};
use cardinal_i18n::tr;
use gpui::{
    canvas, div, prelude::*, px, AnyElement, ClickEvent, Context, FontWeight, SharedString,
    TouchPhase, Window,
};

use super::board::Board;
use super::look;
use super::sheet::{self, Drawer};
use crate::theme::tokens::{space, Control};
use crate::tools::Tool;
use crate::ui::{self, ButtonSize, ButtonVariant};

/// What a button of the bar shows over its name.
#[derive(Clone, Copy)]
enum Face {
    /// The tool's glyph, drawn as on the desktop's rail.
    Tool(Tool),
    /// One of the phone's own icons, by name.
    Own(&'static str),
}

/// The least width of a shape in the sheet: four across a phone.
const CELL: f32 = 84.0;
/// What a cell leaves around its longest word: its border on both sides and a pixel of rounding.
const WORD_ROOM: f32 = 4.0;
/// What stays free under a new note for the lines it will have, in diagram units.
const TO_WRITE: f32 = 48.0;
/// The share of the sheet still under the edge when it starts to take taps.
const RISEN: f32 = 0.1;
/// The tallest the sheet of shapes gets before it scrolls.
const SHAPES_MOST: f32 = 380.0;

/// What a tool of the sheet added to a diagram.
struct Added {
    /// The element to select, new or the table a field was added to.
    id: ElementId,
    /// The new field of the table, when that is what was added.
    field: Option<usize>,
    /// Whether it is written right away, since its text is what it was added for.
    named: bool,
}

/// Whether the phone's sheet offers `tool`: what one tap makes on its own or on the selected element.
fn offered(tool: Tool) -> bool {
    let joins = matches!(
        tool,
        Tool::Attribute | Tool::Identifier | Tool::Specialization | Tool::Field | Tool::KeyField
    );
    (joins || tool.places()) && tool != Tool::Text
}

/// The table a new field goes to: the selected one, or the only one of the diagram.
fn field_table(diagram: &Diagram, selected: Option<ElementId>) -> Option<ElementId> {
    let is_table = |id: &ElementId| diagram.get(*id).is_some_and(|e| e.table().is_some());
    if let Some(table) = selected.filter(is_table) {
        return Some(table);
    }
    let mut tables = diagram.elements.iter().filter(|e| e.table().is_some());
    let only = tables.next().filter(|_| tables.next().is_none());
    only.map(|e| e.id)
}

/// Adds what `tool` makes to `diagram`: joined to the `selected` element when it belongs to one, as an attribute does,
/// and otherwise in the free place of `view` nearest to its middle.
fn add(
    diagram: &mut Diagram,
    tool: Tool,
    selected: Option<ElementId>,
    view: Rect,
) -> Option<Added> {
    let middle = view.center();
    let mut named = false;
    let mut field = None;
    let id = match tool {
        Tool::Attribute | Tool::Identifier => {
            named = true;
            let identifier = tool == Tool::Identifier;
            let owner = selected.and_then(|id| edit::attribute_owner(diagram, id));
            let mark = if identifier { "*" } else { "" };
            let name = format!("{mark}{}", tr!("core.new_name.attribute"));
            let joined = owner.map(|owner| edit::add_attribute(diagram, owner, &name));
            if let Some(id) = joined.and_then(|made| made.first().copied()) {
                return Some(Added { id, field, named });
            }
            let made = edit::attach_attribute(diagram, None, middle, identifier);
            made.first().copied()?
        }
        Tool::Specialization => {
            let general = selected.filter(|id| {
                diagram
                    .get(*id)
                    .is_some_and(|e| matches!(e.kind, ElementKind::Entity))
            });
            if let Some(general) = general {
                let id = edit::specialize(diagram, general).first().copied()?;
                return Some(Added { id, field, named });
            }
            edit::create(
                diagram,
                ElementKind::Specialization(Default::default()),
                middle,
            )
        }
        Tool::Field | Tool::KeyField => {
            named = true;
            let key = tool == Tool::KeyField;
            if let Some(id) = field_table(diagram, selected) {
                field = edit::add_field(diagram, id, key, false);
                return Some(Added { id, field, named });
            }
            let id = edit::create(diagram, ElementKind::Table(Default::default()), middle);
            field = edit::add_field(diagram, id, key, false);
            id
        }
        tool => tool.place(diagram, middle)?,
    };
    if let Some(note) = diagram
        .get_mut(id)
        .filter(|e| matches!(e.kind, ElementKind::Text))
    {
        note.text.clear();
        named = true;
    }
    let mut bounds = layout::drawn_bounds(diagram.get(id)?);
    if tool == Tool::Text {
        bounds.h += TO_WRITE;
    }
    let spot = edit::free_spot(diagram, &[id], (bounds.w, bounds.h), middle, view);
    let from = bounds.center();
    layout::move_elements(
        diagram,
        &[id],
        (spot.x - from.x).round(),
        (spot.y - from.y).round(),
    );
    Some(Added { id, field, named })
}

impl Board {
    /// The tools of the diagram's kind offered in the sheet, in the desktop rail's order. The note is left out: it has
    /// its own button in the bar.
    pub(super) fn placeable(&self) -> Vec<Tool> {
        Tool::for_kind(self.doc().diagram.kind)
            .into_iter()
            .filter(|tool| offered(*tool))
            .collect()
    }

    /// Adds what `tool` makes where it shows, selects it and closes the sheet. A note, an attribute or a field
    /// opens the keyboard to write it; a note starts blank.
    pub(super) fn place(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_writing(cx);
        self.close_shapes(cx);
        self.stop_linking();
        self.gathering = false;
        if self.doc.read_only {
            return;
        }
        let selected = match self.doc.selection.as_slice() {
            [only] => Some(*only),
            _ => None,
        };
        let mut next = self.doc.diagram.clone();
        let Some(added) = add(&mut next, tool, selected, self.free_view()) else {
            return;
        };
        let label = tool.place_label();
        let before = std::mem::replace(&mut self.doc.diagram, next);
        self.doc.touch();
        self.doc.select(vec![added.id]);
        self.doc.field = added.field.map(|i| (added.id, i));
        self.reveal_selection();
        if added.named {
            self.write(Some((before, label)), window, cx);
            return;
        }
        let next = std::mem::replace(&mut self.doc.diagram, before);
        self.doc.commit(&label, next);
        cx.emit(super::board::Edited);
        cx.notify();
    }

    fn tool_button(
        &self,
        id: &'static str,
        face: Face,
        label: SharedString,
        on: bool,
    ) -> gpui_component::button::Button {
        let color = if on {
            self.tokens.accent_text
        } else {
            self.tokens.text_muted
        };
        let wash = self.tokens.accent_wash;
        ui::control(id, ButtonVariant::Ghost, ButtonSize::Default)
            .flex_1()
            .min_w(px(0.0))
            .px_0()
            .h_full()
            .rounded(px(look::canvas::TOOL_RADIUS))
            .when(on, |button| button.bg(wash))
            .accessibility_label(label.clone())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(look::canvas::TOOL_GAP))
                    .child(match face {
                        Face::Tool(tool) => canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                crate::tools::paint_glyph(tool, bounds, color, window, cx)
                            },
                        )
                        .size(px(look::canvas::ICON))
                        .into_any_element(),
                        Face::Own(name) => {
                            look::canvas::icon(look::canvas::own(name), color, look::canvas::ICON)
                                .into_any_element()
                        }
                    })
                    .child(
                        div()
                            .whitespace_nowrap()
                            .text_size(px(look::canvas::TOOL_TEXT))
                            .line_height(px(look::canvas::TOOL_LINE))
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color)
                            .child(label),
                    ),
            )
    }

    /// The bar of tools floating over the bottom of the canvas.
    pub(super) fn render_toolbar(&self, cx: &mut Context<Self>) -> AnyElement {
        let adding = self.shapes.as_ref().is_some_and(|sheet| !sheet.closing());
        let selecting = !self.link_tool && !adding;
        let bar = look::canvas::float(&self.tokens, look::canvas::DOCK_RADIUS)
            .bg(self.tokens.raised)
            .occlude()
            .w_full()
            .max_w(px(look::canvas::DOCK_MOST))
            .h_full()
            .p(px(space::INSIDE))
            .flex()
            .gap(px(look::canvas::TOOLS_APART))
            .child(
                self.tool_button(
                    "phone-tool-select",
                    Face::Own("select"),
                    tr!("tools.label.select").into(),
                    selecting,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.stop_linking();
                    cx.notify();
                })),
            )
            .child(
                self.tool_button(
                    "phone-tool-shape",
                    Face::Own("shape"),
                    tr!("phone.shape").into(),
                    adding,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.toggle_shapes(cx);
                })),
            )
            .child(
                self.tool_button(
                    "phone-tool-link",
                    Face::Own("link"),
                    tr!("tools.label.link").into(),
                    self.link_tool,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_link(cx))),
            )
            .child(
                self.tool_button(
                    "phone-tool-text",
                    Face::Tool(Tool::Text),
                    tr!("tools.label.text").into(),
                    false,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.place(Tool::Text, window, cx)
                })),
            );
        div()
            .absolute()
            .left(px(space::GROUPS))
            .right(px(space::GROUPS))
            .bottom(px(self.covered.1 - look::canvas::DOCK))
            .h(px(look::canvas::DOCK))
            .flex()
            .justify_center()
            .child(bar)
            .into_any_element()
    }

    fn toggle_shapes(&mut self, cx: &mut Context<Self>) {
        if self.shapes.as_ref().is_some_and(|sheet| !sheet.closing()) {
            self.close_shapes(cx);
            return;
        }
        self.props = None;
        self.stop_linking();
        self.shapes = Some(Drawer::opening(ui::motion::now(cx), cx.reduce_motion()));
        cx.notify();
    }

    /// Lowers the sheet of shapes, and drops it once it is down.
    pub(super) fn close_shapes(&mut self, cx: &mut Context<Self>) {
        let (now, reduced) = (ui::motion::now(cx), cx.reduce_motion());
        let Some(sheet) = self.shapes.as_mut().filter(|sheet| !sheet.closing()) else {
            return;
        };
        let number = sheet.close(now, reduced);
        let duration = sheet.duration();
        Self::after_shapes_close(duration, number, cx);
    }

    fn after_shapes_close(duration: std::time::Duration, number: u64, cx: &mut Context<Self>) {
        sheet::after_close(
            duration,
            move |this: &Self| this.shapes.as_ref().is_some_and(|sheet| sheet.gone(number)),
            |this, cx| {
                this.shapes = None;
                cx.notify();
            },
            cx,
        );
        cx.notify();
    }

    fn pull_shapes(&mut self, phase: TouchPhase, y: f32, cx: &mut Context<Self>) {
        let (now, reduced) = (ui::motion::now(cx), cx.reduce_motion());
        let Some(sheet) = &mut self.shapes else {
            return;
        };
        let closed = sheet.follow(phase, y, now, reduced);
        let duration = sheet.duration();
        match closed {
            Some(number) => Self::after_shapes_close(duration, number, cx),
            None => cx.notify(),
        }
    }

    /// The sheet of the kind's shapes, over the bottom of the canvas.
    pub(super) fn render_shapes(
        &self,
        bottom: gpui::Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let sheet = self.shapes.as_ref()?;
        let closing = sheet.closing();
        let (offset, scrim) = sheet::sample(sheet, window, cx);
        let room = f32::from(self.bounds.get().size.width) - 2.0 * space::GROUPS;
        let tools = self.placeable();
        let longest = tools
            .iter()
            .flat_map(|tool| tool.label().split_whitespace())
            .map(|word| {
                let size = look::canvas::LABEL_TEXT;
                super::board::text_width(word, size, FontWeight::NORMAL, window) + WORD_ROOM
            })
            .fold(CELL, f32::max);
        let across = (room / longest).floor().max(1.0);
        let tokens = self.tokens;
        let color = tokens.text_muted;
        let cells: Vec<_> = tools
            .into_iter()
            .enumerate()
            .map(|(i, tool)| {
                ui::plain_button(SharedString::from(format!("phone-place-{i}")))
                    .w(gpui::relative(1.0 / across))
                    .px_0()
                    .py(px(space::INSIDE))
                    .h_auto()
                    .min_h(ui::height(Control::TouchRow))
                    .items_start()
                    .rounded(px(look::canvas::TOOL_RADIUS))
                    .accessibility_label(tool.label())
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        // The second tap of a double one on the button lands on the sheet as it rises.
                        let now = ui::motion::now(cx);
                        let sheet = this.shapes.as_ref();
                        if sheet.is_some_and(|sheet| sheet.hidden(now) < RISEN) {
                            this.place(tool, window, cx)
                        }
                    }))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(look::canvas::TOOL_GAP))
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, cx| {
                                        crate::tools::paint_glyph(tool, bounds, color, window, cx)
                                    },
                                )
                                .size(px(look::canvas::ICON)),
                            )
                            .child(
                                div()
                                    .text_size(px(look::canvas::LABEL_TEXT))
                                    .line_height(px(look::canvas::LABEL_LINE))
                                    .text_color(tokens.text)
                                    .whitespace_normal()
                                    .line_clamp(2)
                                    .w_full()
                                    .text_center()
                                    .child(tool.label()),
                            ),
                    )
            })
            .collect();
        let panel = div()
            .id("phone-shapes")
            .occlude()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(-offset))
            .pb(bottom + px(space::RELATED))
            .flex()
            .flex_col()
            .bg(tokens.raised)
            .rounded_t(px(look::canvas::DOCK_RADIUS))
            .shadow(look::canvas::sheet_shadow(&tokens))
            .child(sheet.measure())
            .child(sheet::below(tokens.raised))
            .child(sheet::grip(sheet.grasp(), cx.entity(), Self::pull_shapes))
            .child(look::canvas::grab_bar(&tokens))
            .child(look::canvas::sheet_header(
                &tokens,
                tr!("phone.shape"),
                None,
                "phone-shapes-close",
                Self::close_shapes,
                cx,
            ))
            .child(
                div()
                    .id("phone-shapes-list")
                    .max_h(px(SHAPES_MOST))
                    .overflow_y_scroll()
                    .track_scroll(sheet.grasp().content())
                    .px(px(space::GROUPS))
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_y(px(space::INSIDE))
                    .children(cells),
            );
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .id("phone-shapes-scrim")
                        .absolute()
                        .inset_0()
                        .bg(gpui::black()
                            .opacity(scrim * look::canvas::scrim(&tokens) / sheet::SCRIM))
                        .when(!closing, |scrim| {
                            // A tap outside the sheet closes it; the sheet's own close button is the control for it.
                            scrim.occlude().on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
                                    this.close_shapes(cx)
                                }),
                            )
                        }),
                )
                .child(panel)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::DiagramKind;

    const VIEW: Rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 390.0,
        h: 640.0,
    };

    #[test]
    fn everything_the_desktop_makes_with_one_tool_is_offered() {
        let missing: Vec<Tool> = Tool::for_kind(DiagramKind::Conceptual)
            .into_iter()
            .chain(Tool::for_kind(DiagramKind::Logical))
            .filter(|tool| !offered(*tool))
            .filter(|tool| {
                !matches!(
                    tool,
                    Tool::Select
                        | Tool::Hand
                        | Tool::Link
                        | Tool::Text
                        | Tool::FreeText
                        | Tool::Comment
                )
            })
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn attributes_join_the_selected_entity_and_the_next_one_joins_it_too() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
        let entity = add(&mut diagram, Tool::Entity, None, VIEW).unwrap().id;
        let first = add(&mut diagram, Tool::Identifier, Some(entity), VIEW).unwrap();
        let second = add(&mut diagram, Tool::Attribute, Some(first.id), VIEW).unwrap();
        assert!(first.named && second.named);
        assert_eq!(diagram.neighbors(entity).len(), 2);
        let ElementKind::Attribute(attribute) = &diagram.get(first.id).unwrap().kind else {
            panic!("an identifier is an attribute");
        };
        assert!(attribute.identifier);
    }

    #[test]
    fn a_field_goes_to_the_only_table_or_brings_its_own() {
        let mut diagram = Diagram::new(DiagramKind::Logical, "t");
        let first = add(&mut diagram, Tool::KeyField, None, VIEW).unwrap();
        let second = add(&mut diagram, Tool::Field, None, VIEW).unwrap();
        assert_eq!(first.id, second.id);
        let table = diagram.get(first.id).unwrap().table().unwrap();
        assert_eq!(second.field, Some(table.fields.len() - 1));
        assert!(table.fields[first.field.unwrap()].primary_key);
    }

    #[test]
    fn shapes_added_one_after_the_other_do_not_cover_each_other() {
        let mut diagram = Diagram::new(DiagramKind::Conceptual, "t");
        let mut placed: Vec<Rect> = Vec::new();
        for tool in [Tool::Entity, Tool::Relationship, Tool::Entity] {
            let id = add(&mut diagram, tool, None, VIEW).unwrap().id;
            let bounds = diagram.get(id).unwrap().bounds;
            assert!(placed.iter().all(|other| !other.intersects(&bounds)));
            placed.push(bounds);
        }
    }
}
