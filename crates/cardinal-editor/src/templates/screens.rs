use cardinal_core::{Diagram, DiagramKind, Point, Rect};
use cardinal_i18n::tr;

use super::boards::hold;
use super::{boxed, elbow, link, square};

/// A sign-in window leading to a browser page that lists orders, each screen holding its fields and buttons.
pub fn wireframe() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Wireframe, "");
    let window = boxed(
        &mut diagram,
        "ui_window",
        Rect::new(40.0, 60.0, 300.0, 270.0),
        tr!("templates.wireframe.sign_in"),
    );
    let email = boxed(
        &mut diagram,
        "ui_input",
        Rect::new(64.0, 110.0, 252.0, 32.0),
        tr!("templates.wireframe.email"),
    );
    let password = boxed(
        &mut diagram,
        "ui_input",
        Rect::new(64.0, 156.0, 252.0, 32.0),
        "••••••••",
    );
    let remember = boxed(
        &mut diagram,
        "ui_checkbox",
        Rect::new(64.0, 204.0, 160.0, 20.0),
        tr!("templates.wireframe.remember"),
    );
    let enter = boxed(
        &mut diagram,
        "ui_button",
        Rect::new(216.0, 270.0, 100.0, 34.0),
        tr!("templates.wireframe.sign_in"),
    );
    hold(&mut diagram, window, &[email, password, remember, enter]);

    let browser = boxed(
        &mut diagram,
        "ui_browser",
        Rect::new(440.0, 20.0, 460.0, 350.0),
        tr!("templates.wireframe.address"),
    );
    let search = boxed(
        &mut diagram,
        "ui_input",
        Rect::new(464.0, 72.0, 300.0, 32.0),
        tr!("templates.wireframe.search"),
    );
    let new = boxed(
        &mut diagram,
        "ui_button",
        Rect::new(776.0, 72.0, 100.0, 32.0),
        tr!("templates.wireframe.new"),
    );
    let tabs = boxed(
        &mut diagram,
        "ui_tabs",
        Rect::new(464.0, 120.0, 412.0, 190.0),
        tr!("templates.wireframe.tabs"),
    );
    let table = boxed(
        &mut diagram,
        "ui_table",
        Rect::new(476.0, 162.0, 388.0, 120.0),
        tr!("templates.wireframe.table"),
    );
    let leave = boxed(
        &mut diagram,
        "ui_button",
        Rect::new(464.0, 324.0, 88.0, 32.0),
        tr!("templates.wireframe.sign_out"),
    );
    hold(&mut diagram, tabs, &[table]);
    hold(&mut diagram, browser, &[search, new, tabs, leave]);

    link(&mut diagram, enter, browser, "");
    if let Some(back) = link(&mut diagram, leave, window, "") {
        elbow(&mut diagram, back, 190.0, 390.0);
    }
    diagram
}

/// An account settings page with its menu, profile fields and switches, and the dialog that confirms deleting the
/// account.
pub fn account_settings() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Wireframe, "");
    let browser = boxed(
        &mut diagram,
        "ui_browser",
        Rect::new(40.0, 20.0, 640.0, 470.0),
        tr!("templates.settings_screen.address"),
    );
    let menu = boxed(
        &mut diagram,
        "ui_panel",
        Rect::new(60.0, 72.0, 160.0, 398.0),
        tr!("templates.settings_screen.menu"),
    );
    let entries = [
        tr!("templates.settings_screen.profile"),
        tr!("templates.settings_screen.security"),
        tr!("templates.settings_screen.billing"),
    ];
    let buttons: Vec<_> = entries
        .into_iter()
        .enumerate()
        .map(|(i, text)| {
            let rect = Rect::new(72.0, 108.0 + i as f32 * 42.0, 136.0, 32.0);
            boxed(&mut diagram, "ui_button", rect, text)
        })
        .collect();
    hold(&mut diagram, menu, &buttons);
    let name = boxed(
        &mut diagram,
        "ui_input",
        Rect::new(244.0, 80.0, 300.0, 32.0),
        tr!("templates.settings_screen.name_field"),
    );
    let email = boxed(
        &mut diagram,
        "ui_input",
        Rect::new(244.0, 124.0, 300.0, 32.0),
        tr!("templates.wireframe.email"),
    );
    let language = boxed(
        &mut diagram,
        "ui_select",
        Rect::new(244.0, 168.0, 300.0, 32.0),
        tr!("templates.settings_screen.language"),
    );
    let notify = boxed(
        &mut diagram,
        "ui_toggle",
        Rect::new(244.0, 228.0, 260.0, 20.0),
        tr!("templates.settings_screen.notify"),
    );
    let digest = boxed(
        &mut diagram,
        "ui_toggle",
        Rect::new(244.0, 262.0, 260.0, 20.0),
        tr!("templates.settings_screen.digest"),
    );
    let cancel = boxed(
        &mut diagram,
        "ui_button",
        Rect::new(244.0, 312.0, 100.0, 32.0),
        tr!("templates.settings_screen.cancel"),
    );
    let save = boxed(
        &mut diagram,
        "ui_button",
        Rect::new(356.0, 312.0, 140.0, 32.0),
        tr!("templates.settings_screen.save"),
    );
    let delete = boxed(
        &mut diagram,
        "ui_button",
        Rect::new(244.0, 420.0, 170.0, 32.0),
        tr!("templates.settings_screen.delete"),
    );
    hold(
        &mut diagram,
        browser,
        &[
            menu, name, email, language, notify, digest, cancel, save, delete,
        ],
    );

    let dialog = boxed(
        &mut diagram,
        "ui_window",
        Rect::new(760.0, 340.0, 300.0, 180.0),
        tr!("templates.settings_screen.confirm"),
    );
    let password = boxed(
        &mut diagram,
        "ui_input",
        Rect::new(784.0, 388.0, 252.0, 32.0),
        tr!("templates.settings_screen.password"),
    );
    let keep = boxed(
        &mut diagram,
        "ui_button",
        Rect::new(784.0, 464.0, 100.0, 32.0),
        tr!("templates.settings_screen.keep"),
    );
    let remove = boxed(
        &mut diagram,
        "ui_button",
        Rect::new(896.0, 464.0, 140.0, 32.0),
        tr!("templates.settings_screen.delete"),
    );
    hold(&mut diagram, dialog, &[password, keep, remove]);

    link(&mut diagram, delete, dialog, "");
    if let Some(back) = link(&mut diagram, keep, browser, "") {
        // Both turns stay outside the browser, so the line meets its right side.
        square(&mut diagram, back);
        if let Some(line) = diagram.get_mut(back).and_then(|e| e.line_mut()) {
            let turns = [Point::new(720.0, 480.0), Point::new(720.0, 255.0)];
            line.points.splice(1..1, turns);
            line.smart = false;
        }
    }
    diagram
}

/// Signing up on a phone: the form, the e-mail code and the welcome screen.
pub fn mobile_sign_up() -> Diagram {
    let mut diagram = Diagram::new(DiagramKind::Wireframe, "");
    let [form, code, welcome] = [0.0, 1.0, 2.0].map(|i: f32| {
        boxed(
            &mut diagram,
            "ui_phone",
            Rect::new(40.0 + i * 320.0, 20.0, 230.0, 440.0),
            "",
        )
    });
    let title = boxed(
        &mut diagram,
        "free_text",
        Rect::new(60.0, 72.0, 190.0, 24.0),
        tr!("templates.sign_up.create"),
    );
    let fields = [
        tr!("templates.sign_up.name_field"),
        tr!("templates.wireframe.email"),
        "••••••••",
    ];
    let mut held: Vec<_> = fields
        .into_iter()
        .enumerate()
        .map(|(i, text)| {
            let rect = Rect::new(60.0, 120.0 + i as f32 * 44.0, 190.0, 32.0);
            boxed(&mut diagram, "ui_input", rect, text)
        })
        .collect();
    let terms = boxed(
        &mut diagram,
        "ui_checkbox",
        Rect::new(60.0, 260.0, 190.0, 20.0),
        tr!("templates.sign_up.terms"),
    );
    let create = boxed(
        &mut diagram,
        "ui_button",
        Rect::new(60.0, 370.0, 190.0, 36.0),
        tr!("templates.sign_up.create"),
    );
    held.extend([title, terms, create]);
    hold(&mut diagram, form, &held);

    let check = boxed(
        &mut diagram,
        "free_text",
        Rect::new(380.0, 72.0, 190.0, 24.0),
        tr!("templates.sign_up.check_mail"),
    );
    let digits = boxed(
        &mut diagram,
        "ui_input",
        Rect::new(380.0, 140.0, 190.0, 32.0),
        tr!("templates.sign_up.code"),
    );
    let resend = boxed(
        &mut diagram,
        "ui_button",
        Rect::new(380.0, 190.0, 190.0, 32.0),
        tr!("templates.sign_up.resend"),
    );
    let confirm = boxed(
        &mut diagram,
        "ui_button",
        Rect::new(380.0, 370.0, 190.0, 36.0),
        tr!("templates.sign_up.confirm"),
    );
    hold(&mut diagram, code, &[check, digits, resend, confirm]);

    let picture = boxed(
        &mut diagram,
        "ui_image",
        Rect::new(700.0, 90.0, 190.0, 160.0),
        "",
    );
    let greeting = boxed(
        &mut diagram,
        "free_text",
        Rect::new(700.0, 280.0, 190.0, 24.0),
        tr!("templates.sign_up.welcome"),
    );
    let begin = boxed(
        &mut diagram,
        "ui_button",
        Rect::new(700.0, 370.0, 190.0, 36.0),
        tr!("templates.sign_up.begin"),
    );
    hold(&mut diagram, welcome, &[picture, greeting, begin]);

    for (button, next) in [(create, code), (confirm, welcome)] {
        if let Some(line) = link(&mut diagram, button, next, "") {
            square(&mut diagram, line);
        }
    }
    diagram
}
