---
paths:
  - "crates/**/*.rs"
---

# Rust

- The workspace lints in the root `Cargo.toml` are the contract. Fix a warning instead of silencing it. An
  `#[allow(...)]` goes on the smallest item possible and carries a one-line `//` reason.
- `clippy.toml` already allows `unwrap`/`expect` inside `#[test]` functions. Integration-test helpers outside `#[test]`
  get a crate-level allow at the top of the test file, never in library code.
- Writing to a `String` with `write!` cannot fail. In a function that does it a lot, put one
  `#[allow(clippy::let_underscore_must_use)]` on the function, commented `// Writing to a String cannot fail.`
- For pairs of the same type, name each one after its role, not its type: `from`/`to`, `source`/`target`,
  `parent`/`child`.
- Platform code sits behind `#[cfg(target_os = "…")]` or `#[cfg(target_family = "wasm")]`. rust-analyzer and a
  Windows build do not compile the other branches. After a rename or a signature change, read every `cfg` branch of
  the touched function, and run the wasm check.
- Keep `pub` items stable across crates when you can. If a signature must change, update every caller in the same
  change, and check with `cargo check --workspace --tests`.
