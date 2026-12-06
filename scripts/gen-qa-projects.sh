#!/usr/bin/env bash
# Writes the large projects of the performance QA (300 tables, 800 flowchart nodes, 300 services with icons, and a
# project of 10 diagrams + 5 documents + 40 slides) into the QA folder.
#
#   scripts/gen-qa-projects.sh [output directory]
#
# The generator is the `gen-projects` binary of the `cardinal-perf` crate; it builds the files through the engine's own
# edits and is deterministic, so running it again rewrites the same projects.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="${1:-C:/Users/T-GAMER/Documents/www/cardinal-qa/projetos}"

# This machine's toolchain; see CLAUDE.local.md. Both are ignored where they do not exist.
if [ -d /e/rust/llvm-mingw-20261020-ucrt-x86_64/bin ]; then
  export PATH="/e/rust/llvm-mingw-20261020-ucrt-x86_64/bin:$PATH"
  toolchain="+stable-x86_64-pc-windows-gnullvm"
else
  toolchain=""
fi

cd "$root"
# shellcheck disable=SC2086
cargo $toolchain run --release -p cardinal-perf --bin gen-projects -- "$out"
