//! Persistent JSON settings under `$XDG_CONFIG_HOME/outplayer/settings.json`.
//!
//! Preserves unknown keys, validates and clamps all known keys (Bug #4), writes atomically with
//! 1-space indentation, unescaped UTF-8, and `fsync` on both file and directory (Bug #5), and
//! tracks a `dirty` flag so autosave only writes when something changed (Bug #9).

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use serde::Serialize;
use serde_json::{Map, Value};
use tempfile::NamedTempFile;

pub const DEFAULT_VOLUME: i32 = 100;
pub const DEFAULT_WINDOW_W: i32 = 806;
pub const DEFAULT_WINDOW_H: i32 = 546;
pub const DEFAULT_PLAYLIST_W: i32 = 280;
pub const DEFAULT_AUTOFIT_MAX_PCT: i32 = 85;
pub const DEFAULT_SEEK_SMALL: i32 = 5;
pub const DEFAULT_SEEK_MEDIUM: i32 = 30;
pub const DEFAULT_SEEK_LARGE: i32 = 60;
pub const DEFAULT_SEEK_HUGE: i32 = 300;
pub const DEFAULT_VOLUME_STEP: i32 = 5;
pub const DEFAULT_SUB_FONT: &str = "IRANSansX Medium";
pub const DEFAULT_SUB_SIZE: i32 = 44;
pub const DEFAULT_SUB_POS: i32 = 100;
pub const DEFAULT_SUB_CODEPAGE: &str = "cp1256";
pub const DEFAULT_SUB_AUTO: &str = "fuzzy";
pub const DEFAULT_UI_STYLE: &str = "classic";
pub const MAX_RECENT: usize = 20;
pub const MAX_POSITIONS: usize = 300;
pub const EQ_BANDS: usize = 10;

/// Returns `$XDG_CONFIG_HOME/outplayer/settings.json`.
pub fn default_config_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(glib::user_config_dir);
    base.join("outplayer").join("settings.json")
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub path: PathBuf,
    pub volume: i32,
    pub mute: bool,
    pub window_w: i32,
    pub window_h: i32,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    pub playlist_visible: bool,
    pub playlist_width: i32,
    pub on_top: String, // never | always | playing
    pub use_x11: bool,
    pub autofit: bool,
    pub autofit_max_pct: i32,
    pub resume: bool,
    pub show_remaining: bool,
    pub repeat: String, // off | one | all
    pub shuffle: bool,
    pub seek_small: i32,
    pub seek_medium: i32,
    pub seek_large: i32,
    pub seek_huge: i32,
    pub volume_step: i32,
    pub hwdec: bool,
    pub sub_font: String,
    pub sub_size: i32,
    pub sub_bold: bool,
    pub sub_codepage: String,
    pub sub_auto: String,
    pub sub_pos: i32,
    pub sub_visible: bool,
    pub preferred_sub_lang: String,
    pub preferred_audio_lang: String,
    pub screenshot_dir: String,
    pub last_dir: String,
    pub last_sub_dir: String,
    pub recent: Vec<String>,
    pub positions: IndexMap<String, f64>,
    pub eq: [i32; EQ_BANDS],
    pub eq_enabled: bool,
    pub first_run: bool,
    pub ui_style: String, // classic | modern
    pub ui_style_chosen: bool,
    /// Unknown keys preserved verbatim across load/save cycles.
    pub extras: IndexMap<String, Value>,
    dirty: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self::new_with_path(default_config_path())
    }
}

impl Settings {
    pub fn new_with_path(path: PathBuf) -> Self {
        Self {
            path,
            volume: DEFAULT_VOLUME,
            mute: false,
            window_w: DEFAULT_WINDOW_W,
            window_h: DEFAULT_WINDOW_H,
            window_x: None,
            window_y: None,
            playlist_visible: false,
            playlist_width: DEFAULT_PLAYLIST_W,
            on_top: "never".to_string(),
            use_x11: false,
            autofit: true,
            autofit_max_pct: DEFAULT_AUTOFIT_MAX_PCT,
            resume: true,
            show_remaining: false,
            repeat: "off".to_string(),
            shuffle: false,
            seek_small: DEFAULT_SEEK_SMALL,
            seek_medium: DEFAULT_SEEK_MEDIUM,
            seek_large: DEFAULT_SEEK_LARGE,
            seek_huge: DEFAULT_SEEK_HUGE,
            volume_step: DEFAULT_VOLUME_STEP,
            hwdec: true,
            sub_font: DEFAULT_SUB_FONT.to_string(),
            sub_size: DEFAULT_SUB_SIZE,
            sub_bold: true,
            sub_codepage: DEFAULT_SUB_CODEPAGE.to_string(),
            sub_auto: DEFAULT_SUB_AUTO.to_string(),
            sub_pos: DEFAULT_SUB_POS,
            sub_visible: true,
            preferred_sub_lang: String::new(),
            preferred_audio_lang: String::new(),
            screenshot_dir: String::new(),
            last_dir: String::new(),
            last_sub_dir: String::new(),
            recent: Vec::new(),
            positions: IndexMap::new(),
            eq: [0; EQ_BANDS],
            eq_enabled: false,
            first_run: true,
            ui_style: DEFAULT_UI_STYLE.to_string(),
            ui_style_chosen: false,
            extras: IndexMap::new(),
            dirty: false,
        }
    }

    pub fn load(path: PathBuf) -> Self {
        let mut s = Self::new_with_path(path.clone());
        let Ok(raw) = fs::read_to_string(&path) else {
            return s;
        };
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&raw) else {
            log::warn!("Ignoring malformed settings file {}", path.display());
            return s;
        };
        s.apply_json_object(map);
        s.dirty = false;
        s
    }

    pub fn load_default() -> Self {
        Self::load(default_config_path())
    }

    fn apply_json_object(&mut self, map: Map<String, Value>) {
        for (key, val) in map {
            match key.as_str() {
                "volume" => self.volume = as_i32(&val, DEFAULT_VOLUME).clamp(0, 100),
                "mute" => self.mute = as_bool(&val, false),
                "window_w" => self.window_w = as_i32(&val, DEFAULT_WINDOW_W).max(336),
                "window_h" => self.window_h = as_i32(&val, DEFAULT_WINDOW_H).max(250),
                "window_x" => self.window_x = as_opt_i32(&val),
                "window_y" => self.window_y = as_opt_i32(&val),
                "playlist_visible" => self.playlist_visible = as_bool(&val, false),
                "playlist_width" => {
                    self.playlist_width = as_i32(&val, DEFAULT_PLAYLIST_W).clamp(140, 1000)
                }
                "on_top" => self.on_top = as_enum(&val, &["never", "always", "playing"], "never"),
                "use_x11" => self.use_x11 = as_bool(&val, false),
                "autofit" => self.autofit = as_bool(&val, true),
                "autofit_max_pct" => {
                    self.autofit_max_pct = as_i32(&val, DEFAULT_AUTOFIT_MAX_PCT).clamp(30, 100)
                }
                "resume" => self.resume = as_bool(&val, true),
                "show_remaining" => self.show_remaining = as_bool(&val, false),
                "repeat" => self.repeat = as_enum(&val, &["off", "one", "all"], "off"),
                "shuffle" => self.shuffle = as_bool(&val, false),
                "seek_small" => self.seek_small = as_i32(&val, DEFAULT_SEEK_SMALL).clamp(1, 3600),
                "seek_medium" => {
                    self.seek_medium = as_i32(&val, DEFAULT_SEEK_MEDIUM).clamp(1, 3600)
                }
                "seek_large" => self.seek_large = as_i32(&val, DEFAULT_SEEK_LARGE).clamp(1, 3600),
                "seek_huge" => self.seek_huge = as_i32(&val, DEFAULT_SEEK_HUGE).clamp(1, 3600),
                "volume_step" => self.volume_step = as_i32(&val, DEFAULT_VOLUME_STEP).clamp(1, 20),
                "hwdec" => self.hwdec = as_bool(&val, true),
                "sub_font" => self.sub_font = as_string(&val, DEFAULT_SUB_FONT).trim().to_string(),
                "sub_size" => self.sub_size = as_i32(&val, DEFAULT_SUB_SIZE).clamp(10, 150),
                "sub_bold" => self.sub_bold = as_bool(&val, true),
                "sub_codepage" => {
                    let raw = as_string(&val, DEFAULT_SUB_CODEPAGE);
                    let cleaned = raw.trim().trim_start_matches('+');
                    self.sub_codepage = if cleaned.is_empty() {
                        "auto".to_string()
                    } else {
                        cleaned.to_string()
                    };
                }
                "sub_auto" => {
                    self.sub_auto =
                        as_enum(&val, &["exact", "fuzzy", "all", "no"], DEFAULT_SUB_AUTO)
                }
                "sub_pos" => self.sub_pos = as_i32(&val, DEFAULT_SUB_POS).clamp(0, 150),
                "sub_visible" => self.sub_visible = as_bool(&val, true),
                "preferred_sub_lang" => self.preferred_sub_lang = as_string(&val, ""),
                "preferred_audio_lang" => self.preferred_audio_lang = as_string(&val, ""),
                "screenshot_dir" => self.screenshot_dir = as_string(&val, ""),
                "last_dir" => self.last_dir = as_string(&val, ""),
                "last_sub_dir" => self.last_sub_dir = as_string(&val, ""),
                "recent" => {
                    if let Value::Array(arr) = val {
                        let mut seen = Vec::new();
                        for item in arr {
                            if let Value::String(s) = item
                                && !s.is_empty()
                                && !seen.contains(&s)
                            {
                                seen.push(s);
                                if seen.len() >= MAX_RECENT {
                                    break;
                                }
                            }
                        }
                        self.recent = seen;
                    }
                }
                "positions" => {
                    if let Value::Object(obj) = val {
                        let mut pos = IndexMap::new();
                        for (k, v) in obj {
                            if let Some(secs) = v.as_f64()
                                && secs.is_finite()
                                && secs >= 0.0
                            {
                                pos.insert(k, (secs * 10.0).round() / 10.0);
                            }
                        }
                        while pos.len() > MAX_POSITIONS {
                            pos.shift_remove_index(0);
                        }
                        self.positions = pos;
                    }
                }
                "eq" => {
                    if let Value::Array(arr) = val
                        && arr.len() == EQ_BANDS
                    {
                        let mut out = [0; EQ_BANDS];
                        let mut ok = true;
                        for (i, item) in arr.iter().enumerate() {
                            if let Some(n) = item.as_i64() {
                                out[i] = (n as i32).clamp(-12, 12);
                            } else if let Some(f) = item.as_f64()
                                && f.is_finite()
                            {
                                out[i] = (f.round() as i32).clamp(-12, 12);
                            } else {
                                ok = false;
                                break;
                            }
                        }
                        if ok {
                            self.eq = out;
                        }
                    }
                }
                "eq_enabled" => self.eq_enabled = as_bool(&val, false),
                "first_run" => self.first_run = as_bool(&val, true),
                "ui_style" => {
                    self.ui_style = as_enum(&val, &["classic", "modern"], DEFAULT_UI_STYLE)
                }
                "ui_style_chosen" => self.ui_style_chosen = as_bool(&val, false),
                _ => {
                    self.extras.insert(key, val);
                }
            }
        }
    }

    pub fn to_json_value(&self) -> Value {
        let mut map = Map::new();
        map.insert("volume".into(), self.volume.into());
        map.insert("mute".into(), self.mute.into());
        map.insert("window_w".into(), self.window_w.into());
        map.insert("window_h".into(), self.window_h.into());
        map.insert(
            "window_x".into(),
            self.window_x.map(Value::from).unwrap_or(Value::Null),
        );
        map.insert(
            "window_y".into(),
            self.window_y.map(Value::from).unwrap_or(Value::Null),
        );
        map.insert("playlist_visible".into(), self.playlist_visible.into());
        map.insert("playlist_width".into(), self.playlist_width.into());
        map.insert("on_top".into(), self.on_top.clone().into());
        map.insert("use_x11".into(), self.use_x11.into());
        map.insert("autofit".into(), self.autofit.into());
        map.insert("autofit_max_pct".into(), self.autofit_max_pct.into());
        map.insert("resume".into(), self.resume.into());
        map.insert("show_remaining".into(), self.show_remaining.into());
        map.insert("repeat".into(), self.repeat.clone().into());
        map.insert("shuffle".into(), self.shuffle.into());
        map.insert("seek_small".into(), self.seek_small.into());
        map.insert("seek_medium".into(), self.seek_medium.into());
        map.insert("seek_large".into(), self.seek_large.into());
        map.insert("seek_huge".into(), self.seek_huge.into());
        map.insert("volume_step".into(), self.volume_step.into());
        map.insert("hwdec".into(), self.hwdec.into());
        map.insert("sub_font".into(), self.sub_font.clone().into());
        map.insert("sub_size".into(), self.sub_size.into());
        map.insert("sub_bold".into(), self.sub_bold.into());
        map.insert("sub_codepage".into(), self.sub_codepage.clone().into());
        map.insert("sub_auto".into(), self.sub_auto.clone().into());
        map.insert("sub_pos".into(), self.sub_pos.into());
        map.insert("sub_visible".into(), self.sub_visible.into());
        map.insert(
            "preferred_sub_lang".into(),
            self.preferred_sub_lang.clone().into(),
        );
        map.insert(
            "preferred_audio_lang".into(),
            self.preferred_audio_lang.clone().into(),
        );
        map.insert("screenshot_dir".into(), self.screenshot_dir.clone().into());
        map.insert("last_dir".into(), self.last_dir.clone().into());
        map.insert("last_sub_dir".into(), self.last_sub_dir.clone().into());
        map.insert(
            "recent".into(),
            Value::Array(self.recent.iter().cloned().map(Value::String).collect()),
        );
        let mut pos_map = Map::new();
        for (k, v) in &self.positions {
            if let Some(num) = serde_json::Number::from_f64(*v) {
                pos_map.insert(k.clone(), Value::Number(num));
            }
        }
        map.insert("positions".into(), Value::Object(pos_map));
        map.insert(
            "eq".into(),
            Value::Array(self.eq.iter().map(|&g| Value::from(g)).collect()),
        );
        map.insert("eq_enabled".into(), self.eq_enabled.into());
        map.insert("first_run".into(), self.first_run.into());
        map.insert("ui_style".into(), self.ui_style.clone().into());
        map.insert("ui_style_chosen".into(), self.ui_style_chosen.into());
        for (k, v) in &self.extras {
            map.insert(k.clone(), v.clone());
        }
        Value::Object(map)
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Saves only if changes have been recorded since the last successful load or save (Bug #9).
    pub fn save_if_dirty(&mut self) -> bool {
        if !self.dirty {
            return false;
        }
        self.save()
    }

    /// Durable atomic write: 1-space JSON indent, unescaped UTF-8, `fsync` file + rename + `fsync` dir.
    pub fn save(&mut self) -> bool {
        let Some(parent) = self.path.parent().filter(|p| !p.as_os_str().is_empty()) else {
            log::error!(
                "Settings path has no parent directory: {}",
                self.path.display()
            );
            return false;
        };
        if let Err(err) = fs::create_dir_all(parent) {
            log::error!(
                "Failed to create settings directory {}: {err}",
                parent.display()
            );
            return false;
        }
        let mut buf = Vec::new();
        let formatter = serde_json::ser::PrettyFormatter::with_indent(b" ");
        let mut ser = serde_json::Serializer::with_formatter(&mut buf, formatter);
        if let Err(err) = self.to_json_value().serialize(&mut ser) {
            log::error!("Failed to serialize settings: {err}");
            return false;
        }

        if let Err(err) = write_atomic_durable(parent, &self.path, &buf) {
            log::error!("Failed to save settings to {}: {err}", self.path.display());
            return false;
        }
        self.dirty = false;
        true
    }

    pub fn add_recent(&mut self, path: &str) {
        if self.recent.first().map(String::as_str) == Some(path) {
            return;
        }
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_string());
        self.recent.truncate(MAX_RECENT);
        self.dirty = true;
    }

    pub fn clear_recent(&mut self) {
        if !self.recent.is_empty() {
            self.recent.clear();
            self.dirty = true;
        }
    }

    pub fn set_position(&mut self, path: &str, seconds: Option<f64>) {
        match seconds {
            Some(secs) if secs.is_finite() && secs >= 0.0 => {
                let rounded = (secs * 10.0).round() / 10.0;
                if self.positions.get(path) == Some(&rounded)
                    && self.positions.last().map(|(k, _)| k.as_str()) == Some(path)
                {
                    return;
                }
                self.positions.shift_remove(path);
                self.positions.insert(path.to_string(), rounded);
                while self.positions.len() > MAX_POSITIONS {
                    self.positions.shift_remove_index(0);
                }
                self.dirty = true;
            }
            _ => {
                if self.positions.shift_remove(path).is_some() {
                    self.dirty = true;
                }
            }
        }
    }

    pub fn get_position(&self, path: &str) -> Option<f64> {
        self.positions.get(path).copied()
    }
}

fn write_atomic_durable(parent: &Path, target: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = tempfile::Builder::new()
        .prefix(".settings-")
        .tempfile_in(parent)?;
    tmp.write_all(bytes)?;
    tmp.flush()?;
    tmp.as_file().sync_all()?;
    let tmp_path = tmp.into_temp_path();
    persist_replace(tmp_path, target)?;
    if let Ok(dir) = File::open(parent)
        && let Err(err) = dir.sync_all()
    {
        log::warn!("fsync on directory {} failed: {err}", parent.display());
    }
    Ok(())
}

fn persist_replace(tmp: tempfile::TempPath, target: &Path) -> io::Result<()> {
    tmp.persist(target).map_err(|e| e.error)?;
    Ok(())
}

fn as_i32(v: &Value, default: i32) -> i32 {
    if let Some(n) = v.as_i64() {
        n.clamp(i32::MIN as i64, i32::MAX as i64) as i32
    } else if let Some(f) = v.as_f64()
        && f.is_finite()
    {
        f.round().clamp(i32::MIN as f64, i32::MAX as f64) as i32
    } else {
        default
    }
}

fn as_opt_i32(v: &Value) -> Option<i32> {
    if v.is_null() {
        return None;
    }
    v.as_i64()
        .map(|n| n.clamp(i32::MIN as i64, i32::MAX as i64) as i32)
}

fn as_bool(v: &Value, default: bool) -> bool {
    v.as_bool().unwrap_or(default)
}

fn as_string(v: &Value, default: &str) -> String {
    v.as_str()
        .map(str::to_string)
        .unwrap_or_else(|| default.to_string())
}

fn as_enum(v: &Value, allowed: &[&str], default: &str) -> String {
    if let Some(s) = v.as_str()
        && allowed.contains(&s)
    {
        return s.to_string();
    }
    default.to_string()
}

// Re-export NamedTempFile only to suppress unused import warning check if needed.
#[allow(dead_code)]
fn _keep_tmp_type(_: NamedTempFile) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_defaults_when_file_missing() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load(dir.path().join("settings.json"));
        assert_eq!(s.volume, 100);
        assert_eq!(s.repeat, "off");
        assert_eq!(s.sub_font, "IRANSansX Medium");
        assert_eq!(s.sub_size, 44);
        assert_eq!(s.sub_codepage, "cp1256");
        assert_eq!(s.ui_style, "classic");
        assert!(!s.ui_style_chosen);
        assert!(!s.is_dirty());
    }

    #[test]
    fn test_sub_font_default_and_explicit_empty() {
        let dir = tempfile::tempdir().unwrap();
        let p1 = dir.path().join("absent.json");
        fs::write(&p1, r#"{"volume": 80}"#).unwrap();
        assert_eq!(Settings::load(p1).sub_font, "IRANSansX Medium");

        let p2 = dir.path().join("empty.json");
        fs::write(&p2, r#"{"sub_font": ""}"#).unwrap();
        assert_eq!(Settings::load(p2).sub_font, "");
    }

    #[test]
    fn test_ui_style_validation_and_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("style.json");
        fs::write(&path, r#"{"ui_style": "bogus", "first_run": false}"#).unwrap();
        let mut s = Settings::load(path.clone());
        assert_eq!(s.ui_style, "classic");
        assert!(!s.ui_style_chosen);

        s.ui_style = "modern".to_string();
        s.ui_style_chosen = true;
        s.mark_dirty();
        assert!(s.save());

        let reloaded = Settings::load(path);
        assert_eq!(reloaded.ui_style, "modern");
        assert!(reloaded.ui_style_chosen);
    }

    #[test]
    fn test_round_trip_unicode_and_indent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("settings.json");
        let mut s = Settings::load(path.clone());
        s.volume = 40;
        s.add_recent("/videos/فیلم.mkv");
        assert!(s.is_dirty());
        assert!(s.save());
        assert!(!s.is_dirty());

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("فیلم"));
        assert!(text.contains("\n \"volume\": 40"));

        let again = Settings::load(path);
        assert_eq!(again.volume, 40);
        assert_eq!(again.recent, vec!["/videos/فیلم.mkv"]);
    }

    #[test]
    fn test_broken_file_falls_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{not json").unwrap();
        let s = Settings::load(path);
        assert_eq!(s.volume, 100);
    }

    #[test]
    fn test_corrupted_types_and_clamping_bug4() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            r#"{"volume": "abc", "eq": [1, 2], "positions": [], "playlist_width": -5, "autofit_max_pct": 999, "repeat": "invalid", "seek_small": 0, "unknown_future_key": {"a": 1}}"#,
        )
        .unwrap();
        let mut s = Settings::load(path.clone());
        assert_eq!(s.volume, 100);
        assert_eq!(s.eq, [0; 10]);
        assert!(s.positions.is_empty());
        assert_eq!(s.playlist_width, 140);
        assert_eq!(s.autofit_max_pct, 100);
        assert_eq!(s.repeat, "off");
        assert_eq!(s.seek_small, 1);
        assert_eq!(
            s.extras.get("unknown_future_key"),
            Some(&serde_json::json!({"a": 1}))
        );
        assert!(s.save());
        let saved: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(saved["unknown_future_key"], serde_json::json!({"a": 1}));
    }

    #[test]
    fn test_recent_dedup_and_cap() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Settings::load(dir.path().join("settings.json"));
        for i in 0..30 {
            s.add_recent(&format!("/v/{i}.mkv"));
        }
        s.add_recent("/v/5.mkv");
        assert_eq!(s.recent.len(), 20);
        assert_eq!(s.recent[0], "/v/5.mkv");
        assert_eq!(
            s.recent.iter().filter(|p| p.as_str() == "/v/5.mkv").count(),
            1
        );
    }

    #[test]
    fn test_resume_positions_and_lru_cap() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Settings::load(dir.path().join("settings.json"));
        s.set_position("/v/a.mkv", Some(61.26));
        assert_eq!(s.get_position("/v/a.mkv"), Some(61.3));
        s.set_position("/v/a.mkv", None);
        assert_eq!(s.get_position("/v/a.mkv"), None);

        for i in 0..305 {
            s.set_position(&format!("/v/{i}.mkv"), Some(10.0));
        }
        assert_eq!(s.positions.len(), 300);
        assert_eq!(s.get_position("/v/0.mkv"), None);
        assert_eq!(s.get_position("/v/304.mkv"), Some(10.0));
    }

    #[test]
    fn test_forced_codepage_prefix_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, r#"{"sub_codepage": "+cp1256"}"#).unwrap();
        assert_eq!(Settings::load(path).sub_codepage, "cp1256");
    }

    #[test]
    fn test_save_if_dirty_bug9() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut s = Settings::load(path.clone());
        assert!(!s.save_if_dirty());
        assert!(!path.exists());
        s.volume = 55;
        s.mark_dirty();
        assert!(s.save_if_dirty());
        assert!(path.exists());
        assert!(!s.save_if_dirty());
    }
}
