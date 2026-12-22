// Dither: a 1-bit figure on the cover and dotted strips over the headings.

#let strip(height: 3pt) = image("/dither/strip.png", width: 100%, height: height, fit: "stretch", scaling: "pixelated")

#set page(
  header: context {
    if show-header and counter(page).get().first() > 1 {
      set text(font: mono-font, size: small-size, fill: muted)
      grid(columns: (1fr, auto), doc-title, text(fill: accent, doc-code))
    }
  },
  footer: context {
    if show-footer and counter(page).get().first() > 1 {
      set text(font: mono-font, size: small-size, fill: muted)
      grid(columns: (1fr, auto), doc-author, [#pad2(counter(page).get().first()) / #pad2(counter(page).final().first())])
    }
  },
)
#set table(stroke: (x, y) => (bottom: hairline + rule))
#show table: set text(size: small-size + 0.5pt)
#show table.cell.where(y: 0): set text(font: mono-font, size: small-size, fill: faint)
#show heading.where(level: 1): it => {
  v(14pt, weak: true)
  strip()
  v(6pt)
  block(below: 10pt, text(font: heading-font, weight: "semibold", size: h1-size, it.body))
}
#show heading.where(level: 2): it => block(above: 16pt, below: 8pt, text(size: h2-size, it.body))

#let cover(dark) = page(fill: paper, header: none, footer: none, {
  set text(fill: ink)
  grid(
    columns: (1fr, auto),
    text(font: mono-font, size: small-size, fill: muted, doc-project),
    text(font: mono-font, size: small-size, fill: accent, if doc-code == "" {
      ghost("code", upper(doc-labels.code))
      ghost("code", "  ·  ", value: false)
    } + upper(edit-tags.slice(0, calc.min(2, edit-tags.len())).join("  ·  "))),
  )
  v(1fr)
  image("/dither/figure.png", width: 100%, scaling: "pixelated")
  v(14pt)
  text(font: mono-font, size: small-size, fill: accent, upper(edit-join(((none, doc-kind), ("date", doc-date), ("status", doc-status)), "  ·  ")))
  v(8pt)
  text(font: display-font, weight: "semibold", size: title-size, tracking: -0.02em, edit("title", doc-title))
  v(1fr)
  strip(height: 4pt)
  v(8pt)
  text(font: mono-font, size: small-size, fill: muted, doc-author)
})
