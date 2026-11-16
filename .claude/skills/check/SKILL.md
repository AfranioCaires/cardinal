---
name: check
description: Run Cardinal's three required checks (clippy with -D warnings, the workspace tests, the wasm check) and report what failed. Use before calling a change done or before a commit.
allowed-tools:
  - "Bash(cargo clippy:*)"
  - "Bash(cargo test:*)"
  - "Bash(cargo check:*)"
---

Run the checks one after the other, and keep only the lines that matter from each:

1. `cargo clippy --workspace --all-targets --all-features -- -D warnings 2>&1 | grep -E "^(warning|error)|-->"`
2. `cargo test --workspace --no-fail-fast 2>&1 | grep -E "^test result|FAILED|panicked"`. Add up the passed and
   failed counts across the `test result` lines.
3. `cargo check -p cardinal --target wasm32-unknown-unknown 2>&1 | grep -E "^(warning|error)|-->"`

If `CLAUDE.local.md` names a toolchain or a PATH for this machine, use it.

Report each check as passed or failed, with the totals. For a failure, give each error's `path:line` and message. Fix
nothing unless the user asked you to.
