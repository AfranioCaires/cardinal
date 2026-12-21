// Grade suíça: a big figure on a black field, black section bands and strict rules.

#set page(
  header: none,
  footer: context {
    if show-footer and counter(page).get().first() > 1 {
      set text(font: mono-font, size: small-size, fill: muted)
      grid(columns: (1fr, auto), doc-project, [#pad2(counter(page).get().first()) / #pad2(counter(page).final().first())])
    }
  },
)
#set table(stroke: (x, y) => (bottom: hairline + ink), inset: (x: 4pt, y: 5pt))
#show table: set text(size: small-size + 0.5pt)
#show table.cell.where(y: 0): set text(font: mono-font, size: small-size, fill: muted, weight: "regular")
#show heading.where(level: 1): it => block(
  width: 100%,
  fill: ink,
  inset: (x: 10pt, y: 9pt),
  above: 20pt,
  below: 14pt,
  {
    set text(fill: paper, font: heading-font, weight: "semibold")
    if it.numbering != none {
      text(size: number-size * 0.5, context pad2(counter(heading).get().first() + 1))
      h(10pt)
    }
    text(size: h1-size * 0.5, it.body)
  },
)
#show heading.where(level: 2): it => block(above: 16pt, below: 8pt, text(size: h2-size, it.body))
#show raw.where(block: true): it => block(width: 100%, fill: fill, inset: 10pt, it)

#let cover(dark) = page(fill: paper, margin: (top: 0pt, bottom: margins.bottom, left: 0pt, right: 0pt), header: none, footer: none, {
  let side = margins.left
  block(width: 100%, height: 70%, fill: ink, inset: (x: side, top: margins.top * 0.7, bottom: 20pt), {
    set text(fill: dark-ink)
    grid(
      columns: (1fr, auto),
      text(font: heading-font, weight: "semibold", size: small-size, doc-project),
      text(font: mono-font, weight: "semibold", size: small-size, fill: accent, edit("code", doc-code)),
    )
    v(1fr)
    let (number, ..unit) = doc-highlight.split(" ")
    edit("highlight", {
      text(font: display-font, weight: "semibold", size: title-size * 3, tracking: -0.04em, fill: white, number)
      if unit.len() > 0 {
        h(10pt)
        text(font: display-font, weight: "semibold", size: title-size * 0.5, fill: white, unit.join(" "))
      }
    })
    v(1fr)
    text(font: display-font, weight: "semibold", size: title-size * 0.45, fill: white, edit("title", doc-title))
  })
  block(width: 100%, inset: (x: side, top: 14pt), {
    line(length: 100%, stroke: 1.5pt + ink)
    v(8pt)
    grid(
      columns: (1fr, 1fr, 1fr),
      ..(
        (doc-labels.version, "version", doc-version),
        (doc-labels.date, "date", doc-date),
        (doc-labels.state, "status", doc-status),
      ).map(((label, key, value)) => {
        text(font: display-font, weight: "semibold", size: title-size * 0.4, edit(key, value))
        v(2pt)
        text(font: mono-font, size: small-size, fill: muted, upper(label))
      }),
    )
    v(24pt)
    line(length: 100%, stroke: hairline + ink)
    v(6pt)
    text(font: mono-font, size: small-size, fill: muted, doc-kind)
  })
})
