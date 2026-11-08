#!/bin/sh
# The wasm-bindgen-cli version must equal the wasm-bindgen version in Cargo.lock (0.2.130).
set -e
here=$(cd "$(dirname "$0")" && pwd)
target=${CARGO_TARGET_DIR:-$here/../../../target}

CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_OPT_LEVEL=s \
  cargo ${CARGO_TOOLCHAIN:+"$CARGO_TOOLCHAIN"} build --release -p cardinal --target wasm32-unknown-unknown

mkdir -p "$here/pkg"
wasm-bindgen --target web --no-typescript \
  --remove-name-section --remove-producers-section \
  --out-dir "$here/pkg" "$target/wasm32-unknown-unknown/release/cardinal.wasm"
echo "wasm pronto em $here/pkg"
