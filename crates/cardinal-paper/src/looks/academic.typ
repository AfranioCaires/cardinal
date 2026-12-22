// Académico: serif body in two columns, a centred title with an abstract, three-line tables, Inter for labels and data.

#set page(
  columns: 2,
  header: context {
    if show-header and counter(page).get().first() > 1 {
      set text(font: body-font, size: small-size, style: "italic", fill: muted)
      grid(columns: (1fr, auto), doc-title, doc-date)
      v(-4pt)
      line(length: 100%, stroke: hairline + rule)
    }
  },
  footer: context {
    if show-footer {
      set text(font: mono-font, size: small-size, fill: muted)
      align(center, str(counter(page).get().first()))
    }
  },
)
#set page(columns: 2)
#set par(justify: true, leading: 0.62em, spacing: 0.9em)
#set text(hyphenate: true)
#set table(stroke: none, inset: (x: 4pt, y: 3.5pt))
#set table.hline(stroke: hairline + ink)
#show table: it => {
  set text(font: mono-font, size: small-size)
  set par(justify: false)
  block(breakable: false, width: 100%, {
    line(length: 100%, stroke: 1pt + ink)
    it
    line(length: 100%, stroke: 1pt + ink)
  })
}
#show table.cell.where(y: 0): it => {
  set text(font: mono-font, size: small-size, weight: "semibold", fill: ink)
  it
}
#show heading: set text(font: heading-font, weight: "semibold", fill: ink)
#show heading.where(level: 1): it => block(above: 14pt, below: 6pt, {
  if it.numbering != none {
    text(size: h1-size, context counter(heading).display())
    h(6pt)
  }
  text(size: h1-size, it.body)
})
#show heading.where(level: 2): it => block(above: 10pt, below: 4pt, {
  if it.numbering != none {
    text(size: h2-size, context counter(heading).display())
    h(6pt)
  }
  text(size: h2-size, style: "italic", it.body)
})
#show figure.caption: set text(font: mono-font, size: small-size, fill: ink)
#show quote.where(block: true): it => block(inset: (x: 12pt), text(style: "italic", it.body))

#let abstract(body) = block(width: 100%, inset: (x: 14pt), {
  text(font: body-font, size: small-size + 1pt, {
    text(weight: "semibold", doc-labels.summary + ". ")
    body
  })
  v(4pt)
})

#let cover(dark) = {
  place(top, float: true, scope: "parent", clearance: 14pt, {
    align(center, {
      text(font: display-font, weight: "semibold", size: title-size, edit("title", doc-title))
      v(8pt)
      text(font: body-font, size: body-size + 1pt, style: "italic", doc-project)
      v(2pt)
      text(font: mono-font, size: small-size, fill: muted, edit-join(((none, doc-kind), ("code", doc-code), ("date", doc-date)), "  ·  ") + if doc-code == "" {
        // No width, so the line stays centred on what it prints.
        box(width: 0pt, height: 0.7em, place(left + bottom, box(width: 200pt, {
          set align(left)
          ghost("code", "  ·  ", value: false)
          ghost("code", doc-labels.code)
        })))
      })
    })
    v(10pt)
    line(length: 100%, stroke: hairline + ink)
  })
}
