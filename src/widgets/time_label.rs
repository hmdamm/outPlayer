//! Elapsed / remaining time display in the control bar.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;

use crate::skin;
use crate::util::fmt_time;

pub struct TimeLabel {
    pub widget: gtk4::DrawingArea,
    position: Cell<f64>,
    duration: Cell<f64>,
    remaining: Cell<bool>,
    text: RefCell<(String, String)>,
    width: Cell<i32>,
    on_click: RefCell<Option<Box<dyn Fn()>>>,
    on_resize: RefCell<Option<Box<dyn Fn()>>>,
}

impl TimeLabel {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        widget.set_content_height(skin::CTRL_H);
        widget.set_size_request(110, skin::CTRL_H);
        widget.set_can_focus(false);
        widget.set_focusable(false);
        widget.set_tooltip_text(Some("Click to switch between elapsed and remaining time"));

        let this = Rc::new(Self {
            widget,
            position: Cell::new(0.0),
            duration: Cell::new(0.0),
            remaining: Cell::new(false),
            text: RefCell::new(("00:00:00".to_string(), " / 00:00:00".to_string())),
            width: Cell::new(110),
            on_click: RefCell::new(None),
            on_resize: RefCell::new(None),
        });

        let d = Rc::clone(&this);
        this.widget.set_draw_func(move |_, cr, w, h| {
            skin::fill_rect(cr, 0.0, 0.0, f64::from(w), f64::from(h), skin::BG);
            let font = skin::ui_font(11, false);
            let attrs = pango::AttrList::new();
            attrs.insert(pango::AttrInt::new_letter_spacing(
                (0.2 * f64::from(pango::SCALE)) as i32,
            ));
            let (left, right) = d.text.borrow().clone();
            let l_layout = skin::make_layout(cr, &left, &font);
            l_layout.set_attributes(Some(&attrs));
            let r_layout = skin::make_layout(cr, &right, &font);
            r_layout.set_attributes(Some(&attrs));
            skin::draw_text_baseline(cr, &l_layout, 0.0, 25.0, skin::TEXT_BRIGHT);
            let lw = skin::text_width(&l_layout);
            skin::draw_text_baseline(cr, &r_layout, lw, 25.0, skin::TEXT_DIM);
        });

        let click = gtk4::GestureClick::new();
        click.set_button(1);
        let c = Rc::clone(&this);
        click.connect_pressed(move |_, _, _, _| {
            if let Some(cb) = c.on_click.borrow().as_ref() {
                cb();
            }
        });
        this.widget.add_controller(click);
        this.fit();
        this
    }

    fn fit(&self) {
        let (left, right) = self.text.borrow().clone();
        let combined = format!("{left}{right}");
        let layout = self.widget.create_pango_layout(Some(&combined));
        let font = skin::ui_font(11, false);
        layout.set_font_description(Some(&font));
        let attrs = pango::AttrList::new();
        attrs.insert(pango::AttrInt::new_letter_spacing(
            (0.2 * f64::from(pango::SCALE)) as i32,
        ));
        layout.set_attributes(Some(&attrs));
        let (lw, _) = layout.pixel_size();
        let w = lw + 3;
        self.width.set(w);
        self.widget.set_content_width(w);
        self.widget.set_size_request(w, skin::CTRL_H);
    }

    pub fn set_remaining(&self, remaining: bool) {
        self.remaining.set(remaining);
        self.set_times(self.position.get(), self.duration.get());
    }

    pub fn remaining(&self) -> bool {
        self.remaining.get()
    }

    pub fn set_times(&self, position: f64, duration: f64) {
        let pos = if position.is_finite() && position > 0.0 {
            position
        } else {
            0.0
        };
        let dur = if duration.is_finite() && duration > 0.0 {
            duration
        } else {
            0.0
        };
        self.position.set(pos);
        self.duration.set(dur);
        let left = if self.remaining.get() && dur > 0.0 {
            format!("-{}", fmt_time((dur - pos).max(0.0)))
        } else {
            fmt_time(pos)
        };
        let right = format!(" / {}", fmt_time(dur));
        let changed = {
            let mut cur = self.text.borrow_mut();
            if cur.0 != left || cur.1 != right {
                let resize = cur.0.len() != left.len();
                *cur = (left, right);
                Some(resize)
            } else {
                None
            }
        };
        if let Some(resize) = changed {
            if resize {
                self.fit();
                if let Some(cb) = self.on_resize.borrow().as_ref() {
                    cb();
                }
            }
            self.widget.queue_draw();
        }
    }

    pub fn width(&self) -> i32 {
        self.width.get()
    }

    pub fn on_click<F: Fn() + 'static>(&self, f: F) {
        *self.on_click.borrow_mut() = Some(Box::new(f));
    }

    pub fn on_resize<F: Fn() + 'static>(&self, f: F) {
        *self.on_resize.borrow_mut() = Some(Box::new(f));
    }
}
