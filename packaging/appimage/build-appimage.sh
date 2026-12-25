#!/usr/bin/env bash
# Builds an Outplayer AppImage bundling libmpv, GTK 4, and optional ffprobe.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ARCH="$(uname -m)"
VER="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)"
APPID="io.github.outplayer.Outplayer"
APPDIR="$ROOT/AppDir"
DIST="$ROOT/dist"
mkdir -p "$DIST"
rm -rf "$APPDIR"
trap 'rm -rf "$APPDIR"' EXIT

LINUXDEPLOY="${LINUXDEPLOY:-$(command -v linuxdeploy || echo "$HOME/.local/bin/linuxdeploy-${ARCH}.AppImage")}"
GTK_PLUGIN="${LINUXDEPLOY_PLUGIN_GTK:-$(command -v linuxdeploy-plugin-gtk.sh || echo "$HOME/.local/bin/linuxdeploy-plugin-gtk.sh")}"
APPIMAGETOOL="${APPIMAGETOOL:-$(command -v appimagetool || echo "$HOME/.local/bin/appimagetool-${ARCH}.AppImage")}"

install -Dm755 "$ROOT/target/release/outplayer" "$APPDIR/usr/bin/outplayer"
if command -v ffprobe >/dev/null 2>&1; then
  install -Dm755 "$(command -v ffprobe)" "$APPDIR/usr/bin/ffprobe"
fi
if command -v yt-dlp >/dev/null 2>&1; then
  install -Dm755 "$(command -v yt-dlp)" "$APPDIR/usr/bin/yt-dlp"
fi
install -Dm644 "$ROOT/data/$APPID.desktop" "$APPDIR/usr/share/applications/$APPID.desktop"
install -Dm644 "$ROOT/data/$APPID.metainfo.xml" "$APPDIR/usr/share/metainfo/$APPID.metainfo.xml"
install -Dm644 "$ROOT/data/icons/hicolor/256x256/apps/$APPID.png" "$APPDIR/$APPID.png"
install -Dm644 "$ROOT/data/icons/hicolor/scalable/apps/$APPID.svg" \
  "$APPDIR/usr/share/icons/hicolor/scalable/apps/$APPID.svg"
for sz in 16 24 32 48 64 128 256 512; do
  install -Dm644 "$ROOT/data/icons/hicolor/${sz}x${sz}/apps/$APPID.png" \
    "$APPDIR/usr/share/icons/hicolor/${sz}x${sz}/apps/$APPID.png"
done

# Ensure dlopen'd libmpv.so.2 is bundled inside AppDir/usr/lib.
# Do NOT bundle libEGL.so.1 / libGL.so.1 — those must come from the host GLVND/GPU driver.
MPV_LIB="$(ldconfig -p | awk '!found && /libmpv\.so\.2/{print $4; found=1}')"
EXTRA_LIBS=()
[ -n "${MPV_LIB:-}" ] && EXTRA_LIBS+=(--library "$MPV_LIB")

export PATH="$(dirname "$GTK_PLUGIN"):$HOME/.local/bin:$PATH"
export APPIMAGE_EXTRACT_AND_RUN=1
export DEPLOY_GTK_VERSION=4
export OUTPUT="$DIST/Outplayer-${VER}-${ARCH}.AppImage"
export LDAI_OUTPUT="$OUTPUT"
export UPDATE_INFORMATION="gh-releases-zsync|hmdamm|outPlayer|latest|Outplayer-*-${ARCH}.AppImage.zsync"
export LDAI_UPDATE_INFORMATION="$UPDATE_INFORMATION"

"$LINUXDEPLOY" --appdir "$APPDIR" \
  --desktop-file "$APPDIR/usr/share/applications/$APPID.desktop" \
  --icon-file "$APPDIR/usr/share/icons/hicolor/256x256/apps/$APPID.png" \
  "${EXTRA_LIBS[@]}" \
  --plugin gtk \
  --output appimage

echo "Built $OUTPUT"
