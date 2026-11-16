#!/usr/bin/env bash
# Linux: portable tarball, .deb (Debian/Ubuntu), .rpm (Fedora/openSUSE) and
# AppImage (any distribution).
# Usage: scripts/package-linux.sh <target-triple>
set -euo pipefail
target="$1"
version="${CARDINAL_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
arch="${target%%-*}"
bin="target/$target/release/cardinal"
logo=crates/cardinal/assets/logo
mkdir -p dist build

desktop() {
  cat <<EOF
[Desktop Entry]
Type=Application
Name=Cardinal
Comment=Diagramming and data modeling
Exec=cardinal %F
Icon=cardinal
Terminal=false
Categories=Development;Graphics;Database;
MimeType=application/x-cardinal;
EOF
}

# AppStream metadata: what software centers (GNOME Software, KDE Discover) and
# appimagetool read for the name, summary and description.
metainfo() {
  cat <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <id>io.github.afraniocaires.cardinal</id>
  <name>Cardinal</name>
  <summary>Diagramming and data modeling</summary>
  <metadata_license>CC0-1.0</metadata_license>
  <project_license>GPL-3.0-or-later</project_license>
  <developer id="io.github.afraniocaires">
    <name>Cardinal contributors</name>
  </developer>
  <description>
    <p>
      Cardinal is a diagram editor for conceptual and logical database models, UML,
      flowcharts, C4, DFD, BPMN, mind maps and whiteboards.
    </p>
    <p>
      It generates SQL from logical models, reverse engineers existing databases, and
      opens and saves brModelo, draw.io, Excalidraw, Astah, PlantUML, Mermaid and more.
    </p>
  </description>
  <launchable type="desktop-id">cardinal.desktop</launchable>
  <url type="homepage">https://github.com/AfranioCaires/cardinal</url>
  <url type="bugtracker">https://github.com/AfranioCaires/cardinal/issues</url>
  <categories>
    <category>Development</category>
    <category>Graphics</category>
  </categories>
  <content_rating type="oars-1.1"/>
  <releases>
    <release version="$version"/>
  </releases>
</component>
EOF
}

# --- portable tarball: binary + `portable` marker, data in ./data
name="cardinal-$version-linux-$arch-portable"
stage="build/$name"
rm -rf "$stage" && mkdir -p "$stage"
cp "$bin" LICENSE README.md "$stage/"
: > "$stage/portable"
tar -C build -czf "dist/$name.tar.gz" "$name"

# --- filesystem tree shared by .deb and .rpm
root="build/root"
rm -rf "$root"
install -Dm755 "$bin" "$root/usr/bin/cardinal"
desktop > build/cardinal.desktop
install -Dm644 build/cardinal.desktop "$root/usr/share/applications/cardinal.desktop"
for s in 16 24 32 48 64 128 256 512; do
  install -Dm644 "$logo/cardinal-icon-$s.png" "$root/usr/share/icons/hicolor/${s}x${s}/apps/cardinal.png"
done
install -Dm644 "$logo/cardinal-icon.svg" "$root/usr/share/icons/hicolor/scalable/apps/cardinal.svg"
install -Dm644 LICENSE "$root/usr/share/doc/cardinal/copyright"
# appimagetool looks for <desktop file name>.appdata.xml.
metainfo > build/cardinal.appdata.xml
install -Dm644 build/cardinal.appdata.xml "$root/usr/share/metainfo/cardinal.appdata.xml"

# --- .deb
debarch="$(dpkg --print-architecture)"
deb="build/deb"
rm -rf "$deb" && cp -a "$root" "$deb"
mkdir -p "$deb/DEBIAN"
cat > "$deb/DEBIAN/control" <<EOF
Package: cardinal
Version: ${version//-/\~}
Section: devel
Priority: optional
Architecture: $debarch
Depends: libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libvulkan1, libx11-xcb1, libxcb1, libfontconfig1, libfreetype6
Maintainer: Cardinal contributors
Homepage: https://github.com/AfranioCaires/cardinal
Description: Diagramming and data modeling
 Conceptual ER and logical modeling, SQL generation, flowcharts and more.
EOF
dpkg-deb --build --root-owner-group "$deb" "dist/cardinal_${version}_${debarch}.deb"

# --- .rpm (only when rpmbuild is around)
if command -v rpmbuild > /dev/null; then
  rpmver="${version//-/_}"
  top="$PWD/build/rpm"
  mkdir -p "$top"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
  cat > "$top/SPECS/cardinal.spec" <<EOF
Name: cardinal
Version: $rpmver
Release: 1
Summary: Diagramming and data modeling
License: GPL-3.0-or-later
URL: https://github.com/AfranioCaires/cardinal
%description
Conceptual ER and logical modeling, SQL generation, flowcharts and more.
%install
cp -a $PWD/$root/. %{buildroot}/
%files
/usr/bin/cardinal
/usr/share/applications/cardinal.desktop
/usr/share/icons/hicolor
/usr/share/doc/cardinal
/usr/share/metainfo/cardinal.appdata.xml
EOF
  rpmbuild --define "_topdir $top" -bb "$top/SPECS/cardinal.spec"
  cp "$top"/RPMS/*/*.rpm dist/
fi

# --- AppImage
appdir="build/Cardinal.AppDir"
rm -rf "$appdir" && cp -a "$root" "$appdir"
cp build/cardinal.desktop "$appdir/cardinal.desktop"
cp "$logo/cardinal-icon-256.png" "$appdir/cardinal.png"
cat > "$appdir/AppRun" <<'EOF'
#!/bin/sh
here="$(dirname "$(readlink -f "$0")")"
exec "$here/usr/bin/cardinal" "$@"
EOF
chmod +x "$appdir/AppRun"
tool="build/appimagetool"
curl -fsSL -o "$tool" "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$arch.AppImage"
chmod +x "$tool"
ARCH="$arch" APPIMAGE_EXTRACT_AND_RUN=1 "$tool" "$appdir" "dist/cardinal-$version-linux-$arch.AppImage"

ls -l dist
