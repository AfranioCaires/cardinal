// Espécime: black and greys, hairlines, a large title over guide lines with its metadata in tags at the right edge.

#let cover(dark) = {
  let ground = if dark { dark-paper } else { paper }
  let color = if dark { dark-ink } else { ink }
  let guide = if dark { dark-rule } else { rule }
  page(fill: ground, header: none, footer: none, {
    set text(fill: color)
    if doc-logo != none {
      place(top + left, doc-logo)
    } else {
      place(top + left, text(font: mono-font, size: small-size, fill: if dark { dark-ink } else { muted }, upper(doc-project)))
    }
    if show-tags {
      let empty = (("code", doc-code, doc-labels.code), ("version", doc-version, doc-labels.version)).filter(((key, value, label)) => value == "")
      let ghosts = empty.map(((key, value, label)) => ghost-frame(
        key,
        guide,
        (x: 6pt, y: 3.5pt),
        text(font: mono-font, size: small-size, tracking: 0.04em, ghost(key, upper(label), ground: ground)),
      ))
      place(top + right, stack(dir: ttb, spacing: 5pt, ..(edit-tags.map(t => tag(t, guide)) + ghosts).map(t => align(right, t))))
    }
    v(1fr)
    for _ in range(guides) {
      line(length: 100%, stroke: hairline + guide)
      v(title-size * 0.35)
    }
    line(length: 100%, stroke: hairline + guide)
    block(inset: (y: title-size * 0.18), text(font: display-font, weight: "semibold", size: title-size, tracking: -0.02em, edit("title", doc-title)))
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
