
// Shared document style. Expects the aesthetic's bindings (fonts, sizes, colours) and the document's
// (doc-title, doc-kind, doc-author, doc-tags with doc-tag-keys, doc-numbered, doc-logo) to be bound before it.

// A cover text the editor lets the reader change in place, `key` naming which: a marker at its top left corner, with
// the size of its type, and one at its bottom right corner, read back by `Pages::cover_fields`. A `none` key or an
// empty text marks nothing.
#let edit(key, body) = if key == none or body == "" or body == none { body } else {
  box({
    place(top + left, context [#metadata((key: key, size: text.size.to-absolute().pt()))<cardinal-field-start>])
    body
    place(bottom + right, [#metadata(key)<cardinal-field-end>])
  })
}

// `pairs` of a key and a text, the empty texts left out, each marked by `edit` and joined by `separator`.
#let edit-join(pairs, separator) = pairs.filter(((key, value)) => value != "").map(((key, value)) => edit(key, value)).join(separator)

// The tags, each marked by `edit` with its key.
#let edit-tags = doc-tags.zip(doc-tag-keys).map(((value, key)) => edit(key, value))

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

#let placeholder(label, height: 72pt) = block(
  width: 100%,
  height: height,
  stroke: (paint: rule, thickness: hairline, dash: "dashed"),
  align(center + horizon, text(font: mono-font, size: small-size, fill: muted, upper(label))),
)
