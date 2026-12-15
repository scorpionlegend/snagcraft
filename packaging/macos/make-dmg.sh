#!/usr/bin/env bash
# Build SnagCraft.app (ad-hoc signed) and a .dmg around it. macOS only.
set -euo pipefail

VERSION="${1:?usage: make-dmg.sh VERSION}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="$ROOT/app/target/release/snagcraft"
WORK="$ROOT/build-macos"
APP="$WORK/SnagCraft.app"

rm -rf "$WORK"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$ROOT/dist"

cp "$BIN" "$APP/Contents/MacOS/snagcraft"
chmod +x "$APP/Contents/MacOS/snagcraft"
sed "s/__VERSION__/$VERSION/g" "$ROOT/packaging/macos/Info.plist" > "$APP/Contents/Info.plist"

# Build the .icns from the master PNG with iconutil.
ICONSET="$WORK/snagcraft.iconset"
mkdir -p "$ICONSET"
SRC="$ROOT/packaging/icons/snagcraft.png"
sips -z 16 16   "$SRC" --out "$ICONSET/icon_16x16.png" >/dev/null
sips -z 32 32   "$SRC" --out "$ICONSET/icon_16x16@2x.png" >/dev/null
sips -z 32 32   "$SRC" --out "$ICONSET/icon_32x32.png" >/dev/null
sips -z 64 64   "$SRC" --out "$ICONSET/icon_32x32@2x.png" >/dev/null
sips -z 128 128 "$SRC" --out "$ICONSET/icon_128x128.png" >/dev/null
sips -z 256 256 "$SRC" --out "$ICONSET/icon_128x128@2x.png" >/dev/null
sips -z 256 256 "$SRC" --out "$ICONSET/icon_256x256.png" >/dev/null
sips -z 512 512 "$SRC" --out "$ICONSET/icon_256x256@2x.png" >/dev/null
cp "$SRC" "$ICONSET/icon_512x512@2x.png"
sips -z 512 512 "$SRC" --out "$ICONSET/icon_512x512.png" >/dev/null
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/snagcraft.icns"

# Ad-hoc signature so the bundle runs locally (Gatekeeper will still warn;
# users can right-click -> Open once). Replace with a Developer ID identity
# for notarized distribution.
codesign --force --deep -s - "$APP" || true

rm -f "$ROOT/dist/SnagCraft-$VERSION.dmg"
hdiutil create -volname "SnagCraft" -srcfolder "$WORK" -ov -format UDZO \
  "$ROOT/dist/SnagCraft-$VERSION.dmg"
echo "Built $ROOT/dist/SnagCraft-$VERSION.dmg"
