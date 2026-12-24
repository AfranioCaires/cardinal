// Despojado: lowercase, soft warm cards and a conversational tone, no rules.

#set page(
  header: context {
    if show-header and counter(page).get().first() > 1 {
      set text(size: small-size, fill: muted)
      grid(columns: (1fr, auto), lower(doc-title), [#counter(page).get().first()/#counter(page).final().first()])
    }
  },
  footer: none,
)
#set par(leading: 0.7em)
#set list(marker: ([·],), indent: 2pt, body-indent: 8pt)
#set table(stroke: (x, y) => (bottom: hairline + rule), inset: (x: 5pt, y: 6pt))
#show table: set text(size: small-size + 0.5pt)
#show table.cell.where(y: 0): set text(font: body-font, size: small-size, fill: muted)
#show heading: set text(font: heading-font, weight: "medium", fill: ink)
#show heading.where(level: 1): it => block(above: 20pt, below: 10pt, text(size: h1-size, lower(it.body)))
#show heading.where(level: 2): it => block(above: 16pt, below: 8pt, text(size: h2-size, lower(it.body)))
#show quote.where(block: true): it => block(
  width: 100%,
  fill: fill,
  radius: 8pt,
  inset: 14pt,
  text(size: body-size, fill: ink, it.body),
)
#let callout = callout.with(radius: 8pt)
#show raw.where(block: true): it => block(width: 100%, fill: fill, radius: 8pt, inset: 12pt, it)

#let cover(dark) = page(fill: paper, header: none, footer: none, {
  set text(size: small-size, fill: muted)
  grid(columns: (1fr, auto), lower(doc-project), slot("code", doc-code, lower(doc-labels.code)))
  v(1fr)
  text(font: display-font, weight: "medium", size: title-size, tracking: -0.03em, fill: ink, lower(edit("title", doc-title)))
  v(12pt)
  text(size: body-size, fill: accent, lower(doc-kind))
  v(28pt)
  let pill(key, value, label, round) = {
    let empty = value == ""
    let inset = (x: 14pt, y: 12pt)
    let radius = if round { 50pt } else { 14pt }
    let body = align(center, {
      text(size: h2-size, fill: ink, slot(key, value, "+"))
      linebreak()
      text(size: small-size, fill: muted, if empty { ghost(key, lower(label), value: false) } else { lower(label) })
    })
    if empty { ghost-frame(key, faint, inset, body, radius: radius) } else { box(stroke: hairline + faint, radius: radius, inset: inset, body) }
  }
  let version = pill("version", doc-version, doc-labels.version, false)
  let status = pill("status", doc-status, doc-labels.state, false)
  // An empty version is not printed, so it goes last and leaves no gap.
  let pills = if doc-version == "" { (status, version) } else { (version, status) }
  stack(dir: ltr, spacing: 10pt, pill("highlight", doc-highlight, doc-labels.code, true), ..pills)
  v(1fr)
  text(size: small-size, fill: muted, lower(edit-join(((none, doc-project), ("date", doc-date), ("status", doc-status)), " · ")))
})
