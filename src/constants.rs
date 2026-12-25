//! Application identity constants and per-distribution runtime dependency hints.

pub const APP_NAME: &str = "Outplayer";
pub const APP_BIN: &str = "outplayer";
pub const APP_ID: &str = "io.github.outplayer.Outplayer";
pub const REPO_URL: &str = "https://github.com/hmdamm/outPlayer";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const ENV_LIBMPV: &str = "OUTPLAYER_LIBMPV";
pub const ENV_LOGLEVEL: &str = "OUTPLAYER_LOGLEVEL";
pub const ENV_NO_GPU_WORKAROUNDS: &str = "OUTPLAYER_NO_GPU_WORKAROUNDS";

/// Per-distribution runtime package install hints shown in fatal engine error dialogs.
/// Exact package names are verified against real containers in M8.
pub const DISTRO_INSTALL_HINTS: &[(&str, &str)] = &[
    ("Debian / Ubuntu", "sudo apt install libgtk-4-1 libmpv2"),
    ("Fedora (RPM Fusion)", "sudo dnf install gtk4 mpv-libs"),
    ("Arch Linux", "sudo pacman -S gtk4 mpv"),
    ("openSUSE", "sudo zypper install libgtk-4-1 libmpv2"),
    ("Alpine Linux", "sudo apk add gtk4.0 mpv-libs"),
];

/// Format a human-readable dependency hint block for the fatal error dialog.
pub fn install_hints_text() -> String {
    let mut out = String::from("Install GTK 4 and libmpv for your distribution:\n");
    for (distro, cmd) in DISTRO_INSTALL_HINTS {
        out.push_str(&format!("  {distro:<22} {cmd}\n"));
    }
    out.push_str(&format!(
        "\nYou can also set {ENV_LIBMPV}=/path/to/libmpv.so.2."
    ));
    out
}
