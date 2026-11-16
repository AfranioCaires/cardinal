---
paths:
  - "crates/cardinal-interop/**"
  - "crates/cardinal-uml/**"
  - "crates/cardinal-drawio/**"
  - "crates/cardinal-excalidraw/**"
  - "crates/cardinal-astah/**"
  - "crates/cardinal-brmodelo/**"
  - "crates/cardinal-readers/**"
  - "crates/cardinal/src/formats.rs"
  - "crates/cardinal/src/formats/**"
---

# Other tools' formats

- A reader never panics on malformed input. Return the crate's error, or skip the broken part and push a translated
  warning. The user sees the warnings when the file opens.
- What Cardinal cannot model, keep in the element's `extra` under a key namespaced by the format (`drawio.style`), so
  a round trip loses nothing.
- Every reader has a fixture-based test: a real file under the crate's `fixtures/` or `tests/` directory, plus a
  round-trip test when the crate also writes the format.
- Shared low-level parsing goes in `cardinal-readers`: XML, Java serialization, ZIP, SQLite, text decoding. Use it
  before writing another parser.
- In the app, a format is a `Format` impl in `crates/cardinal/src/formats.rs`, registered in `registry()`. Order
  matters: a format whose files also look like another's goes first (Astah comes before brModelo).
