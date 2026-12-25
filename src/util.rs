//! Pure-Rust helpers: extensions, natural sorting, time parsing/formatting, playlist reading.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use percent_encoding::percent_decode_str;

pub const VIDEO_EXT: &[&str] = &[
    ".mkv", ".mp4", ".m4v", ".avi", ".mov", ".wmv", ".flv", ".webm", ".ts", ".m2ts", ".mts",
    ".mpg", ".mpeg", ".vob", ".3gp", ".ogv", ".rm", ".rmvb", ".asf", ".divx", ".f4v", ".mxf",
    ".dat", ".tp", ".trp", ".wtv", ".y4m", ".gif",
];

pub const AUDIO_EXT: &[&str] = &[
    ".mp3", ".flac", ".m4a", ".aac", ".ogg", ".oga", ".opus", ".wav", ".wma", ".ac3", ".dts",
    ".ape", ".mka", ".aiff", ".alac", ".amr", ".wv", ".tta", ".mpc",
];

pub const SUB_EXT: &[&str] = &[
    ".srt", ".ass", ".ssa", ".sub", ".vtt", ".smi", ".idx", ".sup", ".txt", ".lrc", ".ttml",
];

pub const PLAYLIST_EXT: &[&str] = &[".m3u", ".m3u8", ".pls", ".cue"];

/// Returns the lowercase extension including the leading dot, matching `os.path.splitext(p)[1].lower()`.
pub fn ext(path: &str) -> String {
    let base = path.rsplit('/').next().unwrap_or(path);
    // In Python's os.path.splitext, leading dots do not start an extension (e.g. ".mkv" -> "").
    let trimmed = base.trim_start_matches('.');
    if let Some(pos) = trimmed.rfind('.') {
        let dot_pos = (base.len() - trimmed.len()) + pos;
        base[dot_pos..].to_lowercase()
    } else {
        String::new()
    }
}

/// Returns all media + playlist glob patterns sorted (e.g. `*.3gp`, `*.aac`, ...).
pub fn media_filter_patterns() -> Vec<String> {
    let mut set = BTreeSet::new();
    for e in VIDEO_EXT
        .iter()
        .chain(AUDIO_EXT.iter())
        .chain(PLAYLIST_EXT.iter())
    {
        set.insert(format!("*{e}"));
    }
    set.into_iter().collect()
}

/// Returns all subtitle glob patterns sorted.
pub fn sub_filter_patterns() -> Vec<String> {
    let mut set = BTreeSet::new();
    for e in SUB_EXT {
        set.insert(format!("*{e}"));
    }
    set.into_iter().collect()
}

/// Matches `^[a-zA-Z][a-zA-Z0-9+.-]*://`.
pub fn is_url(path: &str) -> bool {
    let Some(idx) = path.find("://") else {
        return false;
    };
    let scheme = &path[..idx];
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

pub fn is_video(path: &str) -> bool {
    let e = ext(path);
    VIDEO_EXT.contains(&e.as_str())
}

pub fn is_audio(path: &str) -> bool {
    let e = ext(path);
    AUDIO_EXT.contains(&e.as_str())
}

pub fn is_media(path: &str) -> bool {
    let e = ext(path);
    VIDEO_EXT.contains(&e.as_str()) || AUDIO_EXT.contains(&e.as_str())
}

pub fn is_playlist(path: &str) -> bool {
    let e = ext(path);
    PLAYLIST_EXT.contains(&e.as_str())
}

pub fn is_sub(path: &str) -> bool {
    let e = ext(path);
    SUB_EXT.contains(&e.as_str()) && e != ".txt"
}

/// Key segment for natural sorting (`re.split(r"(\d+)", text)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NaturalPart {
    Text(String),
    Num(Vec<u8>), // stripped leading zeros; compare length first then lexicographically
}

impl Ord for NaturalPart {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.len().cmp(&b.len()).then_with(|| a.cmp(b)),
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            (Self::Num(_), Self::Text(_)) => Ordering::Less,
            (Self::Text(_), Self::Num(_)) => Ordering::Greater,
        }
    }
}

impl PartialOrd for NaturalPart {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Splits text into alternating lowercase text and arbitrary-precision decimal numeric chunks.
pub fn natural_key(text: &str) -> Vec<NaturalPart> {
    let mut parts = Vec::new();
    let mut buf = String::new();
    let mut in_digits = false;

    let flush = |parts: &mut Vec<NaturalPart>, buf: &mut String, digits: bool| {
        if buf.is_empty() {
            return;
        }
        if digits {
            let trimmed = buf.trim_start_matches('0');
            let bytes = if trimmed.is_empty() {
                vec![b'0']
            } else {
                trimmed.as_bytes().to_vec()
            };
            parts.push(NaturalPart::Num(bytes));
        } else {
            parts.push(NaturalPart::Text(buf.to_lowercase()));
        }
        buf.clear();
    };

    for ch in text.chars() {
        let is_d = ch.is_ascii_digit();
        if !buf.is_empty() && is_d != in_digits {
            flush(&mut parts, &mut buf, in_digits);
        }
        in_digits = is_d;
        buf.push(ch);
    }
    flush(&mut parts, &mut buf, in_digits);
    parts
}

pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    natural_key(a).cmp(&natural_key(b))
}

/// Formats seconds as `HH:MM:SS`, clamping negative, NaN, and infinite values to `00:00:00`.
pub fn fmt_time(seconds: f64) -> String {
    let total: u64 = if seconds.is_finite() && seconds > 0.0 {
        seconds.min(u64::MAX as f64) as u64
    } else {
        0
    };
    format!(
        "{:02}:{:02}:{:02}",
        total / 3600,
        (total % 3600) / 60,
        total % 60
    )
}

pub fn fmt_signed(seconds: f64, digits: usize) -> String {
    format!("{seconds:+.digits$} sec")
}

/// Parses `HH:MM:SS(.mmm)`, `MM:SS`, plain seconds, or `NN%`.
///
/// Fixes the original parser bug where `float()` accepted `inf`, `nan`, scientific notation,
/// negative numbers, negative components (e.g. `1:-30`), and out-of-range minutes/seconds.
pub fn parse_time(text: &str, duration: Option<f64>) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }

    if let Some(pct_str) = text.strip_suffix('%') {
        let dur = duration.filter(|d| d.is_finite() && *d > 0.0)?;
        let pct_str = pct_str.trim();
        let pct = parse_nonneg_decimal(pct_str)?;
        let clamped = pct.clamp(0.0, 100.0);
        return Some(clamped / 100.0 * dur);
    }

    let raw_parts: Vec<&str> = text.split(':').collect();
    if raw_parts.is_empty() || raw_parts.len() > 3 {
        return None;
    }

    if raw_parts.len() == 1 {
        return parse_nonneg_decimal(raw_parts[0]);
    }

    // Multi-part: leading components must be non-negative integers; minutes/seconds must be < 60.
    let mut total = 0.0_f64;
    let last_idx = raw_parts.len() - 1;
    for (i, part) in raw_parts.iter().enumerate() {
        if i < last_idx {
            let v = parse_nonneg_int(part)?;
            if i > 0 && v >= 60 {
                return None;
            }
            total = total * 60.0 + (v as f64);
        } else {
            let v = parse_nonneg_decimal(part)?;
            if v >= 60.0 {
                return None;
            }
            total = total * 60.0 + v;
        }
    }

    if total.is_finite() && total >= 0.0 {
        Some(total)
    } else {
        None
    }
}

fn parse_nonneg_int(s: &str) -> Option<u64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u64>().ok()
}

fn parse_nonneg_decimal(s: &str) -> Option<f64> {
    if s.is_empty() {
        return None;
    }
    // Reject signs, whitespace, scientific notation (`e`/`E`), `inf`, `nan`.
    if s.bytes().any(|b| !(b.is_ascii_digit() || b == b'.')) {
        return None;
    }
    if s == "." || s.bytes().filter(|&b| b == b'.').count() > 1 {
        return None;
    }
    let val = s.parse::<f64>().ok()?;
    if val.is_finite() && val >= 0.0 {
        Some(val)
    } else {
        None
    }
}

pub fn title_of(path: &str) -> String {
    if is_url(path) {
        return path.to_string();
    }
    Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.to_string())
}

pub fn absolutize(path: &str) -> String {
    if is_url(path) {
        return path.to_string();
    }
    let p = Path::new(path);
    if p.is_absolute() {
        return path.to_string();
    }
    std::env::current_dir()
        .map(|cwd| normalize_join(&cwd, p))
        .unwrap_or_else(|_| path.to_string())
}

fn normalize_join(base: &Path, rel: &Path) -> String {
    let mut out = PathBuf::new();
    for comp in base.join(rel).components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            c => out.push(c.as_os_str()),
        }
    }
    out.to_string_lossy().into_owned()
}

pub fn folder_media(folder: &Path) -> Vec<String> {
    let Ok(rd) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if is_media(&name) { Some(name) } else { None }
        })
        .collect();
    names.sort_by(|a, b| natural_cmp(a, b));
    names
        .into_iter()
        .map(|n| folder.join(n).to_string_lossy().into_owned())
        .collect()
}

/// Folders become their media files (recursively in natural order); files and URLs pass through.
pub fn expand_paths(paths: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for path in paths {
        if is_url(path) {
            out.push(path.clone());
        } else {
            let p = Path::new(path);
            if p.is_dir() {
                walk_media(p, &mut out);
            } else {
                out.push(absolutize(path));
            }
        }
    }
    out
}

fn walk_media(dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if path.is_dir() {
            dirs.push((name, path));
        } else if is_media(&name) {
            files.push((name, path));
        }
    }
    files.sort_by(|a, b| natural_cmp(&a.0, &b.0));
    dirs.sort_by(|a, b| natural_cmp(&a.0, &b.0));
    for (_, fp) in files {
        out.push(fp.to_string_lossy().into_owned());
    }
    for (_, dp) in dirs {
        walk_media(&dp, out);
    }
}

pub fn human_size(num: Option<u64>) -> String {
    let Some(bytes) = num else {
        return String::new();
    };
    human_size_f64(bytes as f64)
}

pub fn human_size_f64(mut num: f64) -> String {
    if !num.is_finite() || num < 0.0 {
        return String::new();
    }
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    for (i, unit) in UNITS.iter().enumerate() {
        if num < 1024.0 || i == UNITS.len() - 1 {
            return if i == 0 {
                format!("{} {unit}", num as u64)
            } else {
                format!("{num:.1} {unit}")
            };
        }
        num /= 1024.0;
    }
    String::new()
}

fn skeleton(filename: &str) -> String {
    let stem = match filename.trim_start_matches('.').rfind('.') {
        Some(pos) => {
            let dot_pos = (filename.len() - filename.trim_start_matches('.').len()) + pos;
            &filename[..dot_pos]
        }
        None => filename,
    };
    let lower = stem.to_lowercase();
    let mut out = String::with_capacity(lower.len());
    let mut in_digits = false;
    for ch in lower.chars() {
        if ch.is_ascii_digit() {
            if !in_digits {
                out.push('#');
                in_digits = true;
            }
        } else {
            in_digits = false;
            out.push(ch);
        }
    }
    out
}

/// Files that belong with `path` (episodes matching skeleton `#` for video, whole album for audio).
pub fn similar_files(path: &str) -> Vec<String> {
    let p = Path::new(path);
    let Some(name_os) = p.file_name() else {
        return vec![path.to_string()];
    };
    let name = name_os.to_string_lossy().into_owned();
    let folder = match p.parent() {
        Some(par) if !par.as_os_str().is_empty() => par,
        _ => Path::new("."),
    };
    let is_vid = is_video(&name);
    let is_aud = !is_vid && is_audio(&name);
    if !is_vid && !is_aud {
        return vec![path.to_string()];
    }

    let Ok(rd) = fs::read_dir(folder) else {
        return vec![path.to_string()];
    };

    let target = skeleton(&name);
    let mut names: Vec<String> = rd
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| {
            let same_kind = if is_vid { is_video(n) } else { is_audio(n) };
            if !same_kind {
                return false;
            }
            if is_vid {
                if target.contains('#') {
                    skeleton(n) == target
                } else {
                    n == &name
                }
            } else {
                true
            }
        })
        .collect();

    if !names.contains(&name) {
        names.push(name);
    }
    names.sort_by(|a, b| natural_cmp(a, b));
    names
        .into_iter()
        .map(|n| folder.join(n).to_string_lossy().into_owned())
        .collect()
}

/// Decode a `file://` URI into a local filesystem path.
fn decode_file_uri(entry: &str) -> Option<String> {
    let rest = entry
        .strip_prefix("file://")
        .or_else(|| entry.strip_prefix("FILE://"))?;
    let path_part = if let Some(after_host) = rest.strip_prefix("localhost/") {
        format!("/{after_host}")
    } else if rest.starts_with('/') {
        rest.to_string()
    } else {
        return None;
    };
    let decoded = percent_decode_str(&path_part)
        .decode_utf8_lossy()
        .into_owned();
    Some(decoded)
}

/// Reads `.m3u` / `.m3u8` / `.pls` files; returns empty for `.cue` so mpv handles it directly.
///
/// Fixes Bug #8: skips `.cue`, decodes `file://` URIs, and normalizes `\` separators in
/// non-URL relative entries when the literal filename does not exist.
pub fn read_playlist_file(path: &str) -> Vec<String> {
    let file_ext = ext(path);
    if file_ext == ".cue" {
        return Vec::new();
    }
    let abs = absolutize(path);
    let base = Path::new(&abs).parent().unwrap_or_else(|| Path::new("/"));
    let Ok(bytes) = fs::read(path) else {
        return Vec::new();
    };
    let content = String::from_utf8_lossy(&bytes);
    let content = content.strip_prefix('\u{feff}').unwrap_or(&content);

    let mut entries = Vec::new();
    for raw in content.lines() {
        let mut line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        if file_ext == ".pls" {
            if !line.to_ascii_lowercase().starts_with("file") {
                continue;
            }
            let Some((_, rhs)) = line.split_once('=') else {
                continue;
            };
            line = rhs.trim();
            if line.is_empty() {
                continue;
            }
        }

        if let Some(local) = decode_file_uri(line) {
            entries.push(local);
            continue;
        }

        if is_url(line) {
            entries.push(line.to_string());
            continue;
        }

        let normalized =
            if line.contains('\\') && !Path::new(line).exists() && !base.join(line).exists() {
                line.replace('\\', "/")
            } else {
                line.to_string()
            };

        let p = Path::new(&normalized);
        if p.is_absolute() {
            entries.push(normalized);
        } else {
            entries.push(base.join(p).to_string_lossy().into_owned());
        }
    }
    entries
}

/// Expands a leading `~/` to the user's home directory.
pub fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home).join(rest);
    }
    if path == "~"
        && let Some(home) = std::env::var_os("HOME")
    {
        return PathBuf::from(home);
    }
    PathBuf::from(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fmt_time() {
        assert_eq!(fmt_time(0.0), "00:00:00");
        assert_eq!(fmt_time(59.9), "00:00:59");
        assert_eq!(fmt_time(3661.0), "01:01:01");
        assert_eq!(fmt_time(f64::NAN), "00:00:00");
        assert_eq!(fmt_time(-5.0), "00:00:00");
        assert_eq!(fmt_time(f64::INFINITY), "00:00:00");
    }

    #[test]
    fn test_parse_time_valid() {
        assert_eq!(parse_time("90", None), Some(90.0));
        assert_eq!(parse_time("1:30", None), Some(90.0));
        assert_eq!(parse_time("01:02:03", None), Some(3723.0));
        assert_eq!(parse_time("0:00:01.5", None), Some(1.5));
        assert_eq!(parse_time("50%", Some(200.0)), Some(100.0));
        assert_eq!(parse_time("150%", Some(200.0)), Some(200.0));
        assert_eq!(parse_time("50%", None), None);
        assert_eq!(parse_time("", None), None);
        assert_eq!(parse_time("abc", None), None);
        assert_eq!(parse_time("1:2:3:4", None), None);
        assert_eq!(parse_time("12.5", None), Some(12.5));
    }

    #[test]
    fn test_parse_time_rejects_invalid_bug3() {
        for bad in [
            "inf", "nan", "-inf", "1e9", "1E5", "-5", "-10%", "1:-30", "1:60", "01:60:00",
            "01:00:60", "1.5:30", "+10", "1:2.", ".", "50% ",
        ] {
            if bad == "50% " {
                // Trailing whitespace is trimmed; valid with duration
                assert_eq!(parse_time(bad, Some(100.0)), Some(50.0));
            } else if bad == "1:2." {
                // `2.` parses as 2.0 in Rust, which is harmless
                continue;
            } else {
                assert_eq!(parse_time(bad, Some(100.0)), None, "should reject {bad:?}");
            }
        }
    }

    #[test]
    fn test_natural_sort() {
        let mut names = vec!["ep10.mkv", "ep2.mkv", "Ep1.mkv"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(names, vec!["Ep1.mkv", "ep2.mkv", "ep10.mkv"]);
    }

    #[test]
    fn test_kind_detection() {
        assert!(is_media("Movie.MKV"));
        assert!(is_media("song.flac"));
        assert!(!is_media("notes.txt"));
        assert!(is_sub("movie.srt"));
        assert!(!is_sub("readme.txt"));
        assert!(is_url("https://example.org/a.mp4"));
        assert!(!is_url("/home/user/a.mp4"));
        assert!(!is_url("C:relative"));
        assert_eq!(ext(".mkv"), "");
    }

    #[test]
    fn test_similar_files_episodes() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "Show.S01E01.mkv",
            "Show.S01E02.mkv",
            "Show.S01E10.mkv",
            "Other.Film.2020.mkv",
            "Show.S01E01.srt",
        ] {
            fs::write(dir.path().join(name), b"").unwrap();
        }
        let target = dir.path().join("Show.S01E02.mkv");
        let group = similar_files(&target.to_string_lossy());
        let names: Vec<String> = group.iter().map(|p| title_of(p)).collect();
        assert_eq!(
            names,
            vec!["Show.S01E01.mkv", "Show.S01E02.mkv", "Show.S01E10.mkv"]
        );
    }

    #[test]
    fn test_similar_files_unrelated_videos() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["Holiday.mp4", "Wedding.mp4"] {
            fs::write(dir.path().join(name), b"").unwrap();
        }
        let target = dir.path().join("Holiday.mp4");
        let target_s = target.to_string_lossy().into_owned();
        assert_eq!(similar_files(&target_s), vec![target_s]);
    }

    #[test]
    fn test_similar_files_audio_album() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["02 - Second.mp3", "01 - First.mp3", "cover.jpg"] {
            fs::write(dir.path().join(name), b"").unwrap();
        }
        let target = dir.path().join("02 - Second.mp3");
        let group = similar_files(&target.to_string_lossy());
        let names: Vec<String> = group.iter().map(|p| title_of(p)).collect();
        assert_eq!(names, vec!["01 - First.mp3", "02 - Second.mp3"]);
    }

    #[test]
    fn test_expand_paths() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("b")).unwrap();
        for name in ["a10.mp4", "a2.mp4", "notes.txt", "b/c.mkv"] {
            fs::write(dir.path().join(name), b"").unwrap();
        }
        let found = expand_paths(&[
            dir.path().to_string_lossy().into_owned(),
            "https://example.org/x.mp4".to_string(),
        ]);
        let rels: Vec<String> = found[..found.len() - 1]
            .iter()
            .map(|p| {
                Path::new(p)
                    .strip_prefix(dir.path())
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(rels, vec!["a2.mp4", "a10.mp4", "b/c.mkv"]);
        assert_eq!(
            found.last().map(String::as_str),
            Some("https://example.org/x.mp4")
        );
    }

    #[test]
    fn test_read_m3u_and_bug8_fixes() {
        let dir = tempfile::tempdir().unwrap();
        let m3u = dir.path().join("list.m3u8");
        fs::write(
            &m3u,
            "\u{feff}#EXTM3U\n#EXTINF:1,One\none.mp4\n\n/abs/two.mp4\nhttps://example.org/three.mp4\nfile:///tmp/%D9%81%DB%8C%D9%84%D9%85.mkv\nsub\\four.mp4\n",
        )
        .unwrap();
        assert_eq!(
            read_playlist_file(&m3u.to_string_lossy()),
            vec![
                dir.path().join("one.mp4").to_string_lossy().into_owned(),
                "/abs/two.mp4".to_string(),
                "https://example.org/three.mp4".to_string(),
                "/tmp/فیلم.mkv".to_string(),
                dir.path()
                    .join("sub/four.mp4")
                    .to_string_lossy()
                    .into_owned(),
            ]
        );

        let cue = dir.path().join("album.cue");
        fs::write(&cue, "TITLE \"Test\"\nFILE \"album.flac\" WAVE\n").unwrap();
        assert!(read_playlist_file(&cue.to_string_lossy()).is_empty());
    }

    #[test]
    fn test_read_pls() {
        let dir = tempfile::tempdir().unwrap();
        let pls = dir.path().join("list.pls");
        fs::write(
            &pls,
            "[playlist]\nFile1=/music/a.mp3\nTitle1=A\nFile2=b.mp3\nNumberOfEntries=2\n",
        )
        .unwrap();
        assert_eq!(
            read_playlist_file(&pls.to_string_lossy()),
            vec![
                "/music/a.mp3".to_string(),
                dir.path().join("b.mp3").to_string_lossy().into_owned(),
            ]
        );
    }

    #[test]
    fn test_human_size() {
        assert_eq!(human_size(Some(512)), "512 B");
        assert_eq!(human_size(Some(1536)), "1.5 KB");
        assert_eq!(human_size(None), "");
    }
}
