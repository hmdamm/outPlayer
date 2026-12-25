# Changelog

All notable changes to Outplayer are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.0.0] - 2026-12-25

Native Rust + GTK 4 rewrite.

### Added

- 100% native Rust application (edition 2024) using GTK 4, OpenGL (`gtk::GLArea`), and dynamic
  `libmpv.so.2` loading (`OUTPLAYER_LIBMPV` override).
- Custom-drawn dark player window, title bar, seek bar, volume bar, control row, idle watermark
  logo, crisp antialiased window controls, vector glyphs, and SVG/PNG icons (16–512 px).
- Dual switchable interface styles with a first-launch selector (`--choose-style`) and live toggle
  in Preferences / Misc menu:
  - **Classic PotPlayer Style**: traditional compact dark layout with minimal right-click menus.
  - **Modern Glassmorphism Style**: strict monochrome black & white translucent glass HUD with
    high-contrast rims for both dark and bright scenes, formal tabular-numeral HUD typography, and
    fullscreen slide-down auto-hide controls revealed at the screen edges.
- Default subtitle font set to `IRANSansX Medium` size `44` for crisp RTL/Persian/Arabic readability.
- Smart playback speed toggle on `Z`: toggles between `1.0x` and the previous non-default speed
  (e.g. `2.0x` → `1.0x` → `2.0x`), alongside `C` / `X` step adjustments.
- Custom `PlayerCanvas` container with zero idle tick callbacks and exact pixel layout matching
  windowed, maximized, and fullscreen edge-reveal modes.
- PotPlayer-compatible keyboard shortcuts with XKB scan-code fallback for non-Latin layouts,
  full mouse gesture handling, and drag-and-drop with subtitle/append OSD hints.
- Right-click nested context menus, track menus, and playlist panel (`gtk::ListView` +
  `gio::ListStore`) with drag-reordering and bounded parallel `ffprobe` duration probing.
- Control panel (10-band equalizer with presets, video, subtitles, playback), preferences,
  go-to-time, URL, playback/system info, and about dialogs.
- Single-instance hand-off via `gtk::Application` D-Bus (`--new` bypasses), screen-saver
  inhibition via `gtk::Application::inhibit(IDLE)`, screenshots to file and clipboard, and X11
  always-on-top / position persistence via `x11rb`.
- Multi-distribution packaging recipes (Flatpak, AppImage, `.deb`, `.rpm`, Arch `PKGBUILD`,
  Nix flake, Alpine `APKBUILD`, Void `template`, Gentoo ebuild, generic tarball + `install.sh`).

### Fixed

- Per-distro dependency hints in fatal error dialog.
- Framed single-instance IPC via D-Bus.
- Strict `parse_time` validation rejecting `inf`, `nan`, scientific notation, negative values, and
  out-of-range components.
- Per-key settings type checking, range clamping, unknown-key preservation, durable atomic save
  (`fsync` file + dir), and dirty-only autosave.
- `.cue` playlist handling, `file://` URI decoding, and backslash path normalization.
- Eliminated idle 250 ms signal-polling timer and idle autosave writes.
- Cached observed libmpv properties to prevent blocking UI-thread reads.
- Bounded parallel `ffprobe` duration prober with cancellation and timeout.
- Cached Pango font descriptions, coalesced seek/HUD repaints, hidden-style update skipping,
  bounded libmpv demuxer cache (`64 MiB` / `16 MiB`), and unobserved property event filtering.
- Double-click pause restore without OSD flicker, stale load-generation races, playlist ID
  tracking across sort/dedup, O(1) active row updates, mnemonic underscore escaping, and
  unique clipboard screenshot temp files.

[Unreleased]: https://github.com/hmdamm/outPlayer/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/hmdamm/outPlayer/releases/tag/v1.0.0
