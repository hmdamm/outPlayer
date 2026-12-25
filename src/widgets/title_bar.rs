//! Custom title bar with the "Outplayer" menu button, middle-elided title, and 5 window buttons.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;

use crate::constants::APP_NAME;
use crate::skin;
use crate::widgets::IconButton;

pub struct MenuButton {
    pub widget: gtk4::DrawingArea,
    width: i32,
    hover: Cell<bool>,
    on_click: RefCell<Option<Box<dyn Fn()>>>,
}

impl MenuButton {
    pub fn new(text: &str) -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        // Measure text advance using a temporary Pango layout on the widget.
        let layout = widget.create_pango_layout(Some(text));
        let font = skin::ui_font(12, false);
        layout.set_font_description(Some(&font));
        let (lw, _) = layout.pixel_size();
        let chevron_x = 11 + lw + 11;
        let width = skin::MENU_BTN_W.max(chevron_x + 14);

        widget.set_content_width(width);
        widget.set_content_height(skin::TITLE_H);
        widget.set_size_request(width, skin::TITLE_H);
        widget.set_can_focus(false);
        widget.set_focusable(false);

        let text_owned = text.to_string();
        let this = Rc::new(Self {
            widget,
            width,
            hover: Cell::new(false),
            on_click: RefCell::new(None),
        });

        let d = Rc::clone(&this);
        this.widget.set_draw_func(move |_, cr, w, h| {
            let hover = d.hover.get();
            skin::fill_rect(
                cr,
                0.0,
                0.0,
                f64::from(w),
                f64::from(h),
                if hover { skin::BG_HOVER } else { skin::BG },
            );
            let font = skin::ui_font(12, false);
            let layout = skin::make_layout(cr, &text_owned, &font);
            skin::draw_text_baseline(
                cr,
                &layout,
                11.0,
                19.0,
                if hover { skin::TEXT_BRIGHT } else { skin::TEXT },
            );
            skin::draw_icon(cr, "chevron", f64::from(w - 14), 13.0, skin::TEXT_BRIGHT);
        });

        let motion = gtk4::EventControllerMotion::new();
        let m_e = Rc::clone(&this);
        motion.connect_enter(move |_, _, _| {
            m_e.hover.set(true);
            m_e.widget.queue_draw();
        });
        let m_l = Rc::clone(&this);
        motion.connect_leave(move |_| {
            m_l.hover.set(false);
            m_l.widget.queue_draw();
        });
        this.widget.add_controller(motion);

        let click = gtk4::GestureClick::new();
        click.set_button(0);
        let c = Rc::clone(&this);
        click.connect_pressed(move |g, n_press, _, _| {
            if n_press == 1
                && matches!(g.current_button(), 1 | 3)
                && let Some(cb) = c.on_click.borrow().as_ref()
            {
                cb();
            }
        });
        this.widget.add_controller(click);

        this
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn on_click<F: Fn() + 'static>(&self, f: F) {
        *self.on_click.borrow_mut() = Some(Box::new(f));
    }
}

type DragStartCallback = RefCell<Option<Box<dyn Fn(f64, f64, u32)>>>;
type ContextCallback = RefCell<Option<Box<dyn Fn(f64, f64)>>>;

pub struct TitleBar {
    pub widget: gtk4::Box,
    bg_area: gtk4::DrawingArea,
    pub menu_btn: Rc<MenuButton>,
    pub pin_btn: Rc<IconButton>,
    pub min_btn: Rc<IconButton>,
    pub max_btn: Rc<IconButton>,
    pub fs_btn: Rc<IconButton>,
    pub close_btn: Rc<IconButton>,
    title: RefCell<String>,
    press_pos: Cell<Option<(f64, f64)>>,
    drag_started: DragStartCallback,
    on_context: ContextCallback,
    on_double_click: RefCell<Option<Box<dyn Fn()>>>,
}

impl TitleBar {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        widget.set_size_request(-1, skin::TITLE_H);
        widget.set_can_focus(false);
        widget.set_focusable(false);

        let menu_btn = MenuButton::new(APP_NAME);
        let bg_area = gtk4::DrawingArea::new();
        bg_area.set_hexpand(true);
        bg_area.set_content_height(skin::TITLE_H);
        bg_area.set_size_request(0, skin::TITLE_H);

        let make_btn = |icon: &str, tip: &str| {
            let b = IconButton::new(
                icon,
                skin::TITLE_BTN_W,
                skin::TITLE_H,
                tip,
                Some(skin::TEXT),
            );
            b.set_flat(true);
            b.set_hover_bg(skin::BG_HOVER);
            b.set_hover_color(skin::WHITE);
            b
        };
        let pin_btn = make_btn("pin", "Always on top (Ctrl+T)");
        let min_btn = make_btn("minimize", "Minimize");
        let max_btn = make_btn("maximize", "Maximize");
        let fs_btn = make_btn("fullscreen", "Full screen (Enter)");
        let close_btn = make_btn("close", "Close (Alt+F4)");
        close_btn.set_hover_bg(skin::CLASSIC_CLOSE_BG);
        close_btn.set_hover_color(skin::WHITE);

        let right_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        // 1px black divider + 3px left pad + 5 buttons (5*28 = 140) flush to right edge.
        let right_spacer_l = gtk4::DrawingArea::new();
        right_spacer_l.set_content_width(4);
        right_spacer_l.set_size_request(4, skin::TITLE_H);
        right_spacer_l.set_draw_func(|_, cr, w, h| {
            skin::fill_rect(cr, 0.0, 0.0, f64::from(w), f64::from(h), skin::BG);
            skin::fill_rect(cr, 0.0, 0.0, 1.0, f64::from(h), skin::LINE);
        });

        right_box.append(&right_spacer_l);
        for btn in [&pin_btn, &min_btn, &max_btn, &fs_btn, &close_btn] {
            right_box.append(&btn.widget);
        }

        widget.append(&menu_btn.widget);
        widget.append(&bg_area);
        widget.append(&right_box);

        let this = Rc::new(Self {
            widget,
            bg_area,
            menu_btn,
            pin_btn,
            min_btn,
            max_btn,
            fs_btn,
            close_btn,
            title: RefCell::new(String::new()),
            press_pos: Cell::new(None),
            drag_started: RefCell::new(None),
            on_context: RefCell::new(None),
            on_double_click: RefCell::new(None),
        });

        let d = Rc::clone(&this);
        this.bg_area.set_draw_func(move |_, cr, w, h| {
            skin::fill_rect(cr, 0.0, 0.0, f64::from(w), f64::from(h), skin::BG);
            // 1px left divider next to MenuButton
            skin::fill_rect(cr, 0.0, 0.0, 1.0, f64::from(h), skin::LINE);
            let text = d.title.borrow();
            if !text.is_empty() && w > 24 {
                let room = (w - 22).max(0);
                let font = skin::ui_font(12, false);
                let layout = skin::make_layout(cr, &text, &font);
                layout.set_width(room * pango::SCALE);
                layout.set_ellipsize(pango::EllipsizeMode::Middle);
                layout.set_single_paragraph_mode(true);
                skin::draw_text_baseline(cr, &layout, 11.0, 19.0, skin::TEXT);
            }
        });

        let click = gtk4::GestureClick::new();
        click.set_button(0);
        let cp = Rc::clone(&this);
        click.connect_pressed(move |g, n_press, x, y| {
            let btn = g.current_button();
            if btn == 1 {
                if n_press == 2 {
                    cp.press_pos.set(None);
                    if let Some(cb) = cp.on_double_click.borrow().as_ref() {
                        cb();
                    }
                } else if n_press == 1 {
                    cp.press_pos.set(Some((x, y)));
                }
            } else if btn == 3
                && let Some(cb) = cp.on_context.borrow().as_ref()
            {
                cb(x, y);
            }
        });
        let cr_rel = Rc::clone(&this);
        click.connect_released(move |_, _, _, _| {
            cr_rel.press_pos.set(None);
        });
        this.bg_area.add_controller(click);

        let motion = gtk4::EventControllerMotion::new();
        let cm = Rc::clone(&this);
        motion.connect_motion(move |ctrl, x, y| {
            if let Some((px, py)) = cm.press_pos.get() {
                let dist = (x - px).abs() + (y - py).abs();
                if dist > 4.0 {
                    cm.press_pos.set(None);
                    let ts = ctrl.current_event_time();
                    if let Some(cb) = cm.drag_started.borrow().as_ref() {
                        cb(x, y, ts);
                    }
                }
            }
        });
        this.bg_area.add_controller(motion);

        this
    }

    pub fn set_title(&self, title: &str) {
        if *self.title.borrow() != title {
            *self.title.borrow_mut() = title.to_string();
            self.bg_area.queue_draw();
        }
    }

    pub fn on_drag_started<F: Fn(f64, f64, u32) + 'static>(&self, f: F) {
        *self.drag_started.borrow_mut() = Some(Box::new(f));
    }

    pub fn on_context<F: Fn(f64, f64) + 'static>(&self, f: F) {
        *self.on_context.borrow_mut() = Some(Box::new(f));
    }

    pub fn on_double_click<F: Fn() + 'static>(&self, f: F) {
        *self.on_double_click.borrow_mut() = Some(Box::new(f));
    }

    pub fn bg_area(&self) -> &gtk4::DrawingArea {
        &self.bg_area
    }
}
