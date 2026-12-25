//! Main player window, layout allocation, input handling, and all user actions.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::prelude::*;

use crate::constants::APP_NAME;
use crate::dialogs::{
    ControlPanel, EQ_FREQS, control_panel::ControlPanelCallbacks,
    control_panel::ControlPanelSnapshot, show_goto_dialog, show_preferences_dialog,
    show_text_dialog, show_url_dialog,
};
use crate::inhibit::Inhibitor;
use crate::input::{Action, KeyMap};
use crate::layout::{
    LayoutInput, PlayerCanvas, Rect, chrome_extra_for_style, compute_layout, fs_edge_state,
    modern_fs_edge_state,
};
use crate::menus::{build_main_menu, build_track_menu, lang_name, track_label};
use crate::mpv::render::MpvGlArea;
use crate::mpv::{Engine, MpvEvent, MpvValue};
use crate::playlist::PlaylistPanel;
use crate::screenshot;
use crate::settings::{EQ_BANDS, Settings};
use crate::skin::{self, UiStyle};
use crate::util::{
    expand_paths, ext, fmt_time, human_size, is_playlist, is_sub, is_url, media_filter_patterns,
    read_playlist_file, similar_files, sub_filter_patterns, title_of,
};
use crate::widgets::{
    ControlBar, Logo, ModernBottomDeck, ModernTopBar, ModernVignette, Osd, SeekBar, SeekBubble,
    TitleBar, VolumeBar,
};

fn video_codec_label(codec: &str) -> String {
    match codec {
        "h264" => "AVC1".to_string(),
        "hevc" => "HEVC".to_string(),
        "mpeg4" => "MP4V".to_string(),
        "mpeg2video" => "MPEG2".to_string(),
        "vp9" => "VP9".to_string(),
        "vp8" => "VP8".to_string(),
        "av1" => "AV1".to_string(),
        "wmv3" => "WMV3".to_string(),
        "vc1" => "VC1".to_string(),
        "msmpeg4v3" => "DIV3".to_string(),
        other => other.to_ascii_uppercase(),
    }
}

fn audio_codec_label(codec: &str) -> String {
    match codec {
        "eac3" => "E-AC3".to_string(),
        "truehd" => "TrueHD".to_string(),
        "vorbis" => "Vorbis".to_string(),
        "opus" => "Opus".to_string(),
        other => other.to_ascii_uppercase(),
    }
}

fn make_black_fill() -> gtk4::DrawingArea {
    let d = gtk4::DrawingArea::new();
    d.set_can_target(false);
    d.set_can_focus(false);
    d.set_focusable(false);
    d.set_visible(false);
    d.set_draw_func(|_, cr, w, h| {
        skin::fill_rect(cr, 0.0, 0.0, f64::from(w), f64::from(h), skin::LINE);
    });
    d
}

fn make_grip(edge: gdk4::SurfaceEdge, cursor_name: &str) -> gtk4::Box {
    let g = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    g.set_cursor_from_name(Some(cursor_name));
    g.set_can_focus(false);
    g.set_focusable(false);
    let click = gtk4::GestureClick::new();
    click.set_button(1);
    let g_c = g.clone();
    click.connect_pressed(move |gesture, _, _, _| {
        let Some(root) = g_c.root().and_downcast::<gtk4::Window>() else {
            return;
        };
        let Some(surface) = root.surface() else {
            return;
        };
        let Some(toplevel) = surface.downcast_ref::<gdk4::Toplevel>() else {
            return;
        };
        let Some(device) = gesture.device() else {
            return;
        };
        let ts = gesture.current_event_time();
        if let Some((x, y, _)) = surface.device_position(&device) {
            toplevel.begin_resize(edge, Some(&device), 1, x, y, ts);
        } else {
            toplevel.begin_resize(edge, Some(&device), 1, 0.0, 0.0, ts);
        }
    });
    g.add_controller(click);
    g
}

fn set_vis(w: &impl IsA<gtk4::Widget>, vis: bool) {
    if w.is_visible() != vis {
        w.set_visible(vis);
    }
}

fn ctrl_is_held() -> bool {
    gdk4::Display::default()
        .and_then(|d| d.default_seat())
        .and_then(|s| s.keyboard())
        .is_some_and(|k| {
            k.modifier_state()
                .contains(gdk4::ModifierType::CONTROL_MASK)
        })
}

fn extract_dropped_paths(value: &glib::Value) -> Vec<String> {
    let mut paths = Vec::new();
    if let Ok(fl) = value.get::<gdk4::FileList>() {
        for file in fl.files() {
            if let Some(p) = file.path() {
                paths.push(p.to_string_lossy().into_owned());
            } else {
                paths.push(file.uri().to_string());
            }
        }
    } else if let Ok(text) = value.get::<String>() {
        for line in text.lines() {
            let trimmed = line.trim();
            if is_url(trimmed) || Path::new(trimmed).exists() {
                paths.push(trimmed.to_string());
            }
        }
    }
    paths
}

pub struct Player {
    pub app: gtk4::Application,
    pub window: gtk4::ApplicationWindow,
    canvas: PlayerCanvas,
    video_overlay: gtk4::Overlay,
    pub gl: Rc<MpvGlArea>,
    pub logo: Rc<Logo>,
    pub osd: Rc<Osd>,
    fs_top_bg: gtk4::DrawingArea,
    fs_bottom_bg: gtk4::DrawingArea,
    fs_right_bg: gtk4::DrawingArea,
    pub title: Rc<TitleBar>,
    pub seek: Rc<SeekBar>,
    pub volume: Rc<VolumeBar>,
    pub ctrl: Rc<ControlBar>,
    pub modern_vignette: Rc<ModernVignette>,
    pub modern_top: Rc<ModernTopBar>,
    pub modern_bottom: Rc<ModernBottomDeck>,
    pub playlist: Rc<PlaylistPanel>,
    bubble: Rc<SeekBubble>,
    grips: Vec<gtk4::Box>,

    pub engine: Rc<Engine>,
    pub settings: RefCell<Settings>,
    ui_style: Cell<UiStyle>,
    modern_hud_visible: Cell<bool>,
    modern_fs_top: Cell<bool>,
    modern_fs_bottom: Cell<bool>,
    modern_top_slide: Cell<f64>,
    modern_bottom_slide: Cell<f64>,
    modern_top_target: Cell<f64>,
    modern_bottom_target: Cell<f64>,
    inhibitor: Inhibitor,
    keymap: KeyMap,
    held_keycodes: RefCell<HashSet<u32>>,

    pub current_path: RefCell<Option<String>>,
    pub playlist_visible: Cell<bool>,
    pub info_visible: Cell<bool>,
    pub aspect_name: RefCell<String>,
    pub display_mode: RefCell<String>,
    hflip: Cell<bool>,
    vflip: Cell<bool>,
    pub normalize: Cell<bool>,
    eq_active: Cell<bool>,
    file_ready: Cell<bool>,
    gl_ready: Cell<bool>,
    load_gen: Cell<u64>,
    pending_open: RefCell<Vec<(Vec<String>, bool)>>,
    pending_subs: RefCell<Vec<String>>,
    autofit_pending: Cell<bool>,
    resumed_at: Cell<Option<f64>>,
    last_pos: Cell<f64>,
    seek_target: Cell<Option<(Instant, f64)>>,
    fail_count: Cell<u32>,
    was_maximized: Cell<bool>,
    is_fullscreen_flag: Cell<bool>,
    is_maximized_flag: Cell<bool>,
    state_changed_at: Cell<Instant>,
    wanted_size: Cell<Option<(i32, i32, Instant)>>,
    fs_top: Cell<bool>,
    fs_bottom: Cell<bool>,
    fs_right: Cell<bool>,
    fs_pin: Cell<bool>,
    cursor_hidden: Cell<bool>,
    closing: Cell<bool>,
    mouse_in_video: Cell<bool>,
    sub_margin: Cell<Option<i32>>,
    wayland: bool,
    last_layout_size: Cell<(i32, i32)>,
    pointer_pos: Cell<(f64, f64)>,

    cursor_timer: RefCell<Option<glib::SourceId>>,
    info_timer: RefCell<Option<glib::SourceId>>,
    save_timer: RefCell<Option<glib::SourceId>>,
    confirm_timer: RefCell<Option<glib::SourceId>>,
    autofit_timer: RefCell<Option<glib::SourceId>>,
    error_retry_timer: RefCell<Option<glib::SourceId>>,
    hud_anim_timer: RefCell<Option<glib::SourceId>>,

    active_popover: RefCell<Option<gtk4::PopoverMenu>>,
    control_panel: RefCell<Option<Rc<ControlPanel>>>,
    wheel_acc: Cell<f64>,
    video_press: Cell<Option<(f64, f64)>>,
    skip_release: Cell<bool>,
    last_video_rect: Cell<Rect>,
    last_playlist_rect: Cell<Rect>,
    bubble_rect: Cell<Option<Rect>>,
    first_click_pre_pause: Cell<Option<(Instant, bool)>>,
    saved_speed: Cell<Option<f64>>,
}

impl Player {
    pub fn new(
        app: &gtk4::Application,
        settings: Settings,
        silent: bool,
        verbose: bool,
    ) -> Result<Rc<Self>, String> {
        let (engine, ev_rx) = Engine::new(&settings, silent, verbose)?;

        let window = gtk4::ApplicationWindow::builder()
            .application(app)
            .title(APP_NAME)
            .decorated(false)
            .default_width(settings.window_w.max(skin::MIN_W))
            .default_height(settings.window_h.max(skin::MIN_H))
            .build();
        window.add_css_class("outplayer-main");
        window.set_size_request(skin::MIN_W, skin::MIN_H);
        window.set_icon_name(Some(crate::constants::APP_ID));
        // Empty focusable check: main window receives all shortcuts directly.
        window.set_focusable(true);

        let canvas = PlayerCanvas::new();
        canvas.set_hexpand(true);
        canvas.set_vexpand(true);
        canvas.set_overflow(gtk4::Overflow::Hidden);
        window.set_child(Some(&canvas));

        let video_overlay = gtk4::Overlay::new();
        let gl = MpvGlArea::new(Rc::clone(&engine));
        let logo = Logo::new();
        let osd = Osd::new();
        video_overlay.set_child(Some(&gl.area));
        video_overlay.add_overlay(&logo.widget);
        video_overlay.add_overlay(&osd.widget);
        video_overlay.set_measure_overlay(&logo.widget, false);
        video_overlay.set_measure_overlay(&osd.widget, false);
        canvas.add_child(&video_overlay);

        let fs_top_bg = make_black_fill();
        let fs_bottom_bg = make_black_fill();
        let fs_right_bg = make_black_fill();
        canvas.add_child(&fs_top_bg);
        canvas.add_child(&fs_bottom_bg);
        canvas.add_child(&fs_right_bg);

        let title = TitleBar::new();
        let seek = SeekBar::new();
        let volume = VolumeBar::new();
        let ctrl = ControlBar::new();
        let modern_vignette = ModernVignette::new();
        let modern_top = ModernTopBar::new();
        let modern_bottom = ModernBottomDeck::new();
        let playlist = PlaylistPanel::new();
        let bubble = SeekBubble::new();

        canvas.add_child(&title.widget);
        canvas.add_child(&seek.widget);
        canvas.add_child(&volume.widget);
        canvas.add_child(&ctrl.widget);
        canvas.add_child(&modern_vignette.widget);
        canvas.add_child(&modern_top.widget);
        canvas.add_child(&modern_bottom.widget);
        canvas.add_child(&playlist.widget);
        canvas.add_child(&bubble.widget);

        let grips = vec![
            make_grip(gdk4::SurfaceEdge::North, "n-resize"),
            make_grip(gdk4::SurfaceEdge::South, "s-resize"),
            make_grip(gdk4::SurfaceEdge::West, "w-resize"),
            make_grip(gdk4::SurfaceEdge::East, "e-resize"),
            make_grip(gdk4::SurfaceEdge::NorthWest, "nw-resize"),
            make_grip(gdk4::SurfaceEdge::NorthEast, "ne-resize"),
            make_grip(gdk4::SurfaceEdge::SouthWest, "sw-resize"),
            make_grip(gdk4::SurfaceEdge::SouthEast, "se-resize"),
        ];
        for g in &grips {
            canvas.add_child(g);
        }

        volume.set_volume(settings.volume);
        volume.set_muted(settings.mute);
        modern_bottom.set_volume(settings.volume, settings.mute);
        modern_bottom.set_show_remaining(settings.show_remaining);
        modern_bottom.set_playlist_active(settings.playlist_visible);
        ctrl.time.set_remaining(settings.show_remaining);
        ctrl.time.set_times(0.0, 0.0);
        ctrl.list_btn.set_checked(settings.playlist_visible);
        playlist.set_modes(&settings.repeat, settings.shuffle);
        title.pin_btn.set_checked(settings.on_top != "never");
        modern_top.set_pinned(settings.on_top != "never");
        modern_top.set_playlist_active(settings.playlist_visible);
        let initial_style = UiStyle::from_str_lossy(&settings.ui_style);
        if initial_style == UiStyle::Modern {
            window.add_css_class("outplayer-modern");
        }
        logo.set_ui_style(initial_style);
        osd.set_ui_style(initial_style);
        bubble.set_ui_style(initial_style);
        playlist.set_ui_style(initial_style);

        let wayland = gdk4::Display::default()
            .is_some_and(|d| d.downcast_ref::<gdk4_wayland::WaylandDisplay>().is_some());

        let player = Rc::new(Self {
            app: app.clone(),
            window,
            canvas,
            video_overlay,
            gl,
            logo,
            osd,
            fs_top_bg,
            fs_bottom_bg,
            fs_right_bg,
            title,
            seek,
            volume,
            ctrl,
            modern_vignette,
            modern_top,
            modern_bottom,
            playlist,
            bubble,
            grips,
            engine,
            settings: RefCell::new(settings),
            ui_style: Cell::new(initial_style),
            modern_hud_visible: Cell::new(true),
            modern_fs_top: Cell::new(false),
            modern_fs_bottom: Cell::new(false),
            modern_top_slide: Cell::new(1.0),
            modern_bottom_slide: Cell::new(1.0),
            modern_top_target: Cell::new(1.0),
            modern_bottom_target: Cell::new(1.0),
            inhibitor: Inhibitor::new(),
            keymap: KeyMap::new(),
            held_keycodes: RefCell::new(HashSet::new()),
            current_path: RefCell::new(None),
            playlist_visible: Cell::new(false),
            info_visible: Cell::new(false),
            aspect_name: RefCell::new("Default".to_string()),
            display_mode: RefCell::new("fit".to_string()),
            hflip: Cell::new(false),
            vflip: Cell::new(false),
            normalize: Cell::new(false),
            eq_active: Cell::new(false),
            file_ready: Cell::new(false),
            gl_ready: Cell::new(false),
            load_gen: Cell::new(0),
            pending_open: RefCell::new(Vec::new()),
            pending_subs: RefCell::new(Vec::new()),
            autofit_pending: Cell::new(false),
            resumed_at: Cell::new(None),
            last_pos: Cell::new(0.0),
            seek_target: Cell::new(None),
            fail_count: Cell::new(0),
            was_maximized: Cell::new(false),
            is_fullscreen_flag: Cell::new(false),
            is_maximized_flag: Cell::new(false),
            state_changed_at: Cell::new(Instant::now() - Duration::from_secs(10)),
            wanted_size: Cell::new(None),
            fs_top: Cell::new(false),
            fs_bottom: Cell::new(false),
            fs_right: Cell::new(false),
            fs_pin: Cell::new(false),
            cursor_hidden: Cell::new(false),
            closing: Cell::new(false),
            mouse_in_video: Cell::new(false),
            sub_margin: Cell::new(None),
            wayland,
            last_layout_size: Cell::new((0, 0)),
            pointer_pos: Cell::new((0.0, 0.0)),
            cursor_timer: RefCell::new(None),
            info_timer: RefCell::new(None),
            save_timer: RefCell::new(None),
            confirm_timer: RefCell::new(None),
            autofit_timer: RefCell::new(None),
            error_retry_timer: RefCell::new(None),
            hud_anim_timer: RefCell::new(None),
            active_popover: RefCell::new(None),
            control_panel: RefCell::new(None),
            wheel_acc: Cell::new(0.0),
            video_press: Cell::new(None),
            skip_release: Cell::new(false),
            last_video_rect: Cell::new(Rect::new(0, 0, 1, 1)),
            last_playlist_rect: Cell::new(Rect::new(0, 0, 0, 0)),
            bubble_rect: Cell::new(None),
            first_click_pre_pause: Cell::new(None),
            saved_speed: Cell::new(None),
        });

        let pv = player.settings.borrow().playlist_visible;
        player.playlist_visible.set(pv);
        player.ctrl.list_btn.set_checked(pv);

        let p_alloc = Rc::clone(&player);
        player.canvas.set_on_allocate(move |w, h| {
            p_alloc.allocate_layout(w, h);
        });

        player.wire_signals();
        player.wire_input();
        player.wire_dnd();
        player.wire_mpv_events(ev_rx);
        player.apply_eq();

        // X11 saved window position restore
        #[cfg(feature = "x11")]
        if !player.wayland {
            let p_map = Rc::clone(&player);
            player.window.connect_map(move |w| {
                let (wx, wy) = {
                    let s = p_map.settings.borrow();
                    (s.window_x, s.window_y)
                };
                if let (Some(x), Some(y)) = (wx, wy) {
                    crate::x11::set_position(w, x, y);
                }
                p_map.apply_on_top();
            });
        }

        player.relayout();
        Ok(player)
    }

    fn wire_signals(self: &Rc<Self>) {
        // GLArea ready
        let p = Rc::clone(self);
        self.gl.set_on_ready(move || {
            p.gl_ready.set(true);
            let pending = std::mem::take(&mut *p.pending_open.borrow_mut());
            for (paths, append) in pending {
                p.open_paths(&paths, append);
            }
        });

        // Title bar
        let p = Rc::clone(self);
        self.title.menu_btn.on_click(move || {
            p.show_menu(Some((skin::FRAME, skin::FRAME + skin::TITLE_H)));
        });
        let p = Rc::clone(self);
        self.title.pin_btn.on_click(move || p.cycle_on_top());
        let p = Rc::clone(self);
        self.title.min_btn.on_click(move || p.window.minimize());
        let p = Rc::clone(self);
        self.title.max_btn.on_click(move || p.toggle_maximize());
        let p = Rc::clone(self);
        self.title.fs_btn.on_click(move || p.toggle_fullscreen());
        let p = Rc::clone(self);
        self.title.close_btn.on_click(move || p.window.close());
        let p = Rc::clone(self);
        self.title.on_double_click(move || p.toggle_maximize());
        let p = Rc::clone(self);
        self.title.on_drag_started(move |_, _, ts| p.start_move(ts));
        let p = Rc::clone(self);
        self.title.on_context(move |_, _| {
            let (px, py) = p.pointer_pos.get();
            p.show_menu(Some((px as i32, py as i32)));
        });

        // Seek & volume
        let p = Rc::clone(self);
        self.seek
            .on_seek(move |secs, exact| p.seek_bar_seek(secs, exact));
        let p = Rc::clone(self);
        self.seek.on_hover(move |secs, x| p.seek_hover(secs, x));
        let p = Rc::clone(self);
        self.seek.on_wheel(move |dir| {
            let step = f64::from(p.settings.borrow().seek_small);
            p.seek_rel(f64::from(dir) * step);
        });
        let p = Rc::clone(self);
        self.volume.on_volume(move |v| p.set_volume(v));
        let p = Rc::clone(self);
        self.volume.on_mute(move || p.toggle_mute());
        let p = Rc::clone(self);
        self.volume.on_wheel(move |dir| p.volume_step(dir));

        // Control bar
        let p = Rc::clone(self);
        self.ctrl.play_btn.on_click(move || p.toggle_pause());
        let p = Rc::clone(self);
        self.ctrl.stop_btn.on_click(move || p.stop(true));
        let p = Rc::clone(self);
        self.ctrl.prev_btn.on_click(move || p.prev_file());
        let p = Rc::clone(self);
        self.ctrl.next_btn.on_click(move || p.next_file());
        let p = Rc::clone(self);
        self.ctrl
            .open_btn
            .on_click(move || p.open_files_dialog(false));
        let p = Rc::clone(self);
        self.ctrl
            .open_btn
            .on_right_click(move || p.open_folder_dialog(false));
        let p = Rc::clone(self);
        self.ctrl
            .gear_btn
            .on_click(move || p.show_control_panel(None));
        let p = Rc::clone(self);
        self.ctrl.list_btn.on_click(move || p.toggle_playlist());
        let p = Rc::clone(self);
        self.ctrl.time.on_click(move || p.toggle_remaining());

        // Modern floating top bar
        let p = Rc::clone(self);
        self.modern_top.on_close(move || p.window.close());
        let p = Rc::clone(self);
        self.modern_top.on_minimize(move || p.window.minimize());
        let p = Rc::clone(self);
        self.modern_top.on_maximize(move || p.toggle_maximize());
        let p = Rc::clone(self);
        self.modern_top.on_pin(move || p.cycle_on_top());
        let p = Rc::clone(self);
        self.modern_top.on_menu(move |ax, ay| {
            let top_alloc = p.modern_top.widget.allocation();
            p.show_menu(Some((top_alloc.x() + ax, top_alloc.y() + ay)));
        });
        let p = Rc::clone(self);
        self.modern_top.on_fullscreen(move || p.toggle_fullscreen());
        let p = Rc::clone(self);
        self.modern_top.on_playlist(move || p.toggle_playlist());
        let p = Rc::clone(self);
        self.modern_top.on_double_click(move || p.toggle_maximize());
        let p = Rc::clone(self);
        self.modern_top
            .on_drag_started(move |_, _, ts| p.start_move(ts));
        let p = Rc::clone(self);
        self.modern_top.on_context(move |_, _| {
            let (px, py) = p.pointer_pos.get();
            p.show_menu(Some((px as i32, py as i32)));
        });

        // Modern floating bottom control deck
        let p = Rc::clone(self);
        self.modern_bottom
            .on_seek(move |secs, exact| p.seek_bar_seek(secs, exact));
        let p = Rc::clone(self);
        self.modern_bottom
            .on_hover(move |secs_opt, x| match secs_opt {
                Some(s) => p.seek_hover(s, x),
                None => p.seek_hover(-1.0, 0),
            });
        let p = Rc::clone(self);
        self.modern_bottom.on_seek_wheel(move |dir| {
            let step = f64::from(p.settings.borrow().seek_small);
            p.seek_rel(f64::from(dir) * step);
        });
        let p = Rc::clone(self);
        self.modern_bottom.on_volume(move |v| p.set_volume(v));
        let p = Rc::clone(self);
        self.modern_bottom.on_mute(move || p.toggle_mute());
        let p = Rc::clone(self);
        self.modern_bottom
            .on_vol_wheel(move |dir| p.volume_step(dir));
        let p = Rc::clone(self);
        self.modern_bottom
            .on_time_click(move || p.toggle_remaining());
        let p = Rc::clone(self);
        self.modern_bottom.on_prev(move || p.prev_file());
        let p = Rc::clone(self);
        self.modern_bottom.on_back10(move || p.seek_rel(-10.0));
        let p = Rc::clone(self);
        self.modern_bottom.on_play(move || p.toggle_pause());
        let p = Rc::clone(self);
        self.modern_bottom.on_fwd10(move || p.seek_rel(10.0));
        let p = Rc::clone(self);
        self.modern_bottom.on_next(move || p.next_file());
        let p = Rc::clone(self);
        self.modern_bottom
            .on_open(move || p.open_files_dialog(false));
        let p = Rc::clone(self);
        self.modern_bottom
            .on_open_folder(move || p.open_folder_dialog(false));
        let p = Rc::clone(self);
        self.modern_bottom.on_sub_menu(move |ax, ay| {
            let deck = p.modern_bottom.widget.allocation();
            p.show_track_menu_at("sub", deck.x() + ax, deck.y() + ay);
        });
        let p = Rc::clone(self);
        self.modern_bottom.on_audio_menu(move |ax, ay| {
            let deck = p.modern_bottom.widget.allocation();
            p.show_track_menu_at("audio", deck.x() + ax, deck.y() + ay);
        });
        let p = Rc::clone(self);
        self.modern_bottom
            .on_settings(move || p.show_control_panel(None));
        let p = Rc::clone(self);
        self.modern_bottom
            .on_preferences(move || p.show_preferences(None));
        let p = Rc::clone(self);
        self.modern_bottom.on_playlist(move || p.toggle_playlist());

        // Playlist
        let p = Rc::clone(self);
        self.playlist.on_play_row(move |row| p.play_row(row, true));
        let p = Rc::clone(self);
        self.playlist
            .on_add_files(move || p.open_files_dialog(true));
        let p = Rc::clone(self);
        self.playlist
            .on_add_folder(move || p.open_folder_dialog(true));
        let p = Rc::clone(self);
        self.playlist.on_add_url(move || p.open_url_dialog());
        let p = Rc::clone(self);
        self.playlist.on_close(move || p.toggle_playlist());
        let p = Rc::clone(self);
        self.playlist.on_repeat_click(move || p.cycle_repeat());
        let p = Rc::clone(self);
        self.playlist.on_shuffle_click(move || p.toggle_shuffle());
        let p = Rc::clone(self);
        self.playlist.on_changed(move || p.update_title());
        let p = Rc::clone(self);
        self.playlist.on_menu_closed(move || p.restore_focus());

        // Window state signals
        let p = Rc::clone(self);
        self.window.connect_maximized_notify(move |w| {
            let max = w.is_maximized();
            p.is_maximized_flag.set(max);
            p.state_changed_at.set(Instant::now());
            p.title
                .max_btn
                .set_icon(if max { "restore" } else { "maximize" });
            p.modern_top.set_maximized(max);
            p.relayout();
            p.show_cursor();
        });
        let p = Rc::clone(self);
        self.window.connect_fullscreened_notify(move |w| {
            let fs = w.is_fullscreen();
            p.is_fullscreen_flag.set(fs);
            p.state_changed_at.set(Instant::now());
            p.title
                .fs_btn
                .set_icon(if fs { "fullscreen_exit" } else { "fullscreen" });
            p.modern_top.set_fullscreen(fs);
            p.fs_top.set(false);
            p.fs_bottom.set(false);
            p.fs_right.set(false);
            p.modern_fs_top.set(false);
            p.modern_fs_bottom.set(false);
            if p.ui_style.get() == UiStyle::Modern {
                if fs {
                    p.set_modern_hud_targets(false, false, true);
                } else {
                    p.modern_hud_visible.set(true);
                    p.set_modern_hud_targets(true, true, true);
                }
            } else {
                p.relayout();
            }
            p.show_cursor();
        });
        let p = Rc::clone(self);
        self.window.connect_is_active_notify(move |w| {
            if !w.is_active() {
                p.held_keycodes.borrow_mut().clear();
            } else if p.wanted_size.get().is_some() {
                p.schedule_confirm_size(200);
            }
        });

        let p = Rc::clone(self);
        self.window.connect_close_request(move |_| {
            p.perform_shutdown();
            glib::Propagation::Proceed
        });
    }

    fn wire_input(self: &Rc<Self>) {
        // Capture-phase keyboard controller on main window so Tab & shortcuts override GTK nav.
        let kc = gtk4::EventControllerKey::new();
        kc.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let p_press = Rc::clone(self);
        kc.connect_key_pressed(move |_, keyval, keycode, state| {
            // Allow normal typing inside entries / textviews / spinbuttons if somehow focused.
            if let Some(focus) = gtk4::prelude::GtkWindowExt::focus(&p_press.window)
                && (focus.is::<gtk4::Editable>()
                    || focus.is::<gtk4::TextView>()
                    || focus.is::<gtk4::Text>())
            {
                return glib::Propagation::Proceed;
            }
            // Allow playlist Up/Down/Home/End/PgUp/PgDn/Return/Delete/Ctrl+A when playlist is focused.
            if let Some(focus) = gtk4::prelude::GtkWindowExt::focus(&p_press.window)
                && focus.is_ancestor(&p_press.playlist.list_view)
            {
                let ctrl = state.contains(gdk4::ModifierType::CONTROL_MASK);
                let alt = state.contains(gdk4::ModifierType::ALT_MASK);
                if matches!(
                    keyval,
                    gdk4::Key::Up
                        | gdk4::Key::Down
                        | gdk4::Key::Home
                        | gdk4::Key::End
                        | gdk4::Key::Page_Up
                        | gdk4::Key::Page_Down
                        | gdk4::Key::Return
                        | gdk4::Key::KP_Enter
                        | gdk4::Key::Delete
                        | gdk4::Key::Escape
                ) && !ctrl
                    && !alt
                {
                    return glib::Propagation::Proceed;
                }
                if matches!(keyval, gdk4::Key::a | gdk4::Key::A) && ctrl && !alt {
                    return glib::Propagation::Proceed;
                }
            }
            let Some(binding) = p_press.keymap.lookup(keyval, keycode, state) else {
                return glib::Propagation::Proceed;
            };
            let is_repeat = !p_press.held_keycodes.borrow_mut().insert(keycode);
            if is_repeat && !binding.repeat {
                return glib::Propagation::Stop;
            }
            p_press.dispatch_action(binding.action);
            glib::Propagation::Stop
        });
        let p_rel = Rc::clone(self);
        kc.connect_key_released(move |_, _, keycode, _| {
            p_rel.held_keycodes.borrow_mut().remove(&keycode);
        });
        self.window.add_controller(kc);

        // VideoArea mouse gestures
        let click = gtk4::GestureClick::new();
        click.set_button(0);
        let cp = Rc::clone(self);
        click.connect_pressed(move |g, n_press, x, y| {
            let btn = g.current_button();
            match btn {
                1 => {
                    if n_press == 2 {
                        cp.video_press.set(None);
                        cp.skip_release.set(true);
                        cp.video_double_clicked();
                    } else if n_press == 1 {
                        cp.video_press.set(Some((x, y)));
                        cp.skip_release.set(false);
                    }
                }
                2 => cp.toggle_fullscreen(),
                8 => cp.prev_file(),
                9 => cp.next_file(),
                _ => {}
            }
        });
        let cr_rel = Rc::clone(self);
        click.connect_released(move |g, _, x, y| {
            let btn = g.current_button();
            if btn == 1 {
                if cr_rel.video_press.take().is_some() && !cr_rel.skip_release.get() {
                    cr_rel.video_clicked();
                }
                cr_rel.skip_release.set(false);
            } else if btn == 3 {
                let vr = cr_rel.last_video_rect.get();
                cr_rel.show_menu(Some((vr.x + x as i32, vr.y + y as i32)));
            }
        });
        self.video_overlay.add_controller(click);

        // Motion on video overlay (cursor reveal + drag-to-move window > 8 px Manhattan)
        let v_motion = gtk4::EventControllerMotion::new();
        let vm = Rc::clone(self);
        v_motion.connect_motion(move |ctrl, x, y| {
            vm.mouse_in_video.set(true);
            vm.show_cursor();
            if vm.is_playing() {
                vm.restart_cursor_timer();
            }
            if let Some((px, py)) = vm.video_press.get()
                && (x - px).abs() + (y - py).abs() > 8.0
            {
                vm.video_press.set(None);
                vm.start_move(ctrl.current_event_time());
            }
        });
        let vl = Rc::clone(self);
        v_motion.connect_leave(move |_| {
            vl.mouse_in_video.set(false);
        });
        self.video_overlay.add_controller(v_motion);

        // Window-level motion for fullscreen edge reveal, modern HUD reveal, and pointer tracking
        let w_motion = gtk4::EventControllerMotion::new();
        let wm = Rc::clone(self);
        w_motion.connect_motion(move |_, x, y| {
            wm.pointer_pos.set((x, y));
            if wm.ui_style.get() == UiStyle::Modern {
                if wm.is_fullscreen() {
                    let menu_open = wm.active_popover.borrow().is_some();
                    let top_busy = wm.modern_top.is_interacting() || menu_open;
                    let bot_busy = wm.modern_bottom.is_interacting() || menu_open;
                    let (want_top, want_bot) = modern_fs_edge_state(
                        x as i32,
                        y as i32,
                        wm.window.width().max(1),
                        wm.window.height().max(1),
                        wm.modern_fs_top.get(),
                        wm.modern_fs_bottom.get(),
                        top_busy,
                        bot_busy,
                    );
                    if want_top != wm.modern_fs_top.get() || want_bot != wm.modern_fs_bottom.get() {
                        wm.modern_fs_top.set(want_top);
                        wm.modern_fs_bottom.set(want_bot);
                        wm.set_modern_hud_targets(want_top, want_bot, true);
                    }
                    wm.show_cursor();
                    if wm.is_playing() && !want_top && !want_bot {
                        wm.restart_cursor_timer();
                    }
                } else {
                    wm.reveal_modern_hud();
                    if wm.is_playing() {
                        wm.restart_cursor_timer();
                    }
                }
            } else if wm.is_fullscreen() {
                wm.fs_mouse(x as i32, y as i32);
            }
        });
        self.window.add_controller(w_motion);

        // Scroll wheel volume (120-unit accumulator; GDK dy < 0 is scroll up!)
        let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::BOTH_AXES);
        let sc = Rc::clone(self);
        scroll.connect_scroll(move |ctrl, dx, dy| {
            let unit = ctrl.unit();
            let raw = if dy != 0.0 { -dy } else { dx };
            let delta = match unit {
                gdk4::ScrollUnit::Wheel => raw * 120.0,
                _ => raw * 15.0,
            };
            let mut acc = sc.wheel_acc.get() + delta;
            let steps = (acc / 120.0) as i32;
            if steps != 0 {
                acc -= f64::from(steps) * 120.0;
                sc.volume_step(steps);
            }
            sc.wheel_acc.set(acc);
            glib::Propagation::Stop
        });
        self.video_overlay.add_controller(scroll);
    }

    fn wire_dnd(self: &Rc<Self>) {
        let drop_target = gtk4::DropTarget::new(glib::Type::INVALID, gdk4::DragAction::COPY);
        drop_target.set_types(&[gdk4::FileList::static_type(), String::static_type()]);
        drop_target.set_preload(true);

        let p_enter = Rc::clone(self);
        drop_target.connect_enter(move |dt, _, _| {
            let paths = dt
                .value()
                .map(|v| extract_dropped_paths(&v))
                .unwrap_or_default();
            p_enter.handle_drag_enter(&paths, ctrl_is_held());
            gdk4::DragAction::COPY
        });
        let p_motion = Rc::clone(self);
        drop_target.connect_motion(move |dt, _, _| {
            let paths = dt
                .value()
                .map(|v| extract_dropped_paths(&v))
                .unwrap_or_default();
            p_motion.handle_drag_enter(&paths, ctrl_is_held());
            gdk4::DragAction::COPY
        });
        let p_leave = Rc::clone(self);
        drop_target.connect_leave(move |_| {
            p_leave.osd.set_center("");
        });
        let p_drop = Rc::clone(self);
        drop_target.connect_drop(move |_, value, x, y| {
            let paths = extract_dropped_paths(value);
            if paths.is_empty() {
                p_drop.osd.set_center("");
                return false;
            }
            p_drop.handle_drop(&paths, x as i32, y as i32, ctrl_is_held());
            true
        });
        self.window.add_controller(drop_target);
    }

    pub fn handle_drag_enter(&self, paths: &[String], ctrl: bool) -> &'static str {
        let hint = if !paths.is_empty() && paths.iter().all(|p| is_sub(p)) {
            "Drop to load subtitle"
        } else if ctrl {
            "Drop to add to playlist"
        } else {
            "Drop to play"
        };
        self.osd.set_center(hint);
        hint
    }

    pub fn handle_drop(self: &Rc<Self>, paths: &[String], x: i32, y: i32, ctrl: bool) {
        self.osd.set_center("");
        if paths.is_empty() {
            return;
        }
        let on_playlist =
            self.playlist.widget.is_visible() && self.last_playlist_rect.get().contains(x, y);
        let append = on_playlist || ctrl;
        let paths_owned = paths.to_vec();
        let p_open = Rc::clone(self);
        glib::idle_add_local_once(move || {
            p_open.open_paths(&paths_owned, append);
        });
    }

    fn wire_mpv_events(self: &Rc<Self>, rx: async_channel::Receiver<()>) {
        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            while rx.recv().await.is_ok() {
                let Some(p) = weak.upgrade() else {
                    break;
                };
                if p.closing.get() {
                    break;
                }
                for ev in p.engine.drain_events() {
                    p.handle_mpv_event(ev);
                }
            }
        });
    }

    fn handle_mpv_event(self: &Rc<Self>, ev: MpvEvent) {
        match ev {
            MpvEvent::FileLoaded => {
                self.file_ready.set(true);
                self.fail_count.set(0);
                *self.aspect_name.borrow_mut() = "Default".to_string();
                let path_opt = self.current_path.borrow().clone();
                if let Some(path) = &path_opt {
                    self.settings.borrow_mut().add_recent(path);
                }
                let subs = std::mem::take(&mut *self.pending_subs.borrow_mut());
                for sub in subs {
                    self.engine.cmd(&["sub-add", &sub, "select"]);
                }
                self.update_title();
                self.update_logo();
                if let Some(resumed) = self.resumed_at.get() {
                    self.show_osd(
                        &format!(
                            "Resumed at {}  (Backspace: play from the beginning)",
                            fmt_time(resumed)
                        ),
                        3000,
                        false,
                    );
                } else if let Some(path) = &path_opt {
                    self.show_osd(&title_of(path), 1800, false);
                }
            }
            MpvEvent::EndFile { reason, .. } => {
                // MPV_END_FILE_REASON_ERROR = 4
                if reason == 4 {
                    self.file_ready.set(false);
                    let fc = self.fail_count.get() + 1;
                    self.fail_count.set(fc);
                    let name = self
                        .current_path
                        .borrow()
                        .as_deref()
                        .map(title_of)
                        .unwrap_or_default();
                    self.show_osd(&format!("Cannot open: {name}"), 3500, true);
                    if fc < 3
                        && self.playlist.count() > 1
                        && let Some(row) = self.playlist.step(1, "off", false)
                    {
                        let load_g = self.load_gen.get();
                        let weak = Rc::downgrade(self);
                        let id =
                            glib::timeout_add_local_once(Duration::from_millis(1200), move || {
                                if let Some(p) = weak.upgrade()
                                    && p.load_gen.get() == load_g
                                    && !p.closing.get()
                                {
                                    p.error_retry_timer.borrow_mut().take();
                                    p.play_row(row, true);
                                }
                            });
                        if let Some(old) = self.error_retry_timer.borrow_mut().replace(id) {
                            old.remove();
                        }
                    }
                }
            }
            MpvEvent::PropertyChange { name, value } => self.handle_prop(&name, &value),
            _ => {}
        }
    }

    fn handle_prop(self: &Rc<Self>, name: &str, value: &MpvValue) {
        match name {
            "time-pos" => {
                if !self.file_ready.get() {
                    return;
                }
                if let Some(t) = value.as_f64() {
                    self.last_pos.set(t);
                    if self.ui_style.get() == UiStyle::Modern {
                        self.modern_bottom.set_position(t);
                    } else {
                        self.seek.set_position(t);
                        if !self.seek.is_dragging() {
                            self.ctrl.time.set_times(t, self.duration());
                        }
                    }
                }
            }
            "duration" => {
                let dur = value.as_f64().unwrap_or(0.0);
                self.seek.set_duration(dur);
                self.modern_bottom.set_duration(dur);
                if dur > 0.0 {
                    let pos = if self.file_ready.get() {
                        self.last_pos.get()
                    } else {
                        0.0
                    };
                    self.ctrl.time.set_times(pos, dur);
                    if let Some(path) = self.current_path.borrow().as_deref() {
                        self.playlist.set_duration(path, dur);
                    }
                }
            }
            "pause" => self.update_play_state(),
            "volume" => {
                if let Some(v) = value.as_f64() {
                    let iv = v.round() as i32;
                    self.volume.set_volume(iv);
                    self.modern_bottom
                        .set_volume(iv, self.engine.cached_bool("mute", false));
                    let mut s = self.settings.borrow_mut();
                    if s.volume != iv {
                        s.volume = iv;
                        s.mark_dirty();
                    }
                }
            }
            "mute" => {
                if let Some(m) = value.as_bool() {
                    self.volume.set_muted(m);
                    self.modern_bottom
                        .set_volume(self.engine.cached_f64("volume", 100.0).round() as i32, m);
                    let mut s = self.settings.borrow_mut();
                    if s.mute != m {
                        s.mute = m;
                        s.mark_dirty();
                    }
                }
            }
            "track-list" => {
                self.update_logo();
                self.update_badges();
            }
            "chapter-list" => {
                let times: Vec<f64> = value
                    .as_array()
                    .map(|arr| arr.iter().filter_map(|c| c.map_f64("time")).collect())
                    .unwrap_or_default();
                self.seek.set_chapters(times.clone());
                self.modern_bottom.set_chapters(times);
            }
            "media-title" => self.update_title(),
            "idle-active" => {
                if value.as_bool().unwrap_or(false) {
                    self.file_ready.set(false);
                    self.last_pos.set(0.0);
                    self.seek.reset();
                    self.modern_bottom
                        .set_progress(0.0, 0.0, 0.0, Some(Vec::new()), None, None);
                    self.ctrl.time.set_times(0.0, 0.0);
                    self.osd.set_center("");
                }
                self.update_logo();
                self.update_badges();
                self.update_title();
                self.update_play_state();
            }
            "eof-reached" => {
                if !value.as_bool().unwrap_or(false) || !self.file_ready.get() {
                    return;
                }
                if let Some(path) = self.current_path.borrow().clone() {
                    self.settings.borrow_mut().set_position(&path, None);
                }
                let (repeat, shuffle) = {
                    let s = self.settings.borrow();
                    (s.repeat.clone(), s.shuffle)
                };
                if repeat == "one" {
                    self.engine.cmd(&["seek", "0", "absolute"]);
                    self.engine.set_bool("pause", false);
                    return;
                }
                if let Some(row) = self.playlist.step(1, &repeat, shuffle) {
                    self.play_row(row, false);
                } else {
                    self.stop(false);
                }
            }
            "hwdec-current" => self.update_badges(),
            "video-params" => {
                if value.map_i64("dw").unwrap_or(0) > 0 && self.autofit_pending.get() {
                    self.autofit();
                }
                self.update_badges();
            }
            "paused-for-cache" | "cache-buffering-state" => self.update_buffering(),
            "demuxer-cache-time" => {
                let is_remote = self.current_path.borrow().as_deref().is_some_and(is_url);
                if is_remote && let Some(c) = value.as_f64() {
                    self.seek.set_cache_end(Some(c));
                    self.modern_bottom.set_cache(c);
                } else {
                    self.seek.set_cache_end(None);
                    self.modern_bottom.set_cache(0.0);
                }
            }
            "ab-loop-a" | "ab-loop-b" => self.update_ab(),
            _ => {}
        }
    }

    // -- layout --------------------------------------------------------------------------------
    pub fn relayout(&self) {
        let w = self.window.width().max(1);
        let h = self.window.height().max(1);
        self.allocate_layout(w, h);
        self.canvas.queue_allocate();
    }

    pub fn ui_style(&self) -> UiStyle {
        self.ui_style.get()
    }

    pub fn dismiss_popover(&self) {
        let prev = self.active_popover.borrow_mut().take();
        if let Some(prev) = prev {
            prev.popdown();
            prev.unparent();
        }
    }

    pub fn set_ui_style(self: &Rc<Self>, style: UiStyle) {
        self.settings.borrow_mut().ui_style = style.as_str().to_string();
        if self.ui_style.replace(style) == style {
            return;
        }
        let modern = style == UiStyle::Modern;
        if modern {
            self.window.add_css_class("outplayer-modern");
        } else {
            self.window.remove_css_class("outplayer-modern");
        }
        if let Some(cp) = self.control_panel.borrow().as_ref() {
            if modern {
                cp.window.add_css_class("outplayer-modern");
            } else {
                cp.window.remove_css_class("outplayer-modern");
            }
        }
        self.logo.set_ui_style(style);
        self.osd.set_ui_style(style);
        self.bubble.set_ui_style(style);
        self.playlist.set_ui_style(style);
        self.modern_hud_visible.set(true);
        if self.is_fullscreen() && modern {
            self.modern_fs_top.set(false);
            self.modern_fs_bottom.set(false);
            self.set_modern_hud_targets(false, false, false);
        } else {
            self.set_modern_hud_targets(true, true, false);
        }
        self.update_title();
        self.update_badges();
        let pos = self.last_pos.get();
        let dur = self.duration();
        if modern {
            self.modern_bottom.set_duration(dur);
            self.modern_bottom.set_position(pos);
        } else {
            self.seek.set_duration(dur);
            self.seek.set_position(pos);
            self.ctrl.time.set_times(pos, dur);
        }
        self.update_play_state();
        self.relayout();
    }

    pub fn set_modern_hud_targets(self: &Rc<Self>, top: bool, bottom: bool, animate: bool) {
        let tt = if top { 1.0 } else { 0.0 };
        let bt = if bottom { 1.0 } else { 0.0 };
        self.modern_top_target.set(tt);
        self.modern_bottom_target.set(bt);
        if top || bottom {
            self.modern_hud_visible.set(true);
        }
        if !animate {
            if let Some(id) = self.hud_anim_timer.borrow_mut().take() {
                id.remove();
            }
            self.modern_top_slide.set(tt);
            self.modern_bottom_slide.set(bt);
            self.modern_hud_visible.set(top || bottom);
            self.relayout();
            return;
        }
        if self.hud_anim_timer.borrow().is_some() {
            return;
        }
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local(Duration::from_millis(20), move || {
            let Some(p) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if p.closing.get() {
                p.hud_anim_timer.borrow_mut().take();
                return glib::ControlFlow::Break;
            }
            let step = |cur: f64, tgt: f64| -> f64 {
                let d = tgt - cur;
                if d.abs() < 0.03 {
                    tgt
                } else {
                    (cur + d * 0.40).clamp(0.0, 1.0)
                }
            };
            let nt = step(p.modern_top_slide.get(), p.modern_top_target.get());
            let nb = step(p.modern_bottom_slide.get(), p.modern_bottom_target.get());
            p.modern_top_slide.set(nt);
            p.modern_bottom_slide.set(nb);
            let done = (nt - p.modern_top_target.get()).abs() < 0.001
                && (nb - p.modern_bottom_target.get()).abs() < 0.001;
            if done && nt == 0.0 && nb == 0.0 {
                p.modern_hud_visible.set(false);
            }
            p.relayout();
            if done {
                p.hud_anim_timer.borrow_mut().take();
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
        *self.hud_anim_timer.borrow_mut() = Some(id);
    }

    fn reveal_modern_hud(self: &Rc<Self>) {
        if self.ui_style.get() != UiStyle::Modern || self.is_fullscreen() {
            return;
        }
        if self.modern_top_target.get() < 0.99 || self.modern_bottom_target.get() < 0.99 {
            self.set_modern_hud_targets(true, true, true);
        }
    }

    fn allocate_layout(&self, width: i32, height: i32) {
        let w = width.max(1);
        let h = height.max(1);
        let size_changed = (w, h) != self.last_layout_size.get();
        self.last_layout_size.set((w, h));
        let pw = self.settings.borrow().playlist_width;
        let fs = self.is_fullscreen();
        let ui_style = self.ui_style.get();
        let ts = self.modern_top_slide.get();
        let bs = self.modern_bottom_slide.get();
        let rects = compute_layout(LayoutInput {
            width: w,
            height: h,
            playlist_width: pw,
            playlist_visible: self.playlist_visible.get(),
            fullscreen: fs,
            maximized: self.is_maximized(),
            fs_top: self.fs_top.get(),
            fs_bottom: self.fs_bottom.get(),
            fs_right: self.fs_right.get(),
            fs_pin: self.fs_pin.get(),
            ui_style,
            modern_hud_visible: self.modern_hud_visible.get() || ts > 0.01 || bs > 0.01,
            modern_top_slide: ts,
            modern_bottom_slide: bs,
        });

        self.last_video_rect.set(rects.video_area);
        self.last_playlist_rect.set(rects.playlist);

        set_vis(&self.fs_top_bg, rects.show_fs_top_bg);
        set_vis(&self.fs_bottom_bg, rects.show_fs_bottom_bg);
        set_vis(&self.fs_right_bg, rects.show_fs_right_bg);
        set_vis(&self.title.widget, rects.show_top);
        set_vis(&self.seek.widget, rects.show_bottom);
        set_vis(&self.volume.widget, rects.show_bottom);
        set_vis(&self.ctrl.widget, rects.show_bottom);
        set_vis(
            &self.modern_vignette.widget,
            rects.show_modern_top || rects.show_modern_bottom,
        );
        set_vis(&self.modern_top.widget, rects.show_modern_top);
        set_vis(&self.modern_bottom.widget, rects.show_modern_bottom);
        if ui_style == UiStyle::Modern {
            self.modern_top.widget.set_opacity(ts);
            self.modern_bottom.widget.set_opacity(bs);
            self.modern_vignette.widget.set_opacity(ts.max(bs));
        }
        set_vis(&self.playlist.widget, rects.show_right);
        if ui_style == UiStyle::Modern {
            self.osd
                .set_top_offset(if rects.show_modern_top { 60.0 } else { 18.0 });
        }
        if !rects.show_bottom && !rects.show_modern_bottom {
            self.bubble.hide();
            self.bubble_rect.set(None);
        }

        PlayerCanvas::allocate_child(&self.video_overlay, rects.video_area);
        if rects.show_fs_top_bg {
            PlayerCanvas::allocate_child(&self.fs_top_bg, rects.fs_top_bg);
        }
        if rects.show_fs_bottom_bg {
            PlayerCanvas::allocate_child(&self.fs_bottom_bg, rects.fs_bottom_bg);
        }
        if rects.show_fs_right_bg {
            PlayerCanvas::allocate_child(&self.fs_right_bg, rects.fs_right_bg);
        }
        PlayerCanvas::allocate_child(&self.title.widget, rects.title);
        if rects.show_bottom {
            PlayerCanvas::allocate_child(&self.seek.widget, rects.seek);
            PlayerCanvas::allocate_child(&self.volume.widget, rects.volume);
            PlayerCanvas::allocate_child(&self.ctrl.widget, rects.ctrl);
            self.ctrl.relayout(rects.ctrl.w);
        }
        if rects.show_modern_top || rects.show_modern_bottom {
            PlayerCanvas::allocate_child(&self.modern_vignette.widget, rects.video_area);
        }
        if rects.show_modern_top {
            PlayerCanvas::allocate_child(&self.modern_top.widget, rects.modern_top);
        }
        if rects.show_modern_bottom {
            PlayerCanvas::allocate_child(&self.modern_bottom.widget, rects.modern_bottom);
        }
        if rects.show_right {
            PlayerCanvas::allocate_child(&self.playlist.widget, rects.playlist);
            self.playlist.relayout_footer(rects.playlist.w);
        }

        if let Some(br) = self.bubble_rect.get()
            && self.bubble.widget.is_visible()
        {
            PlayerCanvas::allocate_child(&self.bubble.widget, br);
        }

        for (grip, &rect) in self.grips.iter().zip(rects.grips.iter()) {
            set_vis(grip, rects.resizable);
            PlayerCanvas::allocate_child(grip, rect);
        }

        if self.sub_margin.get() != Some(rects.sub_margin_y) {
            self.sub_margin.set(Some(rects.sub_margin_y));
            self.engine
                .set_i64("sub-margin-y", i64::from(rects.sub_margin_y));
        }
        let _ = size_changed;
    }

    // -- state queries -------------------------------------------------------------------------
    pub fn has_file(&self) -> bool {
        !self.engine.cached_bool("idle-active", true)
    }

    pub fn is_playing(&self) -> bool {
        self.has_file()
            && !self.engine.cached_bool("pause", false)
            && !self.engine.cached_bool("eof-reached", false)
    }

    pub fn is_fullscreen(&self) -> bool {
        self.is_fullscreen_flag.get()
    }

    pub fn is_maximized(&self) -> bool {
        self.is_maximized_flag.get()
    }

    pub fn file_ready(&self) -> bool {
        self.file_ready.get()
    }

    pub fn last_pos(&self) -> f64 {
        self.last_pos.get()
    }

    pub fn video_size(&self) -> (i32, i32) {
        let r = self.last_video_rect.get();
        (r.w, r.h)
    }

    pub fn duration(&self) -> f64 {
        self.engine.cached_f64("duration", 0.0)
    }

    pub fn position(&self) -> f64 {
        if self.file_ready.get() {
            self.last_pos.get()
        } else {
            0.0
        }
    }

    pub fn tracks(&self) -> Vec<MpvValue> {
        self.engine
            .cached("track-list")
            .as_array()
            .map(|a| a.to_vec())
            .unwrap_or_default()
    }

    pub fn tracks_of_type(&self, kind: &str) -> Vec<MpvValue> {
        self.tracks()
            .into_iter()
            .filter(|t| t.map_str("type") == Some(kind))
            .collect()
    }

    pub fn chapters(&self) -> Vec<(f64, String)> {
        self.engine
            .cached("chapter-list")
            .as_array()
            .map(|arr| {
                arr.iter()
                    .map(|c| {
                        (
                            c.map_f64("time").unwrap_or(0.0),
                            c.map_str("title").unwrap_or("").to_string(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn ab_points(&self) -> (Option<f64>, Option<f64>) {
        (
            self.engine.cached("ab-loop-a").as_f64(),
            self.engine.cached("ab-loop-b").as_f64(),
        )
    }

    pub fn flips(&self) -> (bool, bool) {
        (self.hflip.get(), self.vflip.get())
    }

    fn has_video(&self) -> bool {
        self.tracks()
            .iter()
            .any(|t| t.map_str("type") == Some("video") && t.map_bool("selected").unwrap_or(false))
    }

    pub fn show_osd(&self, text: &str, ms: u64, error: bool) {
        let color = if error { Some(skin::DANGER) } else { None };
        self.osd.show_message(text, ms, color);
    }

    fn update_ab(&self) {
        let (a, b) = self.ab_points();
        self.seek.set_ab(a, b);
        self.modern_bottom.set_ab(a, b);
    }

    fn update_buffering(&self) {
        if self.engine.cached_bool("paused-for-cache", false) && self.has_file() {
            let pct = self.engine.cached_i64("cache-buffering-state", 0);
            self.osd.set_center(&format!("Buffering {pct}%"));
        } else {
            self.osd.set_center("");
        }
    }

    fn update_play_state(self: &Rc<Self>) {
        let playing = self.is_playing();
        self.ctrl
            .play_btn
            .set_icon(if playing { "pause" } else { "play" });
        self.modern_bottom.set_playing(playing);
        self.inhibitor.set(
            Some(&self.app),
            Some(&self.window),
            playing && self.has_video(),
        );
        self.apply_on_top();
        if !playing {
            // Stop idle autosave timer when paused/stopped so zero periodic wakeups remain.
            if let Some(id) = self.save_timer.borrow_mut().take() {
                id.remove();
            }
            self.remember_position();
            self.settings.borrow_mut().save_if_dirty();
            self.show_cursor();
            if !self.is_fullscreen() {
                self.reveal_modern_hud();
            }
        } else {
            if self.save_timer.borrow().is_none() {
                let weak_save = Rc::downgrade(self);
                let save_id = glib::timeout_add_local(Duration::from_secs(15), move || {
                    let Some(p) = weak_save.upgrade() else {
                        return glib::ControlFlow::Break;
                    };
                    if p.closing.get() || !p.is_playing() {
                        p.save_timer.borrow_mut().take();
                        return glib::ControlFlow::Break;
                    }
                    p.remember_position();
                    p.settings.borrow_mut().save_if_dirty();
                    glib::ControlFlow::Continue
                });
                *self.save_timer.borrow_mut() = Some(save_id);
            }
            self.restart_cursor_timer();
        }
    }

    fn update_logo(&self) {
        let idle = self.engine.cached_bool("idle-active", true);
        let audio_only = self.file_ready.get() && !self.has_video();
        let title = if audio_only && !idle {
            self.current_path
                .borrow()
                .as_deref()
                .map(title_of)
                .unwrap_or_default()
        } else {
            String::new()
        };
        self.logo.set_audio_title(&title);
        self.logo.widget.set_visible(idle || audio_only);
    }

    fn update_badges(&self) {
        if !self.has_file() || !self.file_ready.get() {
            self.ctrl.badges.set_items(Vec::new());
            self.modern_bottom.set_badges("", "", false, 1.0);
            return;
        }
        let mut items = Vec::new();
        let mut vc = String::new();
        let mut ac = String::new();
        let mut hw_flag = false;
        let tracks = self.tracks();
        if let Some(video) = tracks
            .iter()
            .find(|t| t.map_str("type") == Some("video") && t.map_bool("selected").unwrap_or(false))
            && !video.map_bool("albumart").unwrap_or(false)
        {
            let hw = self
                .engine
                .cached_str("hwdec-current")
                .is_some_and(|v| !v.is_empty() && v != "no");
            hw_flag = hw;
            items.push((if hw { "H/W" } else { "S/W" }.to_string(), hw));
            if let Some(c) = video.map_str("codec") {
                vc = video_codec_label(c);
                items.push((vc.clone(), false));
            }
        }
        if let Some(audio) = tracks
            .iter()
            .find(|t| t.map_str("type") == Some("audio") && t.map_bool("selected").unwrap_or(false))
            && let Some(c) = audio.map_str("codec")
        {
            ac = audio_codec_label(c);
            items.push((ac.clone(), false));
        }
        self.ctrl.badges.set_items(items);
        let speed = self.engine.cached_f64("speed", 1.0);
        self.modern_bottom.set_badges(&vc, &ac, hw_flag, speed);
    }

    pub fn update_title(&self) {
        let path_opt = self.current_path.borrow().clone();
        if !self.has_file() || path_opt.is_none() {
            self.title.set_title("");
            self.modern_top.set_title(APP_NAME);
            self.window.set_title(Some(APP_NAME));
            return;
        }
        let path = path_opt.unwrap_or_default();
        let name = if is_url(&path) {
            self.engine
                .cached_str("media-title")
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| path.clone())
        } else {
            title_of(&path)
        };
        let count = self.playlist.count();
        let prefix = match self.playlist.current_row() {
            Some(row) if count > 1 => format!("[{}/{count}] ", row + 1),
            _ => String::new(),
        };
        let full = format!("{prefix}{name}");
        self.title.set_title(&full);
        self.modern_top.set_title(&full);
        self.window.set_title(Some(&format!("{name} - {APP_NAME}")));
    }

    fn remember_position(&self) {
        let Some(path) = self.current_path.borrow().clone() else {
            return;
        };
        if !self.file_ready.get() {
            return;
        }
        let pos = self.last_pos.get();
        let dur = self.duration();
        let mut s = self.settings.borrow_mut();
        if s.resume && pos > 5.0 && (dur <= 0.0 || pos < dur - (dur * 0.03).max(10.0)) {
            s.set_position(&path, Some(pos));
        } else {
            s.set_position(&path, None);
        }
    }

    // -- opening media -------------------------------------------------------------------------
    pub fn open_paths(self: &Rc<Self>, paths: &[String], append: bool) {
        let clean: Vec<String> = paths.iter().filter(|p| !p.is_empty()).cloned().collect();
        if clean.is_empty() {
            return;
        }
        if !self.gl_ready.get() {
            self.pending_open.borrow_mut().push((clean, append));
            return;
        }
        let mut items = Vec::new();
        for p in expand_paths(&clean) {
            if !is_url(&p) && is_playlist(&p) && ext(&p) != ".cue" {
                let parsed = read_playlist_file(&p);
                if parsed.is_empty() {
                    items.push(p);
                } else {
                    items.extend(parsed);
                }
            } else {
                items.push(p);
            }
        }
        let (subs, media): (Vec<String>, Vec<String>) = items.into_iter().partition(|p| is_sub(p));
        if media.is_empty() {
            if !subs.is_empty() && self.has_file() {
                self.add_subtitles(&subs);
            } else if !subs.is_empty() {
                self.show_osd("Open a video first, then add the subtitle", 3000, true);
            } else {
                self.show_osd("No playable files found", 3000, true);
            }
            return;
        }
        if let Some(first_local) = media.iter().find(|p| !is_url(p))
            && let Some(parent) = Path::new(first_local).parent()
        {
            let mut s = self.settings.borrow_mut();
            s.last_dir = parent.to_string_lossy().into_owned();
            s.mark_dirty();
        }
        if append {
            let first = self.playlist.add(&media);
            if !self.has_file() {
                *self.pending_subs.borrow_mut() = subs;
                self.play_row(first, true);
            } else {
                self.show_osd(
                    &format!(
                        "Added {} file{} to the playlist",
                        media.len(),
                        if media.len() == 1 { "" } else { "s" }
                    ),
                    1800,
                    false,
                );
            }
            return;
        }
        let (group, row) = if clean.len() == 1 && media.len() == 1 && Path::new(&media[0]).is_file()
        {
            let g = similar_files(&media[0]);
            let r = g.iter().position(|x| x == &media[0]).unwrap_or(0);
            (g, r)
        } else {
            (media, 0)
        };
        self.playlist.set_items(&group);
        *self.pending_subs.borrow_mut() = subs;
        self.play_row(row, true);
    }

    pub fn play_row(self: &Rc<Self>, row: usize, remember: bool) {
        let Some(path) = self.playlist.path(row) else {
            return;
        };
        if remember {
            self.remember_position();
        }
        self.load_gen.set(self.load_gen.get().wrapping_add(1));
        self.playlist.set_current(Some(row));
        *self.current_path.borrow_mut() = Some(path.clone());
        self.file_ready.set(false);
        self.last_pos.set(0.0);
        self.autofit_pending.set(true);
        self.seek.reset();
        self.ctrl.time.set_times(0.0, 0.0);
        let start = {
            let s = self.settings.borrow();
            if s.resume {
                s.get_position(&path)
            } else {
                None
            }
        };
        self.resumed_at.set(start);
        self.engine.set_bool("pause", false);
        self.engine.load(&path, start);
        self.update_title();
    }

    pub fn add_subtitles(&self, paths: &[String]) {
        if !self.has_file() || paths.is_empty() {
            return;
        }
        for path in paths {
            self.engine.cmd(&["sub-add", path, "select"]);
        }
        self.engine.set_bool("sub-visibility", true);
        if let Some(last) = paths.last() {
            if let Some(parent) = Path::new(last).parent() {
                let mut s = self.settings.borrow_mut();
                s.last_sub_dir = parent.to_string_lossy().into_owned();
                s.mark_dirty();
            }
            self.show_osd(&format!("Subtitle: {}", title_of(last)), 2500, false);
        }
    }

    pub fn stop(self: &Rc<Self>, remember: bool) {
        if remember {
            self.remember_position();
        }
        self.file_ready.set(false);
        self.engine.cmd(&["stop"]);
        self.settings.borrow_mut().save_if_dirty();
    }

    pub fn prev_file(self: &Rc<Self>) {
        self.step_file(-1);
    }

    pub fn next_file(self: &Rc<Self>) {
        self.step_file(1);
    }

    fn step_file(self: &Rc<Self>, direction: isize) {
        if self.playlist.count() == 0 {
            return;
        }
        let (repeat, shuffle) = {
            let s = self.settings.borrow();
            (s.repeat.clone(), s.shuffle)
        };
        let Some(row) = self.playlist.step(direction, &repeat, shuffle) else {
            self.show_osd(
                if direction > 0 {
                    "Last file"
                } else {
                    "First file"
                },
                1800,
                false,
            );
            return;
        };
        self.play_row(row, true);
    }

    pub fn clear_recent(&self) {
        let mut s = self.settings.borrow_mut();
        s.clear_recent();
        s.save();
    }

    // -- playback actions ----------------------------------------------------------------------
    pub fn toggle_pause(self: &Rc<Self>) {
        if !self.has_file() {
            if self.playlist.count() > 0 {
                let row = self.playlist.current_row().unwrap_or(0);
                self.play_row(row, true);
            } else {
                self.open_files_dialog(false);
            }
            return;
        }
        if self.engine.cached_bool("eof-reached", false) {
            self.engine.cmd(&["seek", "0", "absolute"]);
            self.engine.set_bool("pause", false);
            return;
        }
        let paused = !self.engine.cached_bool("pause", false);
        self.engine.set_bool("pause", paused);
        self.show_osd(if paused { "Pause" } else { "Play" }, 1800, false);
    }

    fn seek_osd(&self, target: f64) {
        let dur = self.duration();
        let text = if dur > 0.0 {
            format!("{} / {}", fmt_time(target), fmt_time(dur))
        } else {
            fmt_time(target)
        };
        self.show_osd(&text, 1800, false);
    }

    pub fn seek_rel(&self, amount: f64) {
        if !self.has_file() || !self.file_ready.get() {
            return;
        }
        let now = Instant::now();
        let base = match self.seek_target.get() {
            Some((t, target)) if now.duration_since(t) < Duration::from_millis(600) => target,
            _ => self.last_pos.get(),
        };
        let dur = self.duration();
        let mut target = (base + amount).max(0.0);
        if dur > 0.0 {
            target = target.min(dur);
        }
        self.seek_target.set(Some((now, target)));
        self.engine.cmd(&["seek", &format!("{amount}"), "relative"]);
        self.seek_osd(target);
    }

    pub fn seek_abs(&self, seconds: f64) {
        if !self.has_file() {
            return;
        }
        let clamped = seconds.max(0.0);
        self.engine
            .cmd(&["seek", &format!("{clamped:.3}"), "absolute"]);
        self.seek_osd(clamped);
    }

    fn seek_bar_seek(&self, seconds: f64, exact: bool) {
        if !self.has_file() {
            return;
        }
        let mode = if exact {
            "absolute+exact"
        } else {
            "absolute+keyframes"
        };
        self.engine.cmd(&["seek", &format!("{seconds:.3}"), mode]);
        self.ctrl.time.set_times(seconds, self.duration());
    }

    fn seek_hover(&self, seconds: f64, x: i32) {
        let modern = self.ui_style.get() == UiStyle::Modern;
        let seek_vis = if modern {
            self.modern_bottom.widget.is_visible()
        } else {
            self.seek.widget.is_visible()
        };
        if seconds < 0.0 || !seek_vis {
            self.bubble.hide();
            self.bubble_rect.set(None);
            return;
        }
        let mut text = fmt_time(seconds);
        let mut cur_title = None;
        for (time, title) in self.chapters() {
            if time <= seconds {
                cur_title = Some(title);
            }
        }
        if let Some(t) = cur_title
            && !t.is_empty()
        {
            text.push_str("  ");
            text.push_str(&t);
        }
        let fs = self.is_fullscreen();
        let w = self.window.width().max(1);
        let h = self.window.height().max(1);
        let rects = compute_layout(LayoutInput {
            width: w,
            height: h,
            playlist_width: self.settings.borrow().playlist_width,
            playlist_visible: self.playlist_visible.get(),
            fullscreen: fs,
            maximized: self.is_maximized(),
            fs_top: self.fs_top.get(),
            fs_bottom: self.fs_bottom.get(),
            fs_right: self.fs_right.get(),
            fs_pin: self.fs_pin.get(),
            ui_style: self.ui_style.get(),
            modern_hud_visible: self.modern_hud_visible.get(),
            modern_top_slide: self.modern_top_slide.get(),
            modern_bottom_slide: self.modern_bottom_slide.get(),
        });
        let (cx, by_anchor) = if modern {
            (rects.modern_bottom.x + x, rects.modern_bottom.y - 6)
        } else {
            (rects.seek.x + x, rects.seek.y - 1)
        };
        let (bx, by, bw, bh) = self.bubble.prepare(&text, cx, by_anchor, w);
        let br = Rect::new(bx, by, bw, bh);
        self.bubble_rect.set(Some(br));
        PlayerCanvas::allocate_child(&self.bubble.widget, br);
        self.canvas.queue_allocate();
    }

    pub fn frame_step(&self, direction: i32) {
        if !self.has_file() {
            return;
        }
        let cmd = if direction > 0 {
            "frame-step"
        } else {
            "frame-back-step"
        };
        self.engine.cmd(&[cmd]);
        self.show_osd(
            if direction > 0 {
                "Next frame"
            } else {
                "Previous frame"
            },
            900,
            false,
        );
    }

    pub fn set_speed(&self, value: f64) {
        let clamped = ((value * 100.0).round() / 100.0).clamp(0.2, 12.0);
        self.engine.set_f64("speed", clamped);
        let label = if ((clamped * 100.0).round() as i64) % 10 == 0 {
            format!("Speed: {clamped:.1}x")
        } else {
            format!("Speed: {clamped:.2}x")
        };
        self.show_osd(&label, 1800, false);
        self.update_badges();
    }

    pub fn change_speed(&self, delta: f64) {
        self.set_speed(self.engine.cached_f64("speed", 1.0) + delta);
    }

    pub fn toggle_speed_reset(&self) {
        let cur = self.engine.cached_f64("speed", 1.0);
        let (target, next_saved) = next_toggle_speed(cur, self.saved_speed.get());
        self.saved_speed.set(next_saved);
        self.set_speed(target);
    }

    pub fn ab_set(&self, which: &str) {
        if !self.has_file() {
            return;
        }
        let pos = self.position();
        let prop = if which == "a" {
            "ab-loop-a"
        } else {
            "ab-loop-b"
        };
        self.engine.set_f64(prop, pos);
        let label = if which == "a" { "start" } else { "end" };
        self.show_osd(
            &format!("A-B repeat: {label} point {}", fmt_time(pos)),
            1800,
            false,
        );
    }

    pub fn ab_clear(&self) {
        self.engine.set_str("ab-loop-a", "no");
        self.engine.set_str("ab-loop-b", "no");
        self.show_osd("A-B repeat: off", 1800, false);
    }

    pub fn chapter_step(&self, direction: i32) {
        if self.chapters().is_empty() || !self.has_file() {
            self.show_osd("No chapters", 1800, false);
            return;
        }
        self.engine.cmd(&["add", "chapter", &direction.to_string()]);
        self.show_osd(
            if direction > 0 {
                "Next chapter"
            } else {
                "Previous chapter"
            },
            1800,
            false,
        );
    }

    pub fn set_chapter(&self, index: i64) {
        self.engine.set_i64("chapter", index);
    }

    pub fn set_repeat(&self, mode: &str) {
        let shuffle = {
            let mut s = self.settings.borrow_mut();
            s.repeat = mode.to_string();
            s.mark_dirty();
            s.shuffle
        };
        self.playlist.set_modes(mode, shuffle);
        let msg = match mode {
            "one" => "Repeat: current file",
            "all" => "Repeat: playlist",
            _ => "Repeat: off",
        };
        self.show_osd(msg, 1800, false);
    }

    pub fn cycle_repeat(&self) {
        let next = match self.settings.borrow().repeat.as_str() {
            "off" => "one",
            "one" => "all",
            _ => "off",
        };
        self.set_repeat(next);
    }

    pub fn toggle_shuffle(&self) {
        let (repeat, shuffle) = {
            let mut s = self.settings.borrow_mut();
            s.shuffle = !s.shuffle;
            s.mark_dirty();
            (s.repeat.clone(), s.shuffle)
        };
        self.playlist.set_modes(&repeat, shuffle);
        self.show_osd(
            &format!("Shuffle: {}", if shuffle { "on" } else { "off" }),
            1800,
            false,
        );
    }

    pub fn toggle_resume(&self) {
        let on = {
            let mut s = self.settings.borrow_mut();
            s.resume = !s.resume;
            s.mark_dirty();
            s.resume
        };
        self.show_osd(
            &format!(
                "Remember playback position: {}",
                if on { "on" } else { "off" }
            ),
            1800,
            false,
        );
    }

    // -- subtitles -----------------------------------------------------------------------------
    pub fn toggle_sub_visibility(&self) {
        let visible = !self.engine.cached_bool("sub-visibility", true);
        self.engine.set_bool("sub-visibility", visible);
        {
            let mut s = self.settings.borrow_mut();
            s.sub_visible = visible;
            s.mark_dirty();
        }
        self.show_osd(
            &format!("Subtitles: {}", if visible { "show" } else { "hide" }),
            1800,
            false,
        );
    }

    pub fn set_track_off(&self, kind: &str) {
        let (prop, label) = match kind {
            "sub" => ("sid", "Subtitle"),
            "audio" => ("aid", "Audio"),
            _ => ("vid", "Video"),
        };
        self.engine.set_str(prop, "no");
        self.show_osd(&format!("{label}: off"), 1800, false);
    }

    pub fn set_track_id(&self, kind: &str, track_id: i64) {
        let (prop, label) = match kind {
            "sub" => ("sid", "Subtitle"),
            "audio" => ("aid", "Audio"),
            _ => ("vid", "Video"),
        };
        self.engine.set_i64(prop, track_id);
        if kind == "sub" {
            self.engine.set_bool("sub-visibility", true);
        }
        let info = self
            .tracks_of_type(kind)
            .into_iter()
            .find(|t| t.map_i64("id") == Some(track_id))
            .map(|t| track_label(&t))
            .unwrap_or_else(|| track_id.to_string());
        self.show_osd(&format!("{label}: {info}"), 2200, false);
    }

    pub fn cycle_track(&self, kind: &str) {
        if !self.has_file() {
            return;
        }
        let tracks = self.tracks_of_type(kind);
        if tracks.is_empty() {
            let name = if kind == "sub" { "subtitle" } else { kind };
            self.show_osd(&format!("No {name} tracks"), 1800, false);
            return;
        }
        let mut choices: Vec<Option<i64>> = tracks
            .iter()
            .filter_map(|t| t.map_i64("id"))
            .map(Some)
            .collect();
        if kind == "sub" {
            choices.push(None);
        }
        let current = tracks
            .iter()
            .find(|t| t.map_bool("selected").unwrap_or(false))
            .and_then(|t| t.map_i64("id"));
        let idx = choices
            .iter()
            .position(|&c| c == current)
            .map_or(0, |i| (i + 1) % choices.len());
        match choices[idx] {
            Some(id) => self.set_track_id(kind, id),
            None => self.set_track_off(kind),
        }
    }

    pub fn set_secondary_sub_off(&self) {
        self.engine.set_str("secondary-sid", "no");
    }

    pub fn set_secondary_sub_id(&self, tid: i64) {
        self.engine.set_i64("secondary-sid", tid);
    }

    pub fn sub_delay(&self, delta: Option<f64>) {
        let val = match delta {
            None => 0.0,
            Some(d) => ((self.engine.cached_f64("sub-delay", 0.0) + d) * 1000.0).round() / 1000.0,
        };
        self.engine.set_f64("sub-delay", val);
        self.show_osd(&format!("Subtitle sync: {val:+.1} sec"), 1800, false);
    }

    pub fn sub_scale(&self, delta: f64) {
        let cur = self.engine.cached_f64("sub-scale", 1.0);
        let next = (cur + delta).clamp(0.3, 3.0);
        self.engine.set_f64("sub-scale", next);
        self.show_osd(
            &format!("Subtitle size: {}%", (next * 100.0).round() as i32),
            1800,
            false,
        );
    }

    pub fn sub_move(&self, direction: i64) {
        let next = self.engine.add_i64("sub-pos", direction * 2, 0, 150);
        self.show_osd(&format!("Subtitle position: {next}"), 1800, false);
    }

    pub fn sub_reset(&self) {
        let pos = self.settings.borrow().sub_pos;
        self.engine.set_f64("sub-scale", 1.0);
        self.engine.set_i64("sub-pos", i64::from(pos));
        self.engine.set_f64("sub-delay", 0.0);
        self.show_osd("Subtitle size and position reset", 1800, false);
    }

    pub fn sub_seek(&self, direction: i32) {
        if self.has_file() {
            self.engine.cmd(&["sub-seek", &direction.to_string()]);
        }
    }

    pub fn set_sub_codepage(&self, codepage: &str) {
        {
            let mut s = self.settings.borrow_mut();
            s.sub_codepage = codepage.to_string();
            s.mark_dirty();
        }
        self.engine.set_str("sub-codepage", codepage);
        if self.has_file() {
            self.engine.cmd(&["sub-reload"]);
        }
        self.show_osd(&format!("Subtitle encoding: {codepage}"), 1800, false);
    }

    // -- video ---------------------------------------------------------------------------------
    pub fn set_aspect(&self, label: &str, value: &str) {
        *self.aspect_name.borrow_mut() = label.to_string();
        self.engine.set_str("video-aspect-override", value);
        self.show_osd(&format!("Aspect ratio: {label}"), 1800, false);
    }

    pub fn set_display_mode(&self, mode: &str) {
        *self.display_mode.borrow_mut() = mode.to_string();
        self.engine.set_bool("keepaspect", mode != "stretch");
        self.engine
            .set_f64("panscan", if mode == "fill" { 1.0 } else { 0.0 });
        self.engine.set_bool("video-unscaled", mode == "original");
        let msg = match mode {
            "fill" => "Fill window (crop)",
            "stretch" => "Stretch to window",
            "original" => "Original size",
            _ => "Keep aspect ratio",
        };
        self.show_osd(msg, 1800, false);
    }

    pub fn zoom(&self, delta: f64) {
        let next = self.engine.add_f64("video-zoom", delta, -2.0, 3.0);
        self.show_osd(
            &format!("Zoom: {}%", (2.0_f64.powf(next) * 100.0).round() as i32),
            1800,
            false,
        );
    }

    pub fn pan(&self, dx: f64, dy: f64) {
        if dx != 0.0 {
            self.engine.add_f64("video-pan-x", dx, -3.0, 3.0);
        }
        if dy != 0.0 {
            self.engine.add_f64("video-pan-y", dy, -3.0, 3.0);
        }
    }

    pub fn reset_geometry(&self) {
        for prop in ["video-zoom", "video-pan-x", "video-pan-y"] {
            self.engine.set_f64(prop, 0.0);
        }
        self.set_aspect("Default", "-1");
        self.set_display_mode("fit");
        self.show_osd("Pan & Scan reset", 1800, false);
    }

    pub fn rotate(&self, degrees: Option<i64>) {
        let deg = degrees.unwrap_or((self.engine.cached_i64("video-rotate", 0) + 90) % 360);
        self.engine.set_i64("video-rotate", deg);
        self.show_osd(&format!("Rotation: {deg}°"), 1800, false);
    }

    pub fn toggle_flip(&self, name: &str) {
        let on = if name == "hflip" {
            let v = !self.hflip.get();
            self.hflip.set(v);
            v
        } else {
            let v = !self.vflip.get();
            self.vflip.set(v);
            v
        };
        let label = format!("@fp{name}:{name}");
        self.engine.cmd(&["vf", "toggle", &label]);
        let text = if name == "hflip" {
            "Flip horizontally"
        } else {
            "Flip vertically"
        };
        self.show_osd(
            &format!("{text}: {}", if on { "on" } else { "off" }),
            1800,
            false,
        );
    }

    pub fn image_adjust(&self, prop: &str, direction: i64) {
        let val = self.engine.add_i64(prop, direction * 2, -100, 100);
        let mut chars = prop.chars();
        let cap = chars
            .next()
            .map(|c| c.to_ascii_uppercase().to_string() + chars.as_str())
            .unwrap_or_default();
        self.show_osd(&format!("{cap}: {val:+}"), 1800, false);
    }

    pub fn image_reset(&self) {
        for prop in ["brightness", "contrast", "saturation", "hue", "gamma"] {
            self.engine.set_i64(prop, 0);
        }
        self.show_osd("Image adjustments reset", 1800, false);
    }

    pub fn toggle_deinterlace(&self) {
        let on = !self.engine.cached_bool("deinterlace", false);
        self.engine.set_bool("deinterlace", on);
        self.show_osd(
            &format!("Deinterlace: {}", if on { "on" } else { "off" }),
            1800,
            false,
        );
    }

    pub fn set_hwdec(&self, enabled: bool) {
        {
            let mut s = self.settings.borrow_mut();
            s.hwdec = enabled;
            s.mark_dirty();
        }
        let renderer = self.engine.gl_renderer.borrow().clone();
        self.engine
            .set_str("hwdec", Engine::hwdec_value(enabled, &renderer));
        self.show_osd(
            &format!("Hardware decoding: {}", if enabled { "on" } else { "off" }),
            1800,
            false,
        );
    }

    // -- audio ---------------------------------------------------------------------------------
    pub fn set_volume(&self, value: i32) {
        let v = value.clamp(0, 100);
        self.engine.set_i64("volume", i64::from(v));
        if v > 0 && self.engine.cached_bool("mute", false) {
            self.engine.set_bool("mute", false);
        }
        self.volume.set_volume(v);
        {
            let mut s = self.settings.borrow_mut();
            s.volume = v;
            s.mark_dirty();
        }
        self.show_osd(&format!("Volume: {v}%"), 1800, false);
    }

    pub fn volume_step(&self, direction: i32) {
        let step = self.settings.borrow().volume_step;
        self.set_volume(self.volume.volume() + direction * step);
    }

    pub fn toggle_mute(&self) {
        let muted = !self.engine.cached_bool("mute", false);
        self.engine.set_bool("mute", muted);
        self.volume.set_muted(muted);
        self.show_osd(
            &format!("Mute: {}", if muted { "on" } else { "off" }),
            1800,
            false,
        );
    }

    pub fn audio_delay(&self, delta: Option<f64>) {
        let val = match delta {
            None => 0.0,
            Some(d) => ((self.engine.cached_f64("audio-delay", 0.0) + d) * 1000.0).round() / 1000.0,
        };
        self.engine.set_f64("audio-delay", val);
        self.show_osd(&format!("Audio sync: {val:+.2} sec"), 1800, false);
    }

    pub fn set_audio_device(&self, name: &str) {
        self.engine.set_str("audio-device", name);
    }

    pub fn set_normalize(&self, enabled: bool) {
        if enabled == self.normalize.get() {
            return;
        }
        if enabled {
            self.engine.cmd(&[
                "af",
                "add",
                "@fpnorm:lavfi=[dynaudnorm=g=5:f=250:r=0.9:p=1]",
            ]);
        } else {
            self.engine.cmd(&["af", "remove", "@fpnorm"]);
        }
        self.normalize.set(enabled);
        self.show_osd(
            &format!("Normalize volume: {}", if enabled { "on" } else { "off" }),
            1800,
            false,
        );
    }

    pub fn toggle_normalize(&self) {
        self.set_normalize(!self.normalize.get());
    }

    pub fn apply_eq(&self) {
        let (gains, enabled) = {
            let s = self.settings.borrow();
            (s.eq, s.eq_enabled)
        };
        let bands: Vec<String> = EQ_FREQS
            .iter()
            .zip(gains.iter())
            .filter(|(_, g)| **g != 0)
            .map(|(f, g)| format!("equalizer=f={f}:t=o:w=1:g={g}"))
            .collect();
        if enabled && !bands.is_empty() {
            let arg = format!("@fpeq:lavfi=[{}]", bands.join(","));
            self.engine.cmd(&["af", "add", &arg]);
            self.eq_active.set(true);
        } else if self.eq_active.get() {
            self.engine.cmd(&["af", "remove", "@fpeq"]);
            self.eq_active.set(false);
        }
    }

    // -- screenshots ---------------------------------------------------------------------------
    pub fn screenshot(self: &Rc<Self>, mode: &str, clipboard: bool) {
        if !self.has_file() {
            return;
        }
        let path = if clipboard {
            match screenshot::temp_clipboard_path() {
                Ok(p) => p,
                Err(e) => {
                    self.show_osd(&format!("Screenshot failed: {e}"), 3500, true);
                    return;
                }
            }
        } else {
            let dir = {
                let s = self.settings.borrow();
                screenshot::resolve_screenshot_dir(&s.screenshot_dir)
            };
            if let Err(e) = std::fs::create_dir_all(&dir) {
                self.show_osd(
                    &format!("Cannot create folder: {} ({e})", dir.display()),
                    3500,
                    true,
                );
                return;
            }
            let cur = self.current_path.borrow().clone().unwrap_or_default();
            screenshot::next_screenshot_path(&dir, &cur, self.position())
        };

        let path_str = path.to_string_lossy().into_owned();
        let path_for_cb = path_str.clone();
        let weak = Rc::downgrade(self);
        self.engine
            .cmd_with_reply(&["screenshot-to-file", &path_str, mode], move |err| {
                let Some(p) = weak.upgrade() else {
                    return;
                };
                if err < 0 || !path.exists() {
                    if clipboard {
                        let _ = std::fs::remove_file(&path);
                    }
                    p.show_osd("Screenshot failed", 3500, true);
                    return;
                }
                if clipboard {
                    match screenshot::copy_png_to_clipboard(&path) {
                        Ok(()) => p.show_osd("Frame copied to the clipboard", 1800, false),
                        Err(e) => p.show_osd(&format!("Screenshot failed: {e}"), 3500, true),
                    }
                } else {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or(path_for_cb);
                    p.show_osd(&format!("Saved: {name}"), 2500, false);
                }
            });
    }

    pub fn open_screenshot_folder(&self) {
        let dir = screenshot::resolve_screenshot_dir(&self.settings.borrow().screenshot_dir);
        if let Err(e) = screenshot::open_folder(&self.window, &dir) {
            self.show_osd(&e, 3500, true);
        }
    }

    // -- window actions ------------------------------------------------------------------------
    fn start_move(&self, ts: u32) {
        if self.is_fullscreen() {
            return;
        }
        self.forget_wanted_size();
        let Some(surface) = self.window.surface() else {
            return;
        };
        let Some(toplevel) = surface.downcast_ref::<gdk4::Toplevel>() else {
            return;
        };
        let Some(seat) = gdk4::Display::default().and_then(|d| d.default_seat()) else {
            return;
        };
        let Some(pointer) = seat.pointer() else {
            return;
        };
        let (x, y) = self.pointer_pos.get();
        toplevel.begin_move(&pointer, 1, x, y, ts);
    }

    pub fn toggle_maximize(&self) {
        if self.is_fullscreen() {
            return;
        }
        self.state_changed_at.set(Instant::now());
        self.forget_wanted_size();
        if self.is_maximized() {
            self.window.unmaximize();
        } else {
            self.window.maximize();
        }
    }

    pub fn toggle_fullscreen(&self) {
        self.state_changed_at.set(Instant::now());
        self.forget_wanted_size();
        if self.is_fullscreen() {
            self.is_fullscreen_flag.set(false);
            self.title.fs_btn.set_icon("fullscreen");
            self.fs_top.set(false);
            self.fs_bottom.set(false);
            self.fs_right.set(false);
            self.window.unfullscreen();
            if self.was_maximized.get() {
                self.window.maximize();
            }
            self.relayout();
            self.show_cursor();
        } else {
            self.was_maximized.set(self.is_maximized());
            self.is_fullscreen_flag.set(true);
            self.title.fs_btn.set_icon("fullscreen_exit");
            self.fs_top.set(false);
            self.fs_bottom.set(false);
            self.fs_right.set(false);
            self.window.fullscreen();
            self.relayout();
            self.show_cursor();
        }
    }

    pub fn exit_fullscreen(&self) {
        if self.is_fullscreen() {
            self.toggle_fullscreen();
        }
    }

    fn autofit(self: &Rc<Self>) {
        if !self.autofit_pending.get() {
            return;
        }
        let elapsed = self.state_changed_at.get().elapsed();
        if elapsed < Duration::from_millis(500) {
            let wait = (Duration::from_millis(520) - elapsed).as_millis() as u64;
            let weak = Rc::downgrade(self);
            let id = glib::timeout_add_local_once(Duration::from_millis(wait), move || {
                if let Some(p) = weak.upgrade() {
                    p.autofit_timer.borrow_mut().take();
                    p.autofit();
                }
            });
            if let Some(old) = self.autofit_timer.borrow_mut().replace(id) {
                old.remove();
            }
            return;
        }
        self.autofit_pending.set(false);
        if self.settings.borrow().autofit {
            self.fit_window(None);
        }
    }

    fn fit_window(self: &Rc<Self>, scale: Option<f64>) -> bool {
        let params = self.engine.cached("video-params");
        let (Some(mut dw), Some(mut dh)) = (params.map_f64("dw"), params.map_f64("dh")) else {
            return false;
        };
        if dw <= 0.0 || dh <= 0.0 || self.is_fullscreen() || self.is_maximized() {
            return false;
        }
        let rot = (params.map_i64("rotate").unwrap_or(0)
            + self.engine.cached_i64("video-rotate", 0))
        .rem_euclid(180);
        if rot == 90 {
            std::mem::swap(&mut dw, &mut dh);
        }
        let ratio = f64::from(self.window.scale_factor().max(1));
        let (extra_w, extra_h) = chrome_extra_for_style(
            self.ui_style.get(),
            self.playlist_visible.get(),
            self.settings.borrow().playlist_width,
        );
        let (sw, sh) = self
            .window
            .surface()
            .and_then(|s| gdk4::Display::default().and_then(|d| d.monitor_at_surface(&s)))
            .map(|m| {
                let g = m.geometry();
                (f64::from(g.width()), f64::from(g.height()))
            })
            .unwrap_or((1920.0, 1080.0));

        let (target_w, target_h, limited) = match scale {
            None => {
                let w = dw / ratio;
                let h = dh / ratio;
                let pct = f64::from(self.settings.borrow().autofit_max_pct.clamp(30, 100)) / 100.0;
                let factor = 1.0_f64
                    .min((sw * pct - f64::from(extra_w)) / w)
                    .min((sh * pct - f64::from(extra_h)) / h);
                (w * factor, h * factor, false)
            }
            Some(sc) => {
                let w = dw * sc / ratio;
                let h = dh * sc / ratio;
                let factor = 1.0_f64
                    .min((sw - f64::from(extra_w)) / w)
                    .min((sh - f64::from(extra_h)) / h);
                (w * factor, h * factor, factor < 1.0)
            }
        };
        let cw = target_w
            .round()
            .max(f64::from(skin::MIN_W - 2 * skin::FRAME)) as i32;
        let ch = target_h.round().max(90.0) as i32;
        self.request_size(cw + extra_w, ch + extra_h);
        limited
    }

    fn request_size(self: &Rc<Self>, width: i32, height: i32) {
        self.wanted_size.set(Some((
            width,
            height,
            Instant::now() + Duration::from_secs(10),
        )));
        self.window.set_default_size(width, height);
        self.schedule_confirm_size(350);
    }

    fn forget_wanted_size(&self) {
        self.wanted_size.set(None);
        if let Some(id) = self.confirm_timer.borrow_mut().take() {
            id.remove();
        }
    }

    fn schedule_confirm_size(self: &Rc<Self>, delay_ms: u64) {
        if let Some(id) = self.confirm_timer.borrow_mut().take() {
            id.remove();
        }
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(Duration::from_millis(delay_ms), move || {
            let Some(p) = weak.upgrade() else {
                return;
            };
            p.confirm_timer.borrow_mut().take();
            let Some((w, h, expires)) = p.wanted_size.get() else {
                return;
            };
            if p.closing.get() || Instant::now() > expires || p.is_fullscreen() || p.is_maximized()
            {
                return;
            }
            if (p.window.width(), p.window.height()) != (w, h) {
                p.window.set_default_size(w, h);
            }
        });
        *self.confirm_timer.borrow_mut() = Some(id);
    }

    pub fn set_window_scale(self: &Rc<Self>, percent: i32) {
        if !self.has_file() || !self.has_video() {
            return;
        }
        if self.is_fullscreen() || self.is_maximized() {
            self.show_osd("Window size is not available in full screen", 1800, false);
            return;
        }
        let limited = self.fit_window(Some(f64::from(percent) / 100.0));
        self.show_osd(
            &format!(
                "Window size: {percent}%{}",
                if limited { " (limited by screen)" } else { "" }
            ),
            1800,
            false,
        );
    }

    pub fn toggle_autofit(&self) {
        let mut s = self.settings.borrow_mut();
        s.autofit = !s.autofit;
        s.mark_dirty();
    }

    pub fn toggle_playlist(self: &Rc<Self>) {
        if self.is_fullscreen() && self.ui_style.get() == UiStyle::Classic {
            self.fs_pin.set(!self.fs_pin.get());
            self.relayout();
            return;
        }
        let vis = !self.playlist_visible.get();
        self.playlist_visible.set(vis);
        let pw = {
            let mut s = self.settings.borrow_mut();
            s.playlist_visible = vis;
            s.mark_dirty();
            s.playlist_width
        };
        self.ctrl.list_btn.set_checked(vis);
        self.modern_top.set_playlist_active(vis);
        self.modern_bottom.set_playlist_active(vis);
        if self.ui_style.get() == UiStyle::Classic && !self.is_maximized() {
            let delta = pw + 1;
            let new_w = self.window.width() + if vis { delta } else { -delta };
            self.request_size(new_w.max(skin::MIN_W), self.window.height());
        }
        self.relayout();
    }

    pub fn set_on_top(self: &Rc<Self>, mode: &str) {
        {
            let mut s = self.settings.borrow_mut();
            s.on_top = mode.to_string();
            s.mark_dirty();
        }
        self.title.pin_btn.set_checked(mode != "never");
        self.modern_top.set_pinned(mode != "never");
        if self.wayland && mode != "never" {
            self.show_osd(
                "Always on top needs X11 mode: Preferences > General, or start with --x11",
                4500,
                false,
            );
            return;
        }
        self.apply_on_top();
        let msg = match mode {
            "always" => "On top: always",
            "playing" => "On top: while playing",
            _ => "On top: never",
        };
        self.show_osd(msg, 1800, false);
    }

    pub fn cycle_on_top(self: &Rc<Self>) {
        let next = match self.settings.borrow().on_top.as_str() {
            "never" => "always",
            "always" => "playing",
            _ => "never",
        };
        self.set_on_top(next);
    }

    pub fn apply_on_top(&self) {
        if self.wayland {
            return;
        }
        #[cfg(feature = "x11")]
        {
            let mode = self.settings.borrow().on_top.clone();
            let want = mode == "always" || (mode == "playing" && self.is_playing());
            if !self.is_fullscreen() {
                crate::x11::set_above(&self.window, want);
            }
        }
    }

    fn toggle_remaining(&self) {
        let next = !self.ctrl.time.remaining();
        self.ctrl.time.set_remaining(next);
        self.modern_bottom.set_show_remaining(next);
        {
            let mut s = self.settings.borrow_mut();
            s.show_remaining = next;
            s.mark_dirty();
        }
    }

    // -- info overlay & text -------------------------------------------------------------------
    pub fn toggle_info(self: &Rc<Self>) {
        let vis = !self.info_visible.get();
        self.info_visible.set(vis);
        if vis {
            self.update_info();
            let weak = Rc::downgrade(self);
            let id = glib::timeout_add_local(Duration::from_millis(500), move || {
                let Some(p) = weak.upgrade() else {
                    return glib::ControlFlow::Break;
                };
                if !p.info_visible.get() || p.closing.get() {
                    p.info_timer.borrow_mut().take();
                    return glib::ControlFlow::Break;
                }
                p.update_info();
                glib::ControlFlow::Continue
            });
            if let Some(old) = self.info_timer.borrow_mut().replace(id) {
                old.remove();
            }
        } else {
            if let Some(id) = self.info_timer.borrow_mut().take() {
                id.remove();
            }
            self.osd.set_info("");
        }
    }

    fn update_info(&self) {
        if self.info_visible.get() {
            self.osd.set_info(&self.info_text(true));
        } else {
            self.osd.set_info("");
        }
    }

    pub fn info_text(&self, brief: bool) -> String {
        if !self.has_file() {
            return "No file is open.".to_string();
        }
        let e = &self.engine;
        let path = self.current_path.borrow().clone().unwrap_or_default();
        let mut lines = vec![format!(
            "File      {}",
            if brief { title_of(&path) } else { path.clone() }
        )];
        let fsize = human_size(e.cached("file-size").as_i64().map(|n| n.max(0) as u64));
        let ffmt = e.cached_str("file-format").unwrap_or_default();
        let details: Vec<&str> = [fsize.as_str(), ffmt.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        if !details.is_empty() {
            lines.push(format!("          {}", details.join(", ")));
        }

        let params = e.cached("video-params");
        let tracks = self.tracks();
        if let Some(video) = tracks
            .iter()
            .find(|t| t.map_str("type") == Some("video") && t.map_bool("selected").unwrap_or(false))
        {
            let fps = e
                .cached("container-fps")
                .as_f64()
                .or_else(|| e.cached("estimated-vf-fps").as_f64())
                .unwrap_or(0.0);
            let hw = e
                .cached_str("hwdec-current")
                .filter(|v| !v.is_empty() && v != "no");
            let hw_str = match hw {
                Some(h) => format!("hardware ({h})"),
                None => "software".to_string(),
            };
            lines.push(format!(
                "Video     {}  {}x{}  {fps:.3} fps  {}  {hw_str}",
                video.map_str("codec").unwrap_or("").to_ascii_uppercase(),
                params
                    .map_i64("w")
                    .map_or_else(|| "?".to_string(), |v| v.to_string()),
                params
                    .map_i64("h")
                    .map_or_else(|| "?".to_string(), |v| v.to_string()),
                params.map_str("pixelformat").unwrap_or("")
            ));
            if !brief && let Some(br) = e.cached("video-bitrate").as_f64() {
                lines.push(format!("          {:.0} kb/s", br / 1000.0));
            }
        }
        if let Some(audio) = tracks
            .iter()
            .find(|t| t.map_str("type") == Some("audio") && t.map_bool("selected").unwrap_or(false))
        {
            let ap = e.cached("audio-params");
            let raw_lang = audio.map_str("lang").unwrap_or("");
            let lang = {
                let n = lang_name(raw_lang);
                if n.is_empty() { raw_lang } else { n }
            };
            lines.push(format!(
                "Audio     {}  {} Hz  {} ch  {lang}",
                audio.map_str("codec").unwrap_or("").to_ascii_uppercase(),
                ap.map_i64("samplerate")
                    .map_or_else(|| "?".to_string(), |v| v.to_string()),
                ap.map_i64("channel-count")
                    .map_or_else(|| "?".to_string(), |v| v.to_string()),
            ));
        }
        if let Some(sub) = tracks
            .iter()
            .find(|t| t.map_str("type") == Some("sub") && t.map_bool("selected").unwrap_or(false))
        {
            lines.push(format!(
                "Subtitle  {}  sync {:+.1} sec",
                track_label(sub),
                e.cached_f64("sub-delay", 0.0)
            ));
        }
        let drops =
            e.cached_i64("frame-drop-count", 0) + e.cached_i64("decoder-frame-drop-count", 0);
        lines.push(format!(
            "Playback  {} / {}  {:.2}x  A/V {:+.3}  dropped {drops}",
            fmt_time(self.position()),
            fmt_time(self.duration()),
            e.cached_f64("speed", 1.0),
            e.cached_f64("avsync", 0.0),
        ));

        if !brief {
            lines.push(String::new());
            lines.push("Tracks".to_string());
            for t in &tracks {
                let star = if t.map_bool("selected").unwrap_or(false) {
                    "  *"
                } else {
                    ""
                };
                lines.push(format!(
                    "  {:<6} {}{star}",
                    t.map_str("type").unwrap_or(""),
                    track_label(t)
                ));
            }
            let chaps = self.chapters();
            if !chaps.is_empty() {
                lines.push(String::new());
                lines.push("Chapters".to_string());
                for (i, (time, title)) in chaps.iter().enumerate() {
                    lines.push(format!("  {:2}. {}  {title}", i + 1, fmt_time(*time)));
                }
            }
            lines.push(String::new());
            lines.push("System".to_string());
            lines.push(format!("  mpv      {}", e.mpv_version));
            lines.push(format!("  ffmpeg   {}", e.ffmpeg_version));
            let backend = if self.wayland { "wayland" } else { "x11" };
            lines.push(format!(
                "  display  {backend}, scale {:.2}",
                f64::from(self.window.scale_factor())
            ));
            let logs = e.log_lines.borrow();
            if !logs.is_empty() {
                lines.push(String::new());
                lines.push("Recent engine messages".to_string());
                let skip = logs.len().saturating_sub(15);
                for line in logs.iter().skip(skip) {
                    lines.push(format!("  {line}"));
                }
            }
        }
        lines.join("\n")
    }

    // -- menus & dialogs -----------------------------------------------------------------------
    pub fn show_menu(self: &Rc<Self>, pos: Option<(i32, i32)>) {
        self.show_cursor();
        let (menu, group) = build_main_menu(self);
        self.popup_menu(&menu, &group, pos);
    }

    pub fn show_track_menu(self: &Rc<Self>, kind: &'static str) {
        if !self.has_file() {
            return;
        }
        let (menu, group) = build_track_menu(self, kind);
        let (px, py) = self.pointer_pos.get();
        let pos = if px > 0.0 && py > 0.0 {
            Some((px as i32, py as i32))
        } else {
            Some((self.window.width() / 2, self.window.height() / 2))
        };
        self.popup_menu(&menu, &group, pos);
    }

    pub fn show_track_menu_at(self: &Rc<Self>, kind: &'static str, x: i32, y: i32) {
        if !self.has_file() {
            self.show_osd(
                if kind == "sub" {
                    "No media loaded"
                } else {
                    "No audio tracks"
                },
                1400,
                false,
            );
            return;
        }
        let (menu, group) = build_track_menu(self, kind);
        self.popup_menu(&menu, &group, Some((x, y)));
    }

    fn popup_menu(
        self: &Rc<Self>,
        menu: &gio::Menu,
        group: &gio::SimpleActionGroup,
        pos: Option<(i32, i32)>,
    ) {
        let prev = self.active_popover.borrow_mut().take();
        if let Some(prev) = prev {
            prev.popdown();
            prev.unparent();
        }
        let popover = gtk4::PopoverMenu::from_model_full(menu, gtk4::PopoverMenuFlags::NESTED);
        popover.set_has_arrow(false);
        popover.set_offset(0, 0);
        popover.set_autohide(true);
        popover.add_css_class("outplayer-menu");
        if self.ui_style.get() == UiStyle::Modern {
            popover.add_css_class("outplayer-modern");
        }
        popover.insert_action_group("m", Some(group));
        popover.set_parent(&self.canvas);
        let (x, y) = pos.unwrap_or((self.window.width() / 2, self.window.height() / 2));
        popover.set_pointing_to(Some(&gdk4::Rectangle::new(x, y, 1, 1)));
        let weak = Rc::downgrade(self);
        popover.connect_closed(move |_| {
            if let Some(p) = weak.upgrade() {
                p.active_popover.borrow_mut().take();
                p.restore_focus();
            }
        });
        *self.active_popover.borrow_mut() = Some(popover.clone());
        popover.popup();
    }

    pub fn restore_focus(&self) {
        gtk4::prelude::GtkWindowExt::set_focus(&self.window, None::<&gtk4::Widget>);
        self.window.grab_focus();
    }

    pub fn open_files_dialog(self: &Rc<Self>, append: bool) {
        let filter = gtk4::FileFilter::new();
        filter.set_name(Some("Media files"));
        for pat in media_filter_patterns() {
            filter.add_pattern(&pat);
        }
        let all = gtk4::FileFilter::new();
        all.set_name(Some("All files"));
        all.add_pattern("*");
        let filters = gio::ListStore::new::<gtk4::FileFilter>();
        filters.append(&filter);
        filters.append(&all);

        let dialog = gtk4::FileDialog::builder()
            .title("Open File(s)")
            .filters(&filters)
            .build();
        let last_dir = self.settings.borrow().last_dir.clone();
        let start = if !last_dir.is_empty() {
            Some(std::path::PathBuf::from(last_dir))
        } else {
            glib::user_special_dir(glib::UserDirectory::Videos)
        };
        if let Some(dir) = start {
            dialog.set_initial_folder(Some(&gio::File::for_path(dir)));
        }
        let weak = Rc::downgrade(self);
        dialog.open_multiple(Some(&self.window), gio::Cancellable::NONE, move |res| {
            let Some(p) = weak.upgrade() else {
                return;
            };
            if let Ok(list) = res {
                let mut paths = Vec::new();
                for i in 0..list.n_items() {
                    if let Some(f) = list.item(i).and_downcast::<gio::File>()
                        && let Some(path) = f.path()
                    {
                        paths.push(path.to_string_lossy().into_owned());
                    }
                }
                if !paths.is_empty() {
                    p.open_paths(&paths, append);
                }
            }
            p.restore_focus();
        });
    }

    pub fn open_folder_dialog(self: &Rc<Self>, append: bool) {
        let dialog = gtk4::FileDialog::builder().title("Open Folder").build();
        let last_dir = self.settings.borrow().last_dir.clone();
        if !last_dir.is_empty() {
            dialog.set_initial_folder(Some(&gio::File::for_path(last_dir)));
        }
        let weak = Rc::downgrade(self);
        dialog.select_folder(Some(&self.window), gio::Cancellable::NONE, move |res| {
            let Some(p) = weak.upgrade() else {
                return;
            };
            if let Ok(file) = res
                && let Some(path) = file.path()
            {
                p.open_paths(&[path.to_string_lossy().into_owned()], append);
            }
            p.restore_focus();
        });
    }

    pub fn open_url_dialog(self: &Rc<Self>) {
        let p_ok = Rc::clone(self);
        let p_cl = Rc::clone(self);
        show_url_dialog(
            &self.window,
            move |url, append| p_ok.open_paths(&[url], append),
            move || p_cl.restore_focus(),
        );
    }

    pub fn open_goto_dialog(self: &Rc<Self>) {
        if !self.has_file() {
            return;
        }
        let p_ok = Rc::clone(self);
        let p_cl = Rc::clone(self);
        show_goto_dialog(
            &self.window,
            self.position(),
            self.duration(),
            move |secs| p_ok.seek_abs(secs),
            move || p_cl.restore_focus(),
        );
    }

    pub fn load_subtitle_dialog(self: &Rc<Self>) {
        if !self.has_file() {
            self.show_osd("Open a video first", 1800, false);
            return;
        }
        let filter = gtk4::FileFilter::new();
        filter.set_name(Some("Subtitles"));
        for pat in sub_filter_patterns() {
            filter.add_pattern(&pat);
        }
        let all = gtk4::FileFilter::new();
        all.set_name(Some("All files"));
        all.add_pattern("*");
        let filters = gio::ListStore::new::<gtk4::FileFilter>();
        filters.append(&filter);
        filters.append(&all);

        let dialog = gtk4::FileDialog::builder()
            .title("Load Subtitle")
            .filters(&filters)
            .build();
        let cur_dir = self
            .current_path
            .borrow()
            .as_deref()
            .filter(|p| !is_url(p))
            .and_then(|p| Path::new(p).parent().map(Path::to_path_buf))
            .or_else(|| {
                let s = self.settings.borrow();
                let d = if !s.last_sub_dir.is_empty() {
                    &s.last_sub_dir
                } else {
                    &s.last_dir
                };
                (!d.is_empty()).then(|| std::path::PathBuf::from(d))
            });
        if let Some(dir) = cur_dir {
            dialog.set_initial_folder(Some(&gio::File::for_path(dir)));
        }
        let weak = Rc::downgrade(self);
        dialog.open_multiple(Some(&self.window), gio::Cancellable::NONE, move |res| {
            let Some(p) = weak.upgrade() else {
                return;
            };
            if let Ok(list) = res {
                let mut paths = Vec::new();
                for i in 0..list.n_items() {
                    if let Some(f) = list.item(i).and_downcast::<gio::File>()
                        && let Some(path) = f.path()
                    {
                        paths.push(path.to_string_lossy().into_owned());
                    }
                }
                if !paths.is_empty() {
                    p.add_subtitles(&paths);
                }
            }
            p.restore_focus();
        });
    }

    pub fn load_audio_dialog(self: &Rc<Self>) {
        if !self.has_file() {
            return;
        }
        let dialog = gtk4::FileDialog::builder()
            .title("Load External Audio")
            .build();
        if let Some(dir) = self
            .current_path
            .borrow()
            .as_deref()
            .filter(|p| !is_url(p))
            .and_then(|p| Path::new(p).parent().map(Path::to_path_buf))
        {
            dialog.set_initial_folder(Some(&gio::File::for_path(dir)));
        }
        let weak = Rc::downgrade(self);
        dialog.open(Some(&self.window), gio::Cancellable::NONE, move |res| {
            let Some(p) = weak.upgrade() else {
                return;
            };
            if let Ok(file) = res
                && let Some(path) = file.path()
            {
                let ps = path.to_string_lossy().into_owned();
                p.engine.cmd(&["audio-add", &ps, "select"]);
                p.show_osd(&format!("Audio: {}", title_of(&ps)), 2500, false);
            }
            p.restore_focus();
        });
    }

    pub fn show_control_panel(self: &Rc<Self>, tab: Option<&str>) {
        let panel = {
            let mut slot = self.control_panel.borrow_mut();
            if let Some(existing) = slot.as_ref() {
                Rc::clone(existing)
            } else {
                let p_snap = Rc::downgrade(self);
                let p_eq = Rc::downgrade(self);
                let p_norm = Rc::downgrade(self);
                let p_f64 = Rc::downgrade(self);
                let p_bool = Rc::downgrade(self);
                let p_ir = Rc::downgrade(self);
                let p_sr = Rc::downgrade(self);
                let p_sp = Rc::downgrade(self);
                let p_aba = Rc::downgrade(self);
                let p_abc = Rc::downgrade(self);
                let p_cl = Rc::downgrade(self);
                let cbs = Rc::new(ControlPanelCallbacks {
                    snapshot: Box::new(move || {
                        let Some(p) = p_snap.upgrade() else {
                            return ControlPanelSnapshot {
                                eq: [0; EQ_BANDS],
                                eq_enabled: false,
                                normalize: false,
                                audio_delay: 0.0,
                                image: [0; 5],
                                sub_delay: 0.0,
                                sub_scale: 1.0,
                                sub_pos: 100.0,
                                sub_visible: true,
                                speed: 1.0,
                                ab_a: None,
                                ab_b: None,
                            };
                        };
                        let (eq, eq_enabled) = {
                            let s = p.settings.borrow();
                            (s.eq, s.eq_enabled)
                        };
                        let (ab_a, ab_b) = p.ab_points();
                        let e = &p.engine;
                        ControlPanelSnapshot {
                            eq,
                            eq_enabled,
                            normalize: p.normalize.get(),
                            audio_delay: e.cached_f64("audio-delay", 0.0),
                            image: [
                                e.cached_i64("brightness", 0) as i32,
                                e.cached_i64("contrast", 0) as i32,
                                e.cached_i64("saturation", 0) as i32,
                                e.cached_i64("hue", 0) as i32,
                                e.cached_i64("gamma", 0) as i32,
                            ],
                            sub_delay: e.cached_f64("sub-delay", 0.0),
                            sub_scale: e.cached_f64("sub-scale", 1.0),
                            sub_pos: e.cached_f64("sub-pos", 100.0),
                            sub_visible: e.cached_bool("sub-visibility", true),
                            speed: e.cached_f64("speed", 1.0),
                            ab_a,
                            ab_b,
                        }
                    }),
                    set_eq: Box::new(move |gains, enabled| {
                        if let Some(p) = p_eq.upgrade() {
                            {
                                let mut s = p.settings.borrow_mut();
                                s.eq = gains;
                                s.eq_enabled = enabled;
                                s.mark_dirty();
                            }
                            p.apply_eq();
                        }
                    }),
                    set_normalize: Box::new(move |on| {
                        if let Some(p) = p_norm.upgrade() {
                            p.set_normalize(on);
                        }
                    }),
                    set_f64: Box::new(move |prop, val| {
                        if let Some(p) = p_f64.upgrade() {
                            p.engine.set_f64(prop, val);
                        }
                    }),
                    set_bool: Box::new(move |prop, val| {
                        if let Some(p) = p_bool.upgrade() {
                            p.engine.set_bool(prop, val);
                        }
                    }),
                    image_reset: Box::new(move || {
                        if let Some(p) = p_ir.upgrade() {
                            p.image_reset();
                        }
                    }),
                    sub_reset: Box::new(move || {
                        if let Some(p) = p_sr.upgrade() {
                            p.sub_reset();
                        }
                    }),
                    set_speed: Box::new(move |v| {
                        if let Some(p) = p_sp.upgrade() {
                            p.set_speed(v);
                        }
                    }),
                    ab_set: Box::new(move |w| {
                        if let Some(p) = p_aba.upgrade() {
                            p.ab_set(w);
                        }
                    }),
                    ab_clear: Box::new(move || {
                        if let Some(p) = p_abc.upgrade() {
                            p.ab_clear();
                        }
                    }),
                    on_close: Box::new(move || {
                        if let Some(p) = p_cl.upgrade() {
                            p.restore_focus();
                        }
                    }),
                });
                let panel = ControlPanel::new(&self.window, cbs);
                *slot = Some(Rc::clone(&panel));
                panel
            }
        };
        panel.show(tab);
    }

    pub fn show_preferences(self: &Rc<Self>, tab: Option<&str>) {
        let cur = self.settings.borrow().clone();
        let p_apply = Rc::clone(self);
        let p_close = Rc::clone(self);
        show_preferences_dialog(
            &self.window,
            &cur,
            tab,
            move |new_s, hwdec_changed| {
                let target_style = UiStyle::from_str_lossy(&new_s.ui_style);
                *p_apply.settings.borrow_mut() = new_s;
                p_apply.set_ui_style(target_style);
                p_apply.apply_settings(hwdec_changed);
                p_apply.settings.borrow_mut().save();
            },
            move || p_close.restore_focus(),
        );
    }

    pub fn apply_settings(&self, hwdec_changed: bool) {
        let s = self.settings.borrow().clone();
        let e = &self.engine;
        e.set_i64("sub-font-size", i64::from(s.sub_size));
        e.set_bool("sub-bold", s.sub_bold);
        e.set_str(
            "sub-font",
            if s.sub_font.is_empty() {
                "sans-serif"
            } else {
                &s.sub_font
            },
        );
        e.set_str("sub-auto", &s.sub_auto);
        e.set_str("slang", &s.preferred_sub_lang);
        e.set_str("alang", &s.preferred_audio_lang);
        if e.cached_str("sub-codepage").as_deref() != Some(s.sub_codepage.as_str()) {
            e.set_str("sub-codepage", &s.sub_codepage);
            if self.has_file() {
                e.cmd(&["sub-reload"]);
            }
        }
        if hwdec_changed {
            let renderer = e.gl_renderer.borrow().clone();
            e.set_str("hwdec", Engine::hwdec_value(s.hwdec, &renderer));
        }
    }

    pub fn show_media_info(self: &Rc<Self>) {
        let pc = Rc::clone(self);
        show_text_dialog(
            &self.window,
            "Playback/System Info",
            &self.info_text(false),
            true,
            (620, 460),
            move || pc.restore_focus(),
        );
    }

    pub fn show_about(self: &Rc<Self>) {
        let backend = if self.wayland { "wayland" } else { "x11" };
        let gtk_ver = format!(
            "{}.{}.{}",
            gtk4::major_version(),
            gtk4::minor_version(),
            gtk4::micro_version()
        );
        let text = format!(
            "{APP_NAME} {}\n\n\
             A PotPlayer-style media player for Linux, built on libmpv and GTK 4.\n\
             Free software under the GNU GPL, version 3 or later.\n\
             Not affiliated with Kakao Corp. or PotPlayer.\n\n\
             mpv:     {}\nffmpeg:  {}\nGTK:     {gtk_ver} ({backend})\n\n\
             Right-click the video for the full menu.\n\
             Settings: ~/.config/outplayer/settings.json",
            crate::constants::VERSION,
            self.engine.mpv_version,
            self.engine.ffmpeg_version,
        );
        let pc = Rc::clone(self);
        show_text_dialog(&self.window, "About", &text, false, (460, 300), move || {
            pc.restore_focus()
        });
    }

    pub fn quit(&self) {
        self.window.close();
    }

    // -- cursor & fullscreen edges -------------------------------------------------------------
    fn video_clicked(self: &Rc<Self>) {
        if self.has_file() && !self.engine.cached_bool("eof-reached", false) {
            let prev = self.engine.cached_bool("pause", false);
            self.first_click_pre_pause.set(Some((Instant::now(), prev)));
            self.toggle_pause();
        } else if self.has_file() {
            self.first_click_pre_pause.set(None);
            self.toggle_pause();
        }
    }

    fn video_double_clicked(self: &Rc<Self>) {
        // Bug #13 fix: restore the exact pre-first-click pause state without OSD flicker.
        if self.has_file() {
            if let Some((at, prev_paused)) = self.first_click_pre_pause.take()
                && at.elapsed() < Duration::from_millis(500)
            {
                self.engine.set_bool("pause", prev_paused);
            } else {
                self.toggle_pause();
            }
        }
        self.toggle_fullscreen();
    }

    fn show_cursor(&self) {
        if self.cursor_hidden.replace(false) {
            self.video_overlay.set_cursor(None);
        }
    }

    fn restart_cursor_timer(self: &Rc<Self>) {
        if let Some(id) = self.cursor_timer.borrow_mut().take() {
            id.remove();
        }
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(Duration::from_millis(2000), move || {
            let Some(p) = weak.upgrade() else {
                return;
            };
            p.cursor_timer.borrow_mut().take();
            if p.is_playing() && p.has_video() && p.active_popover.borrow().is_none() {
                let modern_busy = p.ui_style.get() == UiStyle::Modern
                    && (p.modern_top.is_interacting() || p.modern_bottom.is_interacting());
                if !modern_busy && (p.mouse_in_video.get() || p.ui_style.get() == UiStyle::Modern) {
                    p.cursor_hidden.set(true);
                    p.video_overlay.set_cursor_from_name(Some("none"));
                    if p.ui_style.get() == UiStyle::Modern && !p.is_fullscreen() {
                        p.set_modern_hud_targets(false, false, true);
                    }
                }
            }
        });
        *self.cursor_timer.borrow_mut() = Some(id);
    }

    pub fn fs_mouse(&self, px: i32, py: i32) {
        if self.active_popover.borrow().is_some() {
            return;
        }
        let (top, bottom, right) = fs_edge_state(
            px,
            py,
            self.window.width().max(1),
            self.window.height().max(1),
            self.settings.borrow().playlist_width,
            self.fs_top.get(),
            self.fs_bottom.get(),
            self.fs_right.get(),
        );
        if (top, bottom, right) != (self.fs_top.get(), self.fs_bottom.get(), self.fs_right.get()) {
            self.fs_top.set(top);
            self.fs_bottom.set(bottom);
            self.fs_right.set(right);
            self.relayout();
        }
    }

    pub fn dispatch_action(self: &Rc<Self>, action: Action) {
        let s = self.settings.borrow().clone();
        match action {
            Action::TogglePause => self.toggle_pause(),
            Action::ToggleFullscreen => self.toggle_fullscreen(),
            Action::ExitFullscreen => self.exit_fullscreen(),
            Action::SeekSmallBack => self.seek_rel(-f64::from(s.seek_small)),
            Action::SeekSmallFwd => self.seek_rel(f64::from(s.seek_small)),
            Action::SeekMediumBack => self.seek_rel(-f64::from(s.seek_medium)),
            Action::SeekMediumFwd => self.seek_rel(f64::from(s.seek_medium)),
            Action::SeekLargeBack => self.seek_rel(-f64::from(s.seek_large)),
            Action::SeekLargeFwd => self.seek_rel(f64::from(s.seek_large)),
            Action::SeekHugeBack => self.seek_rel(-f64::from(s.seek_huge)),
            Action::SeekHugeFwd => self.seek_rel(f64::from(s.seek_huge)),
            Action::VolumeUp => self.volume_step(1),
            Action::VolumeDown => self.volume_step(-1),
            Action::ToggleMute => self.toggle_mute(),
            Action::PrevFile => self.prev_file(),
            Action::NextFile => self.next_file(),
            Action::PrevChapter => self.chapter_step(-1),
            Action::NextChapter => self.chapter_step(1),
            Action::SeekStart => self.seek_abs(0.0),
            Action::FrameNext => self.frame_step(1),
            Action::FramePrev => self.frame_step(-1),
            Action::SpeedUp => self.change_speed(0.1),
            Action::SpeedDown => self.change_speed(-0.1),
            Action::SpeedReset => self.toggle_speed_reset(),
            Action::GoToDialog => self.open_goto_dialog(),
            Action::AbSetA => self.ab_set("a"),
            Action::AbSetB => self.ab_set("b"),
            Action::AbClear => self.ab_clear(),
            Action::SubDelayBack => self.sub_delay(Some(-0.5)),
            Action::SubDelayFwd => self.sub_delay(Some(0.5)),
            Action::SubDelayReset => self.sub_delay(None),
            Action::AudioDelayBack => self.audio_delay(Some(-0.05)),
            Action::AudioDelayFwd => self.audio_delay(Some(0.05)),
            Action::AudioDelayReset => self.audio_delay(None),
            Action::ToggleSubVisibility => self.toggle_sub_visibility(),
            Action::CycleSubTrack => self.cycle_track("sub"),
            Action::ShowSubMenu => self.show_track_menu("sub"),
            Action::ShowAudioMenu => self.show_track_menu("audio"),
            Action::CycleAudioTrack => self.cycle_track("audio"),
            Action::LoadSubtitleDialog => self.load_subtitle_dialog(),
            Action::SubScaleUp => self.sub_scale(0.1),
            Action::SubScaleDown => self.sub_scale(-0.1),
            Action::SubMoveUp => self.sub_move(-1),
            Action::SubMoveDown => self.sub_move(1),
            Action::OpenFilesDialog => self.open_files_dialog(false),
            Action::OpenFolderDialog => self.open_folder_dialog(false),
            Action::OpenUrlDialog => self.open_url_dialog(),
            Action::Stop => self.stop(true),
            Action::ShowPreferences => self.show_preferences(None),
            Action::TogglePlaylist => self.toggle_playlist(),
            Action::ShowControlPanel => self.show_control_panel(None),
            Action::ShowAbout => self.show_about(),
            Action::ShowMediaInfo => self.show_media_info(),
            Action::ToggleInfo => self.toggle_info(),
            Action::ScreenshotVideo => self.screenshot("video", false),
            Action::ScreenshotSub => self.screenshot("subtitles", false),
            Action::CopyFrameVideo => self.screenshot("video", true),
            Action::CopyFrameSub => self.screenshot("subtitles", true),
            Action::CycleOnTop => self.cycle_on_top(),
            Action::WindowScale(pct) => self.set_window_scale(pct),
            Action::ZoomIn => self.zoom(0.1),
            Action::ZoomOut => self.zoom(-0.1),
            Action::PanLeft => self.pan(-0.02, 0.0),
            Action::PanRight => self.pan(0.02, 0.0),
            Action::PanUp => self.pan(0.0, -0.02),
            Action::PanDown => self.pan(0.0, 0.02),
            Action::ResetGeometry => self.reset_geometry(),
            Action::BrightnessDown => self.image_adjust("brightness", -1),
            Action::BrightnessUp => self.image_adjust("brightness", 1),
            Action::ContrastDown => self.image_adjust("contrast", -1),
            Action::ContrastUp => self.image_adjust("contrast", 1),
            Action::SaturationDown => self.image_adjust("saturation", -1),
            Action::SaturationUp => self.image_adjust("saturation", 1),
            Action::HueDown => self.image_adjust("hue", -1),
            Action::HueUp => self.image_adjust("hue", 1),
            Action::ImageReset => self.image_reset(),
            Action::Rotate90 => self.rotate(None),
            Action::FlipH => self.toggle_flip("hflip"),
            Action::FlipV => self.toggle_flip("vflip"),
            Action::Quit => self.quit(),
            Action::ShowMenuCenter => {
                self.show_menu(Some((self.window.width() / 2, self.window.height() / 2)))
            }
        }
    }

    // -- clean teardown order (§5.4) -----------------------------------------------------------
    pub fn perform_shutdown(&self) {
        if self.closing.replace(true) {
            return;
        }
        self.remember_position();
        {
            let mut s = self.settings.borrow_mut();
            if !self.is_fullscreen() && !self.is_maximized() {
                let w = self.window.width();
                let h = self.window.height();
                if w >= skin::MIN_W && h >= skin::MIN_H {
                    s.window_w = w;
                    s.window_h = h;
                }
                #[cfg(feature = "x11")]
                if !self.wayland
                    && let Some((x, y)) = crate::x11::get_position(&self.window)
                {
                    s.window_x = Some(x);
                    s.window_y = Some(y);
                }
            }
            s.first_run = false;
            s.save();
        }
        for slot in [
            &self.save_timer,
            &self.info_timer,
            &self.cursor_timer,
            &self.confirm_timer,
            &self.autofit_timer,
            &self.error_retry_timer,
            &self.hud_anim_timer,
        ] {
            if let Some(id) = slot.borrow_mut().take() {
                id.remove();
            }
        }
        self.osd.stop_timers();
        self.inhibitor
            .set(Some(&self.app), Some(&self.window), false);
        if let Some(panel) = self.control_panel.borrow().as_ref() {
            panel.close();
        }
        let pop = self.active_popover.borrow_mut().take();
        if let Some(pop) = pop {
            pop.popdown();
            pop.unparent();
        }
        self.playlist.shutdown();
        self.gl.shutdown();
        self.engine.shutdown();
    }
}

fn next_toggle_speed(current: f64, saved: Option<f64>) -> (f64, Option<f64>) {
    let cur = ((current * 100.0).round() / 100.0).clamp(0.2, 12.0);
    if (cur - 1.0).abs() >= 0.005 {
        (1.0, Some(cur))
    } else if let Some(prev) = saved
        && (prev - 1.0).abs() >= 0.005
    {
        (prev, Some(prev))
    } else {
        (1.0, saved)
    }
}

#[cfg(test)]
mod tests {
    use super::next_toggle_speed;

    #[test]
    fn toggle_speed_at_default_with_no_saved_stays_default() {
        assert_eq!(next_toggle_speed(1.0, None), (1.0, None));
    }

    #[test]
    fn toggle_speed_round_trips_between_faster_and_default() {
        let (target, saved) = next_toggle_speed(2.0, None);
        assert_eq!((target, saved), (1.0, Some(2.0)));

        let (target, saved) = next_toggle_speed(target, saved);
        assert_eq!((target, saved), (2.0, Some(2.0)));

        let (target, saved) = next_toggle_speed(target, saved);
        assert_eq!((target, saved), (1.0, Some(2.0)));
    }

    #[test]
    fn toggle_speed_round_trips_between_slower_and_default() {
        let (target, saved) = next_toggle_speed(0.7, None);
        assert_eq!((target, saved), (1.0, Some(0.7)));

        let (target, saved) = next_toggle_speed(target, saved);
        assert_eq!((target, saved), (0.7, Some(0.7)));
    }

    #[test]
    fn toggle_speed_updates_saved_after_manual_change() {
        let (target, saved) = next_toggle_speed(1.5, Some(2.0));
        assert_eq!((target, saved), (1.0, Some(1.5)));

        let (target, saved) = next_toggle_speed(target, saved);
        assert_eq!((target, saved), (1.5, Some(1.5)));
    }

    #[test]
    fn toggle_speed_round_trips_quarter_steps() {
        let (target, saved) = next_toggle_speed(1.25, None);
        assert_eq!((target, saved), (1.0, Some(1.25)));

        let (target, saved) = next_toggle_speed(target, saved);
        assert_eq!((target, saved), (1.25, Some(1.25)));
    }
}
