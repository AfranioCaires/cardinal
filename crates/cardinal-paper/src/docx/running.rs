//! The Word header and footer of each look, saying what its Typst file (or the shared style) prints.

use cardinal_core::paper::{Align, Paper};
use cardinal_core::project::Project;
use cardinal_core::Color;
use cardinal_office::docx::{Line, Part, Running, Words};

use super::color;
use crate::aesthetic::Look;
use crate::markup::footer;
use crate::raster::raster;
use crate::{Aesthetic, Labels};

/// The height of the logo in the corporate header, in points.
const LOGO_HEIGHT: f32 = 14.0;

pub(super) fn running(
    paper: &Paper,
    project: &Project,
    aesthetic: &Aesthetic,
    labels: &Labels,
) -> Running {
    let fonts = &aesthetic.fonts;
    let muted = color(&aesthetic.colors.muted);
    let ink = color(&aesthetic.colors.ink);
    let rule = color(&aesthetic.colors.rule);
    let accent = color(&aesthetic.accent);
    let title = paper.name.as_str();
    let code = paper.props.code.as_str();
    let author = footer(paper, project, labels);
    let text = |text: &str| Part::Text(Words::plain(text));
    let page_of_total = |padded: bool, between: &str| {
        [
            Part::Page { padded },
            Part::Text(Words::plain(between)),
            Part::Pages { padded },
        ]
    };
    let line = |parts: Vec<Part>| Line {
        parts,
        align: Align::Start,
        font: fonts.mono.clone(),
        italic: false,
        color: muted,
        rule: None,
        first_page: false,
    };
    let date = || match paper.props.date.as_str() {
        "" => word_date(&labels.date_pattern).map(|format| Part::Date { format }),
        date => Some(text(date)),
    };
    let ruled = |parts: Vec<Part>, rule: Color| Line {
        rule: Some(rule),
        ..line(parts)
    };

    let (header, foot) = match aesthetic.look {
        Look::Specimen => {
            let mut foot = vec![text(&author.to_uppercase()), Part::Tab];
            foot.extend(page_of_total(true, " / "));
            let header = vec![
                text(&title.to_uppercase()),
                Part::Tab,
                text(&labels.kind.to_uppercase()),
            ];
            (Some(ruled(header, rule)), Some(ruled(foot, rule)))
        }
        Look::Academic => {
            let mut header = vec![text(title), Part::Tab];
            header.extend(date());
            let header = Line {
                font: fonts.body.clone(),
                italic: true,
                ..ruled(header, rule)
            };
            // It has no cover page, so the first page is numbered like the others.
            let foot = Line {
                align: Align::Center,
                first_page: true,
                ..line(vec![Part::Page { padded: false }])
            };
            (Some(header), Some(foot))
        }
        Look::Corporate => {
            let logo = paper.props.logo.as_ref().and_then(raster);
            let logo = match logo {
                Some(logo) => Part::Picture {
                    image: logo.image,
                    height: LOGO_HEIGHT,
                },
                None => text(&format!(
                    "{}  \u{b7}  40 \u{d7} 12 mm",
                    labels.look.logo.to_uppercase()
                )),
            };
            let control: Vec<&str> = [code, title]
                .into_iter()
                .filter(|t| !t.is_empty())
                .collect();
            let header = vec![logo, Part::Tab, text(&control.join("  \u{b7}  "))];
            let mut foot = vec![
                text(&project.author),
                Part::Tab,
                text(&format!("{} ", labels.look.page)),
            ];
            foot.extend(page_of_total(false, &format!(" {} ", labels.look.of)));
            let foot = Line {
                font: fonts.body.clone(),
                ..ruled(foot, rule)
            };
            (Some(ruled(header, rule)), Some(foot))
        }
        Look::Dither => {
            let code = Words {
                color: Some(accent),
                ..Words::plain(code)
            };
            let header = vec![text(title), Part::Tab, Part::Text(code)];
            let mut foot = vec![text(&author), Part::Tab];
            foot.extend(page_of_total(true, " / "));
            (Some(line(header)), Some(line(foot)))
        }
        // A letterhead in place of a cover: every page, the first included.
        Look::Memo => {
            let sender = Words {
                bold: true,
                size: Some(aesthetic.scale.body),
                color: Some(ink),
                ..Words::plain(project.author.clone())
            };
            let code = Words {
                font: Some(fonts.mono.clone()),
                color: Some(muted),
                ..Words::plain(code)
            };
            let header = Line {
                font: fonts.heading.clone(),
                color: ink,
                first_page: true,
                ..ruled(vec![Part::Text(sender), Part::Tab, Part::Text(code)], ink)
            };
            let foot = Line {
                align: Align::End,
                first_page: true,
                ..line(page_of_total(false, "/").into())
            };
            (Some(header), Some(foot))
        }
        Look::Notebook => {
            let header = vec![
                text(title),
                Part::Tab,
                text("p. "),
                Part::Page { padded: false },
            ];
            let mut foot = vec![text(&author), Part::Tab];
            foot.extend(date());
            (Some(line(header)), Some(line(foot)))
        }
        Look::Plain => {
            let mut header = vec![text(&title.to_lowercase()), Part::Tab];
            header.extend(page_of_total(false, "/"));
            let header = Line {
                font: fonts.body.clone(),
                ..line(header)
            };
            (Some(header), None)
        }
        Look::Swiss => {
            let mut foot = vec![text(&project.author), Part::Tab];
            foot.extend(page_of_total(true, " / "));
            (None, Some(line(foot)))
        }
    };
    Running {
        header: header.filter(|_| aesthetic.running.header),
        footer: foot.filter(|_| aesthetic.running.footer),
    }
}

/// The Word date picture of a Typst date pattern such as `[day]/[month]/[year]`; `None` for an empty one.
fn word_date(pattern: &str) -> Option<String> {
    (!pattern.is_empty()).then(|| {
        pattern
            .replace("[day]", "dd")
            .replace("[month]", "MM")
            .replace("[year]", "yyyy")
    })
}
