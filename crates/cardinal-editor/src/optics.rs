//! How large and where to draw each interface icon so the set looks even: the measured optics of every icon, keyed
//! by its asset path.

mod table;

pub use table::TABLE;

/// How to draw one icon so it looks as large as the rest of its set: a scale for its size and the shift, in
/// fractions of its size, that puts the centre of its ink on the centre of its box. The desktop's `assets::measure` derives
/// them from the ink of each icon and writes them to `optics/table.rs`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Optics {
    pub scale: f32,
    pub dx: f32,
    pub dy: f32,
}

/// An icon placed in its slot: the side to draw it at and the shift from the slot's centre, in whole pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fitted {
    pub side: f32,
    pub dx: f32,
    pub dy: f32,
}

impl Optics {
    /// Draws the icon as drawn.
    pub const NONE: Optics = Optics {
        scale: 1.0,
        dx: 0.0,
        dy: 0.0,
    };

    /// The icon in a square slot of `slot` pixels. The side keeps the slot's parity, so the icon centres on whole
    /// pixels.
    pub fn fit(self, slot: f32) -> Fitted {
        let side = slot + 2.0 * ((slot * self.scale - slot) / 2.0).round();
        Fitted {
            side,
            dx: (self.dx * side).round(),
            dy: (self.dy * side).round(),
        }
    }
}

/// The optics of the icon at `key`: an asset path such as `icons/x.svg`, `services/<id>` for a service icon or
/// `tools/<name>` for a rail glyph. An unmeasured key draws as drawn.
pub fn optics(key: &str) -> Optics {
    table::TABLE
        .binary_search_by(|(k, ..)| (*k).cmp(key))
        .ok()
        .and_then(|i| table::TABLE.get(i))
        .map_or(Optics::NONE, |&(_, scale, dx, dy)| Optics { scale, dx, dy })
}
