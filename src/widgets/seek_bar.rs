//! Seek bar with buffer range, chapter ticks, A-B loop span, hover bubble signal, and wheel seek.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;
use std::time::Instant;

use gtk4::prelude::*;

use crate::skin;

const MARGIN: f64 = 5.0;

type SeekCallback = RefCell<Option<Box<dyn Fn(f64, bool)>>>;
type HoverCallback = RefCell<Option<Box<dyn Fn(f64, i32)>>>;
type WheelCallback = RefCell<Option<Box<dyn Fn(i32)>>>;

pub struct SeekBar {
    pub widget: gtk4::DrawingArea,
    duration: Cell<f64>,
    position: Cell<f64>,
    cache_end: Cell<Option<f64>>,
    chapters: RefCell<Vec<f64>>,
    ab: Cell<(Option<f64>, Option<f64>)>,
    dragging: Cell<bool>,
    drag_time: Cell<f64>,
    last_emit: Cell<Option<Instant>>,
    last_drawn_px: Cell<i32>,
    hover: Cell<bool>,
    on_seek: SeekCallback,
    on_hover: HoverCallback,
    on_wheel: WheelCallback,
}

impl SeekBar {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        widget.set_content_height(skin::SEEK_H);
        widget.set_size_request(-1, skin::SEEK_H);
        widget.set_can_focus(false);
        widget.set_focusable(false);

        let this = Rc::new(Self {
            widget,
            duration: Cell::new(0.0),
            position: Cell::new(0.0),
            cache_end: Cell::new(None),
            chapters: RefCell::new(Vec::new()),
            ab: Cell::new((None, None)),
            dragging: Cell::new(false),
            drag_time: Cell::new(0.0),
            last_emit: Cell::new(None),
            last_drawn_px: Cell::new(-1),
            hover: Cell::new(false),
            on_seek: RefCell::new(None),
            on_hover: RefCell::new(None),
            on_wheel: RefCell::new(None),
        });

        let d = Rc::clone(&this);
        this.widget.set_draw_func(move |_, cr, w, h| {
            let wf = f64::from(w);
            let hf = f64::from(h);
            skin::fill_rect(cr, 0.0, 0.0, wf, hf, skin::BG);
            let left = MARGIN;
            let span = (wf - 2.0 * MARGIN).max(1.0);
            let y = f64::from(h / 2 - 1);
            skin::fill_rect(cr, left, y, span, 2.0, skin::LINE);

            let dur = d.duration.get();
            if dur <= 0.0 {
                return;
            }
            let x_of = |secs: f64| left + (secs / dur).clamp(0.0, 1.0) * span;
            let cur = if d.dragging.get() {
                d.drag_time.get()
            } else {
                d.position.get()
            };
            let x = x_of(cur);

            if let Some(cache) = d.cache_end.get()
                && cache > cur
            {
                skin::fill_rect(cr, x, y, x_of(cache) - x, 2.0, skin::BUFFER);
            }
            let (a, b) = d.ab.get();
            if let (Some(pa), Some(pb)) = (a, b)
                && pb > pa
            {
                let (xa, xb) = (x_of(pa), x_of(pb));
                skin::fill_rect(cr, xa, y - 2.0, xb - xa, 1.0, skin::ACCENT);
            }
            skin::fill_rect(cr, left, y, x - left, 2.0, skin::ACCENT);
            for &ch in d.chapters.borrow().iter() {
                if ch > 0.0 && ch < dur {
                    skin::fill_rect(cr, x_of(ch).round(), y - 2.0, 1.0, 6.0, skin::TEXT_DIM);
                }
            }
            for pt in [a, b].into_iter().flatten() {
                skin::fill_rect(cr, x_of(pt).round(), y - 4.0, 1.0, 4.0, skin::ACCENT);
            }
            cr.set_antialias(cairo::Antialias::Default);
            let radius = if d.hover.get() || d.dragging.get() {
                4.5
            } else {
                4.0
            };
            cr.new_path();
            cr.arc(x.max(left), y + 1.0, radius, 0.0, 2.0 * PI);
            skin::KNOB.apply(cr);
            let _ = cr.fill();
        });

        let motion = gtk4::EventControllerMotion::new();
        let me = Rc::clone(&this);
        motion.connect_enter(move |_, _, _| {
            me.hover.set(true);
            me.widget.queue_draw();
        });
        let ml = Rc::clone(&this);
        motion.connect_leave(move |_| {
            ml.hover.set(false);
            if let Some(cb) = ml.on_hover.borrow().as_ref() {
                cb(-1.0, 0);
            }
            ml.widget.queue_draw();
        });
        let mm = Rc::clone(&this);
        motion.connect_motion(move |_, x, _| {
            if mm.duration.get() > 0.0 {
                let t = mm.time_at(x);
                if let Some(cb) = mm.on_hover.borrow().as_ref() {
                    cb(t, x as i32);
                }
                if mm.dragging.get() {
                    mm.drag_time.set(t);
                    let now = Instant::now();
                    let emit = mm
                        .last_emit
                        .get()
                        .is_none_or(|prev| now.duration_since(prev).as_millis() > 50);
                    if emit {
                        mm.last_emit.set(Some(now));
                        if let Some(cb) = mm.on_seek.borrow().as_ref() {
                            cb(t, false);
                        }
                    }
                    mm.widget.queue_draw();
                }
            }
        });
        this.widget.add_controller(motion);

        let click = gtk4::GestureClick::new();
        click.set_button(1);
        let cp = Rc::clone(&this);
        click.connect_pressed(move |_, _, x, _| {
            if cp.duration.get() > 0.0 {
                let t = cp.time_at(x);
                cp.dragging.set(true);
                cp.drag_time.set(t);
                cp.last_emit.set(Some(Instant::now()));
                if let Some(cb) = cp.on_seek.borrow().as_ref() {
                    cb(t, true);
                }
                cp.widget.queue_draw();
            }
        });
        let cr_rel = Rc::clone(&this);
        click.connect_released(move |_, _, _, _| {
            if cr_rel.dragging.replace(false) {
                let t = cr_rel.drag_time.get();
                cr_rel.position.set(t);
                if let Some(cb) = cr_rel.on_seek.borrow().as_ref() {
                    cb(t, true);
                }
                cr_rel.widget.queue_draw();
            }
        });
        let cc = Rc::clone(&this);
        click.connect_cancel(move |_, _| {
            if cc.dragging.replace(false) {
                cc.widget.queue_draw();
            }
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

    fn time_at(&self, x: f64) -> f64 {
        let span = (f64::from(self.widget.width()) - 2.0 * MARGIN).max(1.0);
        ((x - MARGIN) / span).clamp(0.0, 1.0) * self.duration.get()
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging.get()
    }

    pub fn set_duration(&self, dur: f64) {
        let v = if dur.is_finite() && dur > 0.0 {
            dur
        } else {
            0.0
        };
        if (self.duration.get() - v).abs() > 1e-6 {
            self.duration.set(v);
            self.widget.queue_draw();
        }
    }

    pub fn set_position(&self, pos: f64) {
        let v = if pos.is_finite() && pos > 0.0 {
            pos
        } else {
            0.0
        };
        self.position.set(v);
        if !self.dragging.get() && self.widget.is_visible() {
            let dur = self.duration.get();
            let span = (f64::from(self.widget.width()) - 2.0 * MARGIN).max(1.0);
            let px = if dur > 0.0 {
                ((v / dur).clamp(0.0, 1.0) * span).round() as i32
            } else {
                -1
            };
            if px != self.last_drawn_px.get() {
                self.last_drawn_px.set(px);
                self.widget.queue_draw();
            }
        }
    }

    pub fn set_chapters(&self, chapters: Vec<f64>) {
        *self.chapters.borrow_mut() = chapters;
        self.widget.queue_draw();
    }

    pub fn set_ab(&self, a: Option<f64>, b: Option<f64>) {
        self.ab.set((a, b));
        self.widget.queue_draw();
    }

    pub fn set_cache_end(&self, cache_end: Option<f64>) {
        self.cache_end.set(cache_end);
        self.widget.queue_draw();
    }

    pub fn reset(&self) {
        self.duration.set(0.0);
        self.position.set(0.0);
        self.cache_end.set(None);
        self.chapters.borrow_mut().clear();
        self.ab.set((None, None));
        self.dragging.set(false);
        self.last_drawn_px.set(-1);
        self.widget.queue_draw();
    }

    pub fn on_seek<F: Fn(f64, bool) + 'static>(&self, f: F) {
        *self.on_seek.borrow_mut() = Some(Box::new(f));
    }

    pub fn on_hover<F: Fn(f64, i32) + 'static>(&self, f: F) {
        *self.on_hover.borrow_mut() = Some(Box::new(f));
    }

    pub fn on_wheel<F: Fn(i32) + 'static>(&self, f: F) {
        *self.on_wheel.borrow_mut() = Some(Box::new(f));
    }
}
