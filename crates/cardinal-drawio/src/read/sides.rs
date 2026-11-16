use cardinal_core::Sides;

use super::cells::{Cell, Cells, Role};
use crate::codec::shape::{read_sides, shape_name, PARTIAL};

/// The bordered sides of a vertex: its own partial borders, plus the row and column rules of the draw.io table it
/// sits in, which the table shape draws between its rows and between the cells of each row.
pub(crate) fn sides(cells: &Cells, cell: &Cell) -> Option<Sides> {
    let style_map = cell.style_map();
    let own = PARTIAL
        .contains(&shape_name(&style_map).as_str())
        .then(|| read_sides(&style_map));
    let rule = table_rule(cells, cell);
    match (own, rule) {
        (Some(own), Some(rule)) => Some(own.union(rule)),
        (own, rule) => own.or(rule),
    }
}

/// The table rule above a row that is not the first, or left of a cell that is not the first in its row.
fn table_rule(cells: &Cells, cell: &Cell) -> Option<Sides> {
    let parent = cells.get(cell.parent.as_deref()?)?;
    let first = first_child(cells, parent.id.as_str()) == Some(cell.id.as_str());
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
