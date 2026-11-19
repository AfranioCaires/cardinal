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
# version.txt goes to the root of dist/ (vite copies public/): the version of the Cardinal that was built and the
# highest file format it reads, so a host can compare it with the installed binary.
root="$here/../../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n 1)
schema=$(sed -n 's/^pub const SCHEMA_VERSION: u32 = \([0-9]*\);/\1/p' "$root/crates/cardinal-core/src/format.rs")
mkdir -p "$here/public"
printf 'cardinal %s\nformat %s\n' "$version" "$schema" > "$here/public/version.txt"
echo "wasm pronto em $here/pkg"
