---
name: new-format
description: Add a reader (and optionally a writer) for another tool's diagram format to Cardinal, end to end.
argument-hint: "<format name> [sample file path]"
disable-model-invocation: true
---

Add support for the format $ARGUMENTS.

1. **Learn the format.** Read the sample file if one was given. Find the format's public documentation and note the
   version it describes.
2. **Pick the crate.** UML tools go in `cardinal-uml`, text languages (Mermaid-like) in `cardinal-interop`, and a
   larger format gets its own crate next to `cardinal-drawio`. Reuse `cardinal-readers` for XML, ZIP, SQLite and
   Java serialization.
3. **Write the reader** as a function from bytes to a `Diagram` or `Project` plus warnings. Follow
   `.claude/rules/formats.md`: no panics on bad input, translated warnings, and unknown data kept in a namespaced
   `extra`.
4. **Add fixtures and tests.** Put a real sample file under the crate's fixtures, then add a test that opens it and
   checks the element count, the names and the links. Add a round-trip test if there is a writer.
5. **Register it in the app.** Add a `Format` impl in `crates/cardinal/src/formats.rs` and register it in
   `registry()` at the right point in the order. Add the extension to the file dialog filters.
6. **Add translations.** Delegate the format's label, warnings and filter names to the `translator` agent.
7. **Check.** Run `/check`, then delegate to the `reviewer` agent.

Report what the reader supports, what it drops, and with which warning.
