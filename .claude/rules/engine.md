---
paths:
  - "crates/cardinal-core/**"
  - "crates/cardinal-layout/**"
  - "crates/cardinal-sql/**"
  - "crates/cardinal-reverse/**"
  - "crates/cardinal-analysis/**"
---

# Engine crates

- No GPUI, no UI types, no file dialogs. Everything here must build for `wasm32-unknown-unknown` as well.
- Every behavior change comes with a test in the same crate. Name the test after the behavior, in a sentence:
  `self_referencing_fk_gets_no_line`.
- Model edits live in `cardinal-core/src/edit/` and keep the diagram consistent (owners, lines, constraints) in one
  call. A caller should never have to fix things up afterwards.
- Read diagram settings through the typed accessors in `cardinal-core/src/model/extra.rs`, not through raw
  `extra.get("…")` strings. Add an accessor when a new setting appears.
- Geometry helpers (`Rect`, `Point`, outlines, routing) live in `cardinal-core`. Check `geom.rs` and `layout/` before
  writing a new one.
