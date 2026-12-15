#!/usr/bin/env bash
# Build .deb, .rpm and (when flatpak-builder is available) .flatpak packages.
# Expects the release binary at app/target/release/snagcraft.
set -euo pipefail

VERSION="${1:?usage: build-packages.sh VERSION}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="$ROOT/app/target/release/snagcraft"
DESKTOP="$ROOT/packaging/linux/com.scorpionlegend.snagcraft.desktop"
ICON="$ROOT/packaging/icons/snagcraft-512.png"
DIST="$ROOT/dist"
mkdir -p "$DIST"

APP_ID="com.scorpionlegend.snagcraft"
MAINT="Allen Schoepflin <13607758+scorpionlegend@users.noreply.github.com>"

# --------------------------------------------------------------------- .deb
DEBROOT="$ROOT/build-deb"
rm -rf "$DEBROOT"
mkdir -p "$DEBROOT/usr/bin" \
         "$DEBROOT/usr/share/applications" \
         "$DEBROOT/usr/share/icons/hicolor/512x512/apps" \
         "$DEBROOT/usr/share/doc/snagcraft" \
         "$DEBROOT/DEBIAN"
cp "$BIN" "$DEBROOT/usr/bin/snagcraft"
chmod 755 "$DEBROOT/usr/bin/snagcraft"
cp "$DESKTOP" "$DEBROOT/usr/share/applications/$APP_ID.desktop"
cp "$ICON" "$DEBROOT/usr/share/icons/hicolor/512x512/apps/$APP_ID.png"
cp "$ROOT/LICENSE" "$DEBROOT/usr/share/doc/snagcraft/copyright"
cat > "$DEBROOT/DEBIAN/control" <<EOF
Package: snagcraft
Version: $VERSION
Section: graphics
Priority: optional
Architecture: amd64
Maintainer: $MAINT
Depends: libc6, libxcb1, libx11-6, libwayland-client0, libgbm1, libgl1, libasound2
Description: Snagit-style screenshot and annotation editor
 SnagCraft captures regions, windows and scrolling pages; annotates with
 arrows, callouts, stamps and step markers; records to GIF/MP4; OCRs and
 smart-redacts; and organizes captures in a searchable library.
EOF
dpkg-deb --build --root-owner-group "$DEBROOT" "$DIST/snagcraft_${VERSION}_amd64.deb"
echo "Built $DIST/snagcraft_${VERSION}_amd64.deb"

# --------------------------------------------------------------------- .rpm
SRCTREE="$ROOT/build-rpm-src/snagcraft-$VERSION"
rm -rf "$ROOT/build-rpm-src" "$ROOT/build-rpm"
mkdir -p "$SRCTREE"
cp "$BIN" "$SRCTREE/snagcraft"
cp "$DESKTOP" "$SRCTREE/$APP_ID.desktop"
cp "$ICON" "$SRCTREE/$APP_ID.png"
cp "$ROOT/LICENSE" "$SRCTREE/LICENSE"
tar -czf "$ROOT/snagcraft-$VERSION.tar.gz" -C "$ROOT/build-rpm-src" "snagcraft-$VERSION"
mkdir -p "$ROOT/build-rpm"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
cp "$ROOT/snagcraft-$VERSION.tar.gz" "$ROOT/build-rpm/SOURCES/"
cp "$ROOT/packaging/linux/snagcraft.spec" "$ROOT/build-rpm/SPECS/"
rpmbuild --define "_topdir $ROOT/build-rpm" --define "version $VERSION" \
  -bb "$ROOT/build-rpm/SPECS/snagcraft.spec"
cp "$ROOT/build-rpm/RPMS/x86_64/snagcraft-$VERSION-1"*.rpm "$DIST/"
echo "Built $DIST/snagcraft-$VERSION-1.*.rpm"

# ----------------------------------------------------------------- .flatpak
if command -v flatpak-builder >/dev/null 2>&1; then
  REPO="$ROOT/build-flatpak-repo"
  rm -rf "$REPO" "$ROOT/build-flatpak-dir"
  flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo || true
  flatpak-builder --user --install-deps-from=flathub --repo="$REPO" --force-clean \
    "$ROOT/build-flatpak-dir" "$ROOT/packaging/flatpak/$APP_ID.yml"
  flatpak build-bundle "$REPO" "$DIST/snagcraft-$VERSION.flatpak" "$APP_ID"
  echo "Built $DIST/snagcraft-$VERSION.flatpak"
else
  echo "flatpak-builder not found; skipping .flatpak (install flatpak-builder to build it)"
fi
