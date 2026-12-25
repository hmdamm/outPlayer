//! Context menus built live from player state using `gtk::PopoverMenu` + `gio::Menu`.

use std::path::Path;
use std::rc::Rc;

use gtk4::prelude::*;

use crate::app::Player;
use crate::mpv::MpvValue;
use crate::util::{fmt_time, title_of};

pub const ENCODINGS: &[(&str, &str)] = &[
    ("Auto-detect", "auto"),
    ("UTF-8", "utf-8"),
    ("Arabic / Persian (Windows-1256)", "cp1256"),
    ("Cyrillic (Windows-1251)", "cp1251"),
    ("Central European (Windows-1250)", "cp1250"),
    ("Western (Windows-1252)", "cp1252"),
    ("Greek (Windows-1253)", "cp1253"),
    ("Turkish (Windows-1254)", "cp1254"),
    ("Hebrew (Windows-1255)", "cp1255"),
    ("Chinese Simplified (GB18030)", "gb18030"),
    ("Chinese Traditional (Big5)", "big5"),
    ("Japanese (Shift-JIS)", "shift_jis"),
    ("Korean (CP949)", "cp949"),
];

pub const ASPECTS: &[(&str, &str)] = &[
    ("Default", "-1"),
    ("4:3", "4:3"),
    ("16:9", "16:9"),
    ("16:10", "16:10"),
    ("1.85:1", "1.85"),
    ("2.35:1", "2.35"),
    ("2.39:1", "2.39"),
    ("1:1", "1"),
];

pub const SPEEDS: &[f64] = &[0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 3.0, 4.0];

pub fn lang_name(code: &str) -> &'static str {
    match code.to_ascii_lowercase().as_str() {
        "en" | "eng" => "English",
        "fa" | "per" | "fas" => "Persian",
        "ar" | "ara" => "Arabic",
        "fr" | "fre" | "fra" => "French",
        "de" | "ger" | "deu" => "German",
        "es" | "spa" => "Spanish",
        "it" | "ita" => "Italian",
        "ru" | "rus" => "Russian",
        "ja" | "jpn" => "Japanese",
        "ko" | "kor" => "Korean",
        "zh" | "chi" | "zho" => "Chinese",
        "tr" | "tur" => "Turkish",
        "pt" | "por" => "Portuguese",
        "hi" | "hin" => "Hindi",
        "nl" | "dut" | "nld" => "Dutch",
        "sv" | "swe" => "Swedish",
        "pl" | "pol" => "Polish",
        "he" | "heb" => "Hebrew",
        "el" | "gre" | "ell" => "Greek",
        "uk" | "ukr" => "Ukrainian",
        "id" | "ind" => "Indonesian",
        "th" | "tha" => "Thai",
        "vi" | "vie" => "Vietnamese",
        "und" => "Unknown",
        _ => "",
    }
}

pub fn track_label(track: &MpvValue) -> String {
    let lang = track.map_str("lang").unwrap_or("");
    let lname = lang_name(lang);
    let name = if !lname.is_empty() {
        lname.to_string()
    } else if !lang.is_empty() {
        lang.to_ascii_uppercase()
    } else {
        String::new()
    };
    let mut title = track.map_str("title").unwrap_or("").to_string();
    if track.map_bool("external").unwrap_or(false)
        && let Some(ext_fn) = track.map_str("external-filename")
        && let Some(base) = Path::new(ext_fn).file_name()
    {
        title = base.to_string_lossy().into_owned();
    }
    let parts: Vec<&str> = [title.as_str(), name.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    let id = track.map_i64("id").unwrap_or(0);
    let body = if parts.is_empty() {
        "Track".to_string()
    } else {
        parts.join(" - ")
    };
    let mut label = format!("{id}. {body}");
    if let Some(codec) = track.map_str("codec")
        && !codec.is_empty()
    {
        label.push_str(&format!("  [{}]", codec.to_ascii_uppercase()));
    }
    let flags: Vec<&str> = ["default", "forced", "external"]
        .into_iter()
        .filter(|f| track.map_bool(f).unwrap_or(false))
        .collect();
    if !flags.is_empty() {
        label.push_str(&format!("  ({})", flags.join(", ")));
    }
    label
}

fn escape_mnemonic(text: &str) -> String {
    text.replace('_', "__")
}

struct MenuBuilder {
    group: gio::SimpleActionGroup,
    seq: u32,
}

impl MenuBuilder {
    fn new() -> Self {
        Self {
            group: gio::SimpleActionGroup::new(),
            seq: 0,
        }
    }

    fn next_name(&mut self, prefix: &str) -> String {
        self.seq += 1;
        format!("{prefix}_{}", self.seq)
    }

    fn format_label(label: &str, key: &str) -> String {
        let escaped = escape_mnemonic(label);
        if key.is_empty() {
            escaped
        } else {
            format!("{escaped}      {key}")
        }
    }

    fn add_item(
        &mut self,
        menu: &gio::Menu,
        label: &str,
        key: &str,
        enabled: bool,
        f: Box<dyn Fn()>,
    ) {
        let name = self.next_name("a");
        let act = gio::SimpleAction::new(&name, None);
        act.set_enabled(enabled);
        act.connect_activate(move |_, _| f());
        self.group.add_action(&act);
        menu.append(
            Some(&Self::format_label(label, key)),
            Some(&format!("m.{name}")),
        );
    }

    fn add_check(
        &mut self,
        menu: &gio::Menu,
        label: &str,
        key: &str,
        checked: bool,
        enabled: bool,
        f: Box<dyn Fn()>,
    ) {
        let name = self.next_name("c");
        let act = gio::SimpleAction::new_stateful(&name, None, &checked.to_variant());
        act.set_enabled(enabled);
        act.connect_activate(move |a, _| {
            let cur = a.state().and_then(|v| v.get::<bool>()).unwrap_or(false);
            a.set_state(&(!cur).to_variant());
            f();
        });
        self.group.add_action(&act);
        menu.append(
            Some(&Self::format_label(label, key)),
            Some(&format!("m.{name}")),
        );
    }

    fn add_radio_item(
        &mut self,
        menu: &gio::Menu,
        label: &str,
        key: &str,
        selected: bool,
        enabled: bool,
        f: Box<dyn Fn()>,
    ) {
        // Represent exclusive choice visually via stateful boolean action inside menu snapshot
        // (menu is rebuilt fresh on every open so checkmarks always reflect live state).
        let name = self.next_name("r");
        let act = gio::SimpleAction::new_stateful(&name, None, &selected.to_variant());
        act.set_enabled(enabled);
        act.connect_activate(move |_, _| f());
        self.group.add_action(&act);
        let item = gio::MenuItem::new(
            Some(&Self::format_label(label, key)),
            Some(&format!("m.{name}")),
        );
        menu.append_item(&item);
    }

    fn add_tracks(&mut self, menu: &gio::Menu, p: &Rc<Player>, kind: &'static str, with_off: bool) {
        let has = p.has_file();
        let tracks = p.tracks_of_type(kind);
        let any_selected = tracks
            .iter()
            .any(|t| t.map_bool("selected").unwrap_or(false));
        if with_off {
            let pc = Rc::clone(p);
            self.add_radio_item(
                menu,
                "Off",
                "",
                !any_selected,
                has,
                Box::new(move || pc.set_track_off(kind)),
            );
        }
        for track in &tracks {
            let tid = track.map_i64("id").unwrap_or(0);
            let sel = track.map_bool("selected").unwrap_or(false);
            let lbl = track_label(track);
            let pc = Rc::clone(p);
            self.add_radio_item(
                menu,
                &lbl,
                "",
                sel,
                true,
                Box::new(move || pc.set_track_id(kind, tid)),
            );
        }
        if tracks.is_empty() && !with_off {
            let dummy = self.next_name("none");
            let act = gio::SimpleAction::new(&dummy, None);
            act.set_enabled(false);
            self.group.add_action(&act);
            menu.append(Some("(none)"), Some(&format!("m.{dummy}")));
        }
    }
}

pub fn build_main_menu(p: &Rc<Player>) -> (gio::Menu, gio::SimpleActionGroup) {
    let mut b = MenuBuilder::new();
    let has = p.has_file();
    let pl_count = p.playlist.count();
    let s = p.settings.borrow().clone();
    let root = gio::Menu::new();

    // Section 1: Open / Recent / Close
    let s1 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &s1,
        "Open File(s)...",
        "F3",
        true,
        Box::new(move || pc.open_files_dialog(false)),
    );

    let open_sub = gio::Menu::new();
    let o1 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &o1,
        "Open File(s)...",
        "Ctrl+O",
        true,
        Box::new(move || pc.open_files_dialog(false)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &o1,
        "Open Folder...",
        "F2",
        true,
        Box::new(move || pc.open_folder_dialog(false)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &o1,
        "Open URL...",
        "Ctrl+U",
        true,
        Box::new(move || pc.open_url_dialog()),
    );
    open_sub.append_section(None, &o1);
    let o2 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &o2,
        "Load Subtitle...",
        "Alt+O",
        has,
        Box::new(move || pc.load_subtitle_dialog()),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &o2,
        "Load External Audio...",
        "",
        has,
        Box::new(move || pc.load_audio_dialog()),
    );
    open_sub.append_section(None, &o2);
    s1.append_submenu(Some("Open"), &open_sub);

    let recent_sub = gio::Menu::new();
    if !s.recent.is_empty() {
        let r1 = gio::Menu::new();
        for (i, path) in s.recent.iter().take(20).enumerate() {
            let lbl = format!("{}. {}", i + 1, title_of(path));
            let path_c = path.clone();
            let pc = Rc::clone(p);
            b.add_item(
                &r1,
                &lbl,
                "",
                true,
                Box::new(move || pc.open_paths(std::slice::from_ref(&path_c), false)),
            );
        }
        recent_sub.append_section(None, &r1);
    }
    let r2 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &r2,
        "Clear Recent Files",
        "",
        !s.recent.is_empty(),
        Box::new(move || pc.clear_recent()),
    );
    recent_sub.append_section(None, &r2);
    s1.append_submenu(Some("Recent Files"), &recent_sub);

    let pc = Rc::clone(p);
    b.add_item(
        &s1,
        "Close Playback",
        "F4",
        has,
        Box::new(move || pc.stop(true)),
    );
    root.append_section(None, &s1);

    // Section 2: Playback, Subtitles, Video, Audio, Misc
    let s2 = gio::Menu::new();

    // -- Playback --
    let pb = gio::Menu::new();
    let pb1 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &pb1,
        "Play / Pause",
        "Space",
        has || pl_count > 0,
        Box::new(move || pc.toggle_pause()),
    );
    let pc = Rc::clone(p);
    b.add_item(&pb1, "Stop", "F4", has, Box::new(move || pc.stop(true)));
    let pc = Rc::clone(p);
    b.add_item(
        &pb1,
        "Previous File",
        "PgUp",
        pl_count > 1,
        Box::new(move || pc.prev_file()),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &pb1,
        "Next File",
        "PgDn",
        pl_count > 1,
        Box::new(move || pc.next_file()),
    );
    pb.append_section(None, &pb1);

    let pb2 = gio::Menu::new();
    let jmp = gio::Menu::new();
    let j1 = gio::Menu::new();
    for (lbl, key, amt) in [
        (
            format!("Back {} sec", s.seek_small),
            "Left",
            -f64::from(s.seek_small),
        ),
        (
            format!("Forward {} sec", s.seek_small),
            "Right",
            f64::from(s.seek_small),
        ),
        (
            format!("Back {} sec", s.seek_medium),
            "Ctrl+Left",
            -f64::from(s.seek_medium),
        ),
        (
            format!("Forward {} sec", s.seek_medium),
            "Ctrl+Right",
            f64::from(s.seek_medium),
        ),
        (
            format!("Back {} sec", s.seek_large),
            "Shift+Left",
            -f64::from(s.seek_large),
        ),
        (
            format!("Forward {} sec", s.seek_large),
            "Shift+Right",
            f64::from(s.seek_large),
        ),
        (
            format!("Back {} sec", s.seek_huge),
            "Ctrl+Alt+Left",
            -f64::from(s.seek_huge),
        ),
        (
            format!("Forward {} sec", s.seek_huge),
            "Ctrl+Alt+Right",
            f64::from(s.seek_huge),
        ),
    ] {
        let pc = Rc::clone(p);
        b.add_item(&j1, &lbl, key, has, Box::new(move || pc.seek_rel(amt)));
    }
    jmp.append_section(None, &j1);
    let j2 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &j2,
        "Jump to Beginning",
        "Backspace",
        has,
        Box::new(move || pc.seek_abs(0.0)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &j2,
        "Go to Time...",
        "G",
        has,
        Box::new(move || pc.open_goto_dialog()),
    );
    jmp.append_section(None, &j2);
    let j3 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &j3,
        "Previous Subtitle Line",
        "",
        has,
        Box::new(move || pc.sub_seek(-1)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &j3,
        "Next Subtitle Line",
        "",
        has,
        Box::new(move || pc.sub_seek(1)),
    );
    jmp.append_section(None, &j3);
    pb2.append_submenu(Some("Jump"), &jmp);

    let sp = gio::Menu::new();
    let sp1 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &sp1,
        "Faster",
        "C",
        true,
        Box::new(move || pc.change_speed(0.1)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &sp1,
        "Slower",
        "X",
        true,
        Box::new(move || pc.change_speed(-0.1)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &sp1,
        "Normal",
        "Z",
        true,
        Box::new(move || pc.toggle_speed_reset()),
    );
    sp.append_section(None, &sp1);
    let sp2 = gio::Menu::new();
    let cur_speed = p.engine.cached_f64("speed", 1.0);
    for &val in SPEEDS {
        let pc = Rc::clone(p);
        b.add_radio_item(
            &sp2,
            &format!("{val}x"),
            "",
            (cur_speed - val).abs() < 0.005,
            true,
            Box::new(move || pc.set_speed(val)),
        );
    }
    sp.append_section(None, &sp2);
    pb2.append_submenu(Some("Speed"), &sp);

    let fr = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &fr,
        "Next Frame",
        "F",
        has,
        Box::new(move || pc.frame_step(1)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &fr,
        "Previous Frame",
        "D",
        has,
        Box::new(move || pc.frame_step(-1)),
    );
    pb2.append_submenu(Some("Frame Step"), &fr);

    let ab = gio::Menu::new();
    let ab1 = gio::Menu::new();
    let (pa, pb_pt) = p.ab_points();
    let a_lbl = match pa {
        Some(t) => format!("Set Start Point (A)   {}", fmt_time(t)),
        None => "Set Start Point (A)".to_string(),
    };
    let b_lbl = match pb_pt {
        Some(t) => format!("Set End Point (B)   {}", fmt_time(t)),
        None => "Set End Point (B)".to_string(),
    };
    let pc = Rc::clone(p);
    b.add_item(&ab1, &a_lbl, "[", has, Box::new(move || pc.ab_set("a")));
    let pc = Rc::clone(p);
    b.add_item(&ab1, &b_lbl, "]", has, Box::new(move || pc.ab_set("b")));
    ab.append_section(None, &ab1);
    let ab2 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &ab2,
        "Clear A-B Repeat",
        "\\",
        has && (pa.is_some() || pb_pt.is_some()),
        Box::new(move || pc.ab_clear()),
    );
    ab.append_section(None, &ab2);
    pb2.append_submenu(Some("A-B Repeat"), &ab);

    let chapters = p.chapters();
    if !chapters.is_empty() {
        let ch = gio::Menu::new();
        let ch1 = gio::Menu::new();
        let cur_ch = p.engine.cached_i64("chapter", -1);
        for (i, (time, title)) in chapters.iter().enumerate() {
            let lbl = format!(
                "{}. {}   {}",
                i + 1,
                if title.is_empty() {
                    format!("Chapter {}", i + 1)
                } else {
                    title.clone()
                },
                fmt_time(*time)
            );
            let pc = Rc::clone(p);
            b.add_radio_item(
                &ch1,
                &lbl,
                "",
                i as i64 == cur_ch,
                true,
                Box::new(move || pc.set_chapter(i as i64)),
            );
        }
        ch.append_section(None, &ch1);
        let ch2 = gio::Menu::new();
        let pc = Rc::clone(p);
        b.add_item(
            &ch2,
            "Previous Chapter",
            "Shift+PgUp",
            true,
            Box::new(move || pc.chapter_step(-1)),
        );
        let pc = Rc::clone(p);
        b.add_item(
            &ch2,
            "Next Chapter",
            "Shift+PgDn",
            true,
            Box::new(move || pc.chapter_step(1)),
        );
        ch.append_section(None, &ch2);
        pb2.append_submenu(Some("Chapters"), &ch);
    }
    pb.append_section(None, &pb2);

    let pb3 = gio::Menu::new();
    let rp = gio::Menu::new();
    for (lbl, mode) in [("Off", "off"), ("Current File", "one"), ("Playlist", "all")] {
        let pc = Rc::clone(p);
        b.add_radio_item(
            &rp,
            lbl,
            "",
            s.repeat == mode,
            true,
            Box::new(move || pc.set_repeat(mode)),
        );
    }
    pb3.append_submenu(Some("Repeat"), &rp);
    let pc = Rc::clone(p);
    b.add_check(
        &pb3,
        "Shuffle",
        "",
        s.shuffle,
        true,
        Box::new(move || pc.toggle_shuffle()),
    );
    let pc = Rc::clone(p);
    b.add_check(
        &pb3,
        "Remember Playback Position",
        "",
        s.resume,
        true,
        Box::new(move || pc.toggle_resume()),
    );
    pb.append_section(None, &pb3);
    s2.append_submenu(Some("Playback"), &pb);

    // -- Subtitles --
    let sub = gio::Menu::new();
    let su1 = gio::Menu::new();
    let sub_vis = p.engine.cached_bool("sub-visibility", true);
    let pc = Rc::clone(p);
    b.add_check(
        &su1,
        "Show Subtitles",
        "Alt+H",
        sub_vis,
        true,
        Box::new(move || pc.toggle_sub_visibility()),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &su1,
        "Load Subtitle...",
        "Alt+O",
        has,
        Box::new(move || pc.load_subtitle_dialog()),
    );
    sub.append_section(None, &su1);

    let su2 = gio::Menu::new();
    b.add_tracks(&su2, p, "sub", true);
    sub.append_section(None, &su2);

    let su3 = gio::Menu::new();
    let sec = gio::Menu::new();
    let sec_sid = p.engine.cached("secondary-sid").as_i64();
    let pc = Rc::clone(p);
    b.add_radio_item(
        &sec,
        "Off",
        "",
        sec_sid.is_none(),
        has,
        Box::new(move || pc.set_secondary_sub_off()),
    );
    for track in p.tracks_of_type("sub") {
        let tid = track.map_i64("id").unwrap_or(0);
        let lbl = track_label(&track);
        let pc = Rc::clone(p);
        b.add_radio_item(
            &sec,
            &lbl,
            "",
            sec_sid == Some(tid),
            has,
            Box::new(move || pc.set_secondary_sub_id(tid)),
        );
    }
    su3.append_submenu(Some("Secondary Subtitle"), &sec);

    let sy = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &sy,
        "0.5 sec Faster",
        ",",
        has,
        Box::new(move || pc.sub_delay(Some(-0.5))),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &sy,
        "0.5 sec Slower",
        ".",
        has,
        Box::new(move || pc.sub_delay(Some(0.5))),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &sy,
        "Reset Sync",
        "/",
        has,
        Box::new(move || pc.sub_delay(None)),
    );
    su3.append_submenu(Some("Subtitle Sync"), &sy);

    let sz = gio::Menu::new();
    let sz1 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &sz1,
        "Larger",
        "Alt+PgUp",
        true,
        Box::new(move || pc.sub_scale(0.1)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &sz1,
        "Smaller",
        "Alt+PgDn",
        true,
        Box::new(move || pc.sub_scale(-0.1)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &sz1,
        "Move Up",
        "Alt+Up",
        true,
        Box::new(move || pc.sub_move(-1)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &sz1,
        "Move Down",
        "Alt+Down",
        true,
        Box::new(move || pc.sub_move(1)),
    );
    sz.append_section(None, &sz1);
    let sz2 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(&sz2, "Reset", "", true, Box::new(move || pc.sub_reset()));
    sz.append_section(None, &sz2);
    su3.append_submenu(Some("Size and Position"), &sz);

    let en = gio::Menu::new();
    for &(lbl, cp) in ENCODINGS {
        let pc = Rc::clone(p);
        b.add_radio_item(
            &en,
            lbl,
            "",
            s.sub_codepage == cp,
            true,
            Box::new(move || pc.set_sub_codepage(cp)),
        );
    }
    su3.append_submenu(Some("Encoding"), &en);
    sub.append_section(None, &su3);

    let su4 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &su4,
        "Subtitle Settings...",
        "",
        true,
        Box::new(move || pc.show_preferences(Some("Subtitles"))),
    );
    sub.append_section(None, &su4);
    s2.append_submenu(Some("Subtitles"), &sub);

    // -- Video --
    let vid = gio::Menu::new();
    let v1 = gio::Menu::new();
    let ar = gio::Menu::new();
    let cur_ar = p.aspect_name.borrow().clone();
    for &(lbl, val) in ASPECTS {
        let pc = Rc::clone(p);
        b.add_radio_item(
            &ar,
            lbl,
            "",
            cur_ar == lbl,
            true,
            Box::new(move || pc.set_aspect(lbl, val)),
        );
    }
    v1.append_submenu(Some("Aspect Ratio"), &ar);

    let dm = gio::Menu::new();
    let cur_dm = p.display_mode.borrow().clone();
    for (lbl, mode) in [
        ("Keep Aspect Ratio", "fit"),
        ("Fill Window (Crop)", "fill"),
        ("Stretch to Window", "stretch"),
        ("Original Size", "original"),
    ] {
        let pc = Rc::clone(p);
        b.add_radio_item(
            &dm,
            lbl,
            "",
            cur_dm == mode,
            true,
            Box::new(move || pc.set_display_mode(mode)),
        );
    }
    v1.append_submenu(Some("Frame Size"), &dm);

    let zm = gio::Menu::new();
    let z1 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &z1,
        "Zoom In",
        "Num 9",
        true,
        Box::new(move || pc.zoom(0.1)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &z1,
        "Zoom Out",
        "Num 1",
        true,
        Box::new(move || pc.zoom(-0.1)),
    );
    zm.append_section(None, &z1);
    let z2 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &z2,
        "Move Left",
        "Num 4",
        true,
        Box::new(move || pc.pan(-0.02, 0.0)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &z2,
        "Move Right",
        "Num 6",
        true,
        Box::new(move || pc.pan(0.02, 0.0)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &z2,
        "Move Up",
        "Num 8",
        true,
        Box::new(move || pc.pan(0.0, -0.02)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &z2,
        "Move Down",
        "Num 2",
        true,
        Box::new(move || pc.pan(0.0, 0.02)),
    );
    zm.append_section(None, &z2);
    let z3 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &z3,
        "Reset",
        "Num 5",
        true,
        Box::new(move || pc.reset_geometry()),
    );
    zm.append_section(None, &z3);
    v1.append_submenu(Some("Pan & Scan"), &zm);

    let ro = gio::Menu::new();
    let r1 = gio::Menu::new();
    let rot = p.engine.cached_i64("video-rotate", 0);
    for deg in [0_i64, 90, 180, 270] {
        let pc = Rc::clone(p);
        b.add_radio_item(
            &r1,
            &format!("{deg}°"),
            "",
            rot == deg,
            true,
            Box::new(move || pc.rotate(Some(deg))),
        );
    }
    ro.append_section(None, &r1);
    let r2 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &r2,
        "Rotate 90° Clockwise",
        "Alt+K",
        true,
        Box::new(move || pc.rotate(None)),
    );
    let (hflip, vflip) = p.flips();
    let pc = Rc::clone(p);
    b.add_check(
        &r2,
        "Flip Horizontally",
        "Ctrl+Z",
        hflip,
        true,
        Box::new(move || pc.toggle_flip("hflip")),
    );
    let pc = Rc::clone(p);
    b.add_check(
        &r2,
        "Flip Vertically",
        "Ctrl+V",
        vflip,
        true,
        Box::new(move || pc.toggle_flip("vflip")),
    );
    ro.append_section(None, &r2);
    v1.append_submenu(Some("Rotate and Flip"), &ro);

    let im = gio::Menu::new();
    let i1 = gio::Menu::new();
    for (lbl, prop, k_minus, k_plus) in [
        ("Brightness", "brightness", "W", "E"),
        ("Contrast", "contrast", "R", "T"),
        ("Saturation", "saturation", "Y", "U"),
        ("Hue", "hue", "I", "O"),
    ] {
        let pc = Rc::clone(p);
        b.add_item(
            &i1,
            &format!("{lbl} -"),
            k_minus,
            true,
            Box::new(move || pc.image_adjust(prop, -1)),
        );
        let pc = Rc::clone(p);
        b.add_item(
            &i1,
            &format!("{lbl} +"),
            k_plus,
            true,
            Box::new(move || pc.image_adjust(prop, 1)),
        );
    }
    im.append_section(None, &i1);
    let i2 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(&i2, "Reset", "Q", true, Box::new(move || pc.image_reset()));
    im.append_section(None, &i2);
    v1.append_submenu(Some("Image Adjustments"), &im);
    vid.append_section(None, &v1);

    let v2 = gio::Menu::new();
    let deint = p.engine.cached_bool("deinterlace", false);
    let pc = Rc::clone(p);
    b.add_check(
        &v2,
        "Deinterlace",
        "",
        deint,
        true,
        Box::new(move || pc.toggle_deinterlace()),
    );

    let hw = gio::Menu::new();
    let hw1 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_radio_item(
        &hw1,
        "Use Hardware Decoding",
        "",
        s.hwdec,
        true,
        Box::new(move || pc.set_hwdec(true)),
    );
    let pc = Rc::clone(p);
    b.add_radio_item(
        &hw1,
        "Software Decoding",
        "",
        !s.hwdec,
        true,
        Box::new(move || pc.set_hwdec(false)),
    );
    hw.append_section(None, &hw1);
    let hw2 = gio::Menu::new();
    let active_hw = p
        .engine
        .cached_str("hwdec-current")
        .filter(|v| !v.is_empty() && v != "no")
        .unwrap_or_else(|| "none (software)".to_string());
    let act_name = b.next_name("hwstat");
    let act = gio::SimpleAction::new(&act_name, None);
    act.set_enabled(false);
    b.group.add_action(&act);
    hw2.append(
        Some(&format!("Active: {active_hw}")),
        Some(&format!("m.{act_name}")),
    );
    hw.append_section(None, &hw2);
    v2.append_submenu(Some("Hardware Acceleration"), &hw);

    let non_art_videos = p
        .tracks_of_type("video")
        .into_iter()
        .filter(|t| !t.map_bool("albumart").unwrap_or(false))
        .count();
    if non_art_videos > 1 {
        let vt = gio::Menu::new();
        b.add_tracks(&vt, p, "video", false);
        v2.append_submenu(Some("Video Track"), &vt);
    }
    vid.append_section(None, &v2);
    s2.append_submenu(Some("Video"), &vid);

    // -- Audio --
    let aud = gio::Menu::new();
    let a1 = gio::Menu::new();
    let st = gio::Menu::new();
    b.add_tracks(&st, p, "audio", false);
    a1.append_submenu(Some("Select Audio Stream"), &st);
    let pc = Rc::clone(p);
    b.add_item(
        &a1,
        "Load External Audio...",
        "",
        has,
        Box::new(move || pc.load_audio_dialog()),
    );
    aud.append_section(None, &a1);

    let a2 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &a2,
        "Volume Up",
        "Up",
        true,
        Box::new(move || pc.volume_step(1)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &a2,
        "Volume Down",
        "Down",
        true,
        Box::new(move || pc.volume_step(-1)),
    );
    let muted = p.engine.cached_bool("mute", false);
    let pc = Rc::clone(p);
    b.add_check(
        &a2,
        "Mute",
        "M",
        muted,
        true,
        Box::new(move || pc.toggle_mute()),
    );
    aud.append_section(None, &a2);

    let a3 = gio::Menu::new();
    let asy = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &asy,
        "0.05 sec Faster",
        "Shift+,",
        has,
        Box::new(move || pc.audio_delay(Some(-0.05))),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &asy,
        "0.05 sec Slower",
        "Shift+.",
        has,
        Box::new(move || pc.audio_delay(Some(0.05))),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &asy,
        "Reset Sync",
        "Shift+/",
        has,
        Box::new(move || pc.audio_delay(None)),
    );
    a3.append_submenu(Some("Audio Sync"), &asy);

    let dv = gio::Menu::new();
    let cur_dev = p
        .engine
        .cached_str("audio-device")
        .unwrap_or_else(|| "auto".to_string());
    if let Some(list) = p.engine.cached("audio-device-list").as_array() {
        for dev in list {
            let name = dev.map_str("name").unwrap_or("auto").to_string();
            let desc = if name == "auto" {
                "Auto (system default)".to_string()
            } else {
                dev.map_str("description").unwrap_or(&name).to_string()
            };
            let sel = name == cur_dev;
            let pc = Rc::clone(p);
            b.add_radio_item(
                &dv,
                &desc,
                "",
                sel,
                true,
                Box::new(move || pc.set_audio_device(&name)),
            );
        }
    } else {
        let pc = Rc::clone(p);
        b.add_radio_item(
            &dv,
            "Auto (system default)",
            "",
            true,
            true,
            Box::new(move || pc.set_audio_device("auto")),
        );
    }
    a3.append_submenu(Some("Output Device"), &dv);

    let norm = p.normalize.get();
    let pc = Rc::clone(p);
    b.add_check(
        &a3,
        "Normalize Volume",
        "",
        norm,
        true,
        Box::new(move || pc.toggle_normalize()),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &a3,
        "Equalizer...",
        "F7",
        true,
        Box::new(move || pc.show_control_panel(Some("Audio"))),
    );
    aud.append_section(None, &a3);
    s2.append_submenu(Some("Audio"), &aud);

    // -- Misc --
    let misc = gio::Menu::new();
    let m1 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &m1,
        "Save Current Frame",
        "Ctrl+E",
        has,
        Box::new(move || pc.screenshot("video", false)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &m1,
        "Save Current Frame (With Subtitles)",
        "Ctrl+Alt+E",
        has,
        Box::new(move || pc.screenshot("subtitles", false)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &m1,
        "Copy Current Frame",
        "Ctrl+C",
        has,
        Box::new(move || pc.screenshot("video", true)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &m1,
        "Copy Current Frame (With Subtitles)",
        "Ctrl+Alt+C",
        has,
        Box::new(move || pc.screenshot("subtitles", true)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &m1,
        "Open Screenshot Folder",
        "",
        true,
        Box::new(move || pc.open_screenshot_folder()),
    );
    misc.append_section(None, &m1);

    let m2 = gio::Menu::new();
    let ot = gio::Menu::new();
    for (lbl, mode) in [
        ("Never", "never"),
        ("Always", "always"),
        ("While Playing", "playing"),
    ] {
        let pc = Rc::clone(p);
        b.add_radio_item(
            &ot,
            lbl,
            "",
            s.on_top == mode,
            true,
            Box::new(move || pc.set_on_top(mode)),
        );
    }
    m2.append_submenu(Some("On Top"), &ot);

    let ui_sub = gio::Menu::new();
    let cur_style = p.ui_style();
    for (lbl, st) in [
        ("Classic (PotPlayer Style)", crate::skin::UiStyle::Classic),
        ("New (iOS/macOS Style)", crate::skin::UiStyle::Modern),
    ] {
        let pc = Rc::clone(p);
        b.add_radio_item(
            &ui_sub,
            lbl,
            "",
            cur_style == st,
            true,
            Box::new(move || {
                pc.set_ui_style(st);
                let mut s = pc.settings.borrow_mut();
                s.ui_style = st.as_str().to_string();
                s.ui_style_chosen = true;
                s.mark_dirty();
                s.save_if_dirty();
            }),
        );
    }
    m2.append_submenu(Some("Interface Style"), &ui_sub);

    let pc = Rc::clone(p);
    b.add_check(
        &m2,
        "Playback Information (OSD)",
        "Tab",
        p.info_visible.get(),
        true,
        Box::new(move || pc.toggle_info()),
    );
    misc.append_section(None, &m2);
    s2.append_submenu(Some("Misc"), &misc);
    root.append_section(None, &s2);

    // Section 3: Window Size / Full Screen
    let s3 = gio::Menu::new();
    let ws = gio::Menu::new();
    let ws1 = gio::Menu::new();
    for (pct, key) in [(50, "1"), (100, "2"), (150, "3"), (200, "4")] {
        let pc = Rc::clone(p);
        b.add_item(
            &ws1,
            &format!("{pct}%"),
            key,
            has,
            Box::new(move || pc.set_window_scale(pct)),
        );
    }
    ws.append_section(None, &ws1);
    let ws2 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_check(
        &ws2,
        "Fit Window to Video on Open",
        "",
        s.autofit,
        true,
        Box::new(move || pc.toggle_autofit()),
    );
    ws.append_section(None, &ws2);
    s3.append_submenu(Some("Window Size"), &ws);
    let pc = Rc::clone(p);
    b.add_check(
        &s3,
        "Full Screen",
        "Enter",
        p.is_fullscreen(),
        true,
        Box::new(move || pc.toggle_fullscreen()),
    );
    root.append_section(None, &s3);

    // Section 4: Dialogs
    let s4 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(
        &s4,
        "Preferences...",
        "F5",
        true,
        Box::new(move || pc.show_preferences(None)),
    );
    let pc = Rc::clone(p);
    b.add_check(
        &s4,
        "Playlist...",
        "F6",
        p.playlist_visible.get(),
        true,
        Box::new(move || pc.toggle_playlist()),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &s4,
        "Control Panel...",
        "F7",
        true,
        Box::new(move || pc.show_control_panel(None)),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &s4,
        "Playback/System Info...",
        "Ctrl+F1",
        true,
        Box::new(move || pc.show_media_info()),
    );
    let pc = Rc::clone(p);
    b.add_item(
        &s4,
        "About...",
        "F1",
        true,
        Box::new(move || pc.show_about()),
    );
    root.append_section(None, &s4);

    // Section 5: Exit
    let s5 = gio::Menu::new();
    let pc = Rc::clone(p);
    b.add_item(&s5, "Exit", "Alt+F4", true, Box::new(move || pc.quit()));
    root.append_section(None, &s5);

    (root, b.group)
}

pub fn build_track_menu(p: &Rc<Player>, kind: &'static str) -> (gio::Menu, gio::SimpleActionGroup) {
    let mut b = MenuBuilder::new();
    let root = gio::Menu::new();
    let s1 = gio::Menu::new();
    b.add_tracks(&s1, p, kind, kind == "sub");
    root.append_section(None, &s1);
    if kind == "sub" {
        let s2 = gio::Menu::new();
        let pc = Rc::clone(p);
        b.add_item(
            &s2,
            "Load Subtitle...",
            "Alt+O",
            p.has_file(),
            Box::new(move || pc.load_subtitle_dialog()),
        );
        root.append_section(None, &s2);
    }
    (root, b.group)
}
