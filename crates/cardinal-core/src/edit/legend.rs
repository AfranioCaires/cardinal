//! Legends: the block that explains the connections and group colours a diagram uses.
use crate::extra::{legend_anchor, legend_row, LegendAnchor};
use crate::model::{Diagram, ElementId, ElementKind, LegendItem, LegendShape, LineSample};
use crate::{Color, Point, Rect};
use cardinal_i18n::tr;

/// Gap between a legend and the drawing it explains.
const MARGIN: f32 = 24.0;
/// Height of one entry.
const ENTRY_H: f32 = 18.0;
/// Height of the title line.
const TITLE_H: f32 = 22.0;
/// Width of one character of an entry, for sizing the block.
const CHAR_W: f32 = 6.6;
/// Width taken by the swatch or the line sample of an entry, plus its gap.
const SWATCH_W: f32 = 42.0;

/// The distinct ways the connections of `diagram` are drawn, in order of first use.
pub fn connection_samples(diagram: &Diagram) -> Vec<LineSample> {
    let mut samples: Vec<LineSample> = Vec::new();
    for line in diagram.elements.iter().filter_map(|e| e.line()) {
        let sample = LineSample {
            dashed: line.dashed,
            start_arrow: line.a.arrow,
            end_arrow: line.line_end.arrow,
        };
        if !samples.contains(&sample) {
            samples.push(sample);
        }
    }
    samples
}

/// What a legend calls a connection drawn as `sample`.
pub fn sample_name(sample: LineSample) -> &'static str {
    match (sample.start_arrow, sample.end_arrow, sample.dashed) {
        (false, false, false) => tr!("core.legend.line"),
        (false, false, true) => tr!("core.legend.line_dashed"),
        (false, true, false) => tr!("core.legend.arrow"),
        (false, true, true) => tr!("core.legend.arrow_dashed"),
        (true, false, false) => tr!("core.legend.arrow_back"),
        (true, false, true) => tr!("core.legend.arrow_back_dashed"),
        (true, true, false) => tr!("core.legend.two_way"),
        (true, true, true) => tr!("core.legend.two_way_dashed"),
    }
}

/// The entries a legend of `diagram` lists: one per kind of connection, then one per colored, named group.
pub fn legend_items(diagram: &Diagram) -> Vec<LegendItem> {
    let connections = connection_samples(diagram)
        .into_iter()
        .map(|sample| LegendItem {
            text: sample_name(sample).to_string(),
            sample: Some(sample),
            ..LegendItem::default()
        });
    let mut seen: Vec<(String, Color)> = Vec::new();
    for element in diagram.elements.iter().filter(|e| e.container) {
        let name = element.text.lines().next().unwrap_or("").trim();
        let Some(color) = element.style.fill.filter(|c| c.3 > 0) else {
            continue;
        };
        let entry = (name.to_string(), color);
        if !name.is_empty() && !seen.contains(&entry) {
            seen.push(entry);
        }
    }
    let groups = seen.into_iter().map(|(text, color)| LegendItem {
        text,
        color: Some(color),
        ..LegendItem::default()
    });
    connections.chain(groups).collect()
}

/// The size of a legend titled `title` listing `items`, one under the other or side by side when `row`.
pub fn legend_size(title: &str, items: &[LegendItem], row: bool) -> (f32, f32) {
    let width = |item: &LegendItem| SWATCH_W + item.text.chars().count() as f32 * CHAR_W;
    let head = if title.trim().is_empty() {
        0.0
    } else {
        TITLE_H
    };
    let title_w = title.chars().count() as f32 * CHAR_W + 16.0;
    if row {
        let across: f32 = items.iter().map(width).sum::<f32>() + 16.0;
        return (across.max(title_w).max(80.0), head + ENTRY_H + 14.0);
    }
    let widest = items.iter().map(width).fold(0.0, f32::max) + 16.0;
    (
        widest.max(title_w).max(120.0),
        head + items.len() as f32 * ENTRY_H + 12.0,
    )
}

/// Adds a legend of `diagram`'s connections and group colors centered on `at`, and returns its id.
pub fn add_legend(diagram: &mut Diagram, at: Point) -> ElementId {
    let items = legend_items(diagram);
    let title = tr!("core.legend.title");
    let (w, h) = legend_size(title, &items, false);
    diagram.add(
        ElementKind::Legend { items },
        Rect::new((at.x - w / 2.0).round(), (at.y - h / 2.0).round(), w, h),
        title,
    )
}

/// Lists again what `diagram` uses in legend `id`, resizes it for its layout and puts it back in its corner. Entries a
/// person wrote or changed stay as they are, in their place; the others follow the diagram, and what the diagram
/// uses that no entry covers yet is added at the end.
pub fn refresh_legend(diagram: &mut Diagram, id: ElementId) {
    let mut automatic = legend_items(diagram);
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    let ElementKind::Legend { items: current } = &mut element.kind else {
        return;
    };
    let mut merged: Vec<LegendItem> = Vec::new();
    for item in std::mem::take(current) {
        if item.edited {
            merged.push(item);
            continue;
        }
        if let Some(at) = automatic.iter().position(|a| same_source(a, &item)) {
            merged.push(automatic.remove(at));
        }
    }
    let covered = |automatic: &LegendItem, merged: &[LegendItem]| {
        merged
            .iter()
            .any(|item| item.edited && same_source(item, automatic))
    };
    let fresh: Vec<LegendItem> = automatic
        .into_iter()
        .filter(|item| !covered(item, &merged))
        .collect();
    merged.extend(fresh);
    *current = merged;
    arrange_legend(diagram, id);
}

/// Whether two entries show the same thing of the diagram: the same kind of connection or the same group colour.
fn same_source(a: &LegendItem, b: &LegendItem) -> bool {
    match (a.sample, b.sample) {
        (Some(x), Some(y)) => x == y,
        (None, None) => a.color.is_some() && a.color == b.color && a.shape == b.shape,
        _ => false,
    }
}

/// What a new legend entry shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegendSwatch {
    Connection,
    Shape,
    Color,
}

/// Appends an entry showing `swatch` to legend `id` and returns its index.
pub fn add_legend_item(
    diagram: &mut Diagram,
    id: ElementId,
    swatch: LegendSwatch,
) -> Option<usize> {
    let item = match swatch {
        LegendSwatch::Connection => {
            let sample = LineSample {
                dashed: false,
                start_arrow: false,
                end_arrow: true,
            };
            LegendItem {
                text: sample_name(sample).to_string(),
                sample: Some(sample),
                edited: true,
                ..LegendItem::default()
            }
        }
        LegendSwatch::Shape => LegendItem {
            text: tr!("core.legend.new_shape").to_string(),
            shape: Some(LegendShape::Rectangle),
            edited: true,
            ..LegendItem::default()
        },
        LegendSwatch::Color => LegendItem {
            text: tr!("core.legend.new_color").to_string(),
            color: Some(Color(120, 120, 120, 255)),
            edited: true,
            ..LegendItem::default()
        },
    };
    let ElementKind::Legend { items } = &mut diagram.get_mut(id)?.kind else {
        return None;
    };
    items.push(item);
    let index = items.len() - 1;
    arrange_legend(diagram, id);
    Some(index)
}

/// Changes entry `index` of legend `id` with `change` and marks it as written by a person.
pub fn update_legend_item(
    diagram: &mut Diagram,
    id: ElementId,
    index: usize,
    change: impl FnOnce(&mut LegendItem),
) -> bool {
    let Some(ElementKind::Legend { items }) = diagram.get_mut(id).map(|e| &mut e.kind) else {
        return false;
    };
    let Some(item) = items.get_mut(index) else {
        return false;
    };
    change(item);
    item.edited = true;
    arrange_legend(diagram, id);
    true
}

/// Moves entry `from` of legend `id` to position `to` and returns where it landed. Reordering is a change a person
/// made, so the entry is kept when the legend is refreshed.
pub fn move_legend_item(
    diagram: &mut Diagram,
    id: ElementId,
    from: usize,
    to: usize,
) -> Option<usize> {
    let ElementKind::Legend { items } = &mut diagram.get_mut(id)?.kind else {
        return None;
    };
    if from >= items.len() || to >= items.len() {
        return None;
    }
    let mut item = items.remove(from);
    item.edited = true;
    items.insert(to, item);
    arrange_legend(diagram, id);
    Some(to)
}

/// Removes entry `index` of legend `id`.
pub fn remove_legend_item(diagram: &mut Diagram, id: ElementId, index: usize) -> bool {
    let Some(ElementKind::Legend { items }) = diagram.get_mut(id).map(|e| &mut e.kind) else {
        return false;
    };
    if index >= items.len() {
        return false;
    }
    items.remove(index);
    arrange_legend(diagram, id);
    true
}

/// Resizes legend `id` for its entries and layout and, when it is anchored, moves it to its corner of the rest of the
/// drawing.
pub fn arrange_legend(diagram: &mut Diagram, id: ElementId) {
    let Some(element) = diagram.get(id) else {
        return;
    };
    let ElementKind::Legend { items } = &element.kind else {
        return;
    };
    let (w, h) = legend_size(&element.text, items, legend_row(&element.extra));
    let anchor = legend_anchor(&element.extra);
    let others = diagram
        .elements
        .iter()
        .filter(|e| e.id != id)
        .map(|e| diagram.visual_bounds(e))
        .reduce(|a, b| a.union(&b));
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    let (x, y) = match (anchor, others) {
        (Some(anchor), Some(area)) => {
            let above = area.y - MARGIN - h;
            let below = area.bottom() + MARGIN;
            let centre_x = area.x + (area.w - w) / 2.0;
            let centre_y = area.y + (area.h - h) / 2.0;
            match anchor {
                LegendAnchor::TopLeft => (area.x, above),
                LegendAnchor::Top => (centre_x, above),
                LegendAnchor::TopRight => (area.right() - w, above),
                LegendAnchor::Left => (area.x - MARGIN - w, centre_y),
                LegendAnchor::Right => (area.right() + MARGIN, centre_y),
                LegendAnchor::BottomLeft => (area.x, below),
                LegendAnchor::Bottom => (centre_x, below),
                LegendAnchor::BottomRight => (area.right() - w, below),
            }
        }
        _ => (element.bounds.x, element.bounds.y),
    };
    element.bounds = Rect::new(x.round(), y.round(), w, h);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extra::{set_legend_anchor, set_legend_row};
    use crate::{DiagramKind, ElementKind};

    fn flow() -> Diagram {
        let mut diagram = Diagram::new(DiagramKind::Flowchart, "flow");
        let a = diagram.add(ElementKind::Entity, Rect::new(0.0, 0.0, 80.0, 40.0), "A");
        let b = diagram.add(ElementKind::Entity, Rect::new(200.0, 0.0, 80.0, 40.0), "B");
        let c = diagram.add(ElementKind::Entity, Rect::new(400.0, 0.0, 80.0, 40.0), "C");
        for (from, to, dashed) in [(a, b, false), (b, c, false), (a, c, true)] {
            let line = Some(super::super::add_line(&mut diagram, from, to, true));
            if let Some(line) = line.and_then(|id| diagram.get_mut(id)) {
                if let ElementKind::Line(line) = &mut line.kind {
                    line.dashed = dashed;
                    line.line_end.arrow = true;
                }
            }
        }
        diagram
    }

    #[test]
    fn the_legend_lists_each_kind_of_connection_once() {
        let items = legend_items(&flow());
        let samples: Vec<_> = items.iter().filter_map(|item| item.sample).collect();
        assert_eq!(samples.len(), 2);
        assert!(samples.iter().any(|s| s.dashed));
        assert!(samples.iter().any(|s| !s.dashed && s.end_arrow));
    }

    #[test]
    fn the_legend_lists_named_group_colors() {
        let mut diagram = flow();
        let group = diagram.add(
            ElementKind::Entity,
            Rect::new(0.0, 100.0, 300.0, 100.0),
            "VPC",
        );
        if let Some(group) = diagram.get_mut(group) {
            group.container = true;
            group.style.fill = Some(Color(200, 220, 255, 255));
        }
        let items = legend_items(&diagram);
        assert!(items
            .iter()
            .any(|item| item.text == "VPC" && item.color == Some(Color(200, 220, 255, 255))));
    }

    #[test]
    fn an_anchored_legend_goes_below_the_drawing_in_its_corner() {
        let mut diagram = flow();
        let id = add_legend(&mut diagram, Point::new(0.0, 0.0));
        if let Some(legend) = diagram.get_mut(id) {
            set_legend_anchor(&mut legend.extra, Some(LegendAnchor::BottomLeft));
        }
        refresh_legend(&mut diagram, id);
        let legend = diagram.get(id).unwrap().bounds;
        assert!(legend.y >= 40.0 + MARGIN - 1.0);
        assert_eq!(legend.x, 0.0);
    }

    #[test]
    fn a_legend_anchored_on_a_side_is_centred_along_it() {
        let mut diagram = flow();
        let id = add_legend(&mut diagram, Point::new(0.0, 0.0));
        let place = |diagram: &mut Diagram, anchor| {
            if let Some(legend) = diagram.get_mut(id) {
                set_legend_anchor(&mut legend.extra, Some(anchor));
            }
            refresh_legend(diagram, id);
            diagram.get(id).unwrap().bounds
        };
        let top = place(&mut diagram, LegendAnchor::Top);
        assert!((top.x + top.w / 2.0 - 240.0).abs() <= 0.5);
        assert!(top.bottom() <= 0.0);
        let right = place(&mut diagram, LegendAnchor::Right);
        assert!(right.x >= 480.0 + MARGIN - 0.5);
        let left = place(&mut diagram, LegendAnchor::Left);
        assert!(left.right() <= -MARGIN + 0.5);
        assert!((left.y + left.h / 2.0 - right.y - right.h / 2.0).abs() <= 0.5);
        let bottom = place(&mut diagram, LegendAnchor::Bottom);
        assert!(bottom.y >= 40.0 + MARGIN - 1.0);
        assert!((bottom.x - top.x).abs() <= 0.5);
    }

    fn legend_of(diagram: &mut Diagram) -> ElementId {
        let id = add_legend(diagram, Point::new(0.0, 0.0));
        refresh_legend(diagram, id);
        id
    }

    fn items(diagram: &Diagram, id: ElementId) -> Vec<LegendItem> {
        match &diagram.get(id).unwrap().kind {
            ElementKind::Legend { items } => items.clone(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn renaming_an_entry_keeps_it_through_a_refresh() {
        let mut diagram = flow();
        let id = legend_of(&mut diagram);
        assert!(update_legend_item(&mut diagram, id, 0, |item| item.text = "Sync".into()));
        refresh_legend(&mut diagram, id);
        let after = items(&diagram, id);
        assert_eq!(after.first().map(|i| i.text.as_str()), Some("Sync"));
        assert_eq!(after.len(), 2, "the renamed entry is not listed twice");
    }

    #[test]
    fn a_refresh_drops_untouched_entries_the_diagram_no_longer_uses_and_adds_new_ones() {
        let mut diagram = flow();
        let id = legend_of(&mut diagram);
        for element in diagram.elements.iter_mut() {
            if let ElementKind::Line(line) = &mut element.kind {
                line.dashed = false;
            }
        }
        refresh_legend(&mut diagram, id);
        assert_eq!(items(&diagram, id).len(), 1);
    }

    #[test]
    fn a_refresh_keeps_entries_added_by_hand() {
        let mut diagram = flow();
        let id = legend_of(&mut diagram);
        let index = add_legend_item(&mut diagram, id, LegendSwatch::Color).unwrap();
        refresh_legend(&mut diagram, id);
        let after = items(&diagram, id);
        assert!(after
            .get(index)
            .is_some_and(|item| item.color.is_some() && item.edited));
    }

    #[test]
    fn entries_move_and_are_removed_and_the_legend_resizes() {
        let mut diagram = flow();
        let id = legend_of(&mut diagram);
        let before = diagram.get(id).unwrap().bounds.h;
        add_legend_item(&mut diagram, id, LegendSwatch::Shape).unwrap();
        assert!(diagram.get(id).unwrap().bounds.h > before);
        assert_eq!(move_legend_item(&mut diagram, id, 2, 0), Some(0));
        assert_eq!(items(&diagram, id)[0].shape, Some(LegendShape::Rectangle));
        assert_eq!(move_legend_item(&mut diagram, id, 0, 9), None);
        assert!(remove_legend_item(&mut diagram, id, 0));
        assert!(!remove_legend_item(&mut diagram, id, 9));
        assert_eq!(diagram.get(id).unwrap().bounds.h, before);
    }

    #[test]
    fn the_row_layout_is_wider_and_shorter_than_the_column() {
        let items = legend_items(&flow());
        let column = legend_size("Legend", &items, false);
        let row = legend_size("Legend", &items, true);
        assert!(row.0 > column.0);
        assert!(row.1 < column.1);
        let mut extra = std::collections::BTreeMap::new();
        set_legend_row(&mut extra, true);
        assert!(legend_row(&extra));
    }
}
