//! Bottom control row: 5 transport buttons, time label, info badges, gear & playlist buttons.

use std::rc::Rc;

use gtk4::prelude::*;

use crate::skin;
use crate::widgets::{IconButton, InfoBadges, TimeLabel};

fn make_divider() -> gtk4::DrawingArea {
    let d = gtk4::DrawingArea::new();
    d.set_content_width(1);
    d.set_content_height(skin::CTRL_H);
    d.set_size_request(1, skin::CTRL_H);
    d.set_draw_func(|_, cr, w, h| {
        skin::fill_rect(cr, 0.0, 0.0, f64::from(w), f64::from(h), skin::LINE);
    });
    d
}

pub struct ControlBar {
    pub widget: gtk4::Overlay,
    fixed: gtk4::Fixed,
    pub play_btn: Rc<IconButton>,
    pub stop_btn: Rc<IconButton>,
    pub prev_btn: Rc<IconButton>,
    pub next_btn: Rc<IconButton>,
    pub open_btn: Rc<IconButton>,
    pub time: Rc<TimeLabel>,
    pub badges: Rc<InfoBadges>,
    pub gear_btn: Rc<IconButton>,
    pub list_btn: Rc<IconButton>,
    right_div: gtk4::DrawingArea,
    last_width: std::cell::Cell<i32>,
    last_badges_w: std::cell::Cell<i32>,
}

impl ControlBar {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::Overlay::new();
        widget.set_size_request(0, skin::CTRL_H);
        widget.set_overflow(gtk4::Overflow::Hidden);
        widget.set_can_focus(false);
        widget.set_focusable(false);

        let bg = gtk4::DrawingArea::new();
        bg.set_content_height(skin::CTRL_H);
        bg.set_size_request(0, skin::CTRL_H);
        bg.set_hexpand(true);
        bg.set_draw_func(|_, cr, w, h| {
            skin::fill_rect(cr, 0.0, 0.0, f64::from(w), f64::from(h), skin::BG);
            for i in 1..6 {
                skin::fill_rect(
                    cr,
                    f64::from(i * (skin::BTN_W + 1) - 1),
                    0.0,
                    1.0,
                    f64::from(h),
                    skin::LINE,
                );
            }
            skin::fill_rect(
                cr,
                f64::from(w - skin::BTN_W - 1),
                0.0,
                1.0,
                f64::from(h),
                skin::LINE,
            );
        });
        widget.set_child(Some(&bg));

        let fixed = gtk4::Fixed::new();
        fixed.set_size_request(0, skin::CTRL_H);
        fixed.set_overflow(gtk4::Overflow::Hidden);
        fixed.set_can_focus(false);
        fixed.set_focusable(false);
        widget.add_overlay(&fixed);
        widget.set_measure_overlay(&fixed, false);

        let btn =
            |icon: &str, tip: &str| IconButton::new(icon, skin::BTN_W, skin::CTRL_H, tip, None);
        let play_btn = btn("play", "Play/Pause (Space)");
        let stop_btn = btn("stop", "Stop (F4)");
        let prev_btn = btn("prev", "Previous (PgUp)");
        let next_btn = btn("next", "Next (PgDn)");
        let open_btn = btn("eject", "Open file (F3)");
        let transport = [&play_btn, &stop_btn, &prev_btn, &next_btn, &open_btn];
        for (i, b) in transport.iter().enumerate() {
            fixed.put(&b.widget, f64::from(i as i32 * (skin::BTN_W + 1)), 0.0);
        }

        let time = TimeLabel::new();
        let time_x = 5 * (skin::BTN_W + 1) + 10;
        fixed.put(&time.widget, f64::from(time_x), 0.0);

        let badges = InfoBadges::new();
        fixed.put(&badges.widget, f64::from(time_x + 120), 0.0);

        let gear_btn = IconButton::new(
            "gear",
            28,
            skin::CTRL_H,
            "Control panel (F7)",
            Some(skin::ICON_DIM),
        );
        gear_btn.set_flat(true);
        fixed.put(&gear_btn.widget, 0.0, 0.0);

        let right_div = make_divider();
        fixed.put(&right_div, 0.0, 0.0);

        let list_btn = btn("menu", "Playlist (F6)");
        fixed.put(&list_btn.widget, 0.0, 0.0);

        let this = Rc::new(Self {
            widget,
            fixed,
            play_btn,
            stop_btn,
            prev_btn,
            next_btn,
            open_btn,
            time,
            badges,
            gear_btn,
            list_btn,
            right_div,
            last_width: std::cell::Cell::new(0),
            last_badges_w: std::cell::Cell::new(-1),
        });

        let tr = Rc::clone(&this);
        this.time.on_resize(move || {
            let prev = tr.last_width.replace(0);
            if prev > 0 {
                tr.relayout(prev);
            }
        });

        this
    }

    pub fn relayout(&self, width: i32) {
        let w = width.max(1);
        if self.last_width.replace(w) == w {
            return;
        }

        let list_x = w - skin::BTN_W;
        let gear_x = w - 77;
        self.fixed
            .move_(&self.list_btn.widget, f64::from(list_x), 0.0);
        self.fixed
            .move_(&self.right_div, f64::from(list_x - 1), 0.0);
        self.fixed
            .move_(&self.gear_btn.widget, f64::from(gear_x), 0.0);

        let time_x = 5 * (skin::BTN_W + 1) + 10;
        let time_end = time_x + self.time.width();
        let show_time = time_end <= w - skin::BTN_W - 4;
        if self.time.widget.is_visible() != show_time {
            self.time.widget.set_visible(show_time);
        }
        let show_gear = gear_x >= time_end;
        if self.gear_btn.widget.is_visible() != show_gear {
            self.gear_btn.widget.set_visible(show_gear);
        }
        let room = gear_x - time_end - 14;
        let badges_w = room.max(0);
        if self.last_badges_w.replace(badges_w) != badges_w {
            self.badges.widget.set_content_width(badges_w);
            self.badges.widget.set_size_request(0, skin::CTRL_H);
        }
        self.fixed
            .move_(&self.badges.widget, f64::from(time_end + 10), 0.0);
        let show_badges = room > 24;
        if self.badges.widget.is_visible() != show_badges {
            self.badges.widget.set_visible(show_badges);
        }
    }
}
