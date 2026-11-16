# Contributing to Cardinal

Thanks for helping. Issues and pull requests can be written in English or Portuguese.

## Before you start

- **Bugs:** open an issue with the bug template. A diagram file that shows the problem helps a lot.
- **Features:** open an issue first and describe the problem, so we agree on the approach before you write code.
- **Small fixes** (typos, translations, obvious bugs): send a pull request directly.

## Setting up

You need Rust (stable) from [rustup](https://rustup.rs).

```sh
git clone https://github.com/AfranioCaires/cardinal
cd cardinal
cargo run -p cardinal
```

- **Linux:** install the system libraries first with `./scripts/linux-deps.sh` (Debian/Ubuntu), or the equivalent packages for your distribution.
- **Windows:** the MSVC toolchain works out of the box. With the GNU toolchain, use `x86_64-pc-windows-gnullvm`.
- **Web:** see `crates/cardinal/web/README.md`.

## Making a change

1. Fork the repository and create a branch from `main`: `fix/attribute-overlap`, `feat/drawio-import`.
2. Keep the change focused: one pull request per fix or feature.
3. Add tests. The engine crates (`cardinal-core`, `cardinal-layout`, `cardinal-sql`…) are pure Rust and easy to test, so put the logic there rather than in the UI.
4. Run the checks:
   ```sh
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
5. Open the pull request and fill in the template.

## Code style

The full rules, shared by people and coding agents, are in [`AGENTS.md`](AGENTS.md), and the rules for specific
files are in [`.claude/rules/`](.claude/rules). In short:

- Follow `rustfmt`, and keep `cargo clippy --workspace --all-targets -- -D warnings` clean. CI runs it.
- No panics outside tests (`unwrap`, `expect`, unchecked indexing). Propagate errors with `?`, and never drop one silently with `let _ =`.
- Early returns, `?` and `let … else` over nesting. Use `else` only when both branches are real alternatives.
- `unsafe` is denied workspace-wide. It is allowed only for FFI with no safe alternative, on the smallest item, with a `// SAFETY:` comment.
- Modules are `src/name.rs` with children in `src/name/`, never `mod.rs`.
- Comments are rare and explain only a non-obvious why. A comment that restates the code is removed in review.
- Code, identifiers, test data and comments are in English. User-facing text is translated with `tr!`. See [Translations](#translations).
- Until 1.0, file formats and settings can change without migrations.

## Commit messages

We use [Conventional Commits](https://www.conventionalcommits.org):

```
feat(autolayout): keep side tables on the host's row
fix(canvas): right-click selects the element under the pointer
docs: explain portable mode
```

Common types: `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, `build`, `ci`, `chore`. The scope is the crate or area.

## Translations

Catalogs live in `crates/cardinal-i18n/locales/<language>/`, with one TOML file per area of the app (`menu.toml`, `canvas.toml`…).

- **Fixing a translation:** edit the value in that language's file.
- **Adding a language:** copy the `en` folder to `<code>` (for example `es` or `fr-CA`), translate the values, and set `_meta.toml`'s `name` to the language's own name. The build picks the folder up, and the language appears in the Language menu.
- Keep placeholders such as `{count}` exactly as they are. `cargo test -p cardinal-i18n` checks that every language has every key and the same placeholders.
- In code, `tr!("area.key")` returns the text, `tr!("area.key", name = value)` fills placeholders, and `tr_n!("area.key", n)` picks the `.one` or `.other` form.

## Releases

Every push to `main` that passes the tests builds every platform and publishes a release tagged `v<major>.<minor>.<run number>`, with the major and minor taken from the workspace version. Other branches and pull requests only run the checks.

## License

By contributing you agree that your work is released under the [GPL-3.0-or-later](LICENSE).
