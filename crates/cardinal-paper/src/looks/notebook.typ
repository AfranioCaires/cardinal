// Caderno técnico: a dotted grid, a margin column for entry data and square check boxes.

#let dots = tiling(size: (5mm, 5mm), place(center + horizon, circle(radius: 0.5pt, fill: faint)))

#set page(
  margin: (top: margins.top, bottom: margins.bottom, left: margins.left + 20mm, right: margins.right),
  background: place(top + left, rect(width: 100%, height: 100%, fill: dots, stroke: none)),
  header: context {
    if show-header and counter(page).get().first() > 1 {
      set text(font: mono-font, size: small-size, fill: muted)
      grid(columns: (1fr, auto), doc-title, [p. #counter(page).get().first()])
    }
  },
  footer: context {
    if show-footer {
      set text(font: mono-font, size: small-size, fill: muted)
      grid(columns: (1fr, auto), doc-author, doc-date)
    }
  },
)
#set list(marker: (box(width: 6pt, height: 6pt, stroke: hairline + ink),), indent: 2pt, body-indent: 8pt)
#set table(stroke: none, inset: (x: 4pt, y: 5pt))
#show table.cell.where(y: 0): set text(font: mono-font, size: small-size, fill: faint)
#show table.cell.where(x: 0): set text(font: mono-font, size: small-size, fill: muted)
#show heading.where(level: 1): it => block(above: 18pt, below: 8pt, {
  if it.numbering != none {
    place(dx: -(margins.left + 12mm), text(font: mono-font, size: small-size, fill: muted, context pad2(counter(heading).get().first())))
  }
  text(font: heading-font, weight: "semibold", size: h1-size, it.body)
})
#show quote.where(block: true): it => block(
  width: 100%,
  fill: paper,
  stroke: hairline + rule,
  inset: 10pt,
  text(size: body-size, fill: ink, it.body),
)
#let callout = callout.with(stroke: hairline + rule)
#show raw.where(block: true): it => block(width: 100%, fill: paper, stroke: hairline + rule, inset: 10pt, it)

#let cover(dark) = page(fill: paper, header: none, footer: none, {
  let note(label, key, value) = {
    let empty = value == ""
    set text(font: mono-font, size: small-size)
    text(fill: faint, if empty { ghost(key, upper(label), value: false) } else { upper(label) })
    linebreak()
    text(fill: muted, slot(key, value, "+"))
    v(10pt)
  }
  place(dx: -(margins.left + 12mm), top + left, {
    text(font: mono-font, size: small-size, fill: faint, upper(doc-labels.code))
    linebreak()
    text(font: display-font, weight: "semibold", size: h1-size, edit("highlight", doc-highlight))
    v(10pt)
    note(doc-labels.date, "date", doc-date)
    note(doc-labels.state, "status", doc-status)
    note(doc-labels.version, "version", doc-version)
  })
  set text(font: mono-font, size: small-size, fill: muted)
  grid(columns: (1fr, auto), doc-kind + " · " + doc-project, slot("code", doc-code, doc-labels.code))
  v(8pt)
  v(1fr)
  text(font: display-font, weight: "semibold", size: title-size, tracking: -0.02em, fill: ink, edit("title", doc-title))
  v(2fr)
})
