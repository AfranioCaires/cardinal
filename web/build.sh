#!/usr/bin/env sh
# Builds the web reader: the cardinal-web crate to wasm, its JavaScript glue into web/src/core/, then the Vite bundle
# into web/dist/.
#
# CARGO_TOOLCHAIN picks the rustup toolchain (for example +stable-x86_64-pc-windows-gnullvm) and CARGO_TARGET_DIR the
# target directory; both default to the cargo setup of the machine.
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
toolchain="${CARGO_TOOLCHAIN:-}"
target="${CARGO_TARGET_DIR:-$root/target}"
export CARGO_TARGET_DIR="$target"

# wasm-bindgen-cli must match the wasm-bindgen crate in Cargo.lock exactly, or the glue it writes does not load.
version="$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p;}' "$root/Cargo.lock")"
if ! wasm-bindgen --version 2>/dev/null | grep -q "$version"; then
  cargo $toolchain install wasm-bindgen-cli --version "$version" --locked
fi

# The version the settings show: CI's stamp when it sets one, else the release in version.txt.
export CARDINAL_VERSION="${CARDINAL_VERSION:-$(cat "$root/version.txt")}"
cargo $toolchain build --release -p cardinal-web --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir "$root/web/src/core" \
  "$target/wasm32-unknown-unknown/release/cardinal_web.wasm"

cd "$root/web"
[ -d node_modules ] || npm ci
npx vite build
