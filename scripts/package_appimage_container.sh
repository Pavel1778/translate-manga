#!/usr/bin/env bash
# Build the AppImage in containers without /dev/fuse.
#
# `npx tauri build --bundles appimage` shells out to linuxdeploy, which mounts
# its own AppImage through FUSE; that fails with "failed to run linuxdeploy" in
# Docker/CI images that have no /dev/fuse. The same tooling works when the
# AppImages are run with APPIMAGE_EXTRACT_AND_RUN=1, so this script unpacks the
# cached tools, builds an AppDir by hand and calls appimagetool directly.
#
# Requires: patchelf, file, a release build in $CARGO_TARGET_DIR/release.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

VERSION="$(python3 -c 'import json;print(json.load(open("package.json"))["version"])')"
TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/target}"
CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/tauri"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

BIN="$TARGET_DIR/release/zato-pereveli-studio"
[ -x "$BIN" ] || { echo "Нужен release-бинарник: $BIN" >&2; exit 1; }

unpack() { # $1 = cached AppImage, $2 = output dir
  mkdir -p "$2"
  (cd "$2" && APPIMAGE_EXTRACT_AND_RUN=1 "$1" --appimage-extract > /dev/null 2>&1 || true)
  echo "$2/squashfs-root"
}

find_tool() { # $1 = name prefix of the cached tool directory
  find "$CACHE" -maxdepth 2 -type f -name '*.AppImage' -path "*$1*" 2>/dev/null | head -1
}

LINUXDEPLOY_SRC="$(find_tool linuxdeploy- | grep -v 'plugin' | head -1)"
APPIMAGETOOL_SRC="$(find_tool appimagetool)"
[ -n "$LINUXDEPLOY_SRC" ] && [ -f "$LINUXDEPLOY_SRC" ] \
  || { echo "linuxdeploy не найден в $CACHE" >&2; exit 1; }

APPROOT="$(unpack "$LINUXDEPLOY_SRC" "$WORK/linuxdeploy")"
APPDIR="$WORK/AppDir"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/128x128/apps"
cp "$BIN" "$APPDIR/usr/bin/zato-pereveli-studio"
cp src-tauri/icons/128x128.png \
  "$APPDIR/usr/share/icons/hicolor/128x128/apps/zato-pereveli-studio.png"

cat > "$APPDIR/zato-pereveli-studio.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Зато Перевели Studio
Exec=zato-pereveli-studio
Icon=zato-pereveli-studio
Categories=Graphics;
Terminal=false
DESKTOP
cp "$APPDIR/zato-pereveli-studio.desktop" "$APPDIR/usr/share/applications/"

# Bundle the shared libraries linuxdeploy finds, without its FUSE-dependent
# AppImage wrapper.
"$APPROOT/AppRun" --appdir "$APPDIR" \
  -d "$APPDIR/zato-pereveli-studio.desktop" \
  -i "$APPDIR/usr/share/icons/hicolor/128x128/apps/zato-pereveli-studio.png" \
  > /dev/null

if [ -z "$APPIMAGETOOL_SRC" ]; then
  # tauri caches appimagetool inside the linuxdeploy-plugin-appimage bundle;
  # fall back to the plugin AppImage itself, which ships appimagetool.
  APPIMAGETOOL_SRC="$(find_tool linuxdeploy-plugin-appimage)"
fi
[ -n "$APPIMAGETOOL_SRC" ] && [ -f "$APPIMAGETOOL_SRC" ] \
  || { echo "appimagetool не найден в $CACHE (соберите appimage один раз через tauri)" >&2; exit 1; }
TOOLROOT="$(unpack "$APPIMAGETOOL_SRC" "$WORK/appimagetool")"

OUT="releases/$VERSION/zato-pereveli-studio_${VERSION}_amd64.AppImage"
mkdir -p "releases/$VERSION"
# Newer plugin bundles ship the real appimagetool in usr/bin; the AppRun
# wrapper only accepts --appdir and rejects --no-appstream.
TOOL="$TOOLROOT/usr/bin/appimagetool"
[ -x "$TOOL" ] || TOOL="$TOOLROOT/AppRun"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" --no-appstream "$APPDIR" "$PWD/$OUT"
echo "Готово: $OUT"
