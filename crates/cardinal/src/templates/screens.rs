use cardinal_core::{Diagram, DiagramKind, Rect};
use cardinal_i18n::tr;

use super::boards::hold;
use super::{boxed, elbow, link};

/// A sign-in window leading to a browser page that lists orders, each screen holding its fields and buttons.
pub fn wireframe() -> Diagram {
    let mut d = Diagram::new(DiagramKind::Wireframe, "");
    let window = boxed(
        &mut d,
        "ui_window",
        Rect::new(40.0, 60.0, 300.0, 270.0),
        tr!("templates.wireframe.sign_in"),
    );
    let email = boxed(
        &mut d,
        "ui_input",
        Rect::new(64.0, 110.0, 252.0, 32.0),
        tr!("templates.wireframe.email"),
    );
    let password = boxed(
        &mut d,
        "ui_input",
        Rect::new(64.0, 156.0, 252.0, 32.0),
        "••••••••",
    );
    let remember = boxed(
        &mut d,
        "ui_checkbox",
        Rect::new(64.0, 204.0, 160.0, 20.0),
        tr!("templates.wireframe.remember"),
    );
    let enter = boxed(
        &mut d,
        "ui_button",
        Rect::new(216.0, 270.0, 100.0, 34.0),
        tr!("templates.wireframe.sign_in"),
    );
    hold(&mut d, window, &[email, password, remember, enter]);

    let browser = boxed(
        &mut d,
        "ui_browser",
        Rect::new(440.0, 20.0, 460.0, 350.0),
        tr!("templates.wireframe.address"),
    );
    let search = boxed(
        &mut d,
        "ui_input",
        Rect::new(464.0, 72.0, 300.0, 32.0),
        tr!("templates.wireframe.search"),
    );
    let new = boxed(
        &mut d,
        "ui_button",
        Rect::new(776.0, 72.0, 100.0, 32.0),
        tr!("templates.wireframe.new"),
    );
    let tabs = boxed(
        &mut d,
        "ui_tabs",
        Rect::new(464.0, 120.0, 412.0, 190.0),
        tr!("templates.wireframe.tabs"),
    );
    let table = boxed(
        &mut d,
        "ui_table",
        Rect::new(476.0, 162.0, 388.0, 120.0),
        tr!("templates.wireframe.table"),
    );
    let leave = boxed(
        &mut d,
        "ui_button",
        Rect::new(464.0, 324.0, 88.0, 32.0),
        tr!("templates.wireframe.sign_out"),
    );
    hold(&mut d, tabs, &[table]);
    hold(&mut d, browser, &[search, new, tabs, leave]);

    link(&mut d, enter, browser, "");
    let back = link(&mut d, leave, window, "");
    elbow(&mut d, back, 190.0, 390.0);
    d
}
