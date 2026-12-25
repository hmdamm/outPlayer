//! Hover time tooltip bubble shown above the seek bar.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;

use crate::skin::{self, UiStyle};

pub struct SeekBubble {
    pub widget: gtk4::DrawingArea,
    text: RefCell<String>,
    width: Cell<i32>,
    height: Cell<i32>,
    ui_style: Cell<UiStyle>,
}

impl SeekBubble {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        widget.set_can_target(false);
        widget.set_can_focus(false);
        widget.set_focusable(false);
        widget.set_visible(false);

        let this = Rc::new(Self {
            widget,
            text: RefCell::new(String::new()),
            width: Cell::new(0),
            height: Cell::new(0),
            ui_style: Cell::new(UiStyle::Classic),
        });

        let d = Rc::clone(&this);
        this.widget.set_draw_func(move |_, cr, w, h| {
            let wf = f64::from(w);
            let hf = f64::from(h);
            if d.ui_style.get() == UiStyle::Modern {
                skin::draw_glass_surface(
                    cr,
                    0.0,
                    0.0,
                    wf,
                    hf,
                    8.0,
                    skin::MODERN_GLASS_BUBBLE_BG,
                    0.22,
                );
                let font = skin::modern_hud_font(11, pango::Weight::Medium);
                let layout = skin::make_tabular_layout(cr, &d.text.borrow(), &font);
                skin::draw_text_center(cr, &layout, 0.0, 0.0, wf, hf, skin::WHITE);
                return;
            }
            skin::fill_rect(cr, 0.0, 0.0, wf, hf, skin::LINE);
            skin::fill_rect(
                cr,
                1.0,
                1.0,
                (wf - 2.0).max(0.0),
                (hf - 2.0).max(0.0),
                skin::BUBBLE_BG,
            );
            let font = skin::ui_font(11, false);
            let layout = skin::make_layout(cr, &d.text.borrow(), &font);
            skin::draw_text_center(cr, &layout, 0.0, 0.0, wf, hf, skin::TEXT_BRIGHT);
        });
        this
    }

    pub fn set_ui_style(&self, style: UiStyle) {
        if self.ui_style.replace(style) != style {
            self.widget.queue_draw();
        }
    }

    /// Computes desired `(x, y, w, h)` clamped to `parent_w`, updates text, and shows the widget.
    pub fn prepare(
        &self,
        text: &str,
        center_x: i32,
        bottom_y: i32,
        parent_w: i32,
    ) -> (i32, i32, i32, i32) {
        *self.text.borrow_mut() = text.to_string();
        let layout = self.widget.create_pango_layout(Some(text));
        let font = skin::ui_font(11, false);
        layout.set_font_description(Some(&font));
        let (lw, lh) = layout.pixel_size();
        let w = lw + 14;
        let h = lh + 6;
        let max_x = (parent_w - w - 2).max(2);
        let x = (center_x - w / 2).clamp(2, max_x);
        let y = (bottom_y - h).max(0);
        self.width.set(w);
        self.height.set(h);
        self.widget.set_content_width(w);
        self.widget.set_content_height(h);
        self.widget.set_size_request(w, h);
        self.widget.set_visible(true);
        self.widget.queue_draw();
        (x, y, w, h)
    }

    pub fn hide(&self) {
        self.widget.set_visible(false);
    }
}
