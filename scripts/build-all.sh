#!/usr/bin/env bash
# Rebuilds Outplayer release binary and available distribution artifacts into dist/.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
VER="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
ARCH="$(uname -m)"
APPID="io.github.outplayer.Outplayer"
DIST="$ROOT/dist"

mkdir -p "$DIST"
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"

echo "== 1. Building release binary =="
cargo build --release --locked
ls -lh "target/release/outplayer"

echo "== 2. Building generic tarball =="
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT
PKG="outplayer-${VER}-${ARCH}-linux"
mkdir -p "$STAGE/$PKG/icons/hicolor/scalable/apps"
cp "target/release/outplayer" "$STAGE/$PKG/outplayer"
cp "scripts/install.sh" "$STAGE/$PKG/install.sh"
chmod +x "$STAGE/$PKG/install.sh"
cp "LICENSE" "AUTHORS" "README.md" "CHANGELOG.md" "$STAGE/$PKG/"
cp "data/$APPID.desktop" "data/$APPID.metainfo.xml" "data/outplayer.1" "$STAGE/$PKG/"
cp -r "data/icons/hicolor" "$STAGE/$PKG/icons/"
tar -C "$STAGE" -cf - "$PKG" | zstd -19 -T0 -o "$DIST/${PKG}.tar.zst"

echo "== 3. Building .deb =="
if cargo deb --version >/dev/null 2>&1; then
  cargo deb --no-build --output "$DIST/"
else
  echo "skip: cargo-deb not installed"
fi

echo "== 4. Building .rpm =="
if cargo generate-rpm --version >/dev/null 2>&1; then
  cargo generate-rpm --output "$DIST/"
else
  echo "skip: cargo-generate-rpm not installed"
fi

echo "== 5. Building AppImage =="
if [ -x "packaging/appimage/build-appimage.sh" ] && { command -v linuxdeploy >/dev/null 2>&1 || [ -x "$HOME/.local/bin/linuxdeploy-${ARCH}.AppImage" ]; }; then
  bash packaging/appimage/build-appimage.sh || echo "warn: AppImage build failed (see output above)"
else
  echo "skip: linuxdeploy not installed"
fi

echo "== 6. Copying Arch PKGBUILDs =="
cp packaging/arch/PKGBUILD "$DIST/PKGBUILD"
cp packaging/arch/PKGBUILD-bin "$DIST/PKGBUILD-bin"

echo "== 7. Checksums =="
(cd "$DIST" && sha256sum outplayer-* outplayer_* Outplayer-* PKGBUILD PKGBUILD-bin 2>/dev/null > SHA256SUMS || true)
ls -lh "$DIST"
