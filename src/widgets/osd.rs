//! Outlined on-screen display (top-left message, mono info block, centered hint text).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use pangocairo::functions as pc;

use crate::skin::{self, Color, UiStyle};

pub struct Osd {
    pub widget: gtk4::DrawingArea,
    message: RefCell<String>,
    color: Cell<Color>,
    info: RefCell<String>,
    center_text: RefCell<String>,
    ui_style: Cell<UiStyle>,
    top_offset: Cell<f64>,
    clear_source: RefCell<Option<glib::SourceId>>,
}

impl Osd {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        widget.set_can_target(false);
        widget.set_can_focus(false);
        widget.set_focusable(false);
        widget.set_hexpand(true);
        widget.set_vexpand(true);

        let this = Rc::new(Self {
            widget,
            message: RefCell::new(String::new()),
            color: Cell::new(skin::WHITE),
            info: RefCell::new(String::new()),
            center_text: RefCell::new(String::new()),
            ui_style: Cell::new(UiStyle::Classic),
            top_offset: Cell::new(8.0),
            clear_source: RefCell::new(None),
        });

        let d = Rc::clone(&this);
        this.widget.set_draw_func(move |_, cr, w, h| {
            let msg = d.message.borrow();
            let info = d.info.borrow();
            let center = d.center_text.borrow();
            if msg.is_empty() && info.is_empty() && center.is_empty() {
                return;
            }
            cr.set_antialias(cairo::Antialias::Default);
            let modern = d.ui_style.get() == UiStyle::Modern;
            let size = (h as f64 / 22.0).clamp(15.0, 30.0) as i32;
            let mut y = if modern { d.top_offset.get() } else { 8.0_f64 };
            let x = if modern { 16.0 } else { 12.0 };

            if !msg.is_empty() {
                if modern {
                    let pill_px = (size - 4).clamp(13, 18);
                    let font = skin::modern_hud_font(pill_px, pango::Weight::Medium);
                    let lo = skin::make_layout(cr, &msg, &font);
                    let (lw, lh) = lo.pixel_size();
                    let pw = f64::from(lw) + 22.0;
                    let ph = f64::from(lh) + 12.0;
                    skin::draw_glass_surface(
                        cr,
                        x,
                        y,
                        pw,
                        ph,
                        ph / 2.0,
                        skin::MODERN_GLASS_BUBBLE_BG,
                        0.2,
                    );
                    skin::draw_text_center(cr, &lo, x, y, pw, ph, d.color.get());
                    y += ph + 8.0;
                } else {
                    let font = skin::ui_font(size, true);
                    y += draw_outlined(cr, x, y, &msg, &font, d.color.get(), 3.0) + 6.0;
                }
            }

            if !info.is_empty() {
                let m_px = ((f64::from(size) * 0.62) as i32).max(11);
                let font = if modern {
                    skin::modern_mono_font(m_px)
                } else {
                    skin::mono_font(m_px)
                };
                let lines: Vec<&str> = info.split('\n').collect();
                let mut max_w = 0.0_f64;
                let mut line_h = 0.0_f64;
                let layouts: Vec<_> = lines
                    .iter()
                    .map(|l| {
                        let lo = skin::make_layout(cr, l, &font);
                        let (lw, lh) = lo.pixel_size();
                        max_w = max_w.max(f64::from(lw));
                        line_h = line_h.max(f64::from(lh));
                        lo
                    })
                    .collect();
                let bw = max_w + 22.0;
                let bh = line_h * lines.len() as f64 + 16.0;
                if modern {
                    skin::draw_glass_surface(
                        cr,
                        x,
                        y,
                        bw,
                        bh,
                        12.0,
                        skin::MODERN_GLASS_DRAWER_BG,
                        0.18,
                    );
                } else {
                    skin::fill_rect(cr, 10.0, y, bw, bh, skin::OSD_INFO_BG);
                }
                skin::OSD_INFO_TEXT.apply(cr);
                let tx = if modern { x + 11.0 } else { 20.0 };
                for (i, lo) in layouts.iter().enumerate() {
                    cr.move_to(tx, y + 8.0 + i as f64 * line_h);
                    pc::show_layout(cr, lo);
                }
            }

            if !center.is_empty() {
                let c_px = (size - 4).max(14);
                let font = skin::ui_font(c_px, true);
                let lo = skin::make_layout(cr, &center, &font);
                let (lw, lh) = lo.pixel_size();
                draw_outlined(
                    cr,
                    (f64::from(w) - f64::from(lw)) / 2.0,
                    (f64::from(h) - f64::from(lh)) / 2.0,
                    &center,
                    &font,
                    skin::WHITE,
                    3.0,
                );
            }
        });

        this
    }

    pub fn set_ui_style(&self, style: UiStyle) {
        if self.ui_style.replace(style) != style {
            self.widget.queue_draw();
        }
    }

    pub fn set_top_offset(&self, offset: f64) {
        if (self.top_offset.get() - offset).abs() > 0.5 {
            self.top_offset.set(offset);
            self.widget.queue_draw();
        }
    }

    pub fn show_message(self: &Rc<Self>, text: &str, ms: u64, color: Option<Color>) {
        *self.message.borrow_mut() = text.to_string();
        self.color.set(color.unwrap_or(skin::WHITE));
        if let Some(id) = self.clear_source.borrow_mut().take() {
            id.remove();
        }
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(Duration::from_millis(ms), move || {
            if let Some(this) = weak.upgrade() {
                this.clear_source.borrow_mut().take();
                this.message.borrow_mut().clear();
                this.widget.queue_draw();
            }
        });
        *self.clear_source.borrow_mut() = Some(id);
        self.widget.queue_draw();
    }

    pub fn set_info(&self, text: &str) {
        if *self.info.borrow() != text {
            *self.info.borrow_mut() = text.to_string();
            self.widget.queue_draw();
        }
    }

    pub fn set_center(&self, text: &str) {
        if *self.center_text.borrow() != text {
            *self.center_text.borrow_mut() = text.to_string();
            self.widget.queue_draw();
        }
    }

    pub fn message(&self) -> String {
        self.message.borrow().clone()
    }

    pub fn center_text(&self) -> String {
        self.center_text.borrow().clone()
    }

    pub fn info_text(&self) -> String {
        self.info.borrow().clone()
    }

    pub fn stop_timers(&self) {
        if let Some(id) = self.clear_source.borrow_mut().take() {
            id.remove();
        }
    }
}

fn draw_outlined(
    cr: &cairo::Context,
    x: f64,
    y: f64,
    text: &str,
    font: &pango::FontDescription,
    color: Color,
    stroke_w: f64,
) -> f64 {
    let mut total_h = 0.0_f64;
    let mut cur_y = y;
    for line in text.split('\n') {
        let layout = skin::make_layout(cr, line, font);
        let (_, lh) = layout.pixel_size();
        cr.new_path();
        cr.move_to(x, cur_y);
        pc::layout_path(cr, &layout);
        skin::OSD_STROKE.apply(cr);
        cr.set_line_width(stroke_w);
        cr.set_line_join(cairo::LineJoin::Round);
        let _ = cr.stroke_preserve();
        color.apply(cr);
        let _ = cr.fill();
        let step = f64::from(lh);
        cur_y += step;
        total_h += step;
    }
    total_h
}
