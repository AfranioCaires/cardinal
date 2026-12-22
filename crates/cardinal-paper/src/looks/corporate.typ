// Corporativo: a swappable logo, the document control block and the status in the corner.

#let cap(word) = if word == "" { "" } else { upper(word.first()) + word.slice(word.first().len()) }

#let logo-box(height) = if doc-logo != none {
  doc-logo
} else {
  box(
    stroke: (paint: faint, thickness: hairline, dash: "dashed"),
    inset: (x: 8pt, y: 5pt),
    text(font: mono-font, size: small-size, fill: muted, upper(doc-labels.logo) + "  ·  40 × 12 mm"),
  )
}

#let status-tag = text(font: mono-font, size: small-size, weight: "semibold", fill: accent, upper(edit("status", doc-status)))

#set page(
  header: context {
    if show-header and counter(page).get().first() > 1 {
      grid(
        columns: (auto, 1fr),
        align: (left + horizon, right + horizon),
        logo-box(14pt),
        text(font: mono-font, size: small-size, fill: muted, (doc-code, doc-title).filter(t => t != "").join("  ·  ")),
      )
      v(-2pt)
      line(length: 100%, stroke: hairline + rule)
    }
  },
  footer: context {
    if show-footer and counter(page).get().first() > 1 {
      set text(font: body-font, size: small-size, fill: muted)
      line(length: 100%, stroke: hairline + rule)
      v(-4pt)
      grid(
        columns: (1fr, auto),
        doc-project,
        [#doc-labels.page #counter(page).get().first() #doc-labels.of #counter(page).final().first()],
      )
    }
  },
)
#set table(stroke: hairline + rule, fill: (x, y) => if y == 0 { fill })
#show table: set text(size: small-size + 0.5pt)
#show table.cell.where(y: 0): set text(font: heading-font, weight: "semibold", size: small-size, fill: ink)
#show heading.where(level: 1): it => block(above: 18pt, below: 8pt, {
  if it.numbering != none {
    text(font: heading-font, weight: "semibold", size: h1-size, context counter(heading).display() + ".")
    h(6pt)
  }
  text(font: heading-font, weight: "semibold", size: h1-size, it.body)
})
#show heading.where(level: 2): it => block(above: 14pt, below: 6pt, text(size: h2-size, it.body))

#let cover(dark) = page(fill: paper, header: none, footer: none, {
  grid(
    columns: (1fr, auto),
    align: (left + horizon, right + top),
    logo-box(28pt),
    status-tag,
  )
  v(1fr)
  text(font: body-font, size: small-size + 1pt, fill: accent, doc-kind)
  v(6pt)
  text(font: display-font, weight: "semibold", size: title-size, edit("title", doc-title))
  v(8pt)
  text(font: mono-font, size: small-size, fill: muted, upper(doc-tags.zip(doc-tag-keys).filter(((value, key)) => key != none and key != "status").map(((value, key)) => edit(key, value)).join("  ·  ")))
  v(1fr)
  text(font: heading-font, weight: "semibold", size: body-size, doc-labels.control)
  v(4pt)
  set text(size: small-size)
  table(
    columns: (auto, 1fr, auto, 1fr),
    inset: (x: 6pt, y: 5pt),
    stroke: hairline + rule,
    fill: (x, y) => if calc.even(x) { fill },
    text(fill: muted, cap(doc-labels.code)), slot("code", doc-code, "+"),
    text(fill: muted, cap(doc-labels.version)), slot("version", doc-version, "+"),
    text(fill: muted, cap(doc-labels.date)), edit("date", doc-date),
    text(fill: muted, cap(doc-labels.state)), edit("status", doc-status),
    text(fill: muted, cap(doc-labels.author)), table.cell(colspan: 3, doc-project),
  )
  v(24pt)
})
