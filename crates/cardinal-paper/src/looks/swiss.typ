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
  // On a dark screen the band is light, where the accent, lifted for a dark sheet, cannot be read.
  let code-color = if luma(paper).components().first() < 50% { paper } else { accent }
  block(width: 100%, height: 70%, fill: ink, inset: (x: side, top: margins.top * 0.7, bottom: 20pt), {
    set text(fill: paper)
    grid(
      columns: (1fr, auto),
      text(font: heading-font, weight: "semibold", size: small-size, doc-project),
      text(font: mono-font, weight: "semibold", size: small-size, fill: code-color, slot("code", doc-code, doc-labels.code, ground: ink)),
    )
    v(1fr)
    set text(font: display-font, weight: "semibold")
    if doc-highlight == doc-title {
      set par(leading: 0.35em)
      set text(size: title-size * 1.5, tracking: -0.03em)
      layout(area => {
        let longest = calc.max(..doc-title.split(" ").map(word => measure(word).width))
        let widest = calc.min(1, area.width / calc.max(longest, 1pt))
        let at(scale) = text(size: 1em * scale * widest, edit("title", doc-title))
        // The largest of these steps whose lines leave the band some air.
        let scales = (1, 0.85, 0.7, 0.55, 0.4)
        let fits = scales.filter(scale => measure(at(scale), width: area.width).height < area.height * 0.7)
        at(fits.at(0, default: scales.last()))
      })
      v(title-size * 0.4)
    } else {
      let (number, ..unit) = doc-highlight.split(" ")
      let figure(scale) = {
        text(size: title-size * 3 * scale, tracking: -0.04em, number)
        if unit.len() > 0 {
          h(10pt * scale)
          text(size: title-size * 0.5 * scale, unit.join(" "))
        }
      }
      layout(area => {
        let scale = calc.min(1, area.width / calc.max(measure(figure(1)).width, 1pt))
        edit("highlight", figure(calc.max(scale, 0.27)))
      })
      v(1fr)
      text(size: title-size * 0.45, edit("title", doc-title))
    }
  })
  block(width: 100%, inset: (x: side, top: 14pt), {
    line(length: 100%, stroke: 1.5pt + ink)
    v(8pt)
    let version = (doc-labels.version, "version", doc-version)
    let rest = ((doc-labels.date, "date", doc-date), (doc-labels.state, "status", doc-status))
    // An empty version is not printed, so it goes last and leaves no gap.
    let columns = if doc-version == "" { (..rest, version) } else { (version, ..rest) }
    grid(
      columns: (1fr, 1fr, 1fr),
      ..columns.map(((label, key, value)) => {
        text(font: display-font, weight: "semibold", size: title-size * 0.4, slot(key, value, "+"))
        v(2pt)
        text(font: mono-font, size: small-size, fill: muted, if value == "" { ghost(key, upper(label), value: false) } else { upper(label) })
      }),
    )
    v(24pt)
    line(length: 100%, stroke: hairline + ink)
    v(6pt)
    text(font: mono-font, size: small-size, fill: muted, doc-kind)
  })
})
