# Cardinal

Cardinal is a diagram editor written in Rust: conceptual and logical database models, UML, flowcharts, C4, DFD,
BPMN, mind maps and whiteboards. It opens and saves its own `.cardinal` files and reads or writes brModelo 3,
draw.io, Excalidraw, Astah, StarUML, PlantUML, Mermaid, DBML, Prisma, SQL and more. The desktop app and the web
build share one GPUI code base.

These rules apply to everyone who changes the code, people and coding agents alike. Rules that only matter for some
files live in `.claude/rules/` and load when those files are touched.

# Rust coding guidelines

- Prioritize correctness and clarity. Speed and efficiency come second unless the task says otherwise.
- Put logic in the engine crates (`cardinal-core`, `cardinal-layout`, `cardinal-sql`…). They are pure Rust and easy to
  test. The `cardinal` crate only wires that logic to the UI.
- Prefer adding to an existing file over creating many small files, unless the new code is its own responsibility.
- Never create `mod.rs`. A module is `src/name.rs`, with its children in `src/name/`. The only exception is
  `tests/common/mod.rs`, Cargo's convention for helpers shared by integration tests.
- Do not write code that can panic outside tests. That means no `unwrap()`, no `expect()`, and no indexing that can go
  out of bounds. Use `?`, `let … else`, `get()` or a default instead. Clippy enforces this.
- Never silently discard an error with `let _ =`. Propagate it with `?`, show it to the user (`Workspace::say`), or
  handle it explicitly. A discard that stays needs a short comment saying why the error does not matter.
- Make errors that the user can act on reach the UI with a translated message.
- Prefer early returns, `?` and `let … else` to nesting. Use `else` only when both branches are real alternatives that
  produce a value. A `match` or a lookup table beats a long `if / else if` chain.
- `unsafe` is denied for the whole workspace. Use it only for FFI that has no safe alternative among the crates
  already in the tree. Put `#[allow(unsafe_code)]` on the smallest item that needs it, and give every `unsafe` block a
  `// SAFETY:` comment.
- Name things with full words, usually after their type: `diagram`, `element`, `bounds`, `text`. Short names are fine
  only for:
  - conventional handles: `cx`, and `f` for a `Formatter`;
  - loop indexes: `i`, `j`;
  - coordinates and sizes: `x`, `y`, `w`, `h`;
  - map entries: `k`, `v`;
  - tiny closures: `|e| e.id`.
- Scope clones in async blocks by shadowing them inside a block (`{ let doc = doc.clone(); async move { … } }`).
- Do not add features, options or extras the task did not ask for.
- Write all user-facing text with `tr!`. Code, identifiers, test data and comments are in English.
- Before 1.0, file formats and settings can change without migrations. Never add code whose only job is reading what
  an older Cardinal wrote.

# Comments

- Comments are rare. Write a `//` comment only to explain a *why* that the code cannot show. Valid reasons:
  - an external standard, with a lasting reference;
  - a measured performance trade-off, with the numbers;
  - a non-local invariant or precondition;
  - an intentional break from a convention;
  - a non-trivial regex or bitwise operation.
- Never restate the code, narrate the change ("now uses X") or address the reviewer.
- A `///` doc comment says what an item is for and what callers must know, in one or two sentences. Skip it when the
  name and signature already say it.
- Scripts under `scripts/` are the exception: comment them freely.

# Checks

A change is done when all three pass:

```sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p cardinal --target wasm32-unknown-unknown
```

Format only the files you changed, through stdin so rustfmt does not reformat their child modules:
`rustfmt --edition 2021 --emit stdout < file.rs`. `scripts/fmt-changed.sh` does this for every changed file. Never
run `cargo fmt` on the whole workspace.

# Commits and pull requests

- Use [Conventional Commits](https://www.conventionalcommits.org): `feat(canvas): …`, `fix(sql): …`, `refactor: …`.
  The scope is the crate or the area.
- Never add `Co-Authored-By` lines or any other AI attribution to commits or pull requests.
- Commit only when asked, and push only when asked. Every push to `main` publishes a release.

# Rules hygiene

- Propose changes to these rules in the pull request description, not inline in unrelated changes.
- A new rule must be non-obvious, come up repeatedly, and be specific enough to follow. Do not describe the
  architecture here: the code and `README.md` do that.
