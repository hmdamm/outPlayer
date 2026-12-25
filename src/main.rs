//! Outplayer entry point: CLI parsing, backend selection, CSS theme, single-instance D-Bus,
//! UNIX signal handling, and main window lifecycle.

#![deny(unsafe_code)]

use std::cell::RefCell;
use std::path::Path;
use std::process::ExitCode;
use std::rc::Rc;

use clap::Parser;
use gtk4::prelude::*;

use outplayer::app::Player;
use outplayer::constants::{APP_ID, APP_NAME, VERSION, install_hints_text};
use outplayer::dialogs::show_welcome_dialog;
use outplayer::logging;
use outplayer::mpv::ffi::set_env_pre_init;
use outplayer::settings::Settings;
use outplayer::util::is_url;

const APP_CSS: &str = include_str!("style.css");

#[derive(Debug, Parser)]
#[command(
    name = "outplayer",
    about = "PotPlayer-style media player for Linux.",
    version = VERSION,
    override_usage = "outplayer [OPTIONS] [FILES]..."
)]
struct Cli {
    /// Media files, folders, playlists, subtitles or URLs
    #[arg(value_name = "FILES")]
    files: Vec<String>,

    /// Run through X11/XWayland (enables always-on-top)
    #[arg(long)]
    x11: bool,

    /// Force native Wayland
    #[arg(long)]
    wayland: bool,

    /// Start a new instance instead of reusing a running one
    #[arg(long)]
    new: bool,

    /// Start in full screen
    #[arg(short = 'f', long)]
    fullscreen: bool,

    /// Print engine warnings to the terminal
    #[arg(long)]
    verbose: bool,

    /// Show the interface style chooser on startup
    #[arg(long)]
    choose_style: bool,
}

fn load_app_style() {
    if let Some(settings) = gtk4::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(true);
    }
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(APP_CSS);
    if let Some(display) = gdk4::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn show_fatal_error(app: &gtk4::Application, detail: &str) {
    let win = gtk4::Window::builder()
        .application(app)
        .title(APP_NAME)
        .default_width(520)
        .modal(true)
        .build();
    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    vbox.set_margin_top(18);
    vbox.set_margin_bottom(18);
    vbox.set_margin_start(18);
    vbox.set_margin_end(18);

    let msg = format!(
        "The playback engine could not start:\n\n{detail}\n\n{}",
        install_hints_text()
    );
    let label = gtk4::Label::new(Some(&msg));
    label.set_wrap(true);
    label.set_xalign(0.0);
    label.set_selectable(true);
    vbox.append(&label);

    let close = gtk4::Button::with_label("Close");
    close.set_halign(gtk4::Align::End);
    let win_c = win.clone();
    close.connect_clicked(move |_| win_c.close());
    vbox.append(&close);

    win.set_child(Some(&vbox));
    win.present();
}

fn resolve_cmdline_paths(raw_files: &[String], cwd: Option<&Path>) -> Vec<String> {
    raw_files
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| {
            if is_url(s) {
                return s.clone();
            }
            let p = Path::new(s);
            if p.is_absolute() {
                s.clone()
            } else if let Some(base) = cwd {
                base.join(p).to_string_lossy().into_owned()
            } else {
                outplayer::util::absolutize(s)
            }
        })
        .collect()
}

fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().collect();
    // Parse CLI before GTK init so --help / --version work cleanly without a display server.
    if raw_args.iter().any(|a| a == "--version" || a == "-V") {
        println!("{APP_NAME} {VERSION}");
        return ExitCode::SUCCESS;
    }
    let cli = Cli::parse_from(&raw_args);
    logging::init(cli.verbose);

    let settings = Settings::load_default();
    if cli.x11 || (settings.use_x11 && !cli.wayland) {
        set_env_pre_init("GDK_BACKEND", "x11");
    } else if cli.wayland
        || (std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
            && std::env::var_os("GDK_BACKEND").is_none())
    {
        set_env_pre_init("GDK_BACKEND", "wayland,x11");
    }

    let mut flags = gio::ApplicationFlags::HANDLES_COMMAND_LINE;
    // Gracefully fall back to NON_UNIQUE if session D-Bus is unavailable.
    if cli.new || std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none_or(|v| v.is_empty()) {
        flags |= gio::ApplicationFlags::NON_UNIQUE;
    }

    let app = gtk4::Application::builder()
        .application_id(APP_ID)
        .flags(flags)
        .build();

    app.connect_startup(|_| {
        load_app_style();
    });

    let player_slot: Rc<RefCell<Option<Rc<Player>>>> = Rc::new(RefCell::new(None));
    let ps_cmd = Rc::clone(&player_slot);
    let initial_verbose = cli.verbose;
    let initial_fs = cli.fullscreen;
    let initial_choose = cli.choose_style;
    let first_settings = Rc::new(RefCell::new(Some(settings)));
    let fs_ref = Rc::clone(&first_settings);

    app.connect_command_line(move |app, cmdline| {
        let argv: Vec<String> = cmdline
            .arguments()
            .into_iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let parsed = Cli::try_parse_from(&argv).unwrap_or_else(|_| Cli {
            files: Vec::new(),
            x11: false,
            wayland: false,
            new: false,
            fullscreen: false,
            verbose: initial_verbose,
            choose_style: initial_choose,
        });
        let cwd = cmdline.cwd();
        let paths = resolve_cmdline_paths(&parsed.files, cwd.as_deref());

        if let Some(existing) = ps_cmd.borrow().as_ref() {
            if !paths.is_empty() {
                existing.open_paths(&paths, false);
            }
            existing.window.unminimize();
            existing.window.present();
            return 0.into();
        }

        let s = fs_ref
            .borrow_mut()
            .take()
            .unwrap_or_else(Settings::load_default);
        match Player::new(app, s, false, parsed.verbose || initial_verbose) {
            Ok(player) => {
                // Install UNIX SIGINT/SIGTERM handlers via GLib (no 250ms wake timer — Bug #9).
                let p_int = Rc::clone(&player);
                glib_unix::unix_signal_add_local(libc::SIGINT, move || {
                    p_int.window.close();
                    glib::ControlFlow::Break
                });
                let p_term = Rc::clone(&player);
                glib_unix::unix_signal_add_local(libc::SIGTERM, move || {
                    p_term.window.close();
                    glib::ControlFlow::Break
                });

                if !paths.is_empty() {
                    player.open_paths(&paths, false);
                }
                if parsed.fullscreen || initial_fs {
                    player.window.fullscreen();
                }
                player.window.present();

                if !player.settings.borrow().ui_style_chosen
                    || parsed.choose_style
                    || initial_choose
                {
                    let p_prev = Rc::clone(&player);
                    let p_done = Rc::clone(&player);
                    let cur_style = player.ui_style();
                    show_welcome_dialog(
                        &player.window,
                        cur_style,
                        move |style| {
                            p_prev.set_ui_style(style);
                        },
                        move |chosen| {
                            p_done.set_ui_style(chosen);
                            {
                                let mut s = p_done.settings.borrow_mut();
                                s.ui_style = chosen.as_str().to_string();
                                s.ui_style_chosen = true;
                                s.mark_dirty();
                                s.save_if_dirty();
                            }
                            p_done.restore_focus();
                        },
                    );
                }

                *ps_cmd.borrow_mut() = Some(player);
            }
            Err(err) => {
                show_fatal_error(app, &err);
            }
        }
        0.into()
    });

    // Pass original args through GApplication so second launches forward files to the primary instance.
    let code = app.run_with_args(&raw_args);
    if code == glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
