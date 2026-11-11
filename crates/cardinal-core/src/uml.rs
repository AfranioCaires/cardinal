use cardinal_i18n::tr;

use crate::model::{Diagram, DiagramKind, Element, ElementKind, Line, Marker};
use crate::shapes::Glyph;
use crate::Point;

/// Line that separates two compartments of a class box.
pub const SEPARATOR: &str = "--";

/// Height of one text line inside a class box, in diagram units.
pub const LINE_HEIGHT: f32 = 16.0;

/// Space above and below the lines of each compartment, in diagram units.
pub const PADDING: f32 = 4.0;

/// Splits the content of a class box into compartments.
///
/// The first compartment is the name block (stereotypes and name), then attributes, operations and
/// any further ones. There is always at least one compartment, possibly empty.
///
/// # Examples
///
/// ```
/// use cardinal_core::uml::compartments;
///
/// let c = compartments("Order\n--\n- id: Int\n--\n+ total(): Money");
/// assert_eq!(c, vec![vec!["Order"], vec!["- id: Int"], vec!["+ total(): Money"]]);
/// ```
pub fn compartments(text: &str) -> Vec<Vec<&str>> {
    let mut out = vec![Vec::new()];
    for line in text.lines() {
        if line.trim() == SEPARATOR {
            out.push(Vec::new());
            continue;
        }
        out.last_mut()
            .expect("starts with one compartment")
            .push(line);
    }
    out
}

/// Whether a name-block line is a stereotype such as `«interface»` or `<<enumeration>>`, which is drawn in regular weight above the name.
pub fn is_stereotype(line: &str) -> bool {
    let l = line.trim();
    l.starts_with('«') || l.starts_with("<<")
}

/// Height of a compartment holding `lines` text lines. An empty compartment keeps a small gap so it stays visible.
pub fn compartment_height(lines: usize) -> f32 {
    match lines {
        0 => PADDING * 3.0,
        n => n as f32 * LINE_HEIGHT + PADDING * 2.0,
    }
}

/// Size that fits the content of a class box: the sum of the compartment heights, and a width
/// estimated from the longest line at 6.8 units per character, at least 100.
pub fn class_size(text: &str) -> (f32, f32) {
    let parts = compartments(text);
    let h = parts.iter().map(|c| compartment_height(c.len())).sum();
    let longest = parts
        .iter()
        .flatten()
        .map(|l| l.chars().count())
        .max()
        .unwrap_or(0);
    ((longest as f32 * 6.8 + 20.0).max(100.0), h)
}

/// Whether `e` is drawn as a class box, whose text holds compartments rather than a single label.
pub fn is_class_box(e: &Element) -> bool {
    matches!(&e.kind, ElementKind::Shape { shape } if crate::shapes::glyph(shape) == Glyph::Class)
}

/// Resizes a class box to its content: the height fits exactly and the width only grows, so a box the
/// user widened keeps its width. Does nothing for other elements.
pub fn fit_class_box(e: &mut Element) {
    if !is_class_box(e) {
        return;
    }
    let (w, h) = class_size(&e.text);
    e.bounds.w = e.bounds.w.max(w);
    e.bounds.h = h;
}

/// Height of a lifeline's head box for a lifeline `h` units tall.
pub fn lifeline_head(h: f32) -> f32 {
    (h * 0.3).min(40.0)
}

fn is_lifeline(e: &Element) -> bool {
    matches!(&e.kind, ElementKind::Shape { shape } if crate::shapes::glyph(shape) == Glyph::Lifeline)
}

/// Vertical range a message may attach to: below the head of a lifeline, the whole height of anything else.
fn span(e: &Element) -> (f32, f32) {
    let b = e.bounds;
    if is_lifeline(e) {
        return (b.y + lifeline_head(b.h) + 6.0, b.bottom());
    }
    (b.y, b.bottom())
}

/// Where a message meets `e`: the dashed center line of a lifeline, or the side of any other shape (such as an
/// activation bar) that faces `toward`.
fn attach_x(e: &Element, toward: f32) -> f32 {
    let b = e.bounds;
    if is_lifeline(e) {
        return b.center().x;
    }
    if toward > b.center().x {
        b.right()
    } else {
        b.x
    }
}

/// Stores the height of sequence message `e`, which [`message_route`] keeps the message at. Does nothing for other elements.
pub fn set_message_height(e: &mut Element, y: f32) {
    if let Some(l) = e.line_mut() {
        l.points = vec![Point::new(0.0, y), Point::new(0.0, y)];
    }
}

/// Route of a message in a sequence diagram: horizontal, at the height kept in the line's first stored
/// point (see [`set_message_height`]), clamped to the range both ends share. A message from an element to
/// itself is a small loop to its right.
///
/// Returns `None` outside sequence diagrams, for a line with a free end, or when the two ends share no
/// vertical range; the line is then routed like any other.
pub fn message_route(d: &Diagram, le: &Element) -> Option<Vec<Point>> {
    if d.kind != DiagramKind::Sequence {
        return None;
    }
    let l = le.line()?;
    let a = d.get(l.a.element?)?;
    let b = d.get(l.b.element?)?;
    let (lo_a, hi_a) = span(a);
    let (lo_b, hi_b) = span(b);
    let (lo, hi) = (lo_a.max(lo_b), hi_a.min(hi_b));
    if lo > hi {
        return None;
    }
    let y = l
        .points
        .first()
        .map_or((lo + hi) / 2.0, |p| p.y)
        .clamp(lo, hi);
    if a.id == b.id {
        let x = attach_x(a, f32::INFINITY);
        return Some(vec![
            Point::new(x, y),
            Point::new(x + 36.0, y),
            Point::new(x + 36.0, y + 22.0),
            Point::new(x, y + 22.0),
        ]);
    }
    let (ca, cb) = (a.bounds.center().x, b.bounds.center().x);
    Some(vec![
        Point::new(attach_x(a, cb), y),
        Point::new(attach_x(b, ca), y),
    ])
}

/// Route of a line from a UML element to itself outside sequence diagrams: a loop off the top-right corner,
/// leaving through the top edge and coming back through the right edge.
///
/// Returns `None` outside UML diagrams and for lines between two different elements.
pub fn self_loop_route(d: &Diagram, le: &Element) -> Option<Vec<Point>> {
    let l = le.line()?;
    let id =
        l.a.element
            .filter(|a| Some(*a) == l.b.element && d.kind.is_uml())?;
    let b = d.get(id)?.bounds;
    let (x, y) = (
        b.right() - (b.w * 0.25).min(24.0),
        b.y + (b.h * 0.25).min(16.0),
    );
    Some(vec![
        Point::new(x, b.y),
        Point::new(x, b.y - 24.0),
        Point::new(b.right() + 24.0, b.y - 24.0),
        Point::new(b.right() + 24.0, y),
        Point::new(b.right(), y),
    ])
}

/// A UML relationship, applied to a line as a preset of its dash, arrowheads and end markers.
///
/// The target end is `b`, where the line was dropped: the parent of a generalization, the whole of an
/// aggregation or composition, the receiver of a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Association,
    DirectedAssociation,
    Generalization,
    Realization,
    Dependency,
    Aggregation,
    Composition,
    Include,
    Extend,
    SyncMessage,
    AsyncMessage,
    Reply,
    Transition,
}

/// The line fields a relation decides, compared to recognize the relation of an existing line.
#[derive(Clone, Copy, PartialEq)]
struct Signature {
    dashed: bool,
    a_arrow: bool,
    b_arrow: bool,
    /// Only meaningful when an end has an arrowhead; normalized to `false` otherwise.
    open: bool,
    a_marker: Marker,
    b_marker: Marker,
}

impl Signature {
    fn of(l: &Line) -> Self {
        Self {
            dashed: l.dashed,
            a_arrow: l.a.arrow,
            b_arrow: l.b.arrow,
            open: l.open_arrow && (l.a.arrow || l.b.arrow),
            a_marker: l.a.marker,
            b_marker: l.b.marker,
        }
    }
}

impl Relation {
    /// Every relation, in picker order.
    pub const ALL: [Relation; 13] = [
        Relation::Association,
        Relation::DirectedAssociation,
        Relation::Generalization,
        Relation::Realization,
        Relation::Dependency,
        Relation::Aggregation,
        Relation::Composition,
        Relation::Include,
        Relation::Extend,
        Relation::SyncMessage,
        Relation::AsyncMessage,
        Relation::Reply,
        Relation::Transition,
    ];

    /// The relations offered for lines in diagrams of kind `kind`; empty for non-UML kinds.
    pub fn for_kind(kind: DiagramKind) -> &'static [Relation] {
        match kind {
            DiagramKind::Class => &[
                Relation::Association,
                Relation::DirectedAssociation,
                Relation::Generalization,
                Relation::Realization,
                Relation::Dependency,
                Relation::Aggregation,
                Relation::Composition,
            ],
            DiagramKind::UseCase => &[
                Relation::Association,
                Relation::Generalization,
                Relation::Include,
                Relation::Extend,
            ],
            DiagramKind::Sequence => &[
                Relation::SyncMessage,
                Relation::AsyncMessage,
                Relation::Reply,
            ],
            DiagramKind::State => &[Relation::Transition],
            _ => &[],
        }
    }

    /// The relation a new line gets in diagrams of kind `kind`, or `None` outside UML.
    pub fn default_for(kind: DiagramKind) -> Option<Relation> {
        Self::for_kind(kind).first().copied()
    }

    /// Localized name.
    pub fn label(self) -> &'static str {
        match self {
            Relation::Association => tr!("core.uml_relation.association"),
            Relation::DirectedAssociation => tr!("core.uml_relation.directed_association"),
            Relation::Generalization => tr!("core.uml_relation.generalization"),
            Relation::Realization => tr!("core.uml_relation.realization"),
            Relation::Dependency => tr!("core.uml_relation.dependency"),
            Relation::Aggregation => tr!("core.uml_relation.aggregation"),
            Relation::Composition => tr!("core.uml_relation.composition"),
            Relation::Include => tr!("core.uml_relation.include"),
            Relation::Extend => tr!("core.uml_relation.extend"),
            Relation::SyncMessage => tr!("core.uml_relation.sync_message"),
            Relation::AsyncMessage => tr!("core.uml_relation.async_message"),
            Relation::Reply => tr!("core.uml_relation.reply"),
            Relation::Transition => tr!("core.uml_relation.transition"),
        }
    }

    /// The stereotype a use case dependency shows as its line text, or `None` for relations without one.
    pub fn stereotype(self) -> Option<&'static str> {
        match self {
            Relation::Include => Some("«include»"),
            Relation::Extend => Some("«extend»"),
            _ => None,
        }
    }

    fn signature(self) -> Signature {
        let plain = Signature {
            dashed: false,
            a_arrow: false,
            b_arrow: false,
            open: false,
            a_marker: Marker::None,
            b_marker: Marker::None,
        };
        let arrow = |dashed: bool, open: bool| Signature {
            dashed,
            b_arrow: true,
            open,
            ..plain
        };
        let marker = |dashed: bool, m: Marker| Signature {
            dashed,
            b_marker: m,
            ..plain
        };
        match self {
            Relation::Association => plain,
            Relation::DirectedAssociation | Relation::AsyncMessage | Relation::Transition => {
                arrow(false, true)
            }
            Relation::Generalization => marker(false, Marker::Triangle),
            Relation::Realization => marker(true, Marker::Triangle),
            Relation::Dependency | Relation::Include | Relation::Extend | Relation::Reply => {
                arrow(true, true)
            }
            Relation::Aggregation => marker(false, Marker::Diamond),
            Relation::Composition => marker(false, Marker::FilledDiamond),
            Relation::SyncMessage => arrow(false, false),
        }
    }

    /// Turns line element `e` into this relation, keeping its ends, route and end labels.
    ///
    /// The stereotype text of include and extend is set, and a stereotype left over from a previous
    /// preset is cleared; other line text is kept. Does nothing if `e` is not a line.
    pub fn apply(self, e: &mut Element) {
        let Some(l) = e.line_mut() else { return };
        let s = self.signature();
        l.dashed = s.dashed;
        l.a.arrow = s.a_arrow;
        l.b.arrow = s.b_arrow;
        l.open_arrow = s.open;
        l.a.marker = s.a_marker;
        l.b.marker = s.b_marker;
        let leftover = Self::ALL
            .iter()
            .any(|r| r.stereotype() == Some(e.text.as_str()));
        if let Some(st) = self.stereotype() {
            e.text = st.to_string();
            return;
        }
        if leftover {
            e.text.clear();
        }
    }

    /// The relation among `choices` that line element `e` currently matches, if any.
    ///
    /// Include and extend share their look with dependency, so they are told apart by the stereotype text.
    pub fn of(e: &Element, choices: &[Relation]) -> Option<Relation> {
        let l = e.line()?;
        let sig = Signature::of(l);
        let looks = |r: &&Relation| r.signature() == sig;
        choices
            .iter()
            .filter(looks)
            .find(|r| r.stereotype() == Some(e.text.as_str()))
            .or_else(|| {
                choices
                    .iter()
                    .filter(looks)
                    .find(|r| r.stereotype().is_none())
            })
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ElementId;
    use crate::Rect;

    fn line() -> Element {
        Element::new(
            ElementId(1),
            ElementKind::Line(Line::default()),
            Rect::default(),
            "",
        )
    }

    #[test]
    fn every_relation_is_recognized_after_applying_it() {
        for kind in DiagramKind::ALL {
            let choices = Relation::for_kind(kind);
            for &r in choices {
                let mut e = line();
                r.apply(&mut e);
                assert_eq!(Relation::of(&e, choices), Some(r), "{kind:?} {r:?}");
            }
        }
    }

    #[test]
    fn switching_away_from_include_clears_its_stereotype_only() {
        let mut e = line();
        Relation::Include.apply(&mut e);
        assert_eq!(e.text, "«include»");
        Relation::Association.apply(&mut e);
        assert_eq!(e.text, "");
        e.text = "owns".into();
        Relation::Generalization.apply(&mut e);
        assert_eq!(e.text, "owns");
    }

    #[test]
    fn messages_stay_horizontal_at_their_height() {
        let mut d = Diagram::new(DiagramKind::Sequence, "s");
        let lifeline = crate::shapes::def("uml_lifeline").unwrap();
        let a = crate::edit::create_shape(&mut d, lifeline, Point::new(100.0, 200.0));
        let b = crate::edit::create_shape(&mut d, lifeline, Point::new(300.0, 200.0));
        let m = crate::edit::connect_shapes(&mut d, a, b).unwrap()[0];
        set_message_height(d.get_mut(m).unwrap(), 180.0);
        let pts = crate::layout::route(&d, d.get(m).unwrap());
        assert_eq!(
            pts,
            vec![Point::new(100.0, 180.0), Point::new(300.0, 180.0)]
        );
        set_message_height(d.get_mut(m).unwrap(), -500.0);
        let top = crate::layout::route(&d, d.get(m).unwrap())[0].y;
        assert!(top > d.get(a).unwrap().bounds.y + lifeline_head(320.0));
    }

    #[test]
    fn class_size_grows_with_content() {
        let (w1, h1) = class_size("A");
        let (w2, h2) = class_size("A\n--\n- a_rather_long_attribute_name: String\n--\n+ f()");
        assert!(h2 > h1 && w2 > w1);
        assert_eq!(compartments(""), vec![Vec::<&str>::new()]);
        assert!(
            is_stereotype("«interface»") && is_stereotype("<<enum>>") && !is_stereotype("Order")
        );
    }
}
