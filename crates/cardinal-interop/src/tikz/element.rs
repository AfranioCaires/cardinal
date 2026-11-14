//! Per-kind TikZ drawing for [`super::tikz`].

use cardinal_core::layout::{self, HEADER_H, ROW_H};

use super::*;

/// Emits the TikZ commands for one non-line, non-cardinality element, laid out from its drawn bounds.
pub(super) fn element(out: &mut Out, e: &Element) {
    let b = layout::drawn_bounds(e);
    match &e.kind {
        ElementKind::Entity => {
            out.rect("diagshape", b);
            out.text(
                &format!("diaglabel{}", font_style(e, true)),
                b.center(),
                Some(b.w - 8.0),
                &e.text,
            );
        }
        ElementKind::AssociativeEntity => {
            out.rect("diagshape", b);
            let inner = b.inflate(-6.0);
            out.poly("diagline", &inner.diamond(), true);
            let rel = e
                .extra
                .get(cardinal_core::extra::RELATIONSHIP)
                .cloned()
                .unwrap_or_default();
            let name = if rel.trim().is_empty() {
                e.text.clone()
            } else {
                rel
            };
            out.text(
                &format!("diaglabel{}", font_style(e, false)),
                inner.center(),
                Some(inner.w * 0.6),
                &name,
            );
            if name != e.text {
                out.text(
                    &format!("anchor=south west{}", font_style(e, true)),
                    Point::new(b.x + 2.0, b.y - 2.0),
                    None,
                    &e.text,
                );
            }
        }
        ElementKind::Relationship => {
            out.poly("diagshape", &b.diamond(), true);
            out.text(
                &format!("diaglabel{}", font_style(e, false)),
                b.center(),
                Some(b.w * 0.7),
                &e.text,
            );
        }
        ElementKind::Attribute(a) => {
            let c = layout::attribute_circle(e);
            let fill = if a.identifier { "black" } else { "white" };
            let dash = if a.optional { ", dashed" } else { "" };
            out.line(&format!(
                "\\draw[line width=0.6pt, fill={fill}{dash}] {} circle[radius={}];",
                p(c.center()),
                out.pt(c.w / 2.0)
            ));
            let mut name = e.text.clone();
            if a.multivalued {
                name.push_str(&format!(" ({}, {})", a.card_min.trim(), a.card_max.trim()));
            }
            let f = font_style(e, false);
            if a.direction != 0 {
                out.text(
                    &format!("anchor=east{f}"),
                    Point::new(c.x - 3.0, c.center().y),
                    None,
                    &name,
                );
            } else {
                out.text(
                    &format!("anchor=west{f}"),
                    Point::new(c.right() + 3.0, c.center().y),
                    None,
                    &name,
                );
            }
        }
        ElementKind::Specialization(s) | ElementKind::Union(s) => {
            let tri = layout::triangle(b, s.direction);
            out.poly("diagshape", &tri, true);
            let mark = match e.kind {
                ElementKind::Union(_) => "u",
                _ if s.total => "t",
                _ => "p",
            };
            let c = Point::new(
                (tri[0].x + tri[1].x + tri[2].x) / 3.0,
                (tri[0].y + tri[1].y + tri[2].y) / 3.0,
            );
            out.text("font=\\sffamily\\scriptsize\\bfseries", c, None, mark);
            if !e.text.trim().is_empty() {
                out.text(
                    "anchor=west",
                    Point::new(b.right() + 4.0, b.center().y),
                    None,
                    &e.text,
                );
            }
        }
        ElementKind::Table(t) => {
            out.line(&format!(
                "\\draw[diagshape, rounded corners=2pt] {} rectangle {};",
                p(Point::new(b.x, b.y)),
                p(Point::new(b.right(), b.bottom()))
            ));
            out.line(&format!(
                "\\fill[black!8] {} rectangle {};",
                p(Point::new(b.x + 0.8, b.y + 0.8)),
                p(Point::new(b.right() - 0.8, b.y + HEADER_H))
            ));
            out.poly(
                "diagline",
                &[
                    Point::new(b.x, b.y + HEADER_H),
                    Point::new(b.right(), b.y + HEADER_H),
                ],
                false,
            );
            out.text(
                &format!("diaglabel{}", font_style(e, true)),
                Point::new(b.center().x, b.y + HEADER_H / 2.0),
                Some(b.w - 12.0),
                &e.text,
            );
            let both = t.fields.iter().any(|f| f.primary_key && f.foreign_key);
            for (i, f) in t.fields.iter().enumerate() {
                let y = layout::row_top(b, i) + ROW_H / 2.0;
                if f.separator {
                    out.poly(
                        "diagline, dashed, black!50",
                        &[Point::new(b.x + 8.0, y), Point::new(b.right() - 8.0, y)],
                        false,
                    );
                    continue;
                }
                let keys: Vec<&str> = [(f.primary_key, "PK"), (f.foreign_key, "FK")]
                    .into_iter()
                    .filter_map(|(on, name)| on.then_some(name))
                    .collect();
                let tag = match keys.as_slice() {
                    [] if f.unique => "UQ".to_string(),
                    _ => keys.join(" "),
                };
                out.text(
                    "anchor=west, font=\\ttfamily\\scriptsize\\bfseries",
                    Point::new(b.x + 8.0, y),
                    None,
                    &tag,
                );
                let nx = b.x + 8.0 + if both { 44.0 } else { 26.0 };
                let bold = if f.primary_key {
                    ", font=\\sffamily\\footnotesize\\bfseries"
                } else {
                    ""
                };
                out.text(
                    &format!("anchor=west{bold}"),
                    Point::new(nx, y),
                    None,
                    &f.name,
                );
                out.text(
                    "anchor=east, font=\\ttfamily\\scriptsize, text=black!60",
                    Point::new(b.right() - 8.0, y),
                    None,
                    f.data_type.trim(),
                );
            }
        }
        ElementKind::Text => {
            use cardinal_core::extra::TextBox;
            let text_box = TextBox::of(&e.extra).unwrap_or(TextBox::Rectangle);
            if text_box != TextBox::None {
                out.line(&format!(
                    "\\draw[black!40, fill=black!4, rounded corners={}] {} rectangle {};",
                    if text_box == TextBox::Rounded {
                        "6pt"
                    } else {
                        "1pt"
                    },
                    p(Point::new(b.x, b.y)),
                    p(Point::new(b.right(), b.bottom()))
                ));
            }
            let mut body = String::new();
            if let Some(t) = e
                .extra
                .get(cardinal_core::extra::TITLE)
                .filter(|s| !s.trim().is_empty())
            {
                body.push_str(&format!("\\textbf{{{}}}\\\\", latex_escape(t)));
            }
            body.push_str(
                &e.text
                    .lines()
                    .map(latex_escape)
                    .collect::<Vec<_>>()
                    .join("\\\\"),
            );
            if !body.is_empty() {
                out.line(&format!(
                    "\\node[anchor=north west, align=left, text width={}] at {} {{{}}};",
                    out.pt(b.w - 16.0),
                    p(Point::new(b.x + 6.0, b.y + 5.0)),
                    body
                ));
            }
        }
        ElementKind::Legend { items } => {
            out.line(&format!(
                "\\draw[black!40, fill=white, rounded corners=2pt] {} rectangle {};",
                p(Point::new(b.x, b.y)),
                p(Point::new(b.right(), b.bottom()))
            ));
            let mut y = b.y + 6.0;
            if !e.text.trim().is_empty() {
                out.text(
                    "anchor=north west, font=\\sffamily\\footnotesize\\bfseries",
                    Point::new(b.x + 8.0, y),
                    None,
                    &e.text,
                );
                y += 18.0;
            }
            for it in items {
                if let Some(c) = it.color {
                    out.line(&format!(
                        "\\definecolor{{fillcolor}}{{RGB}}{{{},{},{}}}\\draw[fill=fillcolor] {} rectangle {};",
                        c.0,
                        c.1,
                        c.2,
                        p(Point::new(b.x + 8.0, y + 3.0)),
                        p(Point::new(b.x + 18.0, y + 13.0))
                    ));
                }
                out.text(
                    "anchor=west",
                    Point::new(b.x + 24.0, y + 8.0),
                    None,
                    &it.text,
                );
                y += 18.0;
            }
        }
        ElementKind::Shape { .. } => {
            match layout::outline(e) {
                layout::Outline::Ellipse(r) => out.line(&format!(
                    "\\draw[diagshape] {} ellipse[x radius={}, y radius={}];",
                    p(r.center()),
                    out.pt(r.w / 2.0),
                    out.pt(r.h / 2.0)
                )),
                layout::Outline::Diamond(r) => out.poly("diagshape", &r.diamond(), true),
                layout::Outline::Triangle(t) => out.poly("diagshape", &t, true),
                layout::Outline::Rect(r) => out.rect("diagshape", r),
            }
            out.text(
                "diaglabel",
                b.center(),
                Some(b.w - 8.0),
                e.text.lines().next().unwrap_or(""),
            );
        }
        ElementKind::Line(_) | ElementKind::Cardinality(_) | ElementKind::Group => {}
    }
}
