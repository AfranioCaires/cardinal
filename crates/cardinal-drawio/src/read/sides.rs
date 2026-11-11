use cardinal_core::Sides;

use super::cells::{Cell, Cells, Role};
use super::shape::shape_name;
use crate::style::StyleMap;

/// Shapes whose `top`, `right`, `bottom` and `left` style keys turn single borders off.
const PARTIAL: &[&str] = &["partialRectangle", "tableRow"];

/// The bordered sides of a vertex: its own partial borders, plus the row and column rules of the draw.io table it
/// sits in, which the table shape draws between its rows and between the cells of each row.
pub(crate) fn sides(cells: &Cells, c: &Cell) -> Option<Sides> {
    let s = c.style_map();
    let own = PARTIAL
        .contains(&shape_name(&s).as_str())
        .then(|| flags(&s));
    let rule = table_rule(cells, c);
    match (own, rule) {
        (Some(own), Some(rule)) => Some(own.union(rule)),
        (own, rule) => own.or(rule),
    }
}

fn flags(s: &StyleMap) -> Sides {
    let on = |k: &str| s.get(k) != Some("0");
    Sides {
        top: on("top"),
        right: on("right"),
        bottom: on("bottom"),
        left: on("left"),
    }
}

/// The table rule above a row that is not the first, or left of a cell that is not the first in its row.
fn table_rule(cells: &Cells, c: &Cell) -> Option<Sides> {
    let parent = cells.get(c.parent.as_deref()?)?;
    let first = first_child(cells, parent.id.as_str()) == Some(c.id.as_str());
    let shape_of = |cell: &Cell| shape_name(&cell.style_map());
    if shape_of(parent) == "table" {
        return Some(Sides {
            top: !first,
            ..Sides::default()
        });
    }
    let table = cells.get(parent.parent.as_deref()?)?;
    if shape_of(parent) == "tableRow" && shape_of(table) == "table" {
        return Some(Sides {
            left: !first,
            ..Sides::default()
        });
    }
    None
}

fn first_child<'a>(cells: &'a Cells, parent: &str) -> Option<&'a str> {
    cells
        .list
        .iter()
        .zip(&cells.roles)
        .find(|(c, role)| **role == Role::Vertex && c.parent.as_deref() == Some(parent))
        .map(|(c, _)| c.id.as_str())
}
