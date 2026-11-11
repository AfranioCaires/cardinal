use cardinal_core::{Diagram, DiagramKind};
use cardinal_i18n::tr;

/// An org chart of the people in `table`, one per line as name, role, manager and area.
fn chart(table: &str) -> Diagram {
    let mut d = Diagram::new(DiagramKind::OrgChart, "");
    let people =
        cardinal_interop::org::people_from_table(table).expect("the starter people list parses");
    cardinal_interop::org::add_people(&mut d, &people);
    cardinal_layout::keep_arranged(&mut d);
    d
}

/// A small company: a director, three area leads and their teams.
pub fn org_chart() -> Diagram {
    chart(tr!("templates.org_chart.people"))
}

/// A school: the principal, the academic coordinator with the teachers, and the office.
pub fn school_org() -> Diagram {
    chart(tr!("templates.school_org.people"))
}
