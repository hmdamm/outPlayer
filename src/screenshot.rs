//! Screenshot directory resolution, naming, clipboard copy, and folder opening.

use gdk4::prelude::DisplayExt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::constants::APP_NAME;
use crate::util::{expand_tilde, fmt_time, title_of};

pub fn resolve_screenshot_dir(configured: &str) -> PathBuf {
    let trimmed = configured.trim();
    if !trimmed.is_empty() {
        return expand_tilde(trimmed);
    }
    let pictures =
        glib::user_special_dir(glib::UserDirectory::Pictures).unwrap_or_else(glib::home_dir);
    pictures.join(APP_NAME)
}

/// Computes a non-colliding screenshot file path matching `<stem_80>_HH.MM.SS.mmm[_N].png`.
pub fn next_screenshot_path(folder: &Path, media_path: &str, pos_seconds: f64) -> PathBuf {
    let title = if media_path.is_empty() {
        "frame".to_string()
    } else {
        title_of(media_path)
    };
    let stem_raw = match title.rfind('.') {
        Some(idx) if idx > 0 => &title[..idx],
        _ => &title,
    };
    let stem: String = stem_raw
        .chars()
        .take(80)
        .collect::<String>()
        .replace('/', "_");
    let pos = if pos_seconds.is_finite() && pos_seconds > 0.0 {
        pos_seconds
    } else {
        0.0
    };
    let millis = ((pos * 1000.0) as u64) % 1000;
    let time_part = fmt_time(pos).replace(':', ".");
    let base = format!("{stem}_{time_part}.{millis:03}");
    let mut candidate = folder.join(format!("{base}.png"));
    let mut counter = 2_u32;
    while candidate.exists() {
        candidate = folder.join(format!("{base}_{counter}.png"));
        counter += 1;
    }
    candidate
}

/// Creates a unique temporary PNG path for clipboard screenshots (Bug #19 fix).
pub fn temp_clipboard_path() -> Result<PathBuf, String> {
    let file = tempfile::Builder::new()
        .prefix("outplayer-clip-")
        .suffix(".png")
        .tempfile()
        .map_err(|e| format!("temp file error: {e}"))?;
    let (_, path) = file
        .keep()
        .map_err(|e| format!("temp file keep error: {e}"))?;
    Ok(path)
}

/// Copies a PNG file to the default display clipboard as a `gdk::Texture` and removes the temp file.
pub fn copy_png_to_clipboard(path: &Path) -> Result<(), String> {
    let res = (|| {
        let texture = gdk4::Texture::from_filename(path)
            .map_err(|e| format!("Failed to load screenshot texture: {e}"))?;
        let display =
            gdk4::Display::default().ok_or_else(|| "No default display available".to_string())?;
        display.clipboard().set_texture(&texture);
        Ok(())
    })();
    let _ = fs::remove_file(path);
    res
}

/// Ensures the screenshot directory exists and opens it in the file manager via `gtk::FileLauncher`.
pub fn open_folder(parent: &gtk4::ApplicationWindow, folder: &Path) -> Result<(), String> {
    fs::create_dir_all(folder)
        .map_err(|e| format!("Cannot create folder: {} ({e})", folder.display()))?;
    let file = gio::File::for_path(folder);
    let launcher = gtk4::FileLauncher::new(Some(&file));
    launcher.launch(Some(parent), gio::Cancellable::NONE, |res| {
        if let Err(e) = res {
            log::warn!("Failed to open screenshot folder: {e}");
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_next_screenshot_path_unique() {
        let dir = tempfile::tempdir().unwrap();
        let p1 = next_screenshot_path(dir.path(), "/movies/Show.S01E01.mkv", 65.25);
        assert!(
            p1.to_string_lossy()
                .ends_with("Show.S01E01_00.01.05.250.png")
        );
        fs::write(&p1, b"x").unwrap();
        let p2 = next_screenshot_path(dir.path(), "/movies/Show.S01E01.mkv", 65.25);
        assert!(
            p2.to_string_lossy()
                .ends_with("Show.S01E01_00.01.05.250_2.png")
        );
    }
}
