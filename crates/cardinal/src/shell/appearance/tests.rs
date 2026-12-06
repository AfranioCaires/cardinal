use cardinal_core::extra::{style_preset, StylePreset};
use cardinal_core::DiagramKind;
use gpui::{Modifiers, TestAppContext};

use crate::shell::modal::tests::{settle, window};

#[gpui::test]
fn choosing_a_preset_is_stored_in_the_diagram_as_one_undo_step(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    workspace.update(cx, |this, cx| {
        this.open_blank(DiagramKind::Flowchart, cx);
        this.choose_style_preset(StylePreset::Pastel, cx);
    });
    let stored = |cx: &mut gpui::VisualTestContext| {
        workspace.read_with(cx, |this, _| {
            style_preset(&this.doc().unwrap().diagram.extra)
        })
    };
    assert_eq!(stored(cx), StylePreset::Pastel);
    workspace.update(cx, |this, cx| this.undo(false, cx));
    assert_eq!(stored(cx), StylePreset::Standard);
    workspace.update(cx, |this, cx| this.undo(true, cx));
    assert_eq!(stored(cx), StylePreset::Pastel);
}

#[gpui::test]
fn the_popover_offers_the_six_preset_cards_and_a_click_applies_one(cx: &mut TestAppContext) {
    let (cx, workspace) = window(cx);
    workspace.update(cx, |this, cx| this.open_blank(DiagramKind::Flowchart, cx));
    settle(cx);
    workspace.update(cx, |this, cx| {
        this.appearance_open = true;
        cx.notify();
    });
    settle(cx);
    for card in [
        "appearance-standard",
        "appearance-pastel",
        "appearance-bold",
        "appearance-outline",
        "appearance-shadow",
        "appearance-watercolor",
    ] {
        assert!(cx.debug_bounds(card).is_some(), "{card}");
    }
    let bold = cx.debug_bounds("appearance-bold").unwrap();
    cx.simulate_click(bold.center(), Modifiers::none());
    settle(cx);
    let stored = workspace.read_with(cx, |this, _| {
        style_preset(&this.doc().unwrap().diagram.extra)
    });
    assert_eq!(stored, StylePreset::Bold);
}
