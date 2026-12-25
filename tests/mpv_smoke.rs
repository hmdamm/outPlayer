//! Integration smoke test for the libmpv engine and `gtk::GLArea` OpenGL renderer.
//! Run with:
//!   xvfb-run -a -s "-screen 0 1920x1080x24" env GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 \
//!     cargo test --test mpv_smoke -- --nocapture

use std::cell::Cell;
use std::process::Command;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::prelude::*;
use outplayer::mpv::render::MpvGlArea;
use outplayer::mpv::{Engine, MpvEvent};
use outplayer::settings::Settings;

#[test]
fn mpv_engine_loads_and_renders_clip() {
    let dir = tempfile::tempdir().expect("tempdir");
    let clip = dir.path().join("test.mp4");
    let status = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=640x360:rate=24:duration=8",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=8",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(&clip)
        .status()
        .expect("ffmpeg");
    assert!(status.success(), "ffmpeg clip generation failed");

    let app = gtk4::Application::builder()
        .application_id("io.github.outplayer.MpvSmoke")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();

    let passed = Rc::new(Cell::new(false));
    let passed_c = Rc::clone(&passed);
    let clip_path = clip.to_string_lossy().into_owned();
    let cfg_path = dir.path().join("settings.json");

    app.connect_activate(move |app| {
        let settings = Settings::load(cfg_path.clone());
        let (engine, rx) = Engine::new(&settings, true, true).expect("Engine::new");
        println!(
            "mpv={}, ffmpeg={}",
            engine.mpv_version, engine.ffmpeg_version
        );

        let win = gtk4::ApplicationWindow::builder()
            .application(app)
            .title("MpvSmoke")
            .default_width(640)
            .default_height(360)
            .build();
        let gl = MpvGlArea::new(engine.clone());
        win.set_child(Some(&gl.area));

        let loaded = Rc::new(Cell::new(false));
        let loaded_ev = Rc::clone(&loaded);
        let resumed_ok = Rc::new(Cell::new(false));
        let resumed_ev = Rc::clone(&resumed_ok);
        let engine_ev = engine.clone();
        glib::spawn_future_local(async move {
            while rx.recv().await.is_ok() {
                for ev in engine_ev.drain_events() {
                    match ev {
                        MpvEvent::FileLoaded => {
                            loaded_ev.set(true);
                        }
                        MpvEvent::PropertyChange { name, value } if name == "time-pos" => {
                            if let Some(t) = value.as_f64()
                                && t >= 3.0
                            {
                                resumed_ev.set(true);
                            }
                        }
                        _ => {}
                    }
                }
            }
        });

        let eng_ready = engine.clone();
        let path_ready = clip_path.clone();
        gl.set_on_ready(move || {
            // Test mpv_command_node_async map form with start option (start=3.0s).
            assert!(
                eng_ready.load(&path_ready, Some(3.0)),
                "loadfile map command failed"
            );
        });

        win.present();

        let start = Instant::now();
        let app_c = app.clone();
        let win_c = win.clone();
        let gl_c = gl.clone();
        let engine_c = engine.clone();
        let passed_t = Rc::clone(&passed_c);
        glib::timeout_add_local(Duration::from_millis(50), move || {
            if loaded.get() && resumed_ok.get() {
                println!(
                    "PASS: file loaded and resumed at time-pos={:?}, renderer={}",
                    engine_c.cached("time-pos"),
                    engine_c.gl_renderer.borrow()
                );
                passed_t.set(true);
                gl_c.shutdown();
                engine_c.shutdown();
                win_c.close();
                app_c.quit();
                return glib::ControlFlow::Break;
            }
            if start.elapsed() > Duration::from_secs(15) {
                println!(
                    "TIMEOUT: gl_ready={}, loaded={}, time-pos={:?}, logs={:?}",
                    gl_c.is_ready(),
                    loaded.get(),
                    engine_c.cached("time-pos"),
                    engine_c.log_lines.borrow()
                );
                gl_c.shutdown();
                engine_c.shutdown();
                win_c.close();
                app_c.quit();
                return glib::ControlFlow::Break;
            }
            glib::ControlFlow::Continue
        });
    });

    app.run_with_args::<&str>(&[]);
    assert!(passed.get(), "mpv_smoke failed");
}
