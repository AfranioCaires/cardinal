---
name: fmt
description: Format the Rust files changed since HEAD, one file at a time through stdin, so rustfmt does not reformat their child modules.
allowed-tools:
  - "Bash(scripts/fmt-changed.sh:*)"
  - "Bash(bash scripts/fmt-changed.sh:*)"
---

Run `bash scripts/fmt-changed.sh`. With no argument it formats the `.rs` files changed against `HEAD`. Pass paths to
format only those files.

Then report how many files changed. Do not run `cargo fmt`: it reformats the whole workspace.
