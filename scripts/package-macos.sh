#!/usr/bin/env bash
# macOS: Cardinal.app, shipped as a .dmg and a .zip.
# Usage: scripts/package-macos.sh <target-triple>
set -euo pipefail
target="$1"
version="${CARDINAL_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
arch="${target%%-*}"
[ "$arch" = "x86_64" ] && arch=x64
logo=crates/cardinal/assets/logo
app="build/Cardinal.app"

rm -rf build && mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" dist
cp "target/$target/release/cardinal" "$app/Contents/MacOS/cardinal"

# Icon set from the PNG sizes we already have.
iconset="build/cardinal.iconset"
mkdir -p "$iconset"
for s in 16 32 128 256 512; do
  cp "$logo/cardinal-icon-$s.png" "$iconset/icon_${s}x${s}.png"
done
cp "$logo/cardinal-icon-32.png" "$iconset/icon_16x16@2x.png"
cp "$logo/cardinal-icon-64.png" "$iconset/icon_32x32@2x.png"
cp "$logo/cardinal-icon-256.png" "$iconset/icon_128x128@2x.png"
cp "$logo/cardinal-icon-512.png" "$iconset/icon_256x256@2x.png"
iconutil -c icns "$iconset" -o "$app/Contents/Resources/cardinal.icns"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Cardinal</string>
  <key>CFBundleDisplayName</key><string>Cardinal</string>
  <key>CFBundleIdentifier</key><string>app.cardinal.modeler</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleExecutable</key><string>cardinal</string>
  <key>CFBundleIconFile</key><string>cardinal</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeName</key><string>Cardinal project</string>
      <key>CFBundleTypeRole</key><string>Editor</string>
      <key>CFBundleTypeExtensions</key><array><string>cardinal</string><string>brm4</string><string>brM3</string></array>
    </dict>
  </array>
</dict>
</plist>
EOF

# Ad-hoc signature so Apple Silicon runs it (unsigned arm64 binaries are killed).
codesign --force --deep --sign - "$app"

name="cardinal-$version-macos-$arch"
ditto -c -k --keepParent "$app" "dist/$name.zip"
# hdiutil's own estimate of the image size from -srcfolder is sometimes too small and fails with "No space left on
# device", so the size is given: the app's size plus room for the file system.
megabytes=$(du -sm "$app" | cut -f1)
hdiutil create -volname Cardinal -srcfolder "$app" -size "$((megabytes + 32))m" -ov -format UDZO "dist/$name.dmg" > /dev/null
ls -l dist
