#!/usr/bin/env bash
# Formats Rust files one at a time through stdin. Running rustfmt on a path (or cargo fmt)
# also reformats every child module the file declares, which touches unrelated code.
#
# Usage: scripts/fmt-changed.sh [file.rs ...]
# With no arguments, formats the .rs files changed against HEAD, staged or not.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

if [ "$#" -gt 0 ]; then
    files=("$@")
else
    mapfile -t files < <(git diff --name-only --diff-filter=ACMR HEAD -- '*.rs')
fi

changed=0
for file in "${files[@]}"; do
    [ -f "$file" ] || continue
    formatted="$(mktemp)"
    if ! rustfmt --edition 2021 --emit stdout < "$file" > "$formatted"; then
        echo "rustfmt failed on $file" >&2
        rm -f "$formatted"
        exit 1
    fi
    if ! cmp -s "$file" "$formatted"; then
        cat "$formatted" > "$file"
        echo "formatted $file"
        changed=$((changed + 1))
    fi
    rm -f "$formatted"
done

echo "$changed file(s) formatted"
