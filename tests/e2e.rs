//! End-to-end test suite porting `tests/smoke.py` and verifying Outplayer features in-process.
//!
//! Run with:
//!   xvfb-run -a -s "-screen 0 1920x1080x24" env GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 \
//!     cargo test --features e2e --test e2e -- --test-threads=1 --nocapture

#![cfg(feature = "e2e")]

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use outplayer::app::Player;
use outplayer::input::Action;
use outplayer::settings::Settings;

fn ffmpeg(args: &[&str]) {
    let status = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-y"])
        .args(args)
        .status()
        .expect("ffmpeg");
    assert!(status.success(), "ffmpeg failed: {args:?}");
}

fn make_media(dir: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let one = dir.join("Show.S01E01.mp4");
    let two = dir.join("Show.S01E02.mp4");
    let one_s = one.to_string_lossy().into_owned();
    let two_s = two.to_string_lossy().into_owned();
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc2=size=1280x720:rate=24:duration=30",
        "-f",
        "lavfi",
        "-i",
        "sine=frequency=440:duration=30",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-crf",
        "30",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-shortest",
        &one_s,
    ]);
    ffmpeg(&[
        "-f",
        "lavfi",
        "-i",
        "smptebars=size=960x540:rate=30:duration=8",
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-pix_fmt",
        "yuv420p",
        &two_s,
    ]);
    let utf8_sub = dir.join("Show.S01E01.srt");
    fs::write(&utf8_sub, "1\n00:00:00,200 --> 00:00:29,000\nسلام — hello\n")
        .expect("write utf8 sub");

    // CP1256 bytes for "سلام دنبا"
    let legacy = dir.join("legacy.srt");
    let mut bytes = b"1\n00:00:00,200 --> 00:00:29,000\n".to_vec();
    bytes.extend_from_slice(&[0xd3, 0xe1, 0xc7, 0xe3, 0x20, 0xcf, 0xe4, 0xc8, 0xc7, b'\n']);
    fs::write(&legacy, bytes).expect("write legacy sub");

    (one, two, legacy)
}

fn stripes_count(p: &Player) -> usize {
    let Some((w, h, rgba)) = p.gl.grab_rgba_framebuffer() else {
        return 999;
    };
    let x = ((w as f64) * 0.07) as usize;
    let mut prev_luma: Option<i32> = None;
    let mut transitions = 0_usize;
    for y in 0..(h as usize) {
        let idx = (y * w as usize + x) * 4;
        if idx + 2 >= rgba.len() {
            break;
        }
        let luma = (i32::from(rgba[idx]) * 299
            + i32::from(rgba[idx + 1]) * 587
            + i32::from(rgba[idx + 2]) * 114)
            / 1000;
        if let Some(prev) = prev_luma
            && (luma - prev).abs() > 60
        {
            transitions += 1;
        }
        prev_luma = Some(luma);
    }
    transitions
}

fn pump_until<F>(mut cond: F, timeout_secs: u64) -> bool
where
    F: FnMut() -> bool,
{
    let ctx = glib::MainContext::default();
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    while Instant::now() < deadline {
        for _ in 0..32 {
            if !ctx.iteration(false) {
                break;
            }
        }
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    for _ in 0..32 {
        if !ctx.iteration(false) {
            break;
        }
    }
    cond()
}

fn pump_ms(ms: u64) {
    let ctx = glib::MainContext::default();
    let deadline = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < deadline {
        for _ in 0..32 {
            if !ctx.iteration(false) {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

#[test]
fn full_smoke_test() {
    let work = tempfile::Builder::new()
        .prefix("outplayer-smoke-")
        .tempdir()
        .expect("tempdir");
    let cfg_dir = work.path().join("config/outplayer");
    let cfg_path = cfg_dir.join("settings.json");
    let (one, two, legacy) = make_media(work.path());
    let one_s = one.to_string_lossy().into_owned();
    let two_s = two.to_string_lossy().into_owned();
    let legacy_s = legacy.to_string_lossy().into_owned();

    let app = gtk4::Application::builder()
        .application_id("io.github.outplayer.E2E")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_startup(|_| {
        if let Some(s) = gtk4::Settings::default() {
            s.set_gtk_application_prefer_dark_theme(true);
        }
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(include_str!("../src/style.css"));
        if let Some(display) = gdk4::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });

    let failed: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let finished = Rc::new(Cell::new(false));
    let failed_c = Rc::clone(&failed);
    let finished_c = Rc::clone(&finished);

    app.connect_activate(move |app| {
        let check = |name: &str, cond: bool, detail: String| {
            if cond {
                println!("PASS  {name}");
            } else {
                println!("FAIL  {name}  ::  {detail}");
                failed_c.borrow_mut().push(name.to_string());
            }
        };

        let mut settings = Settings::load(cfg_path.clone());
        check(
            "default sub_font is IRANSansX Medium",
            settings.sub_font == "IRANSansX Medium",
            format!("got {:?}", settings.sub_font),
        );
        check(
            "default sub_size is 44",
            settings.sub_size == 44,
            format!("got {}", settings.sub_size),
        );
        check(
            "default ui_style is classic and not chosen",
            settings.ui_style == "classic" && !settings.ui_style_chosen,
            format!(
                "style={} chosen={}",
                settings.ui_style, settings.ui_style_chosen
            ),
        );
        settings.screenshot_dir = work.path().join("shots").to_string_lossy().into_owned();
        let p = Player::new(app, settings, true, false).expect("Player::new");
        p.window.present();

        check(
            "gl initialized",
            pump_until(|| p.gl.is_ready(), 15),
            String::new(),
        );
        check(
            "idle: logo shown, nothing loaded",
            p.logo.widget.is_visible() && !p.has_file(),
            String::new(),
        );

        // Drag & drop hint checks (video, subtitle, Ctrl+append)
        let h_play = p.handle_drag_enter(std::slice::from_ref(&one_s), false);
        check(
            "drag enter video shows 'Drop to play'",
            h_play == "Drop to play" && p.osd.center_text() == "Drop to play",
            h_play.to_string(),
        );
        let h_sub = p.handle_drag_enter(std::slice::from_ref(&legacy_s), false);
        check(
            "drag enter subtitle shows 'Drop to load subtitle'",
            h_sub == "Drop to load subtitle" && p.osd.center_text() == "Drop to load subtitle",
            h_sub.to_string(),
        );
        let h_ctrl = p.handle_drag_enter(std::slice::from_ref(&one_s), true);
        check(
            "drag enter Ctrl+video shows 'Drop to add to playlist'",
            h_ctrl == "Drop to add to playlist" && p.osd.center_text() == "Drop to add to playlist",
            h_ctrl.to_string(),
        );
        // Drop first episode (should auto-queue second episode and load UTF-8 Persian subtitle).
        p.handle_drop(
            std::slice::from_ref(&one_s),
            p.window.width() / 2,
            p.window.height() / 2,
            false,
        );
        let started = pump_until(|| p.file_ready() && p.last_pos() > 0.8, 20);
        check(
            "opening video plays it",
            started && p.current_path.borrow().as_deref() == Some(one_s.as_str()),
            format!("pos={}", p.last_pos()),
        );
        if !started {
            println!("engine logs: {:?}", p.engine.log_lines.borrow());
            p.perform_shutdown();
            p.window.close();
            app.quit();
            finished_c.set(true);
            return;
        }
        check(
            "next episode is auto-queued",
            p.playlist.count() == 2,
            format!("count={}", p.playlist.count()),
        );
        let fitted = pump_until(|| p.video_size() == (1280, 720), 6);
        check(
            "window resized to video (1280x720)",
            fitted,
            format!("got {:?}", p.video_size()),
        );
        let utf8 = pump_until(
            || p.engine.cached_str("sub-text").as_deref() == Some("سلام — hello"),
            6,
        );
        check(
            "subtitle next to video loaded as UTF-8",
            utf8,
            format!("{:?}", p.engine.cached_str("sub-text")),
        );

        // Space pause/resume
        p.dispatch_action(Action::TogglePause);
        check(
            "Space pauses",
            pump_until(|| p.engine.cached_bool("pause", false), 3),
            String::new(),
        );
        p.dispatch_action(Action::TogglePause);
        pump_until(|| !p.engine.cached_bool("pause", true), 3);

        // Right seeks 5 s
        let before = p.last_pos();
        p.dispatch_action(Action::SeekSmallFwd);
        let sought = pump_until(
            || {
                let d = p.last_pos() - before;
                d > 3.5 && d < 9.5
            },
            5,
        );
        check(
            "Right seeks 5 s",
            sought,
            format!("before={before}, after={}", p.last_pos()),
        );

        // Down lowers volume to 95
        p.dispatch_action(Action::VolumeDown);
        check(
            "Down lowers volume to 95",
            pump_until(|| p.engine.cached_i64("volume", 0) == 95, 3),
            format!("{:?}", p.engine.cached("volume")),
        );

        // Subtitle delay . and reset /
        p.dispatch_action(Action::SubDelayFwd);
        check(
            ". delays subtitles by 0.5 s",
            pump_until(
                || (p.engine.cached_f64("sub-delay", 0.0) - 0.5).abs() < 0.01,
                3,
            ),
            format!("{:?}", p.engine.cached("sub-delay")),
        );
        p.dispatch_action(Action::SubDelayReset);
        pump_until(|| p.engine.cached_f64("sub-delay", 1.0).abs() < 0.01, 3);

        // Windows-1256 Persian subtitle decoding
        p.open_paths(std::slice::from_ref(&legacy_s), false);
        let decoded = pump_until(
            || {
                p.engine
                    .cached_str("sub-text")
                    .is_some_and(|t| t.starts_with("سلام د"))
            },
            6,
        );
        check(
            "Windows-1256 subtitle decoded as Persian",
            decoded,
            format!("{:?}", p.engine.cached_str("sub-text")),
        );

        // Fullscreen without chrome + bottom-edge hover reveal + Esc exit
        p.dispatch_action(Action::ToggleFullscreen);
        check(
            "Enter enters fullscreen without chrome",
            pump_until(|| p.is_fullscreen() && !p.ctrl.widget.is_visible(), 5),
            format!(
                "fs={} ctrl={}",
                p.is_fullscreen(),
                p.ctrl.widget.is_visible()
            ),
        );
        pump_ms(300);
        p.fs_mouse(p.window.width() / 2, p.window.height() - 2);
        check(
            "pointer at bottom edge reveals controls",
            pump_until(
                || p.ctrl.widget.is_visible() && p.seek.widget.is_visible(),
                3,
            ),
            String::new(),
        );
        p.dispatch_action(Action::ExitFullscreen);
        check(
            "Esc leaves fullscreen",
            pump_until(|| !p.is_fullscreen() && p.ctrl.widget.is_visible(), 5),
            String::new(),
        );

        // PgDn switches to second episode + framebuffer stripe check + refit
        p.dispatch_action(Action::NextFile);
        let switched = pump_until(
            || {
                p.current_path.borrow().as_deref() == Some(two_s.as_str())
                    && p.file_ready()
                    && p.last_pos() > 0.3
            },
            20,
        );
        check(
            "PgDn plays next file",
            switched,
            format!("path={:?} pos={}", p.current_path.borrow(), p.last_pos()),
        );
        pump_ms(500);
        let st = stripes_count(&p);
        check(
            "picture is clean after switching resolution",
            st <= 4,
            format!("stripes={st}"),
        );
        let refit = pump_until(|| p.video_size() == (960, 540), 6);
        check(
            "window refits to 960x540 after leaving fullscreen",
            refit,
            format!("got {:?}", p.video_size()),
        );

        // Screenshot to file
        p.dispatch_action(Action::ScreenshotVideo);
        let shots_dir = work.path().join("shots");
        let shot_ok = pump_until(
            || fs::read_dir(&shots_dir).is_ok_and(|mut rd| rd.next().is_some()),
            6,
        );
        check("screenshot saves PNG file", shot_ok, String::new());

        // End of playlist stops and shows logo
        p.engine.cmd(&["seek", "7.5", "absolute"]);
        check(
            "end of playlist stops and shows logo",
            pump_until(|| !p.has_file() && p.logo.widget.is_visible(), 15),
            String::new(),
        );

        // Resume position remembered across Stop + Play
        p.play_row(0, false);
        pump_until(|| p.file_ready(), 20);
        p.engine.cmd(&["seek", "12", "absolute"]);
        pump_until(|| p.last_pos() >= 11.5, 10);
        p.dispatch_action(Action::Stop);
        pump_until(|| !p.has_file(), 5);
        p.dispatch_action(Action::TogglePause);
        let resumed = pump_until(|| p.file_ready() && p.last_pos() > 11.0, 20);
        check(
            "playback position is remembered",
            resumed && p.last_pos() < 20.0,
            format!("pos={}", p.last_pos()),
        );

        // 10,000-entry playlist insertion timing (< 1 s)
        let many: Vec<String> = (0..10_000)
            .map(|i| format!("/tmp/item_{i:05}.mkv"))
            .collect();
        let t0 = Instant::now();
        p.playlist.set_items(&many);
        let elapsed = t0.elapsed();
        println!("INFO  10,000 playlist items inserted in {:?}", elapsed);
        check(
            "10,000 playlist items insert in < 1 s",
            elapsed < Duration::from_secs(1) && p.playlist.count() == 10_000,
            format!("elapsed={elapsed:?}"),
        );

        // Control panel opens and closes cleanly
        p.show_control_panel(Some("Video"));
        pump_ms(100);

        // Dual UI style switching (Classic <-> Modern glassmorphism)
        p.set_ui_style(outplayer::skin::UiStyle::Modern);
        pump_ms(200);
        check(
            "modern style switches cleanly",
            p.ui_style() == outplayer::skin::UiStyle::Modern
                && p.window.has_css_class("outplayer-modern")
                && !p.title.widget.is_visible()
                && !p.ctrl.widget.is_visible()
                && p.modern_top.widget.is_visible()
                && p.modern_bottom.widget.is_visible(),
            String::new(),
        );
        // Verify Modern slide-down hide & bottom-edge reveal
        p.set_modern_hud_targets(false, false, false);
        pump_ms(80);
        check(
            "modern fullscreen HUD hides cleanly",
            !p.modern_bottom.widget.is_visible() && !p.modern_top.widget.is_visible(),
            String::new(),
        );
        p.set_modern_hud_targets(false, true, false);
        pump_ms(80);
        check(
            "modern bottom edge reveals control deck",
            p.modern_bottom.widget.is_visible() && !p.modern_top.widget.is_visible(),
            String::new(),
        );
        p.set_modern_hud_targets(true, true, false);
        pump_ms(80);
        p.set_ui_style(outplayer::skin::UiStyle::Classic);
        pump_ms(150);
        check(
            "classic style restores cleanly",
            p.ui_style() == outplayer::skin::UiStyle::Classic
                && !p.window.has_css_class("outplayer-modern")
                && p.title.widget.is_visible()
                && p.ctrl.widget.is_visible()
                && !p.modern_top.widget.is_visible()
                && !p.modern_bottom.widget.is_visible(),
            String::new(),
        );

        // Optional visual verification screenshot capture when OUTPLAYER_SHOT_DIR is set.
        if let Ok(shot_dir) = std::env::var("OUTPLAYER_SHOT_DIR")
            && !shot_dir.is_empty()
        {
            let dir_p = PathBuf::from(&shot_dir);
            let _ = fs::create_dir_all(&dir_p);
            let grab = |name: &str| {
                pump_ms(500);
                let out = dir_p.join(name);
                let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".into());
                let st = Command::new("ffmpeg")
                    .args([
                        "-nostdin",
                        "-v",
                        "error",
                        "-y",
                        "-f",
                        "x11grab",
                        "-video_size",
                        "1320x740",
                        "-i",
                        &display,
                        "-frames:v",
                        "1",
                        &out.to_string_lossy(),
                    ])
                    .status();
                println!("SHOT  {name} -> {st:?}");
            };
            let close_extra_windows = |main: &gtk4::ApplicationWindow| {
                p.dismiss_popover();
                for obj in gtk4::Window::toplevels().iter::<glib::Object>().flatten() {
                    if let Some(w) = obj.downcast_ref::<gtk4::Window>()
                        && w.upcast_ref::<gtk4::Widget>() != main.upcast_ref::<gtk4::Widget>()
                    {
                        w.close();
                    }
                }
                pump_ms(200);
            };

            // Close Control Panel left open by the smoke test
            close_extra_windows(&p.window);
            // Reset to a small clean playlist for crisp screenshots
            p.playlist.set_items(&[one_s.clone(), two_s.clone()]);
            p.settings.borrow_mut().resume = false;
            p.window.unmaximize();
            p.window.set_default_size(1160, 660);
            if p.playlist.widget.is_visible() {
                p.toggle_playlist();
            }
            p.set_ui_style(outplayer::skin::UiStyle::Classic);
            p.open_paths(std::slice::from_ref(&one_s), false);
            pump_until(|| p.file_ready() && p.last_pos() > 0.8, 10);
            p.engine.set_bool("pause", true);
            pump_ms(350);

            // 1. Classic right-click context menu
            p.show_menu(Some((260, 90)));
            grab("01_classic_context_menu.png");
            close_extra_windows(&p.window);

            // 2. Classic Preferences -> General
            p.show_preferences(Some("General"));
            grab("02_classic_prefs_general.png");
            close_extra_windows(&p.window);

            // 3. Classic Preferences -> Subtitles
            p.show_preferences(Some("Subtitles"));
            grab("03_classic_prefs_subtitles.png");
            close_extra_windows(&p.window);

            // 4. First-launch Welcome UI/UX picker
            outplayer::dialogs::show_welcome_dialog(
                &p.window,
                outplayer::skin::UiStyle::Modern,
                |_| {},
                |_| {},
            );
            grab("04_welcome_picker.png");
            close_extra_windows(&p.window);

            // 5. Modern mode idle window
            p.engine.cmd(&["stop"]);
            p.set_ui_style(outplayer::skin::UiStyle::Modern);
            pump_ms(350);
            grab("05_modern_idle.png");

            // 6. Modern mode playing colorful video + Persian subtitle + floating glass HUD
            p.open_paths(std::slice::from_ref(&one_s), false);
            pump_until(|| p.file_ready() && p.last_pos() > 1.2, 10);
            p.engine.set_bool("pause", true);
            p.gl.area.queue_render();
            pump_ms(500);
            grab("06_modern_playing_hud.png");

            // 7. Modern mode glass playlist drawer + glass right-click context menu
            if !p.playlist.widget.is_visible() {
                p.toggle_playlist();
            }
            p.show_menu(Some((220, 90)));
            grab("07_modern_playlist_and_menu.png");
            close_extra_windows(&p.window);

            // 8. Modern mode Preferences dialog
            p.show_preferences(Some("General"));
            grab("08_modern_prefs.png");
            close_extra_windows(&p.window);
        }

        p.perform_shutdown();
        p.window.close();
        check(
            "settings.json written",
            cfg_path.exists(),
            format!("missing {}", cfg_path.display()),
        );
        finished_c.set(true);
        app.quit();
    });

    app.run_with_args::<&str>(&[]);
    assert!(finished.get(), "e2e did not complete");
    let errs = failed.borrow();
    assert!(errs.is_empty(), "e2e failures: {errs:?}");
}

#[test]
#[ignore]
fn two_minute_1080p_zero_drops() {
    let clip = std::env::var("OUTPLAYER_BENCH_CLIP")
        .expect("set OUTPLAYER_BENCH_CLIP to a 1080p video path");
    let secs: u64 = std::env::var("OUTPLAYER_BENCH_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(120);
    assert!(Path::new(&clip).exists(), "missing clip {clip}");

    let tmp = tempfile::tempdir().expect("tempdir");
    // SAFETY: single-threaded ignored test before GTK init.
    unsafe {
        std::env::set_var("XDG_CONFIG_HOME", tmp.path().join("cfg"));
    }

    let cfg_path = tmp.path().join("cfg/outplayer/settings.json");
    let app = gtk4::Application::new(
        Some("io.github.outplayer.Outplayer.BenchDrops"),
        gio::ApplicationFlags::NON_UNIQUE,
    );
    let done = Rc::new(Cell::new(false));
    let done_c = Rc::clone(&done);
    type DropsReport = (i64, i64, i64, String, f64);
    let result: Rc<RefCell<Option<DropsReport>>> = Rc::new(RefCell::new(None));
    let result_c = Rc::clone(&result);

    app.connect_activate(move |app| {
        if done_c.replace(true) {
            return;
        }
        let mut settings = Settings::load(cfg_path.clone());
        settings.autofit = false;
        let p = Player::new(app, settings, true, false).expect("create player");
        p.window.present();
        pump_ms(300);

        p.open_paths(std::slice::from_ref(&clip), false);
        let ready = pump_until(|| p.file_ready() && p.last_pos() > 0.5, 15);
        assert!(ready, "clip failed to start");

        // Run main loop for `secs` seconds without busy-spinning.
        let end = Instant::now() + Duration::from_secs(secs);
        let ctx = glib::MainContext::default();
        while Instant::now() < end {
            for _ in 0..16 {
                if !ctx.iteration(false) {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }

        let fd = p.engine.cached_i64("frame-drop-count", 0);
        let dfd = p.engine.cached_i64("decoder-frame-drop-count", 0);
        let vod = p.engine.cached_i64("vo-delayed-frame-count", 0);
        let hw = p.engine.cached_str("hwdec-current").unwrap_or_default();
        let pos = p.last_pos();
        println!("DROPS_REPORT pos={pos:.2}s hwdec={hw} frame-drop={fd} decoder-drop={dfd} vo-delayed={vod}");
        *result_c.borrow_mut() = Some((fd, dfd, vod, hw, pos));

        p.perform_shutdown();
        p.window.close();
        app.quit();
    });

    app.run_with_args::<&str>(&[]);
    let (fd, dfd, vod, hw, pos) = result.borrow().clone().expect("no report");
    assert_eq!(fd, 0, "frame-drop-count={fd} (pos={pos:.2}s, hw={hw})");
    assert_eq!(
        dfd, 0,
        "decoder-frame-drop-count={dfd} (pos={pos:.2}s, hw={hw})"
    );
    assert_eq!(
        vod, 0,
        "vo-delayed-frame-count={vod} (pos={pos:.2}s, hw={hw})"
    );
}
