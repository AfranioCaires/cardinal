use cardinal_core::{Bends, LinePath, Marker};

use crate::style::StyleMap;

/// Arrow, marker and stroke settings of an edge style, as Cardinal models them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Decor {
    pub a_arrow: bool,
    pub a_marker: Marker,
    pub b_arrow: bool,
    pub b_marker: Marker,
    pub open_arrow: bool,
    pub dashed: bool,
    pub width: f32,
}

/// One line end as Cardinal models it: an arrowhead (open or filled) or a marker.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct End {
    pub arrow: bool,
    pub marker: Marker,
    pub open: bool,
}

const fn mark(marker: Marker) -> End {
    End {
        arrow: false,
        marker,
        open: false,
    }
}

const fn arrow(open: bool) -> End {
    End {
        arrow: true,
        marker: Marker::None,
        open,
    }
}

/// One row of [`ARROWS`].
struct Arrow {
    /// draw.io arrow names; the first is written.
    names: &'static [&'static str],
    /// The `endFill`/`startFill` the row reads, `None` for any.
    reads_fill: Option<bool>,
    /// The fill written with the row, `None` to leave the key out.
    writes_fill: Option<&'static str>,
    end: End,
}

/// draw.io arrows and Cardinal line ends, both ways: reading takes the first row naming the arrow with a matching
/// fill, writing the first row with the same end.
const ARROWS: &[Arrow] = &[
    Arrow {
        names: &["none", ""],
        reads_fill: None,
        writes_fill: None,
        end: mark(Marker::None),
    },
    Arrow {
        names: &["block", "blockThin"],
        reads_fill: Some(false),
        writes_fill: Some("0"),
        end: mark(Marker::Triangle),
    },
    Arrow {
        names: &["diamond", "diamondThin"],
        reads_fill: Some(true),
        writes_fill: Some("1"),
        end: mark(Marker::FilledDiamond),
    },
    Arrow {
        names: &["diamond", "diamondThin"],
        reads_fill: None,
        writes_fill: Some("0"),
        end: mark(Marker::Diamond),
    },
    Arrow {
        names: &["ERone"],
        reads_fill: None,
        writes_fill: Some("0"),
        end: mark(Marker::One),
    },
    Arrow {
        names: &["ERmandOne"],
        reads_fill: None,
        writes_fill: Some("0"),
        end: mark(Marker::MandatoryOne),
    },
    Arrow {
        names: &["ERmany"],
        reads_fill: None,
        writes_fill: Some("0"),
        end: mark(Marker::Many),
    },
    Arrow {
        names: &["ERoneToMany"],
        reads_fill: None,
        writes_fill: Some("0"),
        end: mark(Marker::OneOrMany),
    },
    Arrow {
        names: &["ERzeroToMany"],
        reads_fill: None,
        writes_fill: Some("0"),
        end: mark(Marker::ZeroOrMany),
    },
    Arrow {
        names: &["ERzeroToOne"],
        reads_fill: None,
        writes_fill: Some("0"),
        end: mark(Marker::ZeroOrOne),
    },
    Arrow {
        names: &["open", "openThin", "openAsync", "async"],
        reads_fill: None,
        writes_fill: None,
        end: arrow(true),
    },
    Arrow {
        names: &["classic", "classicThin", "block", "blockThin"],
        reads_fill: Some(true),
        writes_fill: Some("1"),
        end: arrow(false),
    },
    Arrow {
        names: &["classic", "classicThin", "block", "blockThin"],
        reads_fill: Some(false),
        writes_fill: Some("0"),
        end: arrow(true),
    },
];

/// The end an arrow name stands for, or `None` when the name is unknown.
fn read_end(name: &str, fill: bool) -> Option<End> {
    ARROWS
        .iter()
        .find(|a| a.names.contains(&name) && a.reads_fill.is_none_or(|f| f == fill))
        .map(|a| a.end)
}

/// The `(arrow name, fill)` draw.io uses for one Cardinal line end. With a marker the arrowhead flag is ignored, and
/// `open` only matters for an arrowhead.
pub(crate) fn arrow_name(end: End) -> (&'static str, Option<&'static str>) {
    let same = |e: End| match end.marker {
        Marker::None => {
            e.marker == Marker::None && e.arrow == end.arrow && (!e.arrow || e.open == end.open)
        }
        marker => e.marker == marker,
    };
    ARROWS
        .iter()
        .find(|a| same(a.end))
        .map_or(("none", None), |a| (a.names[0], a.writes_fill))
}

/// Decodes the Cardinal-modelled parts of an edge style, plus arrow names it could only approximate.
pub(crate) fn decor(style_map: &StyleMap) -> (Decor, Vec<String>) {
    let b_name = style_map.get("endArrow").unwrap_or("classic");
    let a_name = style_map.get("startArrow").unwrap_or("none");
    let fill = |k: &str| style_map.get(k) != Some("0");
    let mut unknown = Vec::new();
    let mut end = |name: &str, fill: bool| {
        read_end(name, fill).unwrap_or_else(|| {
            unknown.push(name.to_string());
            // Unknown crow's feet are dropped; any other unknown arrow is still an arrowhead.
            match name.starts_with("ER") {
                true => mark(Marker::None),
                false => arrow(!fill),
            }
        })
    };
    let source = end(a_name, fill("startFill"));
    let target = end(b_name, fill("endFill"));
    let open_arrow = [&target, &source]
        .iter()
        .find(|e| e.arrow)
        .is_some_and(|e| e.open);
    let decor = Decor {
        a_arrow: source.arrow,
        a_marker: source.marker,
        b_arrow: target.arrow,
        b_marker: target.marker,
        open_arrow,
        dashed: style_map.flag("dashed"),
        width: style_map.num("strokeWidth").unwrap_or(1.0),
    };
    (decor, unknown)
}

/// draw.io edge styles that route at right angles.
const ORTHOGONAL: &[&str] = &[
    "orthogonalEdgeStyle",
    "elbowEdgeStyle",
    "entityRelationEdgeStyle",
    "isometricEdgeStyle",
];

/// How an edge style says the edge runs: its path, its bends and whether it hops over the edges below it.
pub(crate) fn shape(style_map: &StyleMap) -> (LinePath, Bends, bool) {
    let orthogonal = style_map
        .get("edgeStyle")
        .is_some_and(|e| ORTHOGONAL.contains(&e));
    let path = [LinePath::Straight, LinePath::Orthogonal][orthogonal as usize];
    let bends = if style_map.flag("curved") {
        Bends::Curved
    } else {
        [Bends::Sharp, Bends::Rounded][style_map.flag("rounded") as usize]
    };
    let jumps = style_map.get("jumpStyle").is_some_and(|j| j != "none");
    (path, bends, jumps)
}

/// Sets the edge style keys for `path`, `bends` and `jumps` that differ from what `style_map` already says.
pub(crate) fn apply_shape(style_map: &mut StyleMap, path: LinePath, bends: Bends, jumps: bool) {
    let (was_path, was_bends, was_jumps) = shape(style_map);
    if path != was_path {
        match path {
            LinePath::Orthogonal => style_map.set("edgeStyle", ORTHOGONAL[0]),
            LinePath::Straight => style_map.remove("edgeStyle"),
        }
    }
    if bends != was_bends {
        style_map.remove("curved");
        match bends {
            Bends::Curved => style_map.set("curved", "1"),
            Bends::Rounded => style_map.set("rounded", "1"),
            Bends::Sharp => style_map.set("rounded", "0"),
        }
    }
    match (jumps, was_jumps) {
        (true, false) => style_map.set("jumpStyle", "arc"),
        (false, true) => style_map.remove("jumpStyle"),
        _ => {}
    }
}

/// Where a label cell sits along its edge: draw.io's relative `x` runs from `-1` at the source to `1` at the
/// target. End labels are written at [`END_X`] and read back as end labels beyond [`END_CUTOFF`].
const END_X: f32 = 0.8;
const END_CUTOFF: f32 = 0.5;

/// The relative `x` a label cell is written at for slot `a` (source), `b` (target) or `m` (middle).
pub(crate) fn slot_x(slot: char) -> f32 {
    match slot {
        'a' => -END_X,
        'b' => END_X,
        _ => 0.0,
    }
}

/// The slot of a label cell at relative `x`.
pub(crate) fn slot_of(x: f32) -> char {
    match x {
        x if x <= -END_CUTOFF => 'a',
        x if x >= END_CUTOFF => 'b',
        _ => 'm',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_written_end_reads_back_the_same() {
        let markers = [
            Marker::Triangle,
            Marker::Diamond,
            Marker::FilledDiamond,
            Marker::One,
            Marker::MandatoryOne,
            Marker::Many,
            Marker::OneOrMany,
            Marker::ZeroOrMany,
            Marker::ZeroOrOne,
        ];
        let ends =
            markers
                .map(mark)
                .into_iter()
                .chain([mark(Marker::None), arrow(true), arrow(false)]);
        for end in ends {
            let (name, fill) = arrow_name(end);
            assert_eq!(read_end(name, fill != Some("0")), Some(end), "{name}");
        }
    }

    #[test]
    fn label_slots_survive_a_round_trip() {
        for slot in ['a', 'm', 'b'] {
            assert_eq!(slot_of(slot_x(slot)), slot);
        }
    }
}
