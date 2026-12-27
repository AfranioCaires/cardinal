//! The cover's texts changed right where the page draws them: a click on the title, the code, the version, the date
//! or the figure opens a box over it, and a click on the status opens its choices there.

use cardinal_core::palette::contrast_ratio;
use cardinal_core::project::ModelId;
use cardinal_core::Color;
use cardinal_i18n::tr;
use cardinal_paper::{CoverField, CoverGhost, CoverKey, GhostShape};
use gpui::{
    canvas, div, point, prelude::*, px, AnyElement, Context, Font, FontWeight, Hsla, MouseButton,
    Rgba, SharedString, Styled, TextAlign, TextRun, Window,
};
use gpui_component::input::Escape;
use gpui_component::menu::DropdownMenu as _;

use super::props::Field;
use crate::theme::Tokens;
use crate::ui;
use crate::workspace::Workspace;

/// Room around a cover text that still takes its click, in screen pixels.
const PAD: f32 = 4.0;
/// The narrowest box a cover text is typed in, so a short code still has room to grow.
const EDITOR_MIN_W: f32 = 160.0;
/// The smallest type a cover text is typed in, in points, for a text whose size the cover did not give.
const MIN_SIZE: f32 = 9.0;
/// Line height of the typed text, as a fraction of its size: about what the looks set a wrapped title in.
const LEADING: f32 = 1.2;

/// The greys the place of an empty text is drawn in, the first that reads on the cover's ground being taken: the
/// app's faintest text on light and on dark, and a darker one for a light grey ground.
const GHOST_INKS: [Color; 3] = [
    Color(0x76, 0x76, 0x76, 255),
    Color(0x8A, 0x8A, 0x8A, 255),
    Color(0x5C, 0x5C, 0x5C, 255),
];
/// The inks a place takes with the pointer on it, one for each kind of ground.
const GHOST_INKS_OVER: [Color; 2] = [Color(0x0A, 0x0A, 0x0A, 255), Color(0xED, 0xED, 0xED, 255)];
/// The least contrast a place is drawn with (WCAG AA for text).
const GHOST_CONTRAST: f32 = 4.5;

/// The cover text being typed over: which one, where the cover draws it, and in which paper.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CoverEdit {
    pub key: CoverKey,
    /// The field's place among the layout's cover fields, or among its ghosts for a text the cover leaves empty.
    pub at: usize,
    pub empty: bool,
    doc: u64,
    paper: ModelId,
}

/// The paper property a cover text is, or `None` for the status, which is picked rather than typed.
fn field_of(key: CoverKey) -> Option<Field> {
    match key {
        CoverKey::Title => Some(Field::Name),
        CoverKey::Code => Some(Field::Code),
        CoverKey::Version => Some(Field::Version),
        CoverKey::Date => Some(Field::Date),
        CoverKey::Highlight => Some(Field::Highlight),
        CoverKey::Status => None,
    }
}

/// What the box over cover text `key` reads in words, for a screen reader.
fn label_of(key: CoverKey) -> SharedString {
    SharedString::from(match key {
        CoverKey::Title => tr!("paper.props.name"),
        CoverKey::Code => tr!("paper.props.code"),
        CoverKey::Version => tr!("paper.props.version"),
        CoverKey::Date => tr!("paper.props.date"),
        CoverKey::Status => tr!("paper.props.status"),
        CoverKey::Highlight => tr!("paper.props.highlight"),
    })
}

/// The stretch of its line, in points, that takes a click on the title: the whole text column, short of the cover
/// texts beside it, so a click anywhere on the title's line edits it and not only one on its letters.
fn title_span(title: &CoverField, others: &[&CoverField], column: (f32, f32)) -> (f32, f32) {
    let (mut from, mut to) = (column.0.min(title.x), column.1.max(title.x + title.w));
    let beside = others.iter().filter(|other| {
        other.key != CoverKey::Title && other.y < title.y + title.h && title.y < other.y + other.h
    });
    for other in beside {
        if other.x >= title.x + title.w {
            to = to.min(other.x);
        } else if other.x + other.w <= title.x {
            from = from.max(other.x + other.w);
        }
    }
    (from, to)
}

/// A press and release of the left button at `position`, sent through the window as the pointer would.
fn press_at(position: gpui::Point<gpui::Pixels>, window: &mut Window, cx: &mut gpui::App) {
    let down = gpui::MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: gpui::Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    };
    let up = gpui::MouseUpEvent {
        button: MouseButton::Left,
        position,
        modifiers: gpui::Modifiers::default(),
        click_count: 1,
    };
    // Whether a listener took the press does not matter: an unanswered one leaves the caret at the end.
    let _ = window.dispatch_event(gpui::PlatformInput::MouseDown(down), cx);
    let _ = window.dispatch_event(gpui::PlatformInput::MouseUp(up), cx);
}

fn rgba(color: Color) -> Rgba {
    let [r, g, b, a] = [color.0, color.1, color.2, color.3].map(|v| f32::from(v) / 255.0);
    Rgba { r, g, b, a }
}

/// The grey a place is drawn in on `ground`, and its ink with the pointer on it.
fn ghost_inks(ground: Color) -> (Rgba, Rgba) {
    let [mut rest, ..] = GHOST_INKS;
    for ink in GHOST_INKS {
        if contrast_ratio(ink, ground) >= GHOST_CONTRAST {
            rest = ink;
            break;
        }
    }
    let [dark, light] = GHOST_INKS_OVER;
    let over = if contrast_ratio(dark, ground) >= contrast_ratio(light, ground) {
        dark
    } else {
        light
    };
    (rgba(rest), rgba(over))
}

/// The box around `fields`, as left, top, width and height in points.
fn around<'a>(fields: impl Iterator<Item = &'a CoverField>) -> Option<(f32, f32, f32, f32)> {
    let (left, top, right, bottom) = fields
        .map(|f| (f.x, f.y, f.x + f.w, f.y + f.h))
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))?;
    Some((left, top, right - left, bottom - top))
}

/// `ghost` drawn at `scale` inside a box whose corner is at `origin` in points, its text in the box's own color, on a
/// screen of `density` device pixels per pixel.
fn ghost_piece(ghost: &CoverGhost, origin: (f32, f32), scale: f32, density: f32) -> AnyElement {
    let field = ghost.field;
    let place = |element: gpui::Div| {
        element
            .absolute()
            .left(px((field.x - origin.0) * scale))
            .top(px((field.y - origin.1) * scale))
            .w(px(field.w * scale))
            .h(px(field.h * scale))
    };
    match &ghost.shape {
        GhostShape::Frame {
            color,
            width,
            radius,
        } => {
            // GPUI draws borders in whole device pixels, where the page's picture thins a finer line out by fading it.
            let line = width * scale * density;
            let whole = line.round().max(1.0);
            place(div())
                .border(px(whole / density))
                .border_color(Rgba {
                    a: (line / whole).min(1.0),
                    ..rgba(*color)
                })
                .rounded(px(radius.min(field.h / 2.0) * scale))
                .into_any_element()
        }
        GhostShape::Text {
            text,
            family,
            weight,
            tracking,
            ..
        } => {
            let text = SharedString::from(text.clone());
            let font = Font {
                family: SharedString::from(family.clone()),
                features: Default::default(),
                fallbacks: None,
                weight: FontWeight(f32::from(*weight)),
                style: Default::default(),
            };
            let (size, tracking) = (px(field.size * scale), px(tracking * scale));
            let paint = canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    let color = window.text_style().color;
                    // Text with room between its letters is painted letter by letter, as GPUI has no such setting.
                    let pieces: Vec<SharedString> = if tracking == px(0.0) {
                        vec![text]
                    } else {
                        text.chars()
                            .map(|letter| SharedString::from(letter.to_string()))
                            .collect()
                    };
                    let mut x = bounds.origin.x;
                    for piece in pieces {
                        let run = TextRun {
                            len: piece.len(),
                            font: font.clone(),
                            color,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        let line = window.text_system().shape_line(piece, size, &[run], None);
                        let origin = point(x, bounds.bottom() - line.ascent);
                        let height = line.ascent + line.descent;
                        // A place that cannot be painted is still there to click.
                        line.paint(origin, height, TextAlign::Left, None, window, cx)
                            .ok();
                        x += line.width + tracking;
                    }
                },
            )
            .size_full();
            place(div()).child(paint).into_any_element()
        }
    }
}

impl Workspace {
    /// What cover text `key` shows now: the paper's own value, or what the cover prints in its place when it has none.
    fn cover_text(&self, key: CoverKey) -> String {
        let Some(paper) = self.doc().and_then(|d| d.paper()) else {
            return String::new();
        };
        let props = &paper.props;
        let first = |texts: &[&String]| {
            texts
                .iter()
                .map(|text| text.trim())
                .find(|text| !text.is_empty())
                .unwrap_or_default()
                .to_string()
        };
        match key {
            CoverKey::Title => paper.name.clone(),
            CoverKey::Code => props.code.clone(),
            CoverKey::Version => props.version.clone(),
            CoverKey::Date if props.date.is_empty() => super::today_label(),
            CoverKey::Date => props.date.clone(),
            CoverKey::Highlight => first(&[&props.highlight, &props.code, &paper.name]),
            CoverKey::Status => super::status_label(props.status).to_string(),
        }
    }

    /// Shows the places of the empty texts on page `page` while the pointer is `over` it.
    pub(super) fn paper_cover_hover(&mut self, page: usize, over: bool, cx: &mut Context<Self>) {
        if over {
            self.paper.cover_hover = Some(page);
        } else if self.paper.cover_hover == Some(page) {
            self.paper.cover_hover = None;
        }
        cx.notify();
    }

    /// Opens the box over the cover's field `at`, holding what it shows. A click at `click` puts the caret where it
    /// landed, as typing on the page would; opened from the keyboard, the text is selected.
    pub(crate) fn paper_cover_edit(
        &mut self,
        at: usize,
        click: Option<gpui::Point<gpui::Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field = self.current_layout().and_then(|l| l.covers.get(at));
        if let Some(field) = field.copied() {
            self.open_cover_edit(field, at, false, click, window, cx);
        }
    }

    /// Opens an empty box over the place the cover keeps for an empty text, the layout's ghost `at`.
    fn paper_ghost_edit(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let ghost = self.current_layout().and_then(|l| l.ghosts.get(at));
        if let Some(field) = ghost.map(|ghost| ghost.field) {
            self.open_cover_edit(field, at, true, None, window, cx);
        }
    }

    fn open_cover_edit(
        &mut self,
        field: CoverField,
        at: usize,
        empty: bool,
        click: Option<gpui::Point<gpui::Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.doc() else { return };
        let Some(paper) = doc.active_paper.clone() else {
            return;
        };
        if field_of(field.key).is_none() {
            return;
        }
        let edit = CoverEdit {
            key: field.key,
            at,
            empty,
            doc: doc.id,
            paper,
        };
        self.paper_commit(cx);
        let value = self.cover_text(field.key);
        self.paper.cover_edit = Some(edit);
        self.paper.cover_input.update(cx, |state, cx| {
            state.set_value(value, window, cx);
            state.focus(window, cx);
            if click.is_none() {
                state.select_all(window, cx);
            }
        });
        if let Some(position) = click {
            // The box is drawn on the next frame and laid out by the one after; the click is then handed to it, so
            // the field itself puts the caret under the pointer.
            window.on_next_frame(move |window, _| {
                window.on_next_frame(move |window, cx| press_at(position, window, cx));
            });
        }
        cx.notify();
    }

    /// Takes what was typed over the cover into the paper, as one undo step when it changed.
    pub(crate) fn paper_cover_done(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.paper.cover_edit.take() else {
            return;
        };
        cx.notify();
        let same_paper = self
            .doc()
            .is_some_and(|d| d.id == edit.doc && d.active_paper.as_ref() == Some(&edit.paper));
        let Some(field) = field_of(edit.key).filter(|_| same_paper) else {
            return;
        };
        let typed = self.paper.cover_input.read(cx).value().to_string();
        let value = typed.split_whitespace().collect::<Vec<_>>().join(" ");
        if value == self.cover_text(edit.key) {
            return;
        }
        self.set_paper_field(field, value, cx);
    }

    /// Closes the box over the cover and leaves the paper as it was.
    pub(crate) fn paper_cover_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.paper.cover_edit = None;
        self.paper.focus.focus(window, cx);
        cx.notify();
    }

    /// The cover texts drawn on page `page`, `page_w` points wide, at `scale` screen pixels per point, each taking its
    /// click, and the box of the one being typed over.
    pub(super) fn render_cover_fields(
        &self,
        page: usize,
        page_w: f32,
        scale: f32,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(layout) = self.current_layout() else {
            return Vec::new();
        };
        let status = self
            .doc()
            .and_then(|d| d.paper())
            .map(|p| p.props.status)
            .unwrap_or_default();
        let editing = self.paper.cover_edit.as_ref();
        let editing = editing.filter(|e| !e.empty).map(|e| e.at);
        let right = layout.text_right(page).unwrap_or(page_w);
        let on_page: Vec<&CoverField> = layout.covers.iter().filter(|f| f.page == page).collect();
        layout
            .covers
            .iter()
            .enumerate()
            .filter(|(_, field)| field.page == page)
            .map(|(at, field)| {
                if editing == Some(at) {
                    return self.render_cover_editor(field, (right, page_w), scale, tokens, cx);
                }
                let (from, to) = match field.key {
                    CoverKey::Title => title_span(field, &on_page, (page_w - right, right)),
                    _ => (field.x, field.x + field.w),
                };
                let (left, top) = (from * scale - PAD, field.y * scale - PAD);
                let (w, h) = ((to - from) * scale + 2.0 * PAD, field.h * scale + 2.0 * PAD);
                let id = SharedString::from(format!("paper-cover-{}-{at}", field.key.slug()));
                let button = ui::card_button(id, tokens, cx)
                    .size_full()
                    .p_0()
                    .accessibility_label(label_of(field.key));
                let button = if field.key == CoverKey::Status {
                    let workspace = cx.entity().downgrade();
                    button
                        .dropdown_menu(move |popup, _, _| {
                            super::props::status_menu(popup, status, workspace.clone())
                        })
                        .into_any_element()
                } else {
                    button
                        .on_click(
                            cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                                this.paper_cover_edit(at, event.mouse_position(), window, cx)
                            }),
                        )
                        .into_any_element()
                };
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(w))
                    .h(px(h))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(button)
                    .into_any_element()
            })
            .collect()
    }

    /// The places page `page` keeps for the texts the paper leaves empty, drawn in grey while the pointer is on the
    /// page or the keyboard is on one of them, each taking its click over the whole of what is drawn for it.
    pub(super) fn render_cover_ghosts(
        &self,
        page: usize,
        page_w: f32,
        scale: f32,
        tokens: &Tokens,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(layout) = self.current_layout() else {
            return Vec::new();
        };
        let right = layout.text_right(page).unwrap_or(page_w);
        let editing = self.paper.cover_edit.as_ref().filter(|e| e.empty);
        let places = &self.paper.cover_focus;
        let shown = self.paper.cover_hover == Some(page)
            || places.iter().any(|(_, focus)| focus.is_focused(window));
        let motion = ui::motion::tokens(cx);
        let level = ui::motion::glide(
            ("paper-ghosts", page),
            0.0,
            if shown { 1.0 } else { 0.0 },
            motion.fast,
            ui::motion::SOFT_ENTER,
            window,
            cx,
        );
        let density = window.scale_factor();
        let mut drawn = Vec::new();
        for &(key, ref focus) in places {
            let pieces: Vec<(usize, &CoverGhost)> = layout
                .ghosts
                .iter()
                .enumerate()
                .filter(|(_, ghost)| ghost.field.key == key && ghost.field.page == page)
                .collect();
            let target = pieces.iter().find_map(|(at, ghost)| match ghost.shape {
                GhostShape::Text {
                    value: true,
                    ground,
                    ..
                } => Some((*at, ground)),
                _ => None,
            });
            let bounds = around(pieces.iter().map(|(_, ghost)| &ghost.field));
            let Some(((target, ground), (x, y, w, h))) = target.zip(bounds) else {
                continue;
            };
            let typing = editing.is_some_and(|e| e.at == target);
            let (rest, over) = ghost_inks(ground);
            let origin = (x - PAD / scale, y - PAD / scale);
            let name = key.slug();
            let place = div()
                .id(SharedString::from(format!("paper-ghost-{name}-{page}")))
                .absolute()
                .left(px(origin.0 * scale))
                .top(px(origin.1 * scale))
                .w(px(w * scale + 2.0 * PAD))
                .h(px(h * scale + 2.0 * PAD))
                .opacity(if typing { 1.0 } else { level })
                .text_color(rest)
                .children(
                    pieces
                        .iter()
                        .filter(|(at, _)| !(typing && *at == target))
                        .map(|(_, ghost)| ghost_piece(ghost, origin, scale, density)),
                );
            if typing {
                drawn.push(place.into_any_element());
                if let Some((_, ghost)) = pieces.iter().find(|(at, _)| *at == target) {
                    drawn.push(self.render_cover_editor(
                        &ghost.field,
                        (right, page_w),
                        scale,
                        tokens,
                        cx,
                    ));
                }
                continue;
            }
            let button = ui::card_button(
                SharedString::from(format!("paper-ghost-button-{name}-{page}")),
                tokens,
                cx,
            )
            .absolute()
            .inset_0()
            .size_full()
            .p_0()
            .track_focus(focus)
            .accessibility_label(label_of(key))
            .on_click(
                cx.listener(move |this, _, window, cx| this.paper_ghost_edit(target, window, cx)),
            );
            drawn.push(
                place
                    .hover(|place| place.text_color(Hsla::from(over)))
                    .hover_transition(ui::hover_fade())
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(button)
                    .into_any_element(),
            );
        }
        drawn
    }

    /// The box a cover text is typed in, over the text and in its size, reaching the right edge of the text column
    /// (`right`, in points, on a page `page_w` wide) so it wraps where the page would, and kept inside it.
    fn render_cover_editor(
        &self,
        field: &CoverField,
        (right, page_w): (f32, f32),
        scale: f32,
        tokens: &Tokens,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let w = (field.w.max(right - field.x) * scale + 2.0 * PAD).max(EDITOR_MIN_W);
        let edge = (right.max(field.x + field.w) * scale + PAD).min(page_w * scale);
        let left = (field.x * scale - PAD).min(edge - w).max(0.0);
        let strong = matches!(field.key, CoverKey::Title | CoverKey::Highlight);
        let size = field.size.max(MIN_SIZE) * scale;
        div()
            .absolute()
            .left(px(left))
            .top(px(field.y * scale - PAD))
            .w(px(w))
            .min_h(px(field.h * scale + 2.0 * PAD))
            .px(px(PAD))
            .flex()
            .items_center()
            .rounded(ui::radius(ui::Component::Chip))
            .bg(super::sheet(tokens))
            .border_1()
            .border_color(tokens.accent)
            .text_color(tokens.text)
            .when(strong, |editor| {
                editor.font_weight(gpui::FontWeight::SEMIBOLD)
            })
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                this.paper_cover_cancel(window, cx);
                cx.stop_propagation();
            }))
            .child(
                ui::inline_textarea_sized(&self.paper.cover_input, size, LEADING)
                    .w_full()
                    .aria_label(label_of(field.key)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(key: CoverKey, x: f32, y: f32, w: f32) -> CoverField {
        CoverField {
            key,
            page: 0,
            x,
            y,
            w,
            h: 20.0,
            size: 12.0,
        }
    }

    #[test]
    fn a_click_anywhere_on_the_titles_line_edits_it_short_of_a_text_beside_it() {
        let title = field(CoverKey::Title, 100.0, 200.0, 120.0);
        let alone = title_span(&title, &[&title], (72.0, 520.0));
        assert_eq!(alone, (72.0, 520.0));

        let code = field(CoverKey::Code, 400.0, 205.0, 60.0);
        let below = field(CoverKey::Date, 72.0, 300.0, 80.0);
        assert_eq!(
            title_span(&title, &[&title, &code, &below], (72.0, 520.0)),
            (72.0, 400.0)
        );
    }
}
