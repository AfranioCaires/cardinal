
// Shared document style. Expects the aesthetic's bindings (fonts, sizes, colours) and the document's
// (doc-title, doc-kind, doc-author, doc-tags, doc-numbered, doc-logo) to be bound before it.

#let pad2(n) = if n < 10 { "0" + str(n) } else { str(n) }

#let tag(label, stroke-color) = box(
  stroke: hairline + stroke-color,
  inset: (x: 6pt, y: 3.5pt),
  text(font: mono-font, size: small-size, tracking: 0.04em, upper(label)),
)

#let running-header = context {
  if show-header and counter(page).get().first() > 1 {
    set text(font: mono-font, size: small-size, fill: muted)
    grid(
      columns: (1fr, auto),
      upper(doc-title), upper(doc-kind),
    )
    v(-4pt)
    line(length: 100%, stroke: hairline + rule)
  }
}

#let running-footer = context {
  if show-footer and counter(page).get().first() > 1 {
    set text(font: mono-font, size: small-size, fill: muted)
    line(length: 100%, stroke: hairline + rule)
    v(-4pt)
    grid(
      columns: (1fr, auto),
      upper(doc-author),
      [#pad2(counter(page).get().first()) / #pad2(counter(page).final().first())],
    )
  }
}

#set document(title: doc-title)
#set page(
  paper: paper-size,
  margin: margins,
  fill: paper,
  header: running-header,
  footer: running-footer,
)
#set text(font: body-font, size: body-size, fill: ink, lang: "pt", region: "BR")
#set par(leading: leading, spacing: 1.3em)
#set heading(numbering: if doc-numbered { "1.1" } else { none })
#set list(marker: ([—], [·]), indent: 2pt, body-indent: 8pt)
#set enum(numbering: "1.", indent: 2pt, body-indent: 8pt)
#set table(stroke: hairline + rule, inset: (x: 6pt, y: 5pt))
#show table.cell.where(y: 0): set text(font: mono-font, size: small-size, fill: muted)
#show raw: set text(font: mono-font, size: small-size + 1pt)
#show raw.where(block: true): it => block(width: 100%, fill: fill, inset: 10pt, it)
#show figure.caption: set text(font: mono-font, size: small-size, fill: muted)
#show quote.where(block: true): it => block(inset: (x: 18pt, y: 4pt), text(size: h3-size, fill: muted, it.body))
#show heading: set text(font: heading-font, weight: "semibold", fill: ink)

#show heading.where(level: 1): it => {
  v(18pt, weak: true)
  block(width: 100%, stroke: (top: hairline + rule), inset: (top: 10pt), below: 16pt, {
    if it.numbering != none {
      text(font: display-font, weight: "light", size: number-size, fill: faint, context pad2(counter(heading).get().first()))
      linebreak()
    }
    text(size: h1-size, it.body)
  })
}

#show heading.where(level: 2): it => block(above: 20pt, below: 10pt, {
  if it.numbering != none {
    text(font: mono-font, weight: "regular", size: small-size + 1pt, fill: muted, context counter(heading).display())
    h(8pt)
  }
  text(size: h2-size, it.body)
})

#show heading.where(level: 3): set text(size: h3-size)
#show outline.entry: set text(font: body-font)

#let divider() = block(above: 14pt, below: 14pt, line(length: 100%, stroke: hairline + rule))

#let placeholder(label) = block(
  width: 100%,
  height: 72pt,
  stroke: (paint: rule, thickness: hairline, dash: "dashed"),
  align(center + horizon, text(font: mono-font, size: small-size, fill: muted, upper(label))),
)

#let cover(dark) = {
  let ground = if dark { dark-paper } else { paper }
  let color = if dark { dark-ink } else { ink }
  let guide = if dark { dark-rule } else { rule }
  page(fill: ground, header: none, footer: none, {
    set text(fill: color)
    if doc-logo != none {
      place(top + left, doc-logo)
    }
    if show-tags {
      place(top + right, stack(dir: ttb, spacing: 5pt, ..doc-tags.map(t => align(right, tag(t, guide)))))
    }
    v(1fr)
    for _ in range(guides) {
      line(length: 100%, stroke: hairline + guide)
      v(title-size * 0.35)
    }
    line(length: 100%, stroke: hairline + guide)
    block(inset: (y: title-size * 0.18), text(font: display-font, weight: "semibold", size: title-size, tracking: -0.02em, doc-title))
    line(length: 100%, stroke: hairline + guide)
    for _ in range(guides) {
      v(title-size * 0.35)
      line(length: 100%, stroke: hairline + guide)
    }
    v(18pt)
    text(font: mono-font, size: small-size, fill: if dark { dark-ink } else { muted }, upper(doc-kind))
    v(2fr)
  })
}
