// Memorando: a letterhead on every page and, in place of a cover, the From and To lines.

#set page(
  header: context {
    set text(font: heading-font, size: small-size)
    grid(
      columns: (1fr, auto),
      text(weight: "semibold", size: body-size, doc-project),
      text(font: mono-font, fill: muted, if counter(page).get().first() == 1 { slot("code", doc-code, doc-labels.code) } else { doc-code }),
    )
    v(-4pt)
    line(length: 100%, stroke: hairline + ink)
  },
  footer: context {
    set text(font: mono-font, size: small-size, fill: muted)
    align(right, [#counter(page).get().first()/#counter(page).final().first()])
  },
)
#set par(justify: true, leading: 0.68em, spacing: 1.1em)
#set table(stroke: (x, y) => (bottom: hairline + rule), inset: (x: 5pt, y: 5pt))
#show table.cell.where(y: 0): set text(font: mono-font, size: small-size, fill: muted)
#show table: set text(font: mono-font, size: small-size + 0.5pt)
#show heading: set text(font: heading-font, weight: "semibold", fill: ink)
#show heading.where(level: 1): it => block(above: 16pt, below: 8pt, text(size: h1-size, it.body))
#show heading.where(level: 2): it => block(above: 12pt, below: 6pt, text(size: h2-size, it.body))

#let cover(dark) = {
  v(6pt)
  text(font: display-font, weight: "semibold", size: title-size, if doc-kind != "" { doc-kind } else { edit("title", doc-title) })
  v(10pt)
  let row(label, body) = (text(font: mono-font, size: small-size, fill: muted, label), body)
  grid(
    columns: (auto, 1fr),
    column-gutter: 14pt,
    row-gutter: 6pt,
    align: horizon,
    ..row(doc-labels.from, doc-project),
    ..row(doc-labels.to, box(width: 70%, height: 1em, stroke: (bottom: hairline + rule))),
    ..row(doc-labels.date, edit("date", doc-date)),
    ..row(doc-labels.subject, text(weight: "semibold", edit("title", doc-title))),
  )
  v(4pt)
  line(length: 100%, stroke: hairline + rule)
  v(10pt)
}
