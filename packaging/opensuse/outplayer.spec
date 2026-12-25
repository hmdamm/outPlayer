Name:           outplayer
Version:        1.0.0
Release:        1
Summary:        PotPlayer-style native Rust media player built on GTK 4, OpenGL and libmpv
License:        GPL-3.0-or-later
URL:            https://github.com/hmdamm/outPlayer
Source0:        %{name}-%{version}.tar.gz
BuildRequires:  cargo
BuildRequires:  rustc
BuildRequires:  pkgconfig(gtk4) >= 4.10
BuildRequires:  pkgconfig(mpv) >= 0.35
Requires:       libgtk-4-1 >= 4.10
Requires:       libmpv2 >= 0.35
Recommends:     ffmpeg
Recommends:     yt-dlp

%description
Outplayer is a fast, lightweight native Rust media player for Linux built on
GTK 4, OpenGL, and libmpv.

%prep
%autosetup

%build
cargo build --release --locked

%install
APPID=io.github.outplayer.Outplayer
install -Dm755 target/release/outplayer %{buildroot}%{_bindir}/outplayer
install -Dm644 data/$APPID.desktop %{buildroot}%{_datadir}/applications/$APPID.desktop
install -Dm644 data/$APPID.metainfo.xml %{buildroot}%{_datadir}/metainfo/$APPID.metainfo.xml
install -Dm644 data/outplayer.1 %{buildroot}%{_mandir}/man1/outplayer.1
install -Dm644 data/icons/hicolor/scalable/apps/$APPID.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/$APPID.svg
for sz in 16 24 32 48 64 128 256 512; do
  install -Dm644 data/icons/hicolor/${sz}x${sz}/apps/$APPID.png %{buildroot}%{_datadir}/icons/hicolor/${sz}x${sz}/apps/$APPID.png
done

%files
%license LICENSE
%doc README.md AUTHORS CHANGELOG.md
%{_bindir}/outplayer
%{_datadir}/applications/io.github.outplayer.Outplayer.desktop
%{_datadir}/metainfo/io.github.outplayer.Outplayer.metainfo.xml
%{_mandir}/man1/outplayer.1*
%{_datadir}/icons/hicolor/*/apps/io.github.outplayer.Outplayer.*
