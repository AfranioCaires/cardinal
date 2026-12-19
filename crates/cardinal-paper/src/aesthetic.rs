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
    /// Whether the colours were turned for a dark screen by [`Aesthetic::on_dark`]; printed output never is.
    #[serde(skip)]
    pub dark: bool,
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

impl Aesthetic {
    /// The same aesthetic for a dark screen: the page becomes `sheet` (`#rrggbb`) and every grey keeps its distance
    /// from the page by flipping its lightness, so ink stays as readable on the dark sheet as on paper. Accents keep
    /// their hue and are lifted until they read on the sheet, and the reversed cover band becomes a raised band
    /// instead of a white block on a dark screen.
    pub fn on_dark(&self, sheet: &str) -> Self {
        let sheet_l = hex(sheet).map_or(0.18, |rgb| oklab(rgb).0);
        let flip = |color: &str| -> String {
            let Some(rgb) = hex(color) else {
                return color.to_string();
            };
            let (l, a, b) = oklab(rgb);
            to_hex(srgb((sheet_l + (1.0 - sheet_l) * (1.0 - l), a, b)))
        };
        let lift = |color: &str, by: f32| -> String {
            let Some(rgb) = hex(color) else {
                return color.to_string();
            };
            let (_, a, b) = oklab(rgb);
            to_hex(srgb((sheet_l + by, a, b)))
        };
        let colors = &self.colors;
        let accent = match hex(&self.accent).map(oklab) {
            Some((l, a, b)) if a.hypot(b) > NEUTRAL_CHROMA => {
                to_hex(srgb((l.max(ACCENT_ON_DARK_L), a, b)))
            }
            _ => flip(&self.accent),
        };
        let readable = |color: String, ratio: f32| lifted_to(&color, sheet, ratio).unwrap_or(color);
        Self {
            accent: readable(accent, 4.5),
            colors: Colors {
                ink: readable(flip(&colors.ink), 12.0),
                muted: readable(flip(&colors.muted), 4.5),
                faint: flip(&colors.faint),
                rule: flip(&colors.rule),
                fill: flip(&colors.fill),
                paper: sheet.to_string(),
                dark_paper: lift(&colors.dark_paper, 0.07),
                dark_ink: flip(&colors.ink),
                dark_rule: lift(&colors.dark_rule, 0.16),
            },
            dark: true,
            ..self.clone()
        }
    }
}

/// `color` with its OKLab lightness raised until it reaches `ratio` (WCAG contrast) against `sheet`, or `None`
/// when either is not `#rrggbb`.
fn lifted_to(color: &str, sheet: &str, ratio: f32) -> Option<String> {
    let (sheet, (mut l, a, b)) = (hex(sheet)?, oklab(hex(color)?));
    let mut rgb = srgb((l, a, b));
    while contrast(rgb, sheet) < ratio && l < 1.0 {
        l = (l + 0.005).min(1.0);
        rgb = srgb((l, a, b));
    }
    Some(to_hex(rgb))
}

/// The WCAG 2 contrast ratio of two colours.
fn contrast(x: (u8, u8, u8), y: (u8, u8, u8)) -> f32 {
    let luminance = |(r, g, b): (u8, u8, u8)| {
        0.2126 * to_linear(r) + 0.7152 * to_linear(g) + 0.0722 * to_linear(b)
    };
    let (x, y) = (luminance(x), luminance(y));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Below this OKLab chroma a colour reads as a grey and flips like the greys.
const NEUTRAL_CHROMA: f32 = 0.03;
/// The least OKLab lightness an accent keeps on a dark sheet; 0.72 gives the bundled accents over 4.5:1 on `#111`.
const ACCENT_ON_DARK_L: f32 = 0.72;

fn to_linear(channel: u8) -> f32 {
    let c = f32::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

// OKLab, from Björn Ottosson, "A perceptual color space for image processing" (2020), bottosson.github.io/posts/oklab.
fn oklab((r, g, b): (u8, u8, u8)) -> (f32, f32, f32) {
    let (r, g, b) = (to_linear(r), to_linear(g), to_linear(b));
    let l = (0.412_221_5 * r + 0.536_332_55 * g + 0.051_445_99 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    (
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    )
}

fn srgb((l, a, b): (f32, f32, f32)) -> (u8, u8, u8) {
    let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m_ = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    (
        from_linear(4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_),
        from_linear(-1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_),
        from_linear(-0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_),
    )
}

fn to_hex((r, g, b): (u8, u8, u8)) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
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
    use super::{hex, oklab, Aesthetic};

    fn contrast(a: &str, b: &str) -> f32 {
        super::contrast(hex(a).unwrap_or_default(), hex(b).unwrap_or_default())
    }

    #[test]
    fn a_dark_aesthetic_keeps_its_text_and_accent_readable_on_the_sheet() {
        for slug in Aesthetic::builtin_slugs() {
            let Some(Ok(light)) = Aesthetic::builtin(slug) else {
                panic!("{slug} does not parse");
            };
            let dark = light.on_dark("#111111");
            let colors = &dark.colors;
            assert!(dark.dark && !light.dark, "{slug}");
            assert_eq!(colors.paper, "#111111", "{slug}");
            assert!(
                contrast(&colors.ink, &colors.paper) > 12.0,
                "{slug} ink {}",
                colors.ink
            );
            assert!(
                contrast(&colors.muted, &colors.paper) > 4.5,
                "{slug} muted {}",
                colors.muted
            );
            assert!(
                contrast(&dark.accent, &colors.paper) > 4.5,
                "{slug} accent {}",
                dark.accent
            );
            assert!(
                contrast(&colors.dark_ink, &colors.dark_paper) > 9.0,
                "{slug} band"
            );
            let rule = oklab(hex(&colors.rule).unwrap_or_default()).0;
            let fill = oklab(hex(&colors.fill).unwrap_or_default()).0;
            let sheet = oklab(hex(&colors.paper).unwrap_or_default()).0;
            assert!(
                rule > fill && fill > sheet,
                "{slug}: rules sit above fills above the sheet"
            );
        }
    }

    #[test]
    fn white_and_black_flip_into_the_sheet_and_the_ink() {
        let (white, black) = (oklab((255, 255, 255)).0, oklab((0, 0, 0)).0);
        assert!((white - 1.0).abs() < 0.001 && black.abs() < 0.001);
        assert_eq!(super::to_hex(super::srgb(oklab((17, 17, 17)))), "#111111");
    }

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
