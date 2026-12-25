# Copyright 2026 Outplayer Contributors
# Distributed under the terms of the GNU General Public License v3 or later

EAPI=8

inherit cargo desktop xdg

DESCRIPTION="PotPlayer-style native Rust media player built on GTK 4, OpenGL and libmpv"
HOMEPAGE="https://github.com/hmdamm/outPlayer"
SRC_URI="https://github.com/hmdamm/outPlayer/archive/refs/tags/v${PV}.tar.gz -> ${P}.tar.gz"

LICENSE="GPL-3+"
SLOT="0"
KEYWORDS="~amd64 ~arm64"
IUSE="X"

RDEPEND="
	>=gui-libs/gtk-4.10:4[wayland,X?]
	>=media-video/mpv-0.35:=[libmpv]
	x11-libs/libxkbcommon
	dev-libs/wayland
	X? ( x11-libs/libX11 x11-libs/libxcb )
"
DEPEND="${RDEPEND}"
BDEPEND="virtual/pkgconfig"

src_configure() {
	local myfeatures=(
		$(usex X x11 '')
	)
	cargo_src_configure
}

src_install() {
	local appid="io.github.outplayer.Outplayer"
	cargo_src_install
	domenu data/${appid}.desktop
	insinto /usr/share/metainfo
	doins data/${appid}.metainfo.xml
	doman data/outplayer.1
	doicon -s scalable data/icons/hicolor/scalable/apps/${appid}.svg
	for sz in 16 24 32 48 64 128 256 512; do
		doicon -s "${sz}" data/icons/hicolor/${sz}x${sz}/apps/${appid}.png
	done
	dodoc README.md AUTHORS CHANGELOG.md
}
