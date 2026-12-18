#!/usr/bin/env bash
# Measures Cardinal's performance for the release QA. It builds the app with the `perf` feature in the release profile
# (so the numbers are the real ones), then runs each scenario in its own window, one after the other. The app drives
# itself (it sends no input to the operating system), writes its results and quits.
#
#   scripts/bench.sh                 every scenario, soak included (about 20 minutes)
#   scripts/bench.sh idle pan-zoom   only the scenarios named
#
# Scenarios: idle pan-zoom pan-zoom-board pan-zoom-selected drag-many hover type type-while-saving pan-while-saving tabs icons-scroll document-scroll slides-present
#            big-load soak lists-layers lists-check lists-sql lists-comments (the lists ones are not in the default
#            set: they run on lists-500; the two while-saving ones are not either)
# Do not touch the mouse or keyboard while it runs: the windows are real and in front.
#
# Environment:
#   QA_DIR       the QA folder; the projects are read from $QA_DIR/projetos and the results written to $QA_DIR/perf
#   BENCH_SECONDS  shortens (or lengthens) every scenario, for a trial run
#
# Results: $QA_DIR/perf/<date>-<scenario>.txt (summary) and .csv (every frame and sample). The summary ends in
# `verdict: PASS` or `verdict: FAIL (...)`.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
qa="${QA_DIR:-C:/Users/T-GAMER/Documents/www/cardinal-qa}"
date="$(date +%Y-%m-%d)"
mkdir -p "$qa/perf"

if [ -d /e/rust/llvm-mingw-20261020-ucrt-x86_64/bin ]; then
  export PATH="/e/rust/llvm-mingw-20261020-ucrt-x86_64/bin:$PATH"
  toolchain="+stable-x86_64-pc-windows-gnullvm"
else
  toolchain=""
fi

# The project each scenario opens, from the generator's output.
project_for() {
  case "$1" in
    idle | big-load) echo "logical-300.cardinal" ;;
    pan-zoom | pan-zoom-selected | drag-many | hover) echo "flowchart-800.cardinal" ;;
    pan-zoom-board) echo "board-images.cardinal" ;;
    type-while-saving) echo "lists-500.cardinal" ;;
    pan-while-saving) echo "board-images.cardinal" ;;
    type) echo "logical-300.cardinal" ;;
    icons-scroll) echo "architecture-300.cardinal" ;;
    tabs | document-scroll | slides-present | soak) echo "multi-project.cardinal" ;;
    lists-*) echo "lists-500.cardinal" ;;
    *) return 1 ;;
  esac
}

all="idle pan-zoom pan-zoom-board drag-many hover type tabs icons-scroll document-scroll slides-present big-load soak"
scenarios="${*:-$all}"

cd "$root"
if [ ! -f "$qa/projetos/logical-300.cardinal" ] || [ ! -f "$qa/projetos/lists-500.cardinal" ] \
  || [ ! -f "$qa/projetos/board-images.cardinal" ]; then
  "$root/scripts/gen-qa-projects.sh" "$qa/projetos"
fi

# shellcheck disable=SC2086
cargo $toolchain build -p cardinal --release --features perf
target="${CARGO_TARGET_DIR:-$root/target}"
binary="$target/release/cardinal.exe"
[ -f "$binary" ] || binary="$target/release/cardinal"

failed=0
for scenario in $scenarios; do
  project="$(project_for "$scenario")" || { echo "unknown scenario: $scenario" >&2; exit 2; }
  out="$qa/perf/$date-$scenario"
  echo "== $scenario ($project)"
  CARDINAL_BENCH="$scenario" \
    CARDINAL_BENCH_PROJECT="$qa/projetos/$project" \
    CARDINAL_BENCH_SECONDS="${BENCH_SECONDS:-}" \
    CARDINAL_PERF_OUT="$out" \
    "$binary" || echo "the app exited with an error in $scenario" >&2
  if [ -f "$out.txt" ]; then
    grep -E "^(frames_over_budget|frame_ms|rss_mb|cpu_percent|verdict)" "$out.txt"
    grep -q "verdict: FAIL" "$out.txt" && failed=1
  else
    echo "no results were written for $scenario" >&2
    failed=1
  fi
done
exit "$failed"
