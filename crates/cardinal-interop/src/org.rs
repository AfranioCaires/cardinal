use std::collections::{HashMap, HashSet};

use cardinal_core::edit::{connect_shapes, create_shape};
use cardinal_core::extra::AREA;
use cardinal_core::{shapes, Diagram, ElementId, Point};

/// One line of a people list: who, their role, whom they report to and their area.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub role: String,
    pub boss: String,
    pub area: String,
}

/// Reads a pasted people list: one person per line with name, role, boss and an optional area, separated by tabs
/// (as spreadsheets copy cells), semicolons or commas, whichever the first line uses. A first line whose boss
/// names nobody in the list, and whom nobody reports to, is a header and is skipped. Returns `None` unless the
/// list has at least two named people.
pub fn people_from_table(text: &str) -> Option<Vec<Person>> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let sep = ['\t', ';', ',']
        .into_iter()
        .find(|c| lines.first().is_some_and(|l| l.contains(*c)))?;
    let mut rows: Vec<Person> = lines
        .iter()
        .map(|line| {
            let cells: Vec<String> = line.split(sep).map(|c| c.trim().to_string()).collect();
            let cell = |i: usize| cells.get(i).cloned().unwrap_or_default();
            Person {
                name: cell(0),
                role: cell(1),
                boss: cell(2),
                area: cell(3),
            }
        })
        .collect();
    let key = |s: &str| s.trim().to_lowercase();
    let names: HashSet<String> = rows.iter().skip(1).map(|r| key(&r.name)).collect();
    let header = rows.first().is_some_and(|h| {
        !h.boss.is_empty()
            && !names.contains(&key(&h.boss))
            && rows.iter().skip(1).all(|r| key(&r.boss) != key(&h.name))
    });
    if header {
        rows.remove(0);
    }
    rows.retain(|r| !r.name.is_empty());
    (rows.len() >= 2).then_some(rows)
}

/// Adds `people` to `diagram` as org chart cards in list order, each linked from the card of their boss, and returns
/// the cards. Bosses are matched by name, ignoring case; people whose boss is not on the list start trees of
/// their own. The cards are stacked as they come; laying them out is left to the caller.
pub fn add_people(diagram: &mut Diagram, people: &[Person]) -> Vec<ElementId> {
    let Some(def) = shapes::def("org_person") else {
        return Vec::new();
    };
    let ids: Vec<ElementId> = people
        .iter()
        .enumerate()
        .map(|(i, person)| {
            let id = create_shape(diagram, def, Point::new(0.0, i as f32 * 80.0));
            if let Some(element) = diagram.get_mut(id) {
                let text = [
                    person.name.clone(),
                    format!("{}\n{}", person.name, person.role),
                ];
                element.set_text(text[!person.role.is_empty() as usize].clone());
                if !person.area.is_empty() {
                    element.extra.insert(AREA.into(), person.area.clone());
                }
            }
            id
        })
        .collect();
    let mut by_name: HashMap<String, ElementId> = HashMap::new();
    for (person, id) in people.iter().zip(&ids) {
        by_name
            .entry(person.name.trim().to_lowercase())
            .or_insert(*id);
    }
    for (person, id) in people.iter().zip(&ids) {
        let boss = by_name
            .get(&person.boss.trim().to_lowercase())
            .filter(|b| *b != id);
        let Some(element_id) = boss else { continue };
        // A link the org chart refuses leaves the person heading a tree of their own, like an unknown boss.
        if connect_shapes(diagram, *element_id, *id).is_err() {
            continue;
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;
    use cardinal_core::DiagramKind;

    #[test]
    fn a_pasted_list_skips_its_header_and_links_people_to_their_bosses() {
        let text = "Name\tRole\tBoss\tArea\nAna\tDirector\t\t\nBruno\tSales lead\tana\tSales\nCarla\tSeller\tBruno\tSales\n";
        let people = people_from_table(text).unwrap();
        assert_eq!(people.len(), 3);
        assert_eq!(people[0].name, "Ana");
        assert_eq!(people[2].area, "Sales");

        let mut diagram = Diagram::new(DiagramKind::OrgChart, "t");
        let cards = add_people(&mut diagram, &people);
        assert_eq!(diagram.get(cards[1]).unwrap().text, "Bruno\nSales lead");
        let links: Vec<(ElementId, ElementId)> = diagram
            .elements
            .iter()
            .filter_map(|e| e.line())
            .map(|l| (l.a.element.unwrap(), l.line_end.element.unwrap()))
            .collect();
        assert_eq!(links, vec![(cards[0], cards[1]), (cards[1], cards[2])]);
        assert!(diagram
            .elements
            .iter()
            .filter_map(|e| e.line())
            .all(|l| !l.line_end.arrow));

        assert!(people_from_table("just one line, with a comma").is_none());
        let semicolons = people_from_table("Ana;CEO;\nBia;CTO;Ana").unwrap();
        assert_eq!(
            semicolons.len(),
            2,
            "a first line without a boss is a person"
        );
    }
}
