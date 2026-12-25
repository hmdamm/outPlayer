#!/usr/bin/env bash
# Outplayer distro-agnostic installer.
#
#   ./install.sh            install for current user (~/.local)
#   ./install.sh --system   install system-wide (/usr/local, requires root/sudo)
#   ./install.sh --remove   remove installed files (keeps ~/.config/outplayer)
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MODE="user"
for arg in "$@"; do
  case "$arg" in
    --system) MODE="system" ;;
    --remove) MODE="remove" ;;
    -h|--help)
      sed -n '2,6p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) echo "Unknown option: $arg" >&2; exit 2 ;;
  esac
done

if [ "$MODE" = "system" ]; then
  PREFIX="/usr/local"
  SUDO=""
  if [ "$(id -u)" -ne 0 ]; then SUDO="sudo"; fi
else
  PREFIX="$HOME/.local"
  SUDO=""
fi

BIN_DIR="$PREFIX/bin"
SHARE_DIR="${XDG_DATA_HOME:-$PREFIX/share}"
[ "$MODE" = "system" ] && SHARE_DIR="$PREFIX/share"
APP_ID="io.github.outplayer.Outplayer"

if [ "$MODE" = "remove" ]; then
  for base in "$HOME/.local" "/usr/local"; do
    s=""
    [ "$base" = "/usr/local" ] && [ "$(id -u)" -ne 0 ] && s="sudo"
    $s rm -f "$base/bin/outplayer" \
      "$base/share/applications/$APP_ID.desktop" \
      "$base/share/metainfo/$APP_ID.metainfo.xml" \
      "$base/share/man/man1/outplayer.1" \
      "$base/share/icons/hicolor/scalable/apps/$APP_ID.svg"
    for sz in 16 24 32 48 64 128 256 512; do
      $s rm -f "$base/share/icons/hicolor/${sz}x${sz}/apps/$APP_ID.png"
    done
    $s update-desktop-database "$base/share/applications" 2>/dev/null || true
  done
  echo "Removed Outplayer. Settings stay in ~/.config/outplayer."
  exit 0
fi

# Check runtime libraries (GTK 4 + libmpv.so.2).
has_libs() {
  ldconfig -p 2>/dev/null | grep -q 'libmpv\.so\.2' \
    && ldconfig -p 2>/dev/null | grep -q 'libgtk-4\.so\.1'
}

install_deps_hint() {
  local run=""
  [ "$(id -u)" -ne 0 ] && run="sudo"
  if command -v apt-get >/dev/null 2>&1; then
    echo "Installing runtime dependencies via apt-get..."
    $run apt-get update && $run apt-get install -y libgtk-4-1 libmpv2
  elif command -v dnf >/dev/null 2>&1; then
    echo "Installing runtime dependencies via dnf..."
    $run dnf install -y gtk4 mpv-libs
  elif command -v zypper >/dev/null 2>&1; then
    echo "Installing runtime dependencies via zypper..."
    $run zypper install -y libgtk-4-1 libmpv2
  elif command -v pacman >/dev/null 2>&1; then
    echo "Installing runtime dependencies via pacman..."
    $run pacman -S --needed --noconfirm gtk4 mpv
  elif command -v apk >/dev/null 2>&1; then
    echo "Installing runtime dependencies via apk..."
    $run apk add gtk4.0 mpv-libs
  elif command -v xbps-install >/dev/null 2>&1; then
    echo "Installing runtime dependencies via xbps-install..."
    $run xbps-install -Sy gtk4 libmpv
  elif command -v eopkg >/dev/null 2>&1; then
    echo "Installing runtime dependencies via eopkg..."
    $run eopkg install -y libgtk-4 mpv-libs
  elif command -v emerge >/dev/null 2>&1; then
    echo "Please install media-video/mpv (with libmpv) and gui-libs/gtk:4 via Portage." >&2
    return 1
  elif command -v nix >/dev/null 2>&1; then
    echo "Please run via 'nix run' or install gtk4 and mpv with Nix." >&2
    return 1
  else
    echo "Please install GTK 4 and libmpv using your distribution's package manager." >&2
    return 1
  fi
}

if ! has_libs; then
  install_deps_hint || true
fi

# Locate payload binary (either inside extracted tarball or repo target/release).
SRC_BIN=""
if [ -x "$DIR/outplayer" ]; then
  SRC_BIN="$DIR/outplayer"
elif [ -x "$DIR/../target/release/outplayer" ]; then
  SRC_BIN="$DIR/../target/release/outplayer"
else
  echo "Could not find compiled 'outplayer' binary." >&2
  exit 1
fi

DATA_ROOT="$DIR"
[ -d "$DIR/data" ] && DATA_ROOT="$DIR/data"
[ -d "$DIR/../data" ] && [ ! -d "$DIR/data" ] && DATA_ROOT="$DIR/../data"

$SUDO install -Dm755 "$SRC_BIN" "$BIN_DIR/outplayer"
$SUDO install -Dm644 "$DATA_ROOT/$APP_ID.desktop" "$SHARE_DIR/applications/$APP_ID.desktop"
$SUDO install -Dm644 "$DATA_ROOT/$APP_ID.metainfo.xml" "$SHARE_DIR/metainfo/$APP_ID.metainfo.xml"
$SUDO install -Dm644 "$DATA_ROOT/outplayer.1" "$SHARE_DIR/man/man1/outplayer.1"
$SUDO install -Dm644 "$DATA_ROOT/icons/hicolor/scalable/apps/$APP_ID.svg" \
  "$SHARE_DIR/icons/hicolor/scalable/apps/$APP_ID.svg"
for sz in 16 24 32 48 64 128 256 512; do
  icon="$DATA_ROOT/icons/hicolor/${sz}x${sz}/apps/$APP_ID.png"
  [ -f "$icon" ] && $SUDO install -Dm644 "$icon" "$SHARE_DIR/icons/hicolor/${sz}x${sz}/apps/$APP_ID.png"
done

$SUDO update-desktop-database "$SHARE_DIR/applications" 2>/dev/null || true
$SUDO gtk-update-icon-cache -f -t "$SHARE_DIR/icons/hicolor" 2>/dev/null || true

echo "Installed Outplayer to $BIN_DIR/outplayer"
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) echo "Note: $BIN_DIR is not on your PATH yet." ;;
esac
