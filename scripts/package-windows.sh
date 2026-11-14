#!/usr/bin/env bash
# Windows: a portable zip (exe + `portable` marker) and a plain zip.
# Usage: scripts/package-windows.sh <target-triple>
set -euo pipefail
target="$1"
version="${CARDINAL_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
exe="target/$target/release/cardinal.exe"
arch="${target%%-*}"
case "$arch" in
  x86_64) arch=x64 ;;
  i686) arch=x86 ;;
  aarch64) arch=arm64 ;;
esac
mkdir -p dist

stage() {
  rm -rf "$1" && mkdir -p "$1"
  cp "$exe" "$1/"
  cp LICENSE README.md "$1/"
}

# Regular: settings in the user profile.
name="cardinal-$version-windows-$arch"
stage "$name"
7z a -tzip "dist/$name.zip" "$name" > /dev/null

# Portable: settings and autosaves in .\data beside the exe.
name="cardinal-$version-windows-$arch-portable"
stage "$name"
: > "$name/portable"
7z a -tzip "dist/$name.zip" "$name" > /dev/null

ls -l dist
