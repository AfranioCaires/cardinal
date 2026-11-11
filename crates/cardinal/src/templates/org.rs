use cardinal_core::{Diagram, DiagramKind};
use cardinal_i18n::tr;

/// A small company: a director, three area leads and their teams, read from the localized people list.
pub fn org_chart() -> Diagram {
    let mut d = Diagram::new(DiagramKind::OrgChart, "");
    let people = cardinal_interop::org::people_from_table(tr!("templates.org_chart.people"))
        .expect("the starter people list parses");
    cardinal_interop::org::add_people(&mut d, &people);
    cardinal_layout::keep_arranged(&mut d);
    d
}
