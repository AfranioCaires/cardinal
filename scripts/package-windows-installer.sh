#!/usr/bin/env bash
# Windows: the per-user installer (packaging/windows/cardinal.iss), built with Inno Setup 6.
# Usage: scripts/package-windows-installer.sh <target-triple>
# CARDINAL_EXE overrides the executable packaged (default: the release build of <target-triple>).
#
# Needs ISCC.exe (Inno Setup's compiler) on PATH or in a default folder, per machine or per user; CI installs a
# pinned release and puts it on PATH.
# Signing is optional: when WINDOWS_CERT_PFX (a base64 .pfx) and WINDOWS_CERT_PASSWORD are set, the executable,
# the installer and its uninstaller are signed with signtool; without them the installer is built unsigned.
set -euo pipefail
target="$1"
version="${CARDINAL_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
exe="${CARDINAL_EXE:-target/$target/release/cardinal.exe}"
arch="${target%%-*}"
case "$arch" in
  x86_64) arch=x64 ;;
  i686) arch=x86 ;;
  aarch64) arch=arm64 ;;
esac

iscc=$(command -v ISCC.exe || command -v iscc || true)
for candidate in "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" "/c/Program Files/Inno Setup 6/ISCC.exe" \
  "$LOCALAPPDATA/Programs/Inno Setup 6/ISCC.exe"; do
  [ -z "$iscc" ] && [ -f "$candidate" ] && iscc="$candidate"
done
[ -n "$iscc" ] || { echo "ISCC.exe (Inno Setup 6) not found" >&2; exit 1; }

work="target/installer/$arch"
mkdir -p "$work" dist
python scripts/windows-associations.py "$work/associations.iss"

# Inno Setup takes Windows paths.
win() { cygpath -w "$(realpath "$1")"; }

sign_args=()
if [ -n "${WINDOWS_CERT_PFX:-}" ] && [ -n "${WINDOWS_CERT_PASSWORD:-}" ]; then
  pfx="$work/cert.pfx"
  printf '%s' "$WINDOWS_CERT_PFX" | base64 -d > "$pfx"
  trap 'rm -f "$pfx"' EXIT
  signtool=$(command -v signtool.exe || ls -d "/c/Program Files (x86)/Windows Kits/10/bin/"*/x64/signtool.exe 2>/dev/null | sort -V | tail -1)
  [ -n "$signtool" ] || { echo "signtool.exe not found" >&2; exit 1; }
  timestamp=http://timestamp.digicert.com
  MSYS2_ARG_CONV_EXCL="*" "$signtool" sign /f "$(win "$pfx")" /p "$WINDOWS_CERT_PASSWORD" /fd sha256 /tr "$timestamp" /td sha256 "$(win "$exe")"
  sign_args=(/DSign "/Ssigntool=$(cygpath -w "$signtool") sign /f $(win "$pfx") /p $WINDOWS_CERT_PASSWORD /fd sha256 /tr $timestamp /td sha256 \$f")
else
  echo "No signing certificate: the installer is unsigned."
fi

# Git Bash rewrites arguments that start with "/" into paths; ISCC's switches must reach it untouched.
MSYS2_ARG_CONV_EXCL="*" "$iscc" /Q \
  "/DVersion=$version" "/DArch=$arch" "/DExe=$(win "$exe")" \
  "/DAssociations=$(win "$work/associations.iss")" "/DOutputDir=$(win dist)" \
  "${sign_args[@]}" packaging/windows/cardinal.iss

ls -l dist/*setup*.exe
