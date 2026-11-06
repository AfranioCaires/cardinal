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

/// Options for [`tikz_with`].
#[derive(Clone, Debug)]
pub struct TikzOptions {
    /// TeX points per diagram unit. The default `0.75` makes one diagram unit equal one CSS pixel. Clamped to `0.01..=100` when emitted.
    pub unit_pt: f32,
}

impl Default for TikzOptions {
    fn default() -> Self {
        Self { unit_pt: 0.75 }
    }
}

/// Exports `d` as a `tikzpicture` with the default [`TikzOptions`].
pub fn tikz(d: &Diagram) -> String {
    tikz_with(d, &TikzOptions::default())
}

/// Wraps [`tikz`] in a compilable `standalone` LaTeX document that loads the packages it needs.
pub fn tikz_standalone(d: &Diagram) -> String {
    format!(
        "\\documentclass[tikz,border=6pt]{{standalone}}\n\\usepackage[T1]{{fontenc}}\n\\usepackage{{lmodern}}\n\\usetikzlibrary{{arrows.meta}}\n\\begin{{document}}\n{}\\end{{document}}\n",
        tikz(d)
    )
}

/// Escapes LaTeX special characters in `s`; line breaks become spaces.
pub fn latex_escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\textbackslash{}"),
            '&' | '%' | '$' | '#' | '_' | '{' | '}' => {
                o.push('\\');
                o.push(c);
            }
            '~' => o.push_str("\\textasciitilde{}"),
            '^' => o.push_str("\\textasciicircum{}"),
            '<' => o.push_str("\\textless{}"),
            '>' => o.push_str("\\textgreater{}"),
            '\n' | '\r' => o.push(' '),
            _ => o.push(c),
        }
    }
    o
}

/// Formats a coordinate rounded to one decimal, without a trailing `.0`.
fn n(v: f32) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r:.1}")
    }
}

/// Formats a point as a TikZ `(x,y)` coordinate.
fn p(pt: Point) -> String {
    format!("({},{})", n(pt.x), n(pt.y))
}

/// Output buffer for the picture body, with the options that scale lengths.
struct Out<'a> {
    s: String,
    o: &'a TikzOptions,
}

impl Out<'_> {
    /// Converts diagram units to a TeX length (`..pt`).
    fn pt(&self, units: f32) -> String {
        format!("{}pt", n(units * self.o.unit_pt))
    }
    fn line(&mut self, l: &str) {
        self.s.push_str("  ");
        self.s.push_str(l);
        self.s.push('\n');
    }
    /// Emits a polyline (or polygon when `closed`) with the given TikZ style.
    fn poly(&mut self, style: &str, pts: &[Point], closed: bool) {
        let mut l = format!("\\draw[{style}] ");
        l.push_str(&pts.iter().map(|x| p(*x)).collect::<Vec<_>>().join(" -- "));
        if closed {
            l.push_str(" -- cycle");
        }
        l.push(';');
        self.line(&l);
    }
    fn rect(&mut self, style: &str, r: Rect) {
        self.line(&format!(
            "\\draw[{style}] {} rectangle {};",
            p(Point::new(r.x, r.y)),
            p(Point::new(r.right(), r.bottom()))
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

/// Corners of the diamond inscribed in `r`, clockwise from the top.
fn diamond(r: Rect) -> [Point; 4] {
    let c = r.center();
    [
        Point::new(c.x, r.y),
        Point::new(r.right(), c.y),
        Point::new(c.x, r.bottom()),
        Point::new(r.x, c.y),
    ]
}

/// Font option for the element's style, with bold and italic from the element or `bold_default` when it sets none. Empty for plain text.
fn font_style(e: &Element, bold_default: bool) -> String {
    let (bold, italic) = e
        .style
        .font
        .as_ref()
        .map(|f| (f.bold, f.italic))
        .unwrap_or((bold_default, false));
    let mut s = String::new();
    if bold {
        s.push_str("\\bfseries");
    }
    if italic {
        s.push_str("\\itshape");
    }
    if s.is_empty() {
        String::new()
    } else {
        format!(", font={{\\sffamily\\footnotesize{s}}}")
    }
}

/// Exports `d` as a `tikzpicture` using `o`.
///
/// Draw order is lines, then shapes, then cardinality labels, so labels sit on top of the lines they annotate.
/// Geometry matches the canvas because it comes from [`cardinal_core::layout`].
pub fn tikz_with(d: &Diagram, o: &TikzOptions) -> String {
    let mut out = Out {
        s: String::new(),
        o,
    };
    let kind = match d.kind {
        DiagramKind::Conceptual => tr!("interop.tikz_conceptual"),
        DiagramKind::Logical => tr!("interop.tikz_logical"),
        _ => tr!("interop.tikz_other"),
    };
    out.s.push_str(&tr!(
        "interop.generated_tikz",
        kind = kind,
        name = d.name.replace('\n', " ")
    ));
    out.s.push_str(tr!("interop.tikz_requires"));
    out.s.push_str(&format!(
        "\\begin{{tikzpicture}}[x={u}pt, y=-{u}pt, line join=round,\n  every node/.style={{font=\\sffamily\\footnotesize, inner sep=1pt}},\n  diagshape/.style={{draw, line width=0.8pt, fill=white}},\n  diagline/.style={{draw, line width=0.6pt}},\n  diaglabel/.style={{align=center}},\n  diagcard/.style={{fill=white, inner sep=0.5pt, font=\\sffamily\\scriptsize}}]\n",
        u = format!("{}", (o.unit_pt.clamp(0.01, 100.0) * 1000.0).round() / 1000.0)
    ));
    for e in d.elements.iter().filter(|e| e.line().is_some()) {
        line(&mut out, d, e);
    }
    for e in d
        .elements
        .iter()
        .filter(|e| !e.kind.is_line() && !matches!(e.kind, ElementKind::Cardinality(_)))
    {
        element(&mut out, d, e);
    }
    for e in d
        .elements
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Cardinality(_)))
    {
        let ElementKind::Cardinality(c) = &e.kind else {
            continue;
        };
        if c.line.and_then(|l| d.get(l)).is_none() {
            continue;
        }
        let r = layout::card_rect(d, e);
        out.text("diagcard", r.center(), None, &layout::card_text(c));
    }
    out.s.push_str("\\end{tikzpicture}\n");
    out.s
}

/// Emits a connector along its routed path, with arrowheads, dash and width from the line style.
fn line(out: &mut Out, d: &Diagram, e: &Element) {
    let Some(l) = e.line() else { return };
    let pts = layout::route(d, e);
    if pts.len() < 2 {
        return;
    }
    let tip = if l.open_arrow {
        "{Straight Barb[length=6pt]}"
    } else {
        "{Stealth[length=6pt]}"
    };
    let (head, tail) = (l.a.arrow, l.b.arrow);
    let arrows = if head || tail {
        format!(
            ", {}-{}",
            if head { tip } else { "" },
            if tail { tip } else { "" }
        )
    } else {
        String::new()
    };
    let w = if (l.width - 1.0).abs() > 0.01 {
        format!(", line width={}", out.pt(l.width * 0.8))
    } else {
        String::new()
    };
    let style = format!(
        "diagline{}{arrows}{w}",
        if l.dashed { ", dashed" } else { "" }
    );
    out.poly(&style, &pts, false);
}
