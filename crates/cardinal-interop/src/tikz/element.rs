//! Per-kind TikZ drawing for [`super::tikz`].

use cardinal_core::layout::{self, HEADER_H, ROW_H};

use super::*;

/// Emits the TikZ commands for one non-line, non-cardinality element, laid out from its drawn bounds.
pub(super) fn element(out: &mut Out, element: &Element) {
    let bounds = layout::drawn_bounds(element);
    match &element.kind {
        ElementKind::Entity => {
            out.rect("diagshape", bounds);
            out.text(
                &format!("diaglabel{}", font_style(element, true)),
                bounds.center(),
                Some(bounds.w - 8.0),
                &element.text,
            );
        }
        ElementKind::AssociativeEntity => {
            out.rect("diagshape", bounds);
            let inner = bounds.inflate(-6.0);
            out.poly("diagline", &inner.diamond(), true);
            let rel = element
                .extra
                .get(cardinal_core::extra::RELATIONSHIP)
                .cloned()
                .unwrap_or_default();
            let name = if rel.trim().is_empty() {
                element.text.clone()
            } else {
                rel
            };
            out.text(
                &format!("diaglabel{}", font_style(element, false)),
                inner.center(),
                Some(inner.w * 0.6),
                &name,
            );
            if name != element.text {
                out.text(
                    &format!("anchor=south west{}", font_style(element, true)),
                    Point::new(bounds.x + 2.0, bounds.y - 2.0),
                    None,
                    &element.text,
                );
            }
        }
        ElementKind::Relationship => {
            out.poly("diagshape", &bounds.diamond(), true);
            out.text(
                &format!("diaglabel{}", font_style(element, false)),
                bounds.center(),
                Some(bounds.w * 0.7),
                &element.text,
            );
        }
        ElementKind::Attribute(attribute) => {
            let rect = layout::attribute_circle(element);
            let fill = if attribute.identifier {
                "black"
            } else {
                "white"
            };
            let dash = if attribute.optional { ", dashed" } else { "" };
            out.line(&format!(
                "\\draw[line width=0.6pt, fill={fill}{dash}] {} circle[radius={}];",
                p(rect.center()),
                out.pt(rect.w / 2.0)
            ));
            let mut name = element.text.clone();
            if attribute.multivalued {
                name.push_str(&format!(
                    " ({}, {})",
                    attribute.card_min.trim(),
                    attribute.card_max.trim()
                ));
            }
            let font = font_style(element, false);
            if attribute.direction != 0 {
                out.text(
                    &format!("anchor=east{font}"),
                    Point::new(rect.x - 3.0, rect.center().y),
                    None,
                    &name,
                );
            } else {
                out.text(
                    &format!("anchor=west{font}"),
                    Point::new(rect.right() + 3.0, rect.center().y),
                    None,
                    &name,
                );
            }
        }
        ElementKind::Specialization(specialization) | ElementKind::Union(specialization) => {
            let tri = layout::triangle(bounds, specialization.direction);
            out.poly("diagshape", &tri, true);
            let mark = match element.kind {
                ElementKind::Union(_) => "u",
                _ if specialization.total => "t",
                _ => "p",
            };
            let point = Point::new(
                (tri[0].x + tri[1].x + tri[2].x) / 3.0,
                (tri[0].y + tri[1].y + tri[2].y) / 3.0,
            );
            out.text("font=\\sffamily\\scriptsize\\bfseries", point, None, mark);
            if !element.text.trim().is_empty() {
                out.text(
                    "anchor=west",
                    Point::new(bounds.right() + 4.0, bounds.center().y),
                    None,
                    &element.text,
                );
            }
        }
        ElementKind::Table(table) => {
            out.line(&format!(
                "\\draw[diagshape, rounded corners=2pt] {} rectangle {};",
                p(Point::new(bounds.x, bounds.y)),
                p(Point::new(bounds.right(), bounds.bottom()))
            ));
            out.line(&format!(
                "\\fill[black!8] {} rectangle {};",
                p(Point::new(bounds.x + 0.8, bounds.y + 0.8)),
                p(Point::new(bounds.right() - 0.8, bounds.y + HEADER_H))
            ));
            out.poly(
                "diagline",
                &[
                    Point::new(bounds.x, bounds.y + HEADER_H),
                    Point::new(bounds.right(), bounds.y + HEADER_H),
                ],
                false,
            );
            out.text(
                &format!("diaglabel{}", font_style(element, true)),
                Point::new(bounds.center().x, bounds.y + HEADER_H / 2.0),
                Some(bounds.w - 12.0),
                &element.text,
            );
            let both = table.fields.iter().any(|f| f.primary_key && f.foreign_key);
            for (i, field) in table.fields.iter().enumerate() {
                let y = layout::row_top(bounds, i) + ROW_H / 2.0;
                if field.separator {
                    out.poly(
                        "diagline, dashed, black!50",
                        &[
                            Point::new(bounds.x + 8.0, y),
                            Point::new(bounds.right() - 8.0, y),
                        ],
                        false,
                    );
                    continue;
                }
                let keys: Vec<&str> = [(field.primary_key, "PK"), (field.foreign_key, "FK")]
                    .into_iter()
                    .filter_map(|(on, name)| on.then_some(name))
                    .collect();
                let tag = match keys.as_slice() {
                    [] if field.unique => "UQ".to_string(),
                    _ => keys.join(" "),
                };
                out.text(
                    "anchor=west, font=\\ttfamily\\scriptsize\\bfseries",
                    Point::new(bounds.x + 8.0, y),
                    None,
                    &tag,
                );
                let nx = bounds.x + 8.0 + if both { 44.0 } else { 26.0 };
                let bold = if field.primary_key {
                    ", font=\\sffamily\\footnotesize\\bfseries"
                } else {
                    ""
                };
                out.text(
                    &format!("anchor=west{bold}"),
                    Point::new(nx, y),
                    None,
                    &field.name,
                );
                out.text(
                    "anchor=east, font=\\ttfamily\\scriptsize, text=black!60",
                    Point::new(bounds.right() - 8.0, y),
                    None,
                    field.data_type.trim(),
                );
            }
        }
        ElementKind::Text => {
            use cardinal_core::extra::TextBox;
            let text_box = TextBox::of(&element.extra).unwrap_or(TextBox::Rectangle);
            if text_box != TextBox::None {
                out.line(&format!(
                    "\\draw[black!40, fill=black!4, rounded corners={}] {} rectangle {};",
                    if text_box == TextBox::Rounded {
                        "6pt"
                    } else {
                        "1pt"
                    },
                    p(Point::new(bounds.x, bounds.y)),
                    p(Point::new(bounds.right(), bounds.bottom()))
                ));
            }
            let mut body = String::new();
            if let Some(title) = element
                .extra
                .get(cardinal_core::extra::TITLE)
                .filter(|s| !s.trim().is_empty())
            {
                body.push_str(&format!("\\textbf{{{}}}\\\\", latex_escape(title)));
            }
            body.push_str(
                &element
                    .text
                    .lines()
                    .map(latex_escape)
                    .collect::<Vec<_>>()
                    .join("\\\\"),
            );
            if !body.is_empty() {
                out.line(&format!(
                    "\\node[anchor=north west, align=left, text width={}] at {} {{{}}};",
                    out.pt(bounds.w - 16.0),
                    p(Point::new(bounds.x + 6.0, bounds.y + 5.0)),
                    body
                ));
            }
        }
        ElementKind::Legend { items } => {
            out.line(&format!(
                "\\draw[black!40, fill=white, rounded corners=2pt] {} rectangle {};",
                p(Point::new(bounds.x, bounds.y)),
                p(Point::new(bounds.right(), bounds.bottom()))
            ));
            let mut y = bounds.y + 6.0;
            if !element.text.trim().is_empty() {
                out.text(
                    "anchor=north west, font=\\sffamily\\footnotesize\\bfseries",
                    Point::new(bounds.x + 8.0, y),
                    None,
                    &element.text,
                );
                y += 18.0;
            }
            for item in items {
                if let Some(color) = item.color {
                    out.line(&format!(
                        "\\definecolor{{fillcolor}}{{RGB}}{{{},{},{}}}\\draw[fill=fillcolor] {} rectangle {};",
                        color.0,
                        color.1,
                        color.2,
                        p(Point::new(bounds.x + 8.0, y + 3.0)),
                        p(Point::new(bounds.x + 18.0, y + 13.0))
                    ));
                }
                out.text(
                    "anchor=west",
                    Point::new(bounds.x + 24.0, y + 8.0),
                    None,
                    &item.text,
                );
                y += 18.0;
            }
        }
        ElementKind::Shape { .. } => {
            match layout::outline(element) {
                layout::Outline::Ellipse(rect) => out.line(&format!(
                    "\\draw[diagshape] {} ellipse[x radius={}, y radius={}];",
                    p(rect.center()),
                    out.pt(rect.w / 2.0),
                    out.pt(rect.h / 2.0)
                )),
                layout::Outline::Diamond(rect) => out.poly("diagshape", &rect.diamond(), true),
                layout::Outline::Triangle(points) => out.poly("diagshape", &points, true),
                layout::Outline::Rect(rect) => out.rect("diagshape", rect),
            }
            out.text(
                "diaglabel",
                bounds.center(),
                Some(bounds.w - 8.0),
                element.text.lines().next().unwrap_or(""),
            );
        }
        ElementKind::Line(_) | ElementKind::Cardinality(_) | ElementKind::Group => {}
    }
}
