//! Aesthetics: the look of a document as data (`templates/aesthetics/*.toml`), turned into the Typst preamble.

use std::fmt::Write as _;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::markup::string;
use crate::PaperError;

/// The style rules shared by every aesthetic. They read the `#let` values [`Aesthetic::preamble`] writes before them.
const STYLE: &str = include_str!("style.typ");

const BUILTIN: &[(&str, &str)] = &[
    (
        "especime",
        include_str!("../templates/aesthetics/especime.toml"),
    ),
    (
        "dither",
        include_str!("../templates/aesthetics/dither.toml"),
    ),
    (
        "academico",
        include_str!("../templates/aesthetics/academico.toml"),
    ),
    (
        "corporativo",
        include_str!("../templates/aesthetics/corporativo.toml"),
    ),
    (
        "despojado",
        include_str!("../templates/aesthetics/despojado.toml"),
    ),
    (
        "memorando",
        include_str!("../templates/aesthetics/memorando.toml"),
    ),
    (
        "grade-suica",
        include_str!("../templates/aesthetics/grade-suica.toml"),
    ),
    (
        "caderno-tecnico",
        include_str!("../templates/aesthetics/caderno-tecnico.toml"),
    ),
];

/// The page design an aesthetic draws: its cover, running elements, headings, tables and callouts. Each look has a
/// Typst file in `looks/` that the shared style defers to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Look {
    #[default]
    Specimen,
    Dither,
    Academic,
    Corporate,
    Plain,
    Memo,
    Swiss,
    Notebook,
}

impl Look {
    fn slug(self) -> &'static str {
        match self {
            Self::Specimen => "specimen",
            Self::Dither => "dither",
            Self::Academic => "academic",
            Self::Corporate => "corporate",
            Self::Plain => "plain",
            Self::Memo => "memo",
            Self::Swiss => "swiss",
            Self::Notebook => "notebook",
        }
    }

    fn source(self) -> &'static str {
        match self {
            Self::Specimen => include_str!("looks/specimen.typ"),
            Self::Dither => include_str!("looks/dither.typ"),
            Self::Academic => include_str!("looks/academic.typ"),
            Self::Corporate => include_str!("looks/corporate.typ"),
            Self::Plain => include_str!("looks/plain.typ"),
            Self::Memo => include_str!("looks/memo.typ"),
            Self::Swiss => include_str!("looks/swiss.typ"),
            Self::Notebook => include_str!("looks/notebook.typ"),
        }
    }
}

/// Page, fonts, type scale, greys, rules, cover and running header and footer of a document.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Aesthetic {
    pub name: String,
    #[serde(default)]
    pub look: Look,
    /// The accent colour of the look's small highlights, `#rrggbb`.
    #[serde(default = "default_accent")]
    pub accent: String,
    pub page: PageSetup,
    pub fonts: Fonts,
    pub scale: Scale,
    pub colors: Colors,
    pub rules: Rules,
    pub cover: CoverSetup,
    pub running: Running,
}

fn default_accent() -> String {
    "#0a0a0a".into()
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PageSetup {
    /// A Typst paper name, such as `a4` or `us-letter`.
    pub paper: String,
    /// Margins in millimetres.
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
}

/// Font families by role.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Fonts {
    pub body: String,
    pub heading: String,
    /// Large numbers and the cover title.
    pub display: String,
    pub mono: String,
}

/// Sizes in points; `leading` in em.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Scale {
    pub body: f32,
    pub small: f32,
    pub h1: f32,
    pub h2: f32,
    pub h3: f32,
    pub title: f32,
    pub number: f32,
    pub leading: f32,
}

/// Colours as `#rrggbb`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Colors {
    pub ink: String,
    pub muted: String,
    pub faint: String,
    pub rule: String,
    pub fill: String,
    pub paper: String,
    pub dark_paper: String,
    pub dark_ink: String,
    pub dark_rule: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Rules {
    /// Stroke of rules and table lines, in points.
    pub hairline: f32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CoverSetup {
    /// Guide lines drawn above and below the title.
    pub guides: u8,
    /// Whether the metadata tags show at the right edge.
    pub tags: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Running {
    pub header: bool,
    pub footer: bool,
}

/// The message of `error` without the "invalid aesthetic" prefix its display adds.
fn reason(error: &PaperError) -> String {
    match error {
        PaperError::Aesthetic(message) => message.clone(),
        other => other.to_string(),
    }
}

impl Aesthetic {
    /// Reads an aesthetic from its TOML text.
    pub fn parse(text: &str) -> Result<Self, PaperError> {
        let aesthetic: Self =
            toml::from_str(text).map_err(|e| PaperError::Aesthetic(e.to_string()))?;
        aesthetic.validate()?;
        Ok(aesthetic)
    }

    /// The bundled aesthetic called `slug`, such as `especime`.
    pub fn builtin(slug: &str) -> Option<Result<Self, PaperError>> {
        static PARSED: OnceLock<Vec<(&'static str, Result<Aesthetic, String>)>> = OnceLock::new();
        let all = PARSED.get_or_init(|| {
            BUILTIN
                .iter()
                .map(|(name, text)| (*name, Self::parse(text).map_err(|e| reason(&e))))
                .collect()
        });
        all.iter()
            .find(|(name, _)| *name == slug)
            .map(|(_, parsed)| parsed.clone().map_err(PaperError::Aesthetic))
    }

    /// The slugs of the bundled aesthetics.
    pub fn builtin_slugs() -> impl Iterator<Item = &'static str> {
        BUILTIN.iter().map(|(slug, _)| *slug)
    }

    fn validate(&self) -> Result<(), PaperError> {
        let paper = &self.page.paper;
        if paper.is_empty() || !paper.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(PaperError::Aesthetic(format!("paper size {paper:?}")));
        }
        for color in self.color_list() {
            if hex(color.1).is_none() {
                return Err(PaperError::Aesthetic(format!(
                    "colour {} {:?}",
                    color.0, color.1
                )));
            }
        }
        Ok(())
    }

    fn color_list(&self) -> [(&'static str, &str); 10] {
        let colors = &self.colors;
        [
            ("ink", &colors.ink),
            ("muted", &colors.muted),
            ("faint", &colors.faint),
            ("rule", &colors.rule),
            ("fill", &colors.fill),
            ("paper", &colors.paper),
            ("dark-paper", &colors.dark_paper),
            ("dark-ink", &colors.dark_ink),
            ("dark-rule", &colors.dark_rule),
            ("accent", &self.accent),
        ]
    }

    /// The Typst preamble: the aesthetic's values as `#let` bindings, then the shared style rules.
    #[allow(clippy::let_underscore_must_use)]
    // Writing to a String cannot fail.
    pub fn preamble(&self) -> String {
        let mut out = String::new();
        let page = &self.page;
        let _ = writeln!(out, "#let paper-size = {}", string(&page.paper));
        let _ = writeln!(
            out,
            "#let margins = (top: {}mm, bottom: {}mm, left: {}mm, right: {}mm)",
            number(page.margin_top),
            number(page.margin_bottom),
            number(page.margin_left),
            number(page.margin_right)
        );
        let fonts = &self.fonts;
        for (name, family) in [
            ("body-font", &fonts.body),
            ("heading-font", &fonts.heading),
            ("display-font", &fonts.display),
            ("mono-font", &fonts.mono),
        ] {
            let _ = writeln!(out, "#let {name} = {}", string(family));
        }
        let scale = &self.scale;
        for (name, size) in [
            ("body-size", scale.body),
            ("small-size", scale.small),
            ("h1-size", scale.h1),
            ("h2-size", scale.h2),
            ("h3-size", scale.h3),
            ("title-size", scale.title),
            ("number-size", scale.number),
        ] {
            let _ = writeln!(out, "#let {name} = {}pt", number(size));
        }
        let _ = writeln!(out, "#let leading = {}em", number(scale.leading));
        for (name, color) in self.color_list() {
            let (r, g, b) = hex(color).unwrap_or((0, 0, 0));
            let _ = writeln!(out, "#let {name} = rgb({r}, {g}, {b})");
        }
        let _ = writeln!(out, "#let hairline = {}pt", number(self.rules.hairline));
        let _ = writeln!(out, "#let guides = {}", self.cover.guides);
        let _ = writeln!(out, "#let show-tags = {}", self.cover.tags);
        let _ = writeln!(out, "#let show-header = {}", self.running.header);
        let _ = writeln!(out, "#let show-footer = {}", self.running.footer);
        let _ = writeln!(out, "#let look = {}", string(self.look.slug()));
        out.push_str(STYLE);
        out.push_str(self.look.source());
        out
    }
}

/// A finite, non-negative number as Typst reads it.
fn number(value: f32) -> String {
    let value = if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    };
    format!("{value}")
}

pub(crate) fn hex(color: &str) -> Option<(u8, u8, u8)> {
    let digits = color.strip_prefix('#')?;
    if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    Some((channel(0)?, channel(2)?, channel(4)?))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_failed_aesthetic_reads_invalid_aesthetic_once() {
        let error = super::reason(&super::PaperError::Aesthetic("paper size".into()));
        let shown = super::PaperError::Aesthetic(error).to_string();
        assert_eq!(shown, "invalid aesthetic: paper size");
    }

    use super::*;

    #[test]
    fn every_builtin_aesthetic_parses() {
        for slug in Aesthetic::builtin_slugs() {
            Aesthetic::builtin(slug).unwrap().unwrap();
        }
        let especime = Aesthetic::builtin("especime").unwrap().unwrap();
        assert_eq!(especime.page.paper, "a4");
        assert_eq!(especime.fonts.mono, "Fragment Mono");
    }

    #[test]
    fn each_builtin_aesthetic_draws_its_own_look() {
        let mut looks: Vec<Look> = Aesthetic::builtin_slugs()
            .filter_map(Aesthetic::builtin)
            .filter_map(Result::ok)
            .map(|aesthetic| aesthetic.look)
            .collect();
        let count = looks.len();
        looks.sort_by_key(|look| look.slug());
        looks.dedup();
        assert_eq!(count, 8);
        assert_eq!(looks.len(), count);
    }

    #[test]
    fn the_preamble_names_the_look_and_carries_its_rules() {
        let preamble = Aesthetic::builtin("grade-suica")
            .unwrap()
            .unwrap()
            .preamble();
        assert!(preamble.contains("#let look = \"swiss\""));
        assert!(preamble.contains("black section bands") || preamble.contains("#let cover"));
    }

    #[test]
    fn a_bad_colour_or_paper_is_refused() {
        let text = include_str!("../templates/aesthetics/especime.toml");
        let colour = text.replace("ink = \"#0a0a0a\"", "ink = \"red\\\")\"");
        assert!(matches!(
            Aesthetic::parse(&colour),
            Err(PaperError::Aesthetic(_))
        ));
        let paper = text.replace("paper = \"a4\"", "paper = \"a4\\\")\"");
        assert!(matches!(
            Aesthetic::parse(&paper),
            Err(PaperError::Aesthetic(_))
        ));
    }

    #[test]
    fn the_preamble_binds_the_values() {
        let preamble = Aesthetic::builtin("especime").unwrap().unwrap().preamble();
        assert!(preamble.contains("#let mono-font = \"Fragment Mono\""));
        assert!(preamble.contains("#let ink = rgb(10, 10, 10)"));
        assert!(preamble.contains("#let margins = (top: 30mm"));
    }
}
