//! Volume slider and mute button painted with exact metrics from `widgets.py`.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use gtk4::prelude::*;

use crate::skin;

const LINE_X0: f64 = 22.0;
const LINE_X1: f64 = 91.0;
const KNOB_X0: f64 = 26.0;
const KNOB_X1: f64 = 86.0;

type IntCallback = RefCell<Option<Box<dyn Fn(i32)>>>;

pub struct VolumeBar {
    pub widget: gtk4::DrawingArea,
    volume: Cell<i32>,
    muted: Cell<bool>,
    dragging: Cell<bool>,
    hover_icon: Cell<bool>,
    on_volume: IntCallback,
    on_mute: RefCell<Option<Box<dyn Fn()>>>,
    on_wheel: IntCallback,
}

impl VolumeBar {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        widget.set_content_width(skin::VOLUME_W);
        widget.set_content_height(skin::SEEK_H);
        widget.set_size_request(skin::VOLUME_W, skin::SEEK_H);
        widget.set_can_focus(false);
        widget.set_focusable(false);
        widget.set_tooltip_text(Some("Volume: 100%"));

        let this = Rc::new(Self {
            widget,
            volume: Cell::new(100),
            muted: Cell::new(false),
            dragging: Cell::new(false),
            hover_icon: Cell::new(false),
            on_volume: RefCell::new(None),
            on_mute: RefCell::new(None),
            on_wheel: RefCell::new(None),
        });

        let d = Rc::clone(&this);
        this.widget.set_draw_func(move |_, cr, w, h| {
            skin::fill_rect(cr, 0.0, 0.0, f64::from(w), f64::from(h), skin::BG);
            let y = f64::from(h / 2 - 1);
            let vol = d.volume.get();
            let muted = d.muted.get();
            let icon = if muted || vol == 0 {
                "volume_mute"
            } else if vol < 50 {
                "volume_low"
            } else {
                "volume"
            };
            skin::draw_icon(
                cr,
                icon,
                11.0,
                10.0,
                if d.hover_icon.get() {
                    skin::ICON_HOVER
                } else {
                    skin::ICON_DIM
                },
            );
            let knob_x = KNOB_X0 + (KNOB_X1 - KNOB_X0) * f64::from(vol) / 100.0;
            skin::fill_rect(cr, LINE_X0, y, LINE_X1 - LINE_X0, 2.0, skin::LINE);
            let fill = if muted { skin::TEXT_DIM } else { skin::ACCENT };
            skin::fill_rect(cr, LINE_X0, y, knob_x - LINE_X0, 2.0, fill);
            cr.set_antialias(cairo::Antialias::Default);
            cr.new_path();
            cr.arc(knob_x, y + 1.0, 4.0, 0.0, 2.0 * PI);
            skin::KNOB.apply(cr);
            let _ = cr.fill();
        });

        let motion = gtk4::EventControllerMotion::new();
        let mm = Rc::clone(&this);
        motion.connect_motion(move |_, x, _| {
            let hi = x < LINE_X0 - 4.0;
            if hi != mm.hover_icon.replace(hi) {
                mm.widget.queue_draw();
            }
            if mm.dragging.get()
                && let Some(cb) = mm.on_volume.borrow().as_ref()
            {
                cb(volume_at(x));
            }
        });
        let ml = Rc::clone(&this);
        motion.connect_leave(move |_| {
            if ml.hover_icon.replace(false) {
                ml.widget.queue_draw();
            }
        });
        this.widget.add_controller(motion);

        let click = gtk4::GestureClick::new();
        click.set_button(1);
        let cp = Rc::clone(&this);
        click.connect_pressed(move |_, _, x, _| {
            if x < LINE_X0 - 4.0 {
                if let Some(cb) = cp.on_mute.borrow().as_ref() {
                    cb();
                }
            } else {
                cp.dragging.set(true);
                if let Some(cb) = cp.on_volume.borrow().as_ref() {
                    cb(volume_at(x));
                }
            }
        });
        let cr_rel = Rc::clone(&this);
        click.connect_released(move |_, _, _, _| {
            cr_rel.dragging.set(false);
        });
        let cc = Rc::clone(&this);
        click.connect_cancel(move |_, _| {
            cc.dragging.set(false);
        });
        this.widget.add_controller(click);

        let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::BOTH_AXES);
        let cs = Rc::clone(&this);
        scroll.connect_scroll(move |_, dx, dy| {
            let delta = if dy != 0.0 { -dy } else { dx };
            if delta != 0.0
                && let Some(cb) = cs.on_wheel.borrow().as_ref()
            {
                cb(if delta > 0.0 { 1 } else { -1 });
            }
            glib::Propagation::Stop
        });
        this.widget.add_controller(scroll);

        this
    }

    pub fn volume(&self) -> i32 {
        self.volume.get()
    }

    pub fn set_volume(&self, vol: i32) {
        let clamped = vol.clamp(0, 100);
        self.volume.set(clamped);
        self.widget
            .set_tooltip_text(Some(&format!("Volume: {clamped}%")));
        self.widget.queue_draw();
    }

    pub fn set_muted(&self, muted: bool) {
        if self.muted.replace(muted) != muted {
            self.widget.queue_draw();
        }
    }

    pub fn on_volume<F: Fn(i32) + 'static>(&self, f: F) {
        *self.on_volume.borrow_mut() = Some(Box::new(f));
    }

    pub fn on_mute<F: Fn() + 'static>(&self, f: F) {
        *self.on_mute.borrow_mut() = Some(Box::new(f));
    }

    pub fn on_wheel<F: Fn(i32) + 'static>(&self, f: F) {
        *self.on_wheel.borrow_mut() = Some(Box::new(f));
    }
}

fn volume_at(x: f64) -> i32 {
    let frac = ((x - KNOB_X0) / (KNOB_X1 - KNOB_X0)).clamp(0.0, 1.0);
    (frac * 100.0).round() as i32
}
