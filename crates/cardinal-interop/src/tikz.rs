//! TikZ (LaTeX) export.
//!
//! [`tikz`] draws every element as TikZ commands; `element` holds the per-kind drawing
//! (entities, relationships, tables, legends...). Shapes and routes reuse `cardinal_core::layout`, so
//! the figure matches what the canvas shows.

// Coordinates are diagram units with `y` pointing down (the picture sets `y=-unit`), so the geometry comes straight from `cardinal_core::layout`.

use cardinal_core::layout;
use cardinal_core::*;
use cardinal_i18n::tr;

mod element;
#[cfg(test)]
mod tests;

use element::element;

/// TeX points per diagram unit: one diagram unit is one CSS pixel.
const UNIT_PT: f32 = 0.75;

/// Wraps [`tikz`] in a compilable `standalone` LaTeX document that loads the packages it needs.
pub fn tikz_standalone(diagram: &Diagram) -> String {
    format!(
        "\\documentclass[tikz,border=6pt]{{standalone}}\n\\usepackage[T1]{{fontenc}}\n\\usepackage{{lmodern}}\n\\usetikzlibrary{{arrows.meta}}\n\\begin{{document}}\n{}\\end{{document}}\n",
        tikz(diagram)
    )
}

/// Escapes LaTeX special characters in `s`; line breaks become spaces.
fn latex_escape(s: &str) -> String {
    let mut text = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => text.push_str("\\textbackslash{}"),
            '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                text.push('\\');
                text.push(c);
            }
            '~' => text.push_str("\\textasciitilde{}"),
            '^' => text.push_str("\\textasciicircum{}"),
            '<' => text.push_str("\\textless{}"),
            '>' => text.push_str("\\textgreater{}"),
            '\n' | '\r' => text.push(' '),
            _ => text.push(c),
        }
    }
    text
}

/// Formats a coordinate rounded to one decimal, without a trailing `.0`.
fn n(v: f32) -> String {
    cardinal_core::codec::number(v, 1)
}

/// Formats a point as a TikZ `(x,y)` coordinate.
fn p(pt: Point) -> String {
    format!("({},{})", n(pt.x), n(pt.y))
}

/// Output buffer for the picture body.
struct Out {
    text: String,
}

impl Out {
    /// Converts diagram units to a TeX length (`..pt`).
    fn pt(&self, units: f32) -> String {
        format!("{}pt", n(units * UNIT_PT))
    }
    fn line(&mut self, text: &str) {
        self.text.push_str("  ");
        self.text.push_str(text);
        self.text.push('\n');
    }
    /// Emits a polyline (or polygon when `closed`) with the given TikZ style.
    fn poly(&mut self, style: &str, pts: &[Point], closed: bool) {
        let mut text = format!("\\draw[{style}] ");
        text.push_str(&pts.iter().map(|x| p(*x)).collect::<Vec<_>>().join(" -- "));
        if closed {
            text.push_str(" -- cycle");
        }
        text.push(';');
        self.line(&text);
    }
    fn rect(&mut self, style: &str, rect: Rect) {
        self.line(&format!(
            "\\draw[{style}] {} rectangle {};",
            p(Point::new(rect.x, rect.y)),
            p(Point::new(rect.right(), rect.bottom()))
        ));
    }
    /// Emits a node at `at`, centred by `style`. Skipped when the text is blank. `width` sets the wrap width in diagram units.
    fn text(&mut self, style: &str, at: Point, width: Option<f32>, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        let w = width
            .map(|w| format!(", text width={}", self.pt(w.max(4.0))))
            .unwrap_or_default();
        self.line(&format!(
            "\\node[{style}{w}] at {} {{{}}};",
            p(at),
            latex_escape(text)
        ));
    }
}

/// Font option for the element's style, with bold and italic from the element or `bold_default` when it sets none. Empty for plain text.
fn font_style(element: &Element, bold_default: bool) -> String {
    let (bold, italic) = element
        .style
        .font
        .as_ref()
        .map(|f| (f.bold, f.italic))
        .unwrap_or((bold_default, false));
    let mut text = String::new();
    if bold {
        text.push_str("\\bfseries");
    }
    if italic {
        text.push_str("\\itshape");
    }
    if text.is_empty() {
        String::new()
    } else {
        format!(", font={{\\sffamily\\footnotesize{text}}}")
    }
}

/// Exports `d` as a `tikzpicture`.
///
/// Draw order is lines, then shapes, then cardinality labels, so labels sit on top of the lines they annotate.
/// Geometry matches the canvas because it comes from [`cardinal_core::layout`].
pub fn tikz(diagram: &Diagram) -> String {
    let mut out = Out {
        text: String::new(),
    };
    let kind = match diagram.kind {
        DiagramKind::Conceptual => tr!("interop.tikz_conceptual"),
        DiagramKind::Logical => tr!("interop.tikz_logical"),
        _ => tr!("interop.tikz_other"),
    };
    out.text.push_str(&tr!(
        "interop.generated_tikz",
        kind = kind,
        name = diagram.name.replace('\n', " ")
    ));
    out.text.push_str(tr!("interop.tikz_requires"));
    out.text.push_str(&format!(
        "\\begin{{tikzpicture}}[x={u}pt, y=-{u}pt, line join=round,\n  every node/.style={{font=\\sffamily\\footnotesize, inner sep=1pt}},\n  diagshape/.style={{draw, line width=0.8pt, fill=white}},\n  diagline/.style={{draw, line width=0.6pt}},\n  diaglabel/.style={{align=center}},\n  diagcard/.style={{fill=white, inner sep=0.5pt, font=\\sffamily\\scriptsize}}]\n",
        u = cardinal_core::codec::number(UNIT_PT, 3)
    ));
    for e in diagram.elements.iter().filter(|e| e.line().is_some()) {
        line(&mut out, diagram, e);
    }
    for e in diagram
        .elements
        .iter()
        .filter(|e| !e.kind.is_line() && !matches!(e.kind, ElementKind::Cardinality(_)))
    {
        element(&mut out, e);
    }
    for e in diagram
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Cardinality(_)))
    {
        let ElementKind::Cardinality(card_label) = &e.kind else {
            continue;
        };
        if card_label.line.and_then(|l| diagram.get(l)).is_none() {
            continue;
        }
        let rect = layout::card_rect(diagram, e);
        out.text(
            "diagcard",
            rect.center(),
            None,
            &layout::card_text(card_label),
        );
    }
    out.text.push_str("\\end{tikzpicture}\n");
    out.text
}

/// Emits a connector along its routed path, with arrowheads, dash and width from the line style.
fn line(out: &mut Out, diagram: &Diagram, element: &Element) {
    let Some(l) = element.line() else { return };
    let pts = layout::route(diagram, element);
    if pts.len() < 2 {
        return;
    }
    let tip = if l.open_arrow {
        "{Straight Barb[length=6pt]}"
    } else {
        "{Stealth[length=6pt]}"
    };
    let (head, tail) = (l.a.arrow, l.line_end.arrow);
    let arrows = if head || tail {
        format!(
            ", {}-{}",
            if head { tip } else { "" },
            if tail { tip } else { "" }
        )
    } else {
        String::new()
    };
    let text = if (l.width - 1.0).abs() > 0.01 {
        format!(", line width={}", out.pt(l.width * 0.8))
    } else {
        String::new()
    };
    let style = format!(
        "diagline{}{arrows}{text}",
        if l.dashed { ", dashed" } else { "" }
    );
    out.poly(&style, &pts, false);
}
