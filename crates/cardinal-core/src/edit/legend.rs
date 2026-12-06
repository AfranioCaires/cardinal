//! Legends: the block that explains the connections and group colours a diagram uses.
use crate::extra::{legend_anchor, legend_row, Corner};
use crate::model::{Diagram, ElementId, ElementKind, LegendItem, LineSample};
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

/// Lists again what `diagram` uses in legend `id`, resizes it for its layout and puts it back in its corner.
pub fn refresh_legend(diagram: &mut Diagram, id: ElementId) {
    let items = legend_items(diagram);
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    let ElementKind::Legend { items: current } = &mut element.kind else {
        return;
    };
    *current = items;
    arrange_legend(diagram, id);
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
    let corner = legend_anchor(&element.extra);
    let others = diagram
        .elements
        .iter()
        .filter(|e| e.id != id)
        .map(|e| diagram.visual_bounds(e))
        .reduce(|a, b| a.union(&b));
    let Some(element) = diagram.get_mut(id) else {
        return;
    };
    let (x, y) = match (corner, others) {
        (Some(corner), Some(area)) => match corner {
            Corner::TopLeft => (area.x, area.y - MARGIN - h),
            Corner::TopRight => (area.right() - w, area.y - MARGIN - h),
            Corner::BottomLeft => (area.x, area.bottom() + MARGIN),
            Corner::BottomRight => (area.right() - w, area.bottom() + MARGIN),
        },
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
            set_legend_anchor(&mut legend.extra, Some(Corner::BottomLeft));
        }
        refresh_legend(&mut diagram, id);
        let legend = diagram.get(id).unwrap().bounds;
        assert!(legend.y >= 40.0 + MARGIN - 1.0);
        assert_eq!(legend.x, 0.0);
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
