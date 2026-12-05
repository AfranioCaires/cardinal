use std::collections::BTreeMap;

use cardinal_core::extra::{self, StrokeStyle};
use cardinal_core::{Color, Element};

/// CSS properties of a `style`, `classDef` or `linkStyle` statement, in the order written.
pub(super) type Props = Vec<(String, String)>;

/// Element and diagram extras that keep what the model has no field for, so a round trip loses nothing.
pub(super) mod keys {
    /// Node or line extra: the CSS properties the model cannot hold, as written in Mermaid.
    pub(crate) const STYLE: &str = "mermaid.style";
    /// Node extra: the classes given by `:::` or `class`, separated by spaces.
    pub(crate) const CLASS: &str = "mermaid.class";
    /// Node extra: the tooltip of a `click` link.
    pub(crate) const TOOLTIP: &str = "mermaid.tooltip";
    /// Node extra: the window a `click` link opens in, such as `_blank`.
    pub(crate) const TARGET: &str = "mermaid.target";
    /// Node extra: a `click` that calls a script instead of opening a link, everything after the node id.
    pub(crate) const CALLBACK: &str = "mermaid.click";
    /// Line extra: `o` or `x` when end `a` is drawn as a circle or a cross instead of an arrowhead.
    pub(crate) const END_A: &str = "mermaid.end_a";
    /// Line extra: as [`END_A`] for end `b`.
    pub(crate) const END_B: &str = "mermaid.end_b";
    /// Diagram extra: `RL` or `BT`, the directions the layout cannot show by itself.
    pub(crate) const DIRECTION: &str = "mermaid.direction";
    /// Diagram extra: one `classDef` per line, as `name properties`.
    pub(crate) const CLASS_DEFS: &str = "mermaid.class_defs";
    /// Diagram extra: the properties of `linkStyle default`.
    pub(crate) const LINK_DEFAULT: &str = "mermaid.link_default";
}

/// Width given to the lines of a thick `==>` link; plain links are `1.0`.
pub(super) const THICK: f32 = 2.0;

/// Reads `fill:#f9f,stroke:#333,stroke-width:4px`. Commas inside parentheses, as in `rgb(1, 2, 3)`, stay in the value.
pub(super) fn parse(text: &str) -> Props {
    let mut fields = Vec::new();
    let (mut depth, mut from) = (0usize, 0);
    for (i, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                fields.push(&text[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    fields.push(&text[from..]);
    fields
        .into_iter()
        .filter_map(|field| {
            let (key, value) = field.split_once(':')?;
            let (key, value) = (key.trim(), value.trim().trim_end_matches(';').trim());
            (!key.is_empty()).then(|| (key.to_string(), value.to_string()))
        })
        .collect()
}

/// Writes properties back as `key:value,key:value`.
pub(super) fn text(props: &Props) -> String {
    props
        .iter()
        .map(|(k, v)| format!("{k}:{v}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// A CSS color in hex, `rgb()` or `rgba()` form; `None` for names and anything else.
pub(super) fn color(value: &str) -> Option<Color> {
    let value = value.trim();
    if value.starts_with('#') {
        return Color::from_hex(value);
    }
    let inner = value
        .strip_prefix("rgba(")
        .or_else(|| value.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    let channel = |i: usize| parts.get(i)?.parse::<u8>().ok();
    let alpha = match parts.get(3) {
        Some(a) => (a.parse::<f32>().ok()?.clamp(0.0, 1.0) * 255.0).round() as u8,
        None => 255,
    };
    (parts.len() <= 4).then_some(())?;
    Some(Color(channel(0)?, channel(1)?, channel(2)?, alpha))
}

/// A CSS length such as `4px` or `2`, in diagram units.
fn length(value: &str) -> Option<f32> {
    value
        .trim()
        .trim_end_matches("px")
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|w| w.is_finite() && *w >= 0.0)
}

/// A `stroke-dasharray` value as an outline dash: short dashes are dots.
fn dash(value: &str) -> StrokeStyle {
    let first = value
        .split([' ', ','])
        .find(|s| !s.is_empty())
        .and_then(length);
    match first {
        Some(0.0) | None => StrokeStyle::Solid,
        Some(d) if d <= 2.0 => StrokeStyle::Dotted,
        Some(_) => StrokeStyle::Dashed,
    }
}

/// What the style properties of a node or a link set, split into what the model holds and the rest.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Look {
    pub(super) fill: Option<Color>,
    pub(super) stroke: Option<Color>,
    pub(super) color: Option<Color>,
    pub(super) width: Option<f32>,
    pub(super) dash: StrokeStyle,
    /// Properties the model has no field for, by name.
    pub(super) rest: BTreeMap<String, String>,
}

impl Look {
    /// The look `props` give, later properties overriding earlier ones. Links have no fill, so theirs stays in `rest`.
    pub(super) fn of(props: &Props, link: bool) -> Look {
        let mut look = Look::default();
        for (key, value) in props {
            let known = match key.as_str() {
                "fill" if !link => color(value).map(|c| look.fill = Some(c)),
                "stroke" => color(value).map(|c| look.stroke = Some(c)),
                "color" => color(value).map(|c| look.color = Some(c)),
                "stroke-width" => length(value).map(|w| look.width = Some(w)),
                "stroke-dasharray" => {
                    look.dash = dash(value);
                    Some(())
                }
                _ => None,
            };
            match known {
                Some(()) => look.rest.remove(key),
                None => look.rest.insert(key.clone(), value.clone()),
            };
        }
        look
    }

    /// The look node `element` has: its colors, its outline extras and the properties kept from Mermaid.
    pub(super) fn of_node(element: &Element) -> Look {
        Look {
            fill: element.style.fill,
            stroke: element.style.border,
            color: element.style.text_color,
            width: extra::stroke_width(&element.extra),
            dash: StrokeStyle::of(&element.extra),
            rest: rest_of(element),
        }
    }

    /// Sets node `element` to this look, clearing what the look leaves unset.
    pub(super) fn store_node(&self, element: &mut Element) {
        element.style.fill = self.fill;
        element.style.border = self.stroke;
        element.style.text_color = self.color;
        match self.width {
            Some(w) => element
                .extra
                .insert(extra::STROKE_WIDTH.into(), w.to_string()),
            None => element.extra.remove(extra::STROKE_WIDTH),
        };
        self.dash.store(&mut element.extra);
        self.store_rest(element);
    }

    /// The look line `element` has. Its width counts only where it differs from what the link operator draws.
    pub(super) fn of_link(element: &Element) -> Look {
        let line = element.line();
        let width = line.map_or(1.0, |l| l.width);
        let dashed = line.is_some_and(|l| l.dashed);
        let drawn = if !dashed && width == THICK {
            THICK
        } else {
            1.0
        };
        Look {
            fill: None,
            stroke: element.style.border,
            color: element.style.text_color,
            width: (width != drawn).then_some(width),
            dash: StrokeStyle::Solid,
            rest: rest_of(element),
        }
    }

    /// Sets line `element` to this look; `thick` is whether its operator was `==`.
    pub(super) fn store_link(&self, element: &mut Element, thick: bool) {
        element.style.border = self.stroke;
        element.style.text_color = self.color;
        if let Some(line) = element.line_mut() {
            line.width = self.width.unwrap_or(if thick { THICK } else { 1.0 });
            line.dashed |= self.dash != StrokeStyle::Solid;
        }
        self.store_rest(element);
    }

    fn store_rest(&self, element: &mut Element) {
        let props: Props = self
            .rest
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        extra::set_or_remove(&mut element.extra, keys::STYLE, text(&props));
    }

    /// The properties to write so that a node or link whose classes give `base` gets this look.
    pub(super) fn props_over(&self, base: &Look) -> Props {
        let mut props = Props::new();
        let hex = |c: Color| c.to_hex_alpha();
        if let Some(c) = self.fill.filter(|c| base.fill != Some(*c)) {
            props.push(("fill".into(), hex(c)));
        }
        if let Some(c) = self.stroke.filter(|c| base.stroke != Some(*c)) {
            props.push(("stroke".into(), hex(c)));
        }
        if let Some(c) = self.color.filter(|c| base.color != Some(*c)) {
            props.push(("color".into(), hex(c)));
        }
        if let Some(w) = self.width.filter(|w| base.width != Some(*w)) {
            props.push(("stroke-width".into(), format!("{w}px")));
        }
        if self.dash != base.dash {
            let pattern = match self.dash {
                StrokeStyle::Solid => "0",
                StrokeStyle::Dashed => "5 5",
                StrokeStyle::Dotted => "2 2",
            };
            props.push(("stroke-dasharray".into(), pattern.into()));
        }
        for (key, value) in &self.rest {
            if base.rest.get(key) != Some(value) {
                props.push((key.clone(), value.clone()));
            }
        }
        props
    }
}

/// The Mermaid properties kept in `element`'s extra.
fn rest_of(element: &Element) -> BTreeMap<String, String> {
    element
        .extra
        .get(keys::STYLE)
        .map(|s| parse(s).into_iter().collect())
        .unwrap_or_default()
}
