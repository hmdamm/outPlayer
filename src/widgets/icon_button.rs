//! Vector icon button painted with Cairo using `skin::draw_icon`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;

use crate::skin::{self, Color, UiStyle};

pub struct IconButton {
    pub widget: gtk4::DrawingArea,
    icon: RefCell<String>,
    color: Cell<Color>,
    hover_color: Cell<Color>,
    hover_bg: Cell<Option<Color>>,
    checked: Cell<bool>,
    flat: Cell<bool>,
    enabled: Cell<bool>,
    hover: Cell<bool>,
    down: Cell<bool>,
    ui_style: Cell<UiStyle>,
    on_click: RefCell<Option<Box<dyn Fn()>>>,
    on_right_click: RefCell<Option<Box<dyn Fn()>>>,
}

impl IconButton {
    pub fn new(icon: &str, w: i32, h: i32, tip: &str, color: Option<Color>) -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        widget.set_content_width(w);
        widget.set_content_height(h);
        widget.set_size_request(w, h);
        widget.set_can_focus(false);
        widget.set_focusable(false);
        if !tip.is_empty() {
            widget.set_tooltip_text(Some(tip));
        }

        let this = Rc::new(Self {
            widget,
            icon: RefCell::new(icon.to_string()),
            color: Cell::new(color.unwrap_or(skin::ICON)),
            hover_color: Cell::new(skin::ICON_HOVER),
            hover_bg: Cell::new(None),
            checked: Cell::new(false),
            flat: Cell::new(false),
            enabled: Cell::new(true),
            hover: Cell::new(false),
            down: Cell::new(false),
            ui_style: Cell::new(UiStyle::Classic),
            on_click: RefCell::new(None),
            on_right_click: RefCell::new(None),
        });

        let d = Rc::clone(&this);
        this.widget.set_draw_func(move |_, cr, width, height| {
            let wf = f64::from(width);
            let hf = f64::from(height);
            let modern = d.ui_style.get() == UiStyle::Modern;
            if modern {
                if d.enabled.get() && (d.hover.get() || d.down.get() || d.checked.get()) {
                    let pill = if d.checked.get() {
                        skin::MODERN_ACCENT_SOFT
                    } else if d.down.get() {
                        skin::MODERN_PILL_PRESS
                    } else {
                        skin::MODERN_PILL_HOVER
                    };
                    skin::fill_rounded_rect(
                        cr,
                        3.0,
                        3.0,
                        (wf - 6.0).max(0.0),
                        (hf - 6.0).max(0.0),
                        6.0,
                        pill,
                    );
                }
            } else {
                let bg = if d.enabled.get() && d.hover.get() {
                    if let Some(hbg) = d.hover_bg.get() {
                        if d.down.get() {
                            hbg.with_alpha(0.85)
                        } else {
                            hbg
                        }
                    } else if !d.flat.get() {
                        if d.down.get() {
                            skin::BG_PRESS
                        } else {
                            skin::BG_HOVER
                        }
                    } else {
                        skin::BG
                    }
                } else if !d.flat.get() && d.enabled.get() && d.down.get() {
                    skin::BG_PRESS
                } else {
                    skin::BG
                };
                skin::fill_rect(cr, 0.0, 0.0, wf, hf, bg);
            }
            let col = if !d.enabled.get() {
                skin::ICON_OFF
            } else if d.checked.get() {
                if modern { skin::WHITE } else { skin::ACCENT }
            } else if d.hover.get() {
                d.hover_color.get()
            } else {
                d.color.get()
            };
            skin::draw_icon(
                cr,
                &d.icon.borrow(),
                f64::from(width / 2),
                f64::from(height / 2),
                col,
            );
        });

        let motion = gtk4::EventControllerMotion::new();
        let m_enter = Rc::clone(&this);
        motion.connect_enter(move |_, _, _| {
            m_enter.hover.set(true);
            m_enter.widget.queue_draw();
        });
        let m_leave = Rc::clone(&this);
        motion.connect_leave(move |_| {
            m_leave.hover.set(false);
            m_leave.down.set(false);
            m_leave.widget.queue_draw();
        });
        this.widget.add_controller(motion);

        let click = gtk4::GestureClick::new();
        click.set_button(0);
        let c_press = Rc::clone(&this);
        click.connect_pressed(move |g, _, _, _| {
            let btn = g.current_button();
            if btn == 1 {
                c_press.down.set(true);
                c_press.widget.queue_draw();
            } else if btn == 3
                && c_press.enabled.get()
                && let Some(cb) = c_press.on_right_click.borrow().as_ref()
            {
                cb();
            }
        });
        let c_rel = Rc::clone(&this);
        click.connect_released(move |g, _, x, y| {
            if g.current_button() == 1 && c_rel.down.replace(false) {
                c_rel.widget.queue_draw();
                let inside = x >= 0.0
                    && y >= 0.0
                    && x < f64::from(c_rel.widget.width())
                    && y < f64::from(c_rel.widget.height());
                if inside
                    && c_rel.enabled.get()
                    && let Some(cb) = c_rel.on_click.borrow().as_ref()
                {
                    cb();
                }
            }
        });
        let c_cancel = Rc::clone(&this);
        click.connect_cancel(move |_, _| {
            c_cancel.down.set(false);
            c_cancel.widget.queue_draw();
        });
        this.widget.add_controller(click);

        this
    }

    pub fn set_flat(&self, flat: bool) {
        self.flat.set(flat);
        self.widget.queue_draw();
    }

    pub fn set_ui_style(&self, style: UiStyle) {
        if self.ui_style.replace(style) != style {
            self.widget.queue_draw();
        }
    }

    pub fn set_hover_color(&self, color: Color) {
        self.hover_color.set(color);
        self.widget.queue_draw();
    }

    pub fn set_hover_bg(&self, color: Color) {
        self.hover_bg.set(Some(color));
        self.widget.queue_draw();
    }

    pub fn set_icon(&self, icon: &str) {
        if *self.icon.borrow() != icon {
            *self.icon.borrow_mut() = icon.to_string();
            self.widget.queue_draw();
        }
    }

    pub fn set_checked(&self, checked: bool) {
        if self.checked.replace(checked) != checked {
            self.widget.queue_draw();
        }
    }

    pub fn set_tooltip(&self, tip: &str) {
        self.widget.set_tooltip_text(Some(tip));
    }

    pub fn on_click<F: Fn() + 'static>(&self, f: F) {
        *self.on_click.borrow_mut() = Some(Box::new(f));
    }

    pub fn on_right_click<F: Fn() + 'static>(&self, f: F) {
        *self.on_right_click.borrow_mut() = Some(Box::new(f));
    }
}
