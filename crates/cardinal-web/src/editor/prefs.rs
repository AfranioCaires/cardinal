//! The preferences of the settings window that change how the open diagram is drawn and edited: thick lines, colour
//! vision, snapping and the SQL dialect a new project starts with.

use cardinal_core::palette::ColorVision;

use cardinal_editor::sql::{Target, DIALECT_KEY};

use super::Board;

/// How much thicker lines are drawn on screen with thick lines on, as the desktop draws them.
pub const THICK_STROKE_SCALE: f32 = 2.0;

/// The accessibility settings the scene is drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Access {
    pub stroke_scale: f32,
    pub vision: ColorVision,
}

impl Default for Access {
    fn default() -> Self {
        Access {
            stroke_scale: 1.0,
            vision: ColorVision::Standard,
        }
    }
}

/// The colour vision stored as `name` in the settings, the standard one for a name it does not know.
pub fn vision_named(name: &str) -> ColorVision {
    match name {
        "protanopia" => ColorVision::Protanopia,
        "deuteranopia" => ColorVision::Deuteranopia,
        "tritanopia" => ColorVision::Tritanopia,
        _ => ColorVision::Standard,
    }
}

impl Board {
    /// Draws lines thicker with `thick`, and the colours for colour vision `vision`; `true` when that changes anything.
    pub fn set_access(&mut self, thick: bool, vision: &str) -> bool {
        let access = Access {
            stroke_scale: if thick { THICK_STROKE_SCALE } else { 1.0 },
            vision: vision_named(vision),
        };
        if access == self.access {
            return false;
        }
        self.access = access;
        self.prims = None;
        true
    }

    /// Makes moving snap to the grid and the other shapes, or not.
    pub fn set_snap(&mut self, on: bool) {
        if self.snaps() != on {
            self.toggle_snap();
        }
    }

    /// Gives a project that has nothing drawn yet and no SQL dialect the dialect `name`, as the desktop seeds a new
    /// project with the one chosen in the settings. A project already drawn in keeps what it has.
    pub fn seed_dialect(&mut self, name: &str) -> bool {
        let Some(target) = Target::from_name(name) else {
            return false;
        };
        let project = self.doc.project();
        let blank = project
            .models
            .iter()
            .all(|model| model.diagram.elements.is_empty());
        if !blank || project.settings.contains_key(DIALECT_KEY) {
            return false;
        }
        self.doc.seed_setting(DIALECT_KEY, target.name());
        true
    }
}

#[cfg(test)]
mod tests;
