//! Non-modal Control Panel dialog (`F7`): 10-band EQ, picture, subtitles, and playback controls.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;

use crate::settings::EQ_BANDS;
use crate::util::fmt_time;

pub const EQ_FREQS: [i32; EQ_BANDS] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

pub const EQ_PRESETS: &[(&str, [i32; EQ_BANDS])] = &[
    ("Flat", [0; EQ_BANDS]),
    ("Bass Boost", [7, 6, 5, 3, 1, 0, 0, 0, 0, 0]),
    ("Treble Boost", [0, 0, 0, 0, 0, 1, 3, 5, 6, 7]),
    ("Vocal", [-3, -2, 0, 2, 4, 4, 3, 1, 0, -1]),
    ("Rock", [5, 4, 2, 0, -1, -1, 1, 3, 4, 5]),
    ("Pop", [-1, 0, 2, 4, 4, 2, 0, -1, -1, -1]),
    ("Classical", [4, 3, 2, 1, 0, 0, 0, 1, 2, 3]),
    ("Movie", [4, 3, 1, 0, 1, 2, 3, 2, 1, 1]),
];

pub struct ControlPanelSnapshot {
    pub eq: [i32; EQ_BANDS],
    pub eq_enabled: bool,
    pub normalize: bool,
    pub audio_delay: f64,
    pub image: [i32; 5], // brightness, contrast, saturation, hue, gamma
    pub sub_delay: f64,
    pub sub_scale: f64,
    pub sub_pos: f64,
    pub sub_visible: bool,
    pub speed: f64,
    pub ab_a: Option<f64>,
    pub ab_b: Option<f64>,
}

pub struct ControlPanelCallbacks {
    pub snapshot: Box<dyn Fn() -> ControlPanelSnapshot>,
    pub set_eq: Box<dyn Fn([i32; EQ_BANDS], bool)>,
    pub set_normalize: Box<dyn Fn(bool)>,
    pub set_f64: Box<dyn Fn(&'static str, f64)>,
    pub set_bool: Box<dyn Fn(&'static str, bool)>,
    pub image_reset: Box<dyn Fn()>,
    pub sub_reset: Box<dyn Fn()>,
    pub set_speed: Box<dyn Fn(f64)>,
    pub ab_set: Box<dyn Fn(&'static str)>,
    pub ab_clear: Box<dyn Fn()>,
    pub on_close: Box<dyn Fn()>,
}

pub struct ControlPanel {
    pub window: gtk4::Window,
    notebook: gtk4::Notebook,
    loading: Cell<bool>,
    eq_enable: gtk4::CheckButton,
    eq_sliders: Vec<gtk4::Scale>,
    normalize: gtk4::CheckButton,
    audio_delay: gtk4::SpinButton,
    image_sliders: Vec<(&'static str, gtk4::Scale, gtk4::Label)>,
    sub_delay: gtk4::SpinButton,
    sub_scale: gtk4::Scale,
    sub_pos: gtk4::Scale,
    sub_visible: gtk4::CheckButton,
    speed: gtk4::Scale,
    speed_label: gtk4::Label,
    ab_label: gtk4::Label,
    refresh_timer: RefCell<Option<glib::SourceId>>,
    cbs: Rc<ControlPanelCallbacks>,
}

const IMAGE_PROPS: [(&str, &str); 5] = [
    ("Brightness", "brightness"),
    ("Contrast", "contrast"),
    ("Saturation", "saturation"),
    ("Hue", "hue"),
    ("Gamma", "gamma"),
];

impl ControlPanel {
    pub fn new(parent: &gtk4::ApplicationWindow, cbs: Rc<ControlPanelCallbacks>) -> Rc<Self> {
        let window = gtk4::Window::builder()
            .transient_for(parent)
            .title("Control Panel")
            .resizable(false)
            .default_width(470)
            .default_height(330)
            .hide_on_close(true)
            .build();
        window.add_css_class("outplayer-dialog");
        if parent.has_css_class("outplayer-modern") {
            window.add_css_class("outplayer-modern");
        }
        window.set_size_request(470, 330);

        let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        outer.set_margin_top(8);
        outer.set_margin_bottom(8);
        outer.set_margin_start(8);
        outer.set_margin_end(8);
        let notebook = gtk4::Notebook::new();
        notebook.set_vexpand(true);
        outer.append(&notebook);
        window.set_child(Some(&outer));

        // -- Audio tab --
        let audio_page = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        audio_page.set_margin_top(10);
        audio_page.set_margin_bottom(10);
        audio_page.set_margin_start(10);
        audio_page.set_margin_end(10);

        let top_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let eq_enable = gtk4::CheckButton::with_label("Enable equalizer");
        let top_spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        top_spacer.set_hexpand(true);
        let mut preset_names: Vec<&str> = vec!["Preset..."];
        for (name, _) in EQ_PRESETS {
            preset_names.push(name);
        }
        let preset_dropdown = gtk4::DropDown::from_strings(&preset_names);
        top_row.append(&eq_enable);
        top_row.append(&top_spacer);
        top_row.append(&preset_dropdown);
        audio_page.append(&top_row);

        let grid = gtk4::Grid::new();
        grid.set_column_homogeneous(true);
        grid.set_column_spacing(4);
        grid.set_row_spacing(4);
        grid.set_vexpand(true);
        let mut eq_sliders = Vec::with_capacity(EQ_BANDS);
        for (i, freq) in EQ_FREQS.iter().enumerate() {
            let s = gtk4::Scale::with_range(gtk4::Orientation::Vertical, -12.0, 12.0, 1.0);
            s.set_inverted(true); // +12 dB at top, -12 dB at bottom matching Qt vertical slider
            s.set_draw_value(false);
            s.set_size_request(-1, 130);
            s.set_vexpand(true);
            s.set_halign(gtk4::Align::Center);
            s.set_can_focus(false);
            let lbl_text = if *freq >= 1000 {
                format!("{}k", freq / 1000)
            } else {
                freq.to_string()
            };
            let lbl = gtk4::Label::new(Some(&lbl_text));
            lbl.add_css_class("eq-freq");
            grid.attach(&s, i as i32, 0, 1, 1);
            grid.attach(&lbl, i as i32, 1, 1, 1);
            eq_sliders.push(s);
        }
        audio_page.append(&grid);

        let bottom_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        let normalize = gtk4::CheckButton::with_label("Normalize volume");
        let bot_spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        bot_spacer.set_hexpand(true);
        let sync_lbl = gtk4::Label::new(Some("Audio sync (sec):"));
        let audio_delay = gtk4::SpinButton::with_range(-60.0, 60.0, 0.05);
        audio_delay.set_digits(2);
        bottom_row.append(&normalize);
        bottom_row.append(&bot_spacer);
        bottom_row.append(&sync_lbl);
        bottom_row.append(&audio_delay);
        audio_page.append(&bottom_row);
        notebook.append_page(&audio_page, Some(&gtk4::Label::new(Some("Audio"))));

        // -- Video tab --
        let video_page = gtk4::Grid::new();
        video_page.set_column_spacing(10);
        video_page.set_row_spacing(10);
        video_page.set_margin_top(14);
        video_page.set_margin_bottom(14);
        video_page.set_margin_start(14);
        video_page.set_margin_end(14);
        let mut image_sliders = Vec::with_capacity(5);
        for (row, (label, prop)) in IMAGE_PROPS.iter().enumerate() {
            let lbl = gtk4::Label::new(Some(label));
            lbl.set_xalign(0.0);
            let s = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, -100.0, 100.0, 1.0);
            s.set_draw_value(false);
            s.set_hexpand(true);
            s.set_can_focus(false);
            let val_lbl = gtk4::Label::new(Some("0"));
            val_lbl.set_width_chars(4);
            val_lbl.set_xalign(1.0);
            let hbox = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
            hbox.append(&s);
            hbox.append(&val_lbl);
            video_page.attach(&lbl, 0, row as i32, 1, 1);
            video_page.attach(&hbox, 1, row as i32, 1, 1);
            image_sliders.push((*prop, s, val_lbl));
        }
        let vid_reset = gtk4::Button::with_label("Reset");
        vid_reset.set_halign(gtk4::Align::Start);
        video_page.attach(&vid_reset, 1, 5, 1, 1);
        notebook.append_page(&video_page, Some(&gtk4::Label::new(Some("Video"))));

        // -- Subtitles tab --
        let sub_page = gtk4::Grid::new();
        sub_page.set_column_spacing(10);
        sub_page.set_row_spacing(10);
        sub_page.set_margin_top(14);
        sub_page.set_margin_bottom(14);
        sub_page.set_margin_start(14);
        sub_page.set_margin_end(14);

        let sub_delay = gtk4::SpinButton::with_range(-600.0, 600.0, 0.5);
        sub_delay.set_digits(1);
        let sub_scale = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 30.0, 300.0, 1.0);
        sub_scale.set_draw_value(false);
        sub_scale.set_hexpand(true);
        sub_scale.set_can_focus(false);
        let sub_pos = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 0.0, 150.0, 1.0);
        sub_pos.set_draw_value(false);
        sub_pos.set_hexpand(true);
        sub_pos.set_can_focus(false);
        let sub_visible = gtk4::CheckButton::with_label("Show subtitles");
        let sub_reset = gtk4::Button::with_label("Reset");
        sub_reset.set_halign(gtk4::Align::Start);

        let add_row = |grid: &gtk4::Grid, r: i32, lbl: &str, w: &gtk4::Widget| {
            let l = gtk4::Label::new(Some(lbl));
            l.set_xalign(0.0);
            grid.attach(&l, 0, r, 1, 1);
            grid.attach(w, 1, r, 1, 1);
        };
        add_row(&sub_page, 0, "Subtitle sync (sec)", sub_delay.upcast_ref());
        add_row(&sub_page, 1, "Size", sub_scale.upcast_ref());
        add_row(&sub_page, 2, "Vertical position", sub_pos.upcast_ref());
        sub_page.attach(&sub_visible, 1, 3, 1, 1);
        sub_page.attach(&sub_reset, 1, 4, 1, 1);
        notebook.append_page(&sub_page, Some(&gtk4::Label::new(Some("Subtitles"))));

        // -- Playback tab --
        let pb_page = gtk4::Grid::new();
        pb_page.set_column_spacing(10);
        pb_page.set_row_spacing(10);
        pb_page.set_margin_top(14);
        pb_page.set_margin_bottom(14);
        pb_page.set_margin_start(14);
        pb_page.set_margin_end(14);

        let speed = gtk4::Scale::with_range(gtk4::Orientation::Horizontal, 20.0, 400.0, 1.0);
        speed.set_draw_value(false);
        speed.set_hexpand(true);
        speed.set_can_focus(false);
        let speed_label = gtk4::Label::new(Some("1.0x"));
        speed_label.set_width_chars(5);
        let speed_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        speed_row.append(&speed);
        speed_row.append(&speed_label);
        add_row(&pb_page, 0, "Speed", speed_row.upcast_ref());

        let normal_btn = gtk4::Button::with_label("Normal Speed");
        normal_btn.set_halign(gtk4::Align::Start);
        pb_page.attach(&normal_btn, 1, 1, 1, 1);

        let ab_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let btn_a = gtk4::Button::with_label("Set A");
        let btn_b = gtk4::Button::with_label("Set B");
        let btn_clr = gtk4::Button::with_label("Clear");
        ab_row.append(&btn_a);
        ab_row.append(&btn_b);
        ab_row.append(&btn_clr);
        add_row(&pb_page, 2, "A-B repeat", ab_row.upcast_ref());

        let ab_label = gtk4::Label::new(Some("A: --:--:--    B: --:--:--"));
        ab_label.set_xalign(0.0);
        pb_page.attach(&ab_label, 1, 3, 1, 1);
        notebook.append_page(&pb_page, Some(&gtk4::Label::new(Some("Playback"))));

        let this = Rc::new(Self {
            window,
            notebook,
            loading: Cell::new(false),
            eq_enable,
            eq_sliders,
            normalize,
            audio_delay,
            image_sliders,
            sub_delay,
            sub_scale,
            sub_pos,
            sub_visible,
            speed,
            speed_label,
            ab_label,
            refresh_timer: RefCell::new(None),
            cbs,
        });

        // Wire EQ signals
        let push_eq = {
            let t = Rc::clone(&this);
            Rc::new(move || {
                if t.loading.get() {
                    return;
                }
                let mut gains = [0_i32; EQ_BANDS];
                for (i, s) in t.eq_sliders.iter().enumerate() {
                    gains[i] = s.value().round() as i32;
                }
                (t.cbs.set_eq)(gains, t.eq_enable.is_active());
            })
        };
        let pe = Rc::clone(&push_eq);
        this.eq_enable.connect_toggled(move |_| pe());
        for s in &this.eq_sliders {
            let ps = Rc::clone(&push_eq);
            s.connect_value_changed(move |_| ps());
        }
        let t_pre = Rc::clone(&this);
        let pe_pre = Rc::clone(&push_eq);
        preset_dropdown.connect_selected_notify(move |dd| {
            let idx = dd.selected() as usize;
            if idx == 0 {
                return;
            }
            if let Some((_, gains)) = EQ_PRESETS.get(idx - 1) {
                t_pre.loading.set(true);
                for (s, &g) in t_pre.eq_sliders.iter().zip(gains.iter()) {
                    s.set_value(f64::from(g));
                }
                t_pre.eq_enable.set_active(true);
                t_pre.loading.set(false);
                pe_pre();
                dd.set_selected(0);
            }
        });

        let t_norm = Rc::clone(&this);
        this.normalize.connect_toggled(move |cb| {
            if !t_norm.loading.get() {
                (t_norm.cbs.set_normalize)(cb.is_active());
            }
        });
        let t_ad = Rc::clone(&this);
        this.audio_delay.connect_value_changed(move |sb| {
            if !t_ad.loading.get() {
                (t_ad.cbs.set_f64)("audio-delay", sb.value());
            }
        });

        // Video tab signals
        for (prop, slider, label) in &this.image_sliders {
            let prop = *prop;
            let lbl = label.clone();
            let t = Rc::clone(&this);
            slider.connect_value_changed(move |s| {
                let v = s.value().round() as i32;
                lbl.set_text(&v.to_string());
                if !t.loading.get() {
                    (t.cbs.set_f64)(prop, f64::from(v));
                }
            });
        }
        let t_vr = Rc::clone(&this);
        vid_reset.connect_clicked(move |_| {
            (t_vr.cbs.image_reset)();
            t_vr.refresh();
        });

        // Subtitle tab signals
        let t_sd = Rc::clone(&this);
        this.sub_delay.connect_value_changed(move |sb| {
            if !t_sd.loading.get() {
                (t_sd.cbs.set_f64)("sub-delay", sb.value());
            }
        });
        let t_ss = Rc::clone(&this);
        this.sub_scale.connect_value_changed(move |s| {
            if !t_ss.loading.get() {
                (t_ss.cbs.set_f64)("sub-scale", s.value() / 100.0);
            }
        });
        let t_sp = Rc::clone(&this);
        this.sub_pos.connect_value_changed(move |s| {
            if !t_sp.loading.get() {
                (t_sp.cbs.set_f64)("sub-pos", s.value());
            }
        });
        let t_sv = Rc::clone(&this);
        this.sub_visible.connect_toggled(move |cb| {
            if !t_sv.loading.get() {
                (t_sv.cbs.set_bool)("sub-visibility", cb.is_active());
            }
        });
        let t_sr = Rc::clone(&this);
        sub_reset.connect_clicked(move |_| {
            (t_sr.cbs.sub_reset)();
            t_sr.refresh();
        });

        // Playback tab signals
        let t_spd = Rc::clone(&this);
        this.speed.connect_value_changed(move |s| {
            let val = s.value().round() as i32;
            let txt = if val % 10 != 0 {
                format!("{:.2}x", f64::from(val) / 100.0)
            } else {
                format!("{:.1}x", f64::from(val) / 100.0)
            };
            t_spd.speed_label.set_text(&txt);
            if !t_spd.loading.get() {
                (t_spd.cbs.set_f64)("speed", f64::from(val) / 100.0);
            }
        });
        let t_ns = Rc::clone(&this);
        normal_btn.connect_clicked(move |_| {
            (t_ns.cbs.set_speed)(1.0);
            t_ns.refresh();
        });
        let t_a = Rc::clone(&this);
        btn_a.connect_clicked(move |_| (t_a.cbs.ab_set)("a"));
        let t_b = Rc::clone(&this);
        btn_b.connect_clicked(move |_| (t_b.cbs.ab_set)("b"));
        let t_c = Rc::clone(&this);
        btn_clr.connect_clicked(move |_| (t_c.cbs.ab_clear)());

        // Start/stop 400ms refresh timer strictly on show/hide (Bug #9 discipline).
        let t_show = Rc::clone(&this);
        this.window.connect_show(move |_| {
            t_show.refresh();
            t_show.start_timer();
        });
        let t_hide = Rc::clone(&this);
        this.window.connect_hide(move |_| {
            t_hide.stop_timer();
            (t_hide.cbs.on_close)();
        });

        let kc = gtk4::EventControllerKey::new();
        let w_esc = this.window.clone();
        kc.connect_key_pressed(move |_, key, _, _| {
            if key == gdk4::Key::Escape {
                w_esc.close();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        this.window.add_controller(kc);

        this
    }

    pub fn select_tab(&self, name: &str) {
        let n = self.notebook.n_pages();
        for i in 0..n {
            if let Some(page) = self.notebook.nth_page(Some(i))
                && let Some(lbl) = self.notebook.tab_label(&page).and_downcast::<gtk4::Label>()
                && lbl.text() == name
            {
                self.notebook.set_current_page(Some(i));
                return;
            }
        }
    }

    pub fn show(&self, tab: Option<&str>) {
        if let Some(name) = tab {
            self.select_tab(name);
        }
        self.refresh();
        self.window.present();
    }

    pub fn close(&self) {
        self.stop_timer();
        self.window.close();
    }

    fn start_timer(self: &Rc<Self>) {
        self.stop_timer();
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local(Duration::from_millis(400), move || {
            let Some(this) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            if !this.window.is_visible() {
                this.refresh_timer.borrow_mut().take();
                return glib::ControlFlow::Break;
            }
            this.refresh();
            glib::ControlFlow::Continue
        });
        *self.refresh_timer.borrow_mut() = Some(id);
    }

    pub fn stop_timer(&self) {
        if let Some(id) = self.refresh_timer.borrow_mut().take() {
            id.remove();
        }
    }

    pub fn refresh(&self) {
        let snap = (self.cbs.snapshot)();
        self.loading.set(true);
        for (s, &g) in self.eq_sliders.iter().zip(snap.eq.iter()) {
            if !s.has_focus() {
                s.set_value(f64::from(g));
            }
        }
        self.eq_enable.set_active(snap.eq_enabled);
        self.normalize.set_active(snap.normalize);
        if !self.audio_delay.has_focus() {
            self.audio_delay.set_value(snap.audio_delay);
        }
        for (idx, (_, s, lbl)) in self.image_sliders.iter().enumerate() {
            if !s.has_focus() {
                let v = snap.image[idx];
                s.set_value(f64::from(v));
                lbl.set_text(&v.to_string());
            }
        }
        if !self.sub_delay.has_focus() {
            self.sub_delay.set_value(snap.sub_delay);
        }
        if !self.sub_scale.has_focus() {
            self.sub_scale.set_value((snap.sub_scale * 100.0).round());
        }
        if !self.sub_pos.has_focus() {
            self.sub_pos.set_value(snap.sub_pos);
        }
        self.sub_visible.set_active(snap.sub_visible);
        if !self.speed.has_focus() {
            self.speed.set_value((snap.speed * 100.0).round());
            self.speed_label.set_text(&format!("{:.2}x", snap.speed));
        }
        let a_str = snap.ab_a.map_or_else(|| "--:--:--".to_string(), fmt_time);
        let b_str = snap.ab_b.map_or_else(|| "--:--:--".to_string(), fmt_time);
        self.ab_label.set_text(&format!("A: {a_str}    B: {b_str}"));
        self.loading.set(false);
    }
}
