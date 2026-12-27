//! The design system's non-colour tokens: type roles, icon sizes, control heights, radii, spacing, borders,
//! shadows, motion and intent delays.
//!
//! Values come from the approved design system: DESIGN.md (decisions log and Brand) and the drawn book (`livroA.js`:
//! the "Escala" table of chapter 03 and the component styles `.cb`, `.fi`, `.sg`, `.mn`, `.tip`, `.dlg`, `.ir`,
//! `.dtab`, `.rl`). Where the design system names no value, the Kit's own default is used and the item says so.
//! Colours stay in [`super::Tokens`].

use std::time::Duration;

use gpui::{point, px, rgba, BoxShadow, FontWeight, Rgba};

use super::{Tokens, DISPLAY_FONT, MONO_FONT, UI_FONT};

/// A role in the type scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextRole {
    /// Book, site and slide covers.
    Display,
    /// Start screen and empty states.
    Heading,
    /// Dialog titles and the selected item in the inspector.
    Title,
    /// Running text.
    Body,
    /// Buttons, fields and menus.
    Control,
    /// Status bar and field labels.
    Label,
    /// DSL, code and measurements.
    Code,
    /// Tab type codes and key caps.
    Chip,
}

/// Family, size, line height and weight of one [`TextRole`], in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub family: &'static str,
    pub size: f32,
    pub line_height: f32,
    pub weight: FontWeight,
}

impl TextRole {
    /// Every role, largest first.
    pub const ALL: [TextRole; 8] = [
        TextRole::Display,
        TextRole::Heading,
        TextRole::Title,
        TextRole::Body,
        TextRole::Control,
        TextRole::Label,
        TextRole::Code,
        TextRole::Chip,
    ];

    pub fn style(self) -> TextStyle {
        let (family, size, line_height, weight) = match self {
            TextRole::Display => (DISPLAY_FONT, 48.0, 48.0, FontWeight::SEMIBOLD),
            TextRole::Heading => (DISPLAY_FONT, 28.0, 32.0, FontWeight::SEMIBOLD),
            TextRole::Title => (UI_FONT, 15.0, 20.0, FontWeight::SEMIBOLD),
            TextRole::Body => (UI_FONT, 13.0, 20.0, FontWeight::NORMAL),
            TextRole::Control => (UI_FONT, 12.5, 16.0, FontWeight::MEDIUM),
            TextRole::Label => (UI_FONT, 11.5, 16.0, FontWeight::NORMAL),
            TextRole::Code => (MONO_FONT, 12.0, 18.0, FontWeight::NORMAL),
            TextRole::Chip => (MONO_FONT, 11.0, 14.0, FontWeight::NORMAL),
        };
        TextStyle {
            family,
            size,
            line_height,
            weight,
        }
    }
}

/// An icon size. Icons are drawn on a 24 grid and scaled to one of these. A screen never names a size: it names the
/// [`Region`] the icon sits in, and [`Region::icon`] picks the size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSize {
    /// Beside 11.5 px text: a field's error, a hint, and the chevrons and checks inside a control.
    Small,
    /// Beside the status bar's 11.5 px text.
    Status,
    /// Beside 12.5 to 13 px text: buttons, fields, menu and list rows, title bar, toolbars and dialogs.
    Inline,
    /// The rail and the cards of the start screen (the book draws rail icons at 16).
    Panel,
    /// A placeholder that stands alone in an empty card, with no text beside it.
    Large,
}

impl IconSize {
    /// Every size, smallest first.
    pub const ALL: [IconSize; 5] = [
        IconSize::Small,
        IconSize::Status,
        IconSize::Inline,
        IconSize::Panel,
        IconSize::Large,
    ];

    pub const fn px(self) -> f32 {
        match self {
            IconSize::Small => 12.0,
            IconSize::Status => 13.0,
            IconSize::Inline => 15.0,
            IconSize::Panel => 16.0,
            IconSize::Large => 20.0,
        }
    }
}

/// Where an icon sits. Each region takes the icon step a little larger than the text beside it, as the book draws it
/// (`.cb`, `.fi`, `.mn` at 15 beside 12.5 px text; `.rl` at 16; `.stb` at 13 and `.msg` at 12 beside 11.5 px text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    TitleBar,
    /// Canvas, paper, slide and SQL toolbars, and the format bars.
    Toolbar,
    /// The tool rail.
    Rail,
    /// The header of a side panel or a drawer.
    PanelHeader,
    /// Rows of lists, trees, the inspector and the settings pages.
    ListRow,
    /// The destinations of a page's side bar: the start screen's and the settings'.
    Sidebar,
    Menu,
    /// The prefix or suffix of a text field.
    Field,
    /// Text and icon buttons of the default size.
    Button,
    /// The status bar and its small buttons.
    StatusBar,
    /// The body of a dialog.
    Dialog,
    /// Cards and banners of the start screen.
    Card,
    /// A one-line message or hint under a field.
    Message,
    /// Chevrons and checks that trail a label inside a control.
    Indicator,
    /// The cross of a close button that trails a label, such as a tab's. The cross fills only the middle half of its
    /// box, so it takes the inline step to read as a cross beside the label.
    Close,
    /// A glyph alone in an empty card.
    Placeholder,
    /// A glyph alone in a phone button, sized for the finger that taps it.
    Touch,
}

impl Region {
    pub const ALL: [Region; 17] = [
        Region::TitleBar,
        Region::Toolbar,
        Region::Rail,
        Region::PanelHeader,
        Region::ListRow,
        Region::Sidebar,
        Region::Menu,
        Region::Field,
        Region::Button,
        Region::StatusBar,
        Region::Dialog,
        Region::Card,
        Region::Message,
        Region::Indicator,
        Region::Close,
        Region::Placeholder,
        Region::Touch,
    ];

    /// The icon step of this region.
    pub const fn icon(self) -> IconSize {
        match self {
            Region::TitleBar
            | Region::Toolbar
            | Region::PanelHeader
            | Region::ListRow
            | Region::Menu
            | Region::Field
            | Region::Button
            | Region::Dialog => IconSize::Inline,
            Region::Card | Region::Sidebar | Region::Rail => IconSize::Panel,
            Region::StatusBar => IconSize::Status,
            Region::Message | Region::Indicator | Region::Close => IconSize::Small,
            Region::Placeholder | Region::Touch => IconSize::Large,
        }
    }

    /// The type role of the text beside an icon of this region, if it has any.
    pub const fn text(self) -> Option<TextRole> {
        match self {
            Region::TitleBar
            | Region::Toolbar
            | Region::PanelHeader
            | Region::ListRow
            | Region::Menu
            | Region::Field
            | Region::Button
            | Region::Indicator
            | Region::Close => Some(TextRole::Control),
            Region::Dialog | Region::Card | Region::Sidebar => Some(TextRole::Body),
            Region::StatusBar | Region::Message => Some(TextRole::Label),
            Region::Rail | Region::Placeholder | Region::Touch => None,
        }
    }
}

/// A control whose height the design system fixes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Button,
    IconButton,
    Input,
    Select,
    /// The track of a segmented control.
    Segmented,
    /// One option inside the segmented track.
    SegmentedItem,
    /// A document tab in the title bar, as tall as the bar's other controls.
    Tab,
    /// A button or field in the title bar: 24 px, so each keeps 10 px of the 44 px bar above and below it.
    Bar,
    /// A row of a list or of the inspector.
    ListRow,
    MenuItem,
    /// Key caps and type chips.
    Chip,
    Tooltip,
    RailTool,
    /// The least side of a click target that is not a text label: close buttons and dots.
    Target,
    /// A control of the phone app: the least side a finger taps, which both iOS and Android ask for.
    Touch,
    /// A row of the phone app's lists, with a title and a line under it.
    TouchRow,
}

impl Control {
    pub const ALL: [Control; 16] = [
        Control::Button,
        Control::Bar,
        Control::IconButton,
        Control::Input,
        Control::Select,
        Control::Segmented,
        Control::SegmentedItem,
        Control::Tab,
        Control::ListRow,
        Control::MenuItem,
        Control::Chip,
        Control::Tooltip,
        Control::RailTool,
        Control::Target,
        Control::Touch,
        Control::TouchRow,
    ];

    pub const fn height(self) -> f32 {
        match self {
            Control::Button
            | Control::IconButton
            | Control::Input
            | Control::Select
            | Control::Segmented
            | Control::MenuItem
            | Control::Tooltip => 28.0,
            Control::SegmentedItem => 28.0 - 2.0 * optical::SEGMENTED_INSET,
            Control::ListRow | Control::RailTool => 32.0,
            Control::Tab | Control::Bar => 24.0,
            Control::Chip => 20.0,
            Control::Target => 24.0,
            Control::Touch => 44.0,
            Control::TouchRow => 56.0,
        }
    }
}

/// The text size of a segmented option, which is the book's 12 px medium rather than the control type.
pub const SEGMENTED_TEXT: f32 = 12.0;

/// The text size of a tooltip, the book's 12 px medium (`.tip`).
pub const TOOLTIP_TEXT: f32 = 12.0;

/// The column of an inspector field's label (the book's `.ir`): the control takes the rest of the row beside it.
pub const FIELD_LABEL_W: f32 = 84.0;

/// A shape whose corner radius the design system fixes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    /// Chips, key caps and checkboxes.
    Chip,
    /// List rows, tabs and rail tools.
    ListRow,
    /// A row inside a menu.
    MenuItem,
    /// An option inside a segmented track.
    SegmentedItem,
    Tooltip,
    /// Buttons, fields, selects, segmented tracks and diagram shapes.
    Control,
    /// Menus, popovers and toasts.
    Menu,
    Dialog,
}

impl Component {
    pub const ALL: [Component; 8] = [
        Component::Chip,
        Component::ListRow,
        Component::MenuItem,
        Component::SegmentedItem,
        Component::Tooltip,
        Component::Control,
        Component::Menu,
        Component::Dialog,
    ];

    /// The corner radius, in pixels. A highlight inside a container takes the container's inner radius
    /// ([`inner_radius`]), so a menu row is never a pill on its own.
    pub const fn radius(self) -> f32 {
        match self {
            Component::Chip => 4.0,
            Component::ListRow | Component::Tooltip => 7.0,
            Component::MenuItem => inner_radius(Component::Menu, inset::POPOVER),
            Component::SegmentedItem => inner_radius(Component::Control, optical::SEGMENTED_INSET),
            Component::Control => 8.0,
            Component::Menu => 12.0,
            Component::Dialog => 14.0,
        }
    }

    /// The control whose height this shape takes, for the shapes that are rows inside something else.
    pub const fn height(self) -> Option<f32> {
        match self {
            Component::Chip => Some(Control::Chip.height()),
            Component::ListRow => Some(Control::ListRow.height()),
            Component::MenuItem => Some(Control::MenuItem.height()),
            Component::SegmentedItem => Some(Control::SegmentedItem.height()),
            Component::Tooltip => Some(Control::Tooltip.height()),
            Component::Control => Some(Control::Button.height()),
            Component::Menu | Component::Dialog => None,
        }
    }
}

/// The radius of a shape inset `inset` pixels inside `container` (DESIGN.md, optical balance: nested radius = outer
/// − inset).
pub const fn inner_radius(container: Component, inset: f32) -> f32 {
    let radius = container.radius() - inset;
    if radius > 0.0 {
        radius
    } else {
        0.0
    }
}

/// The spacing scale, in pixels: every gap, padding and margin is one of these steps.
pub const SPACING: [f32; 10] = [0.0, 4.0, 8.0, 12.0, 16.0, 20.0, 24.0, 32.0, 48.0, 64.0];

/// The distance between sibling elements, named by how closely they belong together (Gestalt proximity). A step is
/// always tighter than the one that holds it: a gap never matches or exceeds its parent's gap on the same axis.
pub mod space {
    /// Parts of one control: icon and label, label and chevron, value and unit.
    pub const INSIDE: f32 = 4.0;
    /// Items packed into one cluster that each draw their own background: menu and list rows, a bar's icon buttons.
    pub const TIGHT: f32 = 4.0;
    /// A label or heading and what it names: a stacked field, a section's content, a hint or error under a field.
    pub const LABEL: f32 = 4.0;
    /// Siblings of one group: a footer's buttons, chips, side-by-side fields, a label and its value in a row.
    pub const RELATED: f32 = 8.0;
    /// Rows of fields in one group, and the clusters of a bar.
    pub const ROWS: f32 = 12.0;
    /// Groups inside one container, such as a dialog's body or a card.
    pub const GROUPS: f32 = 16.0;
    /// Titled sections of a page.
    pub const SECTIONS: f32 = 24.0;
    /// Large regions or page blocks, and the room left at the end of a scrolling page.
    pub const REGION: f32 = 48.0;
    /// The open room of a cover screen.
    pub const HERO: f32 = 64.0;
}

/// The distance from a container's edge to its content. A container's inset is at least the largest gap between its
/// children on the same axis, so the children read as its own.
pub mod inset {
    /// A compact icon button, chip or key cap.
    pub const ICON: f32 = 4.0;
    /// A menu or popover of rows, from its edge to the rows.
    pub const POPOVER: f32 = 4.0;
    /// The sides of a field, list or menu row, tab, segmented option, tooltip or compact bar.
    pub const CONTROL: f32 = 8.0;
    /// The sides of a text button.
    pub const BUTTON: f32 = 12.0;
    /// A side panel, the inspector, a panel header, a bar (status, title, tools) or a toast.
    pub const PANEL: f32 = 12.0;
    /// A floating object to the edge of the region it floats over: the minimap, the find bar, badges.
    pub const OVERLAY: f32 = 12.0;
    /// A card, banner or content popover.
    pub const CARD: f32 = 16.0;
    pub const DIALOG: f32 = 20.0;
    /// The side margin of a page: home, settings, onboarding.
    pub const PAGE: f32 = 32.0;
}

// The parts of one control sit no farther apart than the rows of a cluster, which sit no farther apart than a label
// from what it names; and a container is inset at least as far as its children are apart, so they read as its own.
const _: () = {
    assert!(space::INSIDE <= space::TIGHT && space::TIGHT <= space::LABEL);
    assert!(inset::CONTROL >= space::INSIDE);
    assert!(inset::BUTTON >= space::INSIDE);
    assert!(inset::POPOVER >= space::TIGHT);
    assert!(inset::PANEL >= space::ROWS);
    assert!(inset::CARD >= space::GROUPS);
    assert!(inset::DIALOG >= space::GROUPS);
    assert!(inset::PAGE >= space::SECTIONS);
    // Key chips at the end of a field sit as far from its right edge as from its top and bottom.
    assert!(Control::Chip.height() + 2.0 * inset::ICON == Control::Input.height());
    // The palette's search text starts on its rows' text edge.
    assert!(inset::POPOVER + inset::CONTROL == inset::PANEL);
};

/// Optical adjustments, which sit off the spacing scale on purpose: each corrects how a shape reads, not how far
/// apart two things are.
pub mod optical {
    /// Inset between a segmented track's edge and its options: the track's ring. At 4 an option would drop to 20 px
    /// in a 28 px track.
    pub const SEGMENTED_INSET: f32 = 2.0;
    /// The room between an icon button's edge and its glyph. A row's inset minus this lines a trailing icon button's
    /// glyph up with the row's text edge instead of the button's box.
    pub const GLYPH_INSET: f32 = 6.0;
    /// The gap between a chosen swatch or picture and the ring that marks it.
    pub const RING_GAP: f32 = 2.0;
    /// The drop that centres a 16 px icon on the 20 px first line of the text beside it.
    pub const ICON_ON_LINE: f32 = 2.0;
    /// The gap between the keys of a shortcut hint written as text ("Ctrl K"): a space in the mono face is about
    /// 7 px and reads as two hints.
    pub const KEY_GAP: f32 = 3.0;
}

/// Width of hairlines and control borders.
pub const BORDER: f32 = 1.0;
/// Width of the focus outline, drawn in the accent.
pub const FOCUS_RING: f32 = 2.0;

/// How far a surface sits above the one under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elevation {
    /// A surface lifted inside its container, such as the selected option of a segmented track.
    Raised,
    /// Menus, popovers, toasts and dialogs (DESIGN.md 2026-12-04: shadows only on floating surfaces, and small).
    Floating,
}

/// One layer of a shadow, as CSS writes it: offset, blur and spread in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowLayer {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
}

impl Elevation {
    /// The layers of this elevation on `tokens`' surfaces; the last layer is the 1 px ring that edges the surface.
    pub fn layers(self, tokens: &Tokens) -> Vec<ShadowLayer> {
        let layer = |y: f32, blur: f32, spread: f32, color: Rgba| ShadowLayer {
            x: 0.0,
            y,
            blur,
            spread,
            color,
        };
        match (self, tokens.dark) {
            (Elevation::Raised, _) => vec![
                layer(1.0, 2.0, 0.0, rgba(0x0000001F)),
                layer(0.0, 0.0, BORDER, tokens.hairline_strong),
            ],
            (Elevation::Floating, false) => vec![
                layer(1.0, 2.0, 0.0, rgba(0x0000000F)),
                layer(2.0, 6.0, 0.0, rgba(0x0000000D)),
                layer(0.0, 0.0, BORDER, rgba(0x00000012)),
            ],
            (Elevation::Floating, true) => vec![
                layer(2.0, 6.0, 0.0, rgba(0x00000073)),
                layer(0.0, 0.0, BORDER, rgba(0xFFFFFF14)),
            ],
        }
    }

    /// The layers as GPUI shadows.
    pub fn shadows(self, tokens: &Tokens) -> Vec<BoxShadow> {
        self.layers(tokens)
            .into_iter()
            .map(|layer| BoxShadow {
                color: layer.color.into(),
                offset: point(px(layer.x), px(layer.y)),
                // CSS's blur is twice the gaussian's deviation; GPUI's shader takes the deviation itself (the Kit's
                // `popover_shadow` makes the same conversion).
                blur_radius: px(layer.blur / 2.0),
                spread_radius: px(layer.spread),
                inset: false,
            })
            .collect()
    }
}

/// A cubic Bézier easing, as the CSS `cubic-bezier()` control points.
pub type Bezier = [f32; 4];

/// Durations and easings of interface motion. The design system sets only the rule (motion only where it explains a
/// change, gentler under reduced motion), so the full-motion durations and easings are the Kit's `MotionTokens`
/// defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// Micro-feedback and things leaving: switches, checks, a toast going away.
    pub fast: Duration,
    /// Overlays, panels, toasts and screen changes.
    pub normal: Duration,
    /// Dialogs, large moves and a first-run drawing arriving.
    pub slow: Duration,
    /// A menu settling into place from its anchor's side as it fades in, when the pointer opens it.
    pub menu: Duration,
    /// An indicator or a reordered row sliding to its new place.
    pub slide: Duration,
    /// A drop line gliding into the gap it marks.
    pub glide: Duration,
    /// How far, in pixels, a surface rises into place as it arrives and sinks as it leaves.
    pub travel: f32,
    /// Something arriving.
    pub easing_enter: Bezier,
    /// Something leaving.
    pub easing_exit: Bezier,
    /// Something moving between two places on screen.
    pub easing_move: Bezier,
}

impl Motion {
    /// The motion tokens. When `reduced`, arrivals and departures become a plain crossfade of 120 to 150 ms that
    /// travels nowhere, and menus, indicators, reordered rows and drop lines jump to their place.
    pub fn new(reduced: bool) -> Self {
        let ms = Duration::from_millis;
        let full = Self {
            fast: ms(120),
            normal: ms(180),
            slow: ms(280),
            menu: ms(150),
            slide: ms(250),
            glide: ms(150),
            travel: 8.0,
            easing_enter: [0.16, 1.0, 0.3, 1.0],
            easing_exit: [0.4, 0.0, 1.0, 1.0],
            easing_move: [0.2, 0.0, 0.0, 1.0],
        };
        if !reduced {
            return full;
        }
        Self {
            normal: ms(150),
            slow: ms(150),
            menu: Duration::ZERO,
            slide: Duration::ZERO,
            glide: Duration::ZERO,
            travel: 0.0,
            ..full
        }
    }
}

/// How long the pointer rests on a control before its tooltip shows (the Kit's `TooltipDefaults`).
pub const TOOLTIP_DELAY: Duration = Duration::from_millis(500);
/// How long a tooltip stays after the pointer leaves; entering another control within it shows that one at once.
pub const TOOLTIP_GRACE: Duration = Duration::from_millis(300);
/// How long the pointer rests on an item before its hover preview opens (the Kit's `HoverCard`).
pub const PREVIEW_DELAY: Duration = Duration::from_millis(450);
/// How long after a hover preview closes that entering another item opens its preview at once, as tooltips do.
pub const PREVIEW_GRACE: Duration = Duration::from_millis(300);
/// How long a hover preview stays after the pointer leaves it (the Kit's `HoverCard`).
pub const PREVIEW_CLOSE_DELAY: Duration = Duration::from_millis(300);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_family_of_the_type_scale_runs_from_largest_to_smallest() {
        let styles = TextRole::ALL.map(TextRole::style);
        for (i, bigger) in styles.iter().enumerate() {
            for smaller in styles.iter().skip(i + 1) {
                let same_kind = (bigger.family == MONO_FONT) == (smaller.family == MONO_FONT);
                assert!(
                    !same_kind || bigger.size > smaller.size,
                    "{bigger:?} > {smaller:?}"
                );
            }
        }
        for style in styles {
            assert!(style.line_height >= style.size, "{style:?}");
            assert_eq!(style.line_height.fract(), 0.0, "{style:?}");
        }
    }

    #[test]
    fn the_display_face_is_only_used_from_28_px_up() {
        for style in TextRole::ALL.map(TextRole::style) {
            if style.family == DISPLAY_FONT {
                assert!(style.size >= 28.0, "{style:?}");
            }
        }
    }

    #[test]
    fn icon_sizes_grow_in_whole_pixels() {
        let sizes = IconSize::ALL.map(IconSize::px);
        assert!(sizes.windows(2).all(|pair| pair[0] < pair[1]), "{sizes:?}");
        assert!(sizes.iter().all(|size| size.fract() == 0.0));
    }

    #[test]
    fn every_icon_is_a_little_larger_than_the_text_beside_it() {
        for region in Region::ALL {
            let Some(role) = region.text() else {
                continue;
            };
            let ratio = region.icon().px() / role.style().size;
            // Indicators and close crosses sit inside a control at the text's x-height, not beside it as a glyph.
            let low = if matches!(region, Region::Indicator | Region::Close) {
                0.9
            } else {
                1.0
            };
            assert!(
                (low..=1.3).contains(&ratio),
                "{region:?}: {} px icon beside {} px text",
                region.icon().px(),
                role.style().size
            );
        }
    }

    #[test]
    fn controls_that_sit_side_by_side_share_one_height() {
        let row = [
            Control::Button,
            Control::IconButton,
            Control::Input,
            Control::Select,
            Control::Segmented,
        ];
        assert!(row
            .iter()
            .all(|control| control.height() == Control::Button.height()));
        assert_eq!(Control::Tab.height(), Control::Bar.height());
        assert!(Control::ALL.iter().all(|control| control.height() > 0.0));
        assert!(Control::Target.height() >= 24.0);
    }

    #[test]
    fn the_shell_bars_keep_the_books_sizes_and_the_kit_agrees() {
        assert_eq!(crate::theme::TITLE_H, 44.0);
        assert_eq!(
            f32::from(gpui_component::TITLE_BAR_HEIGHT),
            crate::theme::TITLE_H
        );
        assert_eq!(crate::theme::RAIL_W, 48.0);
        assert_eq!(crate::theme::STATUS_H, 28.0);
        assert_eq!(Region::Rail.icon().px(), 16.0);
        assert_eq!(
            (crate::theme::RAIL_W - Control::RailTool.height()) / 2.0,
            8.0
        );
    }

    #[test]
    fn a_highlight_inside_a_container_takes_the_containers_inner_radius() {
        assert_eq!(
            Component::MenuItem.radius(),
            Component::Menu.radius() - inset::POPOVER
        );
        assert_eq!(
            Component::SegmentedItem.radius(),
            Component::Control.radius() - optical::SEGMENTED_INSET
        );
        assert_eq!(inner_radius(Component::Chip, 10.0), 0.0);
    }

    #[test]
    fn no_row_is_rounded_into_a_pill() {
        for component in Component::ALL {
            if let Some(height) = component.height() {
                assert!(
                    component.radius() < height / 2.0,
                    "{component:?}: {} on {height}",
                    component.radius()
                );
            }
        }
    }

    #[test]
    fn radii_grow_with_the_surface() {
        let order = [
            Component::Chip,
            Component::ListRow,
            Component::Control,
            Component::Menu,
            Component::Dialog,
        ]
        .map(Component::radius);
        assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{order:?}");
    }

    #[test]
    fn the_spacing_scale_climbs_in_multiples_of_4() {
        assert!(SPACING.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(SPACING.first(), Some(&0.0));
        assert_eq!(SPACING.last(), Some(&64.0));
        assert!(SPACING.iter().all(|step| step % 4.0 == 0.0));
    }

    #[test]
    fn every_relation_sits_on_the_scale() {
        let steps = [
            space::INSIDE,
            space::TIGHT,
            space::LABEL,
            space::RELATED,
            space::ROWS,
            space::GROUPS,
            space::SECTIONS,
            space::REGION,
            space::HERO,
            inset::ICON,
            inset::POPOVER,
            inset::CONTROL,
            inset::BUTTON,
            inset::PANEL,
            inset::OVERLAY,
            inset::CARD,
            inset::DIALOG,
            inset::PAGE,
        ];
        for step in steps {
            assert!(SPACING.contains(&step), "{step} is off the scale");
        }
    }

    #[test]
    fn closer_relations_take_smaller_gaps() {
        let ladder = [
            space::LABEL,
            space::RELATED,
            space::ROWS,
            space::GROUPS,
            space::SECTIONS,
            space::REGION,
            space::HERO,
        ];
        assert!(
            ladder.windows(2).all(|pair| pair[0] < pair[1]),
            "{ladder:?}"
        );
    }

    #[test]
    fn reduced_motion_turns_arrivals_into_a_short_crossfade_and_slides_into_jumps() {
        let reduced = Motion::new(true);
        let crossfade = Duration::from_millis(120)..=Duration::from_millis(150);
        for duration in [reduced.fast, reduced.normal, reduced.slow] {
            assert!(crossfade.contains(&duration), "{duration:?}");
        }
        assert_eq!(reduced.travel, 0.0);
        assert_eq!(
            [reduced.menu, reduced.slide, reduced.glide],
            [Duration::ZERO; 3]
        );
        let full = Motion::new(false);
        assert!(Duration::ZERO < full.fast && full.fast < full.normal && full.normal < full.slow);
        assert_eq!(
            [full.menu, full.glide, full.slide],
            [150, 150, 250].map(Duration::from_millis)
        );
        assert_eq!(full.travel, 8.0);
        assert_eq!(reduced.easing_enter, full.easing_enter);
    }

    #[test]
    fn floating_surfaces_are_edged_by_a_one_pixel_ring_in_both_themes() {
        for tokens in [Tokens::light(), Tokens::dark()] {
            for elevation in [Elevation::Raised, Elevation::Floating] {
                let layers = elevation.layers(&tokens);
                let ring = layers.last().expect("every elevation has a ring");
                assert_eq!((ring.blur, ring.spread), (0.0, BORDER));
                assert!(layers
                    .iter()
                    .all(|layer| layer.blur <= 6.0 && layer.y <= 2.0));
            }
        }
    }

    #[test]
    fn gpui_shadows_halve_the_css_blur() {
        let tokens = Tokens::light();
        let shadows = Elevation::Floating.shadows(&tokens);
        let layers = Elevation::Floating.layers(&tokens);
        assert_eq!(shadows.len(), layers.len());
        for (shadow, layer) in shadows.iter().zip(&layers) {
            assert_eq!(shadow.blur_radius, px(layer.blur / 2.0));
        }
    }
}
