<p align="center">
  <img src="docs/images/icon.png" width="96" alt="Outplayer icon">
</p>

<h1 align="center">Outplayer</h1>

<p align="center">
  <strong>A fast, native Rust media player for Linux built on GTK 4, OpenGL, and libmpv.</strong><br>
  Switch seamlessly between a Classic PotPlayer interface and a Modern Black &amp; White Glassmorphism HUD.
</p>

<p align="center">
  <a href="https://github.com/hmdamm/outPlayer/releases/latest"><img src="https://img.shields.io/badge/release-v1.0.0-white?style=flat-square&labelColor=111111" alt="Release v1.0.0"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-2f81f7?style=flat-square&labelColor=111111" alt="License: GPL-3.0-or-later"></a>
  <img src="https://img.shields.io/badge/rust-edition%202024-e07a3f?style=flat-square&labelColor=111111" alt="Rust edition 2024">
  <img src="https://img.shields.io/badge/toolkit-GTK%204%20%2B%20OpenGL-3fb950?style=flat-square&labelColor=111111" alt="GTK 4 and OpenGL">
  <img src="https://img.shields.io/badge/platform-All%20Linux%20Distros%20(x86__64%20%26%20ARM64)-a3a3a3?style=flat-square&labelColor=111111" alt="All Linux Distributions">
  <a href="https://github.com/hmdamm/outPlayer/actions/workflows/ci.yml"><img src="https://github.com/hmdamm/outPlayer/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
</p>

<p align="center">
  <a href="#showcase">Screenshots</a> •
  <a href="#features">Features</a> •
  <a href="#installation">Installation</a> •
  <a href="#usage">Usage</a> •
  <a href="#keyboard-shortcuts">Shortcuts</a> •
  <a href="#building-from-source">Build</a> •
  <a href="#privacy--security">Security</a>
</p>

---

<p align="center">
  <img src="docs/images/classic-main.png" alt="Outplayer — Classic PotPlayer Interface with docked playlist and subtitles">
</p>

<p align="center">
  <sub><em>Outplayer Classic PotPlayer interface — compact dark chrome, crisp antialiased window controls, yellow seek bar, and docked playlist.</em></sub>
</p>

Outplayer combines the speed and reliability of **[libmpv](https://mpv.io)** with a lightweight native **Rust + GTK 4 + OpenGL** shell. It ships with two distinct, instantly switchable interfaces: the familiar compact **Classic PotPlayer Style** and a refined **Modern Black &amp; White Glassmorphism Style** engineered to stay razor-sharp over both dark cinema scenes and bright daylight frames.

---

## Showcase

<table>
  <tr>
    <th width="50%">Classic Minimal Right-Click Menu</th>
    <th width="50%">First-Launch Style Selector</th>
  </tr>
  <tr>
    <td><img src="docs/images/classic-dark.png" alt="Classic PotPlayer interface with minimal right-click context menu"></td>
    <td><img src="docs/images/welcome-picker.png" alt="First-launch interface style chooser dialog"></td>
  </tr>
  <tr>
    <th>Modern Glassmorphism — Dark Scene</th>
    <th>Modern Glassmorphism — Light Scene</th>
  </tr>
  <tr>
    <td><img src="docs/images/modern-dark.png" alt="Modern Glassmorphism on a dark video scene"></td>
    <td><img src="docs/images/modern-light.png" alt="Modern Glassmorphism on a bright daylight video scene"></td>
  </tr>
  <tr>
    <th>Modern Translucent Playlist</th>
    <th>Compact Preferences &amp; Live Style Switcher</th>
  </tr>
  <tr>
    <td><img src="docs/images/modern-playlist-menu.png" alt="Modern translucent playlist drawer"></td>
    <td><img src="docs/images/preferences.png" alt="Preferences dialog with Interface Style switcher"></td>
  </tr>
</table>

---

## Features

### Dual Interface Styles
- **Classic PotPlayer Style** — sharp dark chrome, crisp antialiased window controls, compact right-click menus with zero excess padding, yellow seek bar, and docked playlist panel.
- **Modern Glassmorphism Style** — strict monochrome black &amp; white translucent glass HUD with high-contrast inner/outer rims legible over both pure-black and pure-white scenes, formal tabular-numeral HUD typography (`tnum=1, lnum=1`), and fullscreen slide-down auto-hide controls revealed at the top/bottom screen edges.
- **Switch anytime** — choose your style on first launch (or with `--choose-style`) and toggle live in **Preferences → General** or **Misc → Interface Style**.

### Playback &amp; Performance
- Powered by dynamically loaded **`libmpv.so.2`** with copy-back hardware decoding (**VA-API** on Intel/AMD, **NVDEC** on NVIDIA).
- Native **Rust** (edition 2024) + **GTK 4** + **`gtk::GLArea`** with fat-LTO stripped release binary (`~1.9 MB`).
- Coalesced HUD/seek repaints, cached Pango font descriptions, hidden-style update skipping, bounded demuxer cache (`64 MiB` forward / `16 MiB` back), and zero idle polling timers.
- Smart playback speed control: `C` / `X` step speed up or down, while **`Z` toggles between `1.0x` and your previous speed** (e.g., `2.0x` → `1.0x` → `2.0x`).
- Frame stepping, A-B repeat, chapters, zoom &amp; pan, rotation, flip, aspect ratio presets, and screenshots to file or clipboard.

### Subtitles
- Automatic loading of matching subtitle files next to the video; drag-and-drop any subtitle onto a playing video to load it immediately.
- Default font **`IRANSansX Medium` size `44`** for crisp Persian, Arabic, and Latin legibility.
- Automatic UTF-8 detection with **Windows-1256** fallback (switchable from the menu).
- Secondary subtitle support, sync delay adjustments, scaling, and vertical positioning shortcuts.

### Playlist, Controls &amp; Linux Integration
- Automatic queuing of sibling episodes/files, drag-and-drop reordering, bounded parallel `ffprobe` duration probing, sorting, repeat, and shuffle.
- Built-in **Control Panel** with a 10-band audio equalizer and presets, video picture controls, subtitle options, and speed slider.
- Remembers playback position per file locally in `~/.config/outplayer/settings.json`.
- Native **Wayland** and **X11** support (always-on-top &amp; window position persistence via `--x11`), screen-saver inhibition, and single-instance D-Bus hand-off (`--new` opens a second window).
- Keyboard shortcuts use XKB scan-code fallbacks so they keep working under non-Latin keyboard layouts.

---

## Installation

All prebuilt binaries (`x86_64` &amp; `aarch64`) and checksums are published on **[GitHub Releases](https://github.com/hmdamm/outPlayer/releases/latest)**.

### Universal Packages (Every Linux Distribution)

#### AppImage (`x86_64` &amp; `aarch64`)
Runs directly on virtually any Linux distribution without installing dependencies (includes `.zsync` for delta updates):

```sh
chmod +x Outplayer-1.0.0-x86_64.AppImage
./Outplayer-1.0.0-x86_64.AppImage
```

#### Flatpak (`x86_64` &amp; `aarch64`)
Single-file sandboxed bundle — ideal for immutable and standard distros (Fedora Silverblue, Bazzite, SteamOS, Ubuntu, Mint, Arch, openSUSE, NixOS, Debian):

```sh
flatpak install --user ./Outplayer-1.0.0-x86_64.flatpak
flatpak run io.github.outplayer.Outplayer
```

*(Replace `x86_64` with `aarch64` on ARM64 machines.)*

### Native Packages by Distribution

| Distribution | Package / Command |
|---|---|
| **Debian / Ubuntu / Linux Mint / Pop!_OS / Zorin / Elementary** | `sudo apt install ./outplayer_1.0.0-1_amd64.deb` *(or `_arm64.deb`)* |
| **Fedora / Nobara / RHEL / CentOS Stream / AlmaLinux / Rocky Linux** | `sudo dnf install ./outplayer-1.0.0-1.x86_64.rpm` *(or `.aarch64.rpm`)* |
| **Arch Linux / Manjaro / EndeavourOS / CachyOS** | Download `PKGBUILD-bin` (prebuilt) or `PKGBUILD` (from source) and run `makepkg -si` |
| **NixOS / Nix** | `nix run github:hmdamm/outPlayer?dir=packaging/nix` |
| **Generic Linux (`.tar.zst`)** | `tar -xf outplayer-1.0.0-x86_64-linux.tar.zst && cd outplayer-1.0.0-x86_64-linux && ./install.sh` |
| **openSUSE / Alpine / Void / Gentoo** | Use **AppImage** or **Flatpak** above, or build from the recipes in [`packaging/`](packaging/) |

*(Pass `--system` to `install.sh` for a `/usr/local` install, or `--remove` to uninstall.)*

### Verify Checksums

```sh
sha256sum -c SHA256SUMS --ignore-missing
```

### Runtime Dependencies (Tarball / Source Builds)

| Distribution | Command |
|---|---|
| Fedora (RPM Fusion) | `sudo dnf install gtk4 mpv-libs` |
| Debian / Ubuntu | `sudo apt install libgtk-4-1 libmpv2` |
| Arch Linux | `sudo pacman -S gtk4 mpv` |
| openSUSE | `sudo zypper install libgtk-4-1 libmpv2` |
| Alpine Linux | `sudo apk add gtk4.0 mpv-libs` |

Optional: `ffmpeg` (for playlist duration probing) and `yt-dlp` (for streaming online video URLs).

Native packaging recipes are maintained under [`packaging/`](packaging/) for Flatpak, AppImage, Arch (`PKGBUILD` / `PKGBUILD-bin`), Nix (`flake.nix`), Alpine (`APKBUILD`), Void (`template`), openSUSE/RPM specs, and Gentoo (`.ebuild`).

---

## Usage

```sh
outplayer                      # empty window — drag & drop media onto it
outplayer movie.mkv            # play a video file
outplayer movie.mkv subs.srt   # play with an explicit subtitle file
outplayer ~/Videos/Show/       # queue a folder
outplayer https://...          # stream a URL (yt-dlp supported)
outplayer --choose-style       # open the interface style selector
```

**Flags:** `-f` / `--fullscreen`, `--choose-style`, `--x11` (run through X11/XWayland for always-on-top), `--wayland`, `--new` (open a second window), `--verbose`, `--version`.

**Mouse gestures:** click = play/pause, double-click = fullscreen, drag = move window, wheel = volume, middle click = fullscreen, right click = context menu, back/forward buttons = previous/next file. In fullscreen, move the pointer to the top/bottom/right edges to reveal controls or the playlist.

<details>
<summary><b>Keyboard Shortcuts</b></summary>

| Keys | Action |
|---|---|
| `Space` | Play / pause |
| `Enter` / `F11` | Fullscreen (`Esc` exits) |
| `Left` / `Right` | Seek 5 s (`Ctrl`: 30 s, `Shift`: 1 min, `Ctrl+Alt`: 5 min) |
| `Up` / `Down` | Volume up / down; `M` mutes |
| `PgUp` / `PgDn` | Previous / next file (`Shift`: chapter) |
| `Backspace` / `Home` | Jump to start |
| `F` / `D` | Next / previous frame |
| `C` / `X` / `Z` | Faster / slower / **toggle `1.0x` ↔ previous speed** |
| `G` | Go to time |
| `[` `]` `\` | A-B repeat: start / end / clear |
| `,` `.` `/` | Subtitle delay −0.5 s / +0.5 s / reset |
| `Shift+,` `Shift+.` `Shift+/` | Audio delay −0.05 s / +0.05 s / reset |
| `Alt+O` | Load subtitle file |
| `Alt+H` / `Alt+L` / `L` | Toggle subtitles / next subtitle / subtitle menu |
| `A` / `Shift+A` | Audio track menu / cycle audio track |
| `Alt+PgUp` / `Alt+PgDn` / `Alt+Up` / `Alt+Down` | Subtitle size and vertical position |
| `Ctrl+O` / `F3` / `F2` / `Ctrl+U` | Open files / folder / URL |
| `F4` | Close playback |
| `F5` / `F6` / `F7` | Preferences / playlist / control panel |
| `Tab` / `Ctrl+F1` | Playback info overlay / full info window |
| `Ctrl+E` / `Ctrl+C` | Save / copy screenshot (`Ctrl+Alt`: with subtitles) |
| `1` `2` `3` `4` | Window size 50% / 100% / 150% / 200% |
| `W`/`E`, `R`/`T`, `Y`/`U`, `I`/`O`, `Q` | Brightness, contrast, saturation, hue, reset |
| Numpad `9`/`1`, `4`/`6`/`8`/`2`, `5` | Zoom / pan / reset |
| `Alt+K` / `Ctrl+Z` / `Ctrl+V` | Rotate / horizontal flip / vertical flip |
| `Ctrl+T` | Always on top (X11) |
| `Ctrl+Q` / `Alt+F4` | Quit |

</details>

---

## Building from Source

Install GTK 4 (`>= 4.10`) and libmpv (`>= 0.35`) development libraries along with stable Rust:

```sh
git clone https://github.com/hmdamm/outPlayer.git
cd outPlayer
cargo build --release --locked
```

Run tests and checks:

```sh
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --lib
xvfb-run -a -s "-screen 0 1920x1080x24" \
  env GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 \
  cargo test --features e2e --test e2e -- --test-threads=1
```

See [CONTRIBUTING.md](CONTRIBUTING.md) and [CHANGELOG.md](CHANGELOG.md) for more details.

---

## Troubleshooting

- **Hardware decoding:** Outplayer prefers copy-back decoders (`vaapi-copy` on Intel/AMD, `nvdec-copy` on NVIDIA). If the badge shows `S/W`, install your GPU's VA-API driver (e.g., `intel-media-driver`).
- **Custom `libmpv`:** Set `OUTPLAYER_LIBMPV=/path/to/libmpv.so.2` to override dynamic loading.
- **Intel Mesa workaround:** High-quality scalers that can artifact on certain Intel Mesa drivers are avoided automatically; set `OUTPLAYER_NO_GPU_WORKAROUNDS=1` to disable.
- **Wayland notes:** Always-on-top and window position persistence require X11 (`--x11`).
- **Debug logs:** Run `outplayer --verbose` (or `OUTPLAYER_LOGLEVEL=v`), or press `Ctrl+F1` to inspect recent engine messages.

---

## Privacy &amp; Security

- **Zero telemetry:** Outplayer makes no analytics, tracking, or background network requests. Network access happens only when you explicitly open a streaming URL.
- **Local config only:** Preferences, recent files, and resume positions are stored locally in `~/.config/outplayer/settings.json` with atomic writes.
- **Memory safety:** `unsafe` code is isolated strictly to `src/mpv/` FFI bindings with `// SAFETY:` comments, and dependencies are audited with `cargo-deny` and `cargo-audit` in CI.
- **Reporting vulnerabilities:** Please use [GitHub Security Advisories](https://github.com/hmdamm/outPlayer/security/advisories/new) — see [SECURITY.md](SECURITY.md).

---

## License &amp; Credits

Outplayer is free software distributed under the **[GNU General Public License v3.0 or later](LICENSE)**.
Copyright (C) Ali Milani (original Python/Qt implementation) and Outplayer Contributors (native Rust + GTK 4 rewrite). See [AUTHORS](AUTHORS).

Built on [mpv](https://mpv.io) / libmpv, [FFmpeg](https://ffmpeg.org), and [GTK 4](https://www.gtk.org) / [gtk-rs](https://gtk-rs.org).

Outplayer is an independent project and is not affiliated with or endorsed by Kakao Corp.; PotPlayer is their trademark, referenced solely to describe the familiar interaction style. All controls and icons are drawn programmatically by Outplayer.
