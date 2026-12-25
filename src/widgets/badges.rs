//! Small dim/accent codec & hwdec badges in the control bar.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;

use crate::skin;

pub struct InfoBadges {
    pub widget: gtk4::DrawingArea,
    items: RefCell<Vec<(String, bool)>>,
    on_click: RefCell<Option<Box<dyn Fn()>>>,
}

impl InfoBadges {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        widget.set_content_height(skin::CTRL_H);
        widget.set_size_request(0, skin::CTRL_H);
        widget.set_can_focus(false);
        widget.set_focusable(false);

        let this = Rc::new(Self {
            widget,
            items: RefCell::new(Vec::new()),
            on_click: RefCell::new(None),
        });

        let d = Rc::clone(&this);
        this.widget.set_draw_func(move |_, cr, w, h| {
            skin::fill_rect(cr, 0.0, 0.0, f64::from(w), f64::from(h), skin::BG);
            let font = skin::ui_font(10, false);
            let mut x = 0.0_f64;
            for (text, on) in d.items.borrow().iter() {
                let layout = skin::make_layout(cr, text, &font);
                let tw = skin::text_width(&layout);
                if x + tw > f64::from(w) {
                    break;
                }
                let color = if *on { skin::ACCENT } else { skin::TEXT_DIM };
                skin::draw_text_vcenter(cr, &layout, x, 0.0, f64::from(h) + 1.0, color);
                x += tw + 12.0;
            }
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
        this
    }

    pub fn set_items(&self, items: Vec<(String, bool)>) {
        let filtered: Vec<(String, bool)> =
            items.into_iter().filter(|(t, _)| !t.is_empty()).collect();
        if *self.items.borrow() != filtered {
            *self.items.borrow_mut() = filtered;
            self.widget.queue_draw();
        }
    }

    pub fn on_click<F: Fn() + 'static>(&self, f: F) {
        *self.on_click.borrow_mut() = Some(Box::new(f));
    }
}
