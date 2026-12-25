//! Idle screen watermark logo and audio-only track title overlay.

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use gtk4::prelude::*;

use crate::constants::APP_NAME;
use crate::skin::{self, Color, UiStyle};

pub struct Logo {
    pub widget: gtk4::DrawingArea,
    audio_title: RefCell<String>,
    ui_style: Cell<UiStyle>,
}

impl Logo {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        widget.set_can_target(false);
        widget.set_can_focus(false);
        widget.set_focusable(false);
        widget.set_hexpand(true);
        widget.set_vexpand(true);

        let this = Rc::new(Self {
            widget,
            audio_title: RefCell::new(String::new()),
            ui_style: Cell::new(UiStyle::Classic),
        });

        let d = Rc::clone(&this);
        this.widget.set_draw_func(move |_, cr, w, h| {
            let wf = f64::from(w);
            let hf = f64::from(h);
            if d.ui_style.get() == UiStyle::Modern {
                // Pure monochrome black & white cinema radial backdrop
                let bg = cairo::RadialGradient::new(
                    wf * 0.5,
                    hf * 0.44,
                    0.0,
                    wf * 0.5,
                    hf * 0.48,
                    wf.max(hf) * 0.72,
                );
                bg.add_color_stop_rgb(0.0, 0.09, 0.09, 0.09);
                bg.add_color_stop_rgb(0.5, 0.035, 0.035, 0.035);
                bg.add_color_stop_rgb(1.0, 0.0, 0.0, 0.0);
                cr.rectangle(0.0, 0.0, wf, hf);
                let _ = cr.set_source(&bg);
                let _ = cr.fill();

                // Subtle neutral white halo behind emblem
                let glow = cairo::RadialGradient::new(
                    wf * 0.5,
                    hf * 0.45,
                    0.0,
                    wf * 0.5,
                    hf * 0.45,
                    155.0,
                );
                glow.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.075);
                glow.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.0);
                cr.rectangle(0.0, 0.0, wf, hf);
                let _ = cr.set_source(&glow);
                let _ = cr.fill();

                let cx = wf / 2.0;
                let cy = hf / 2.0 - 20.0;
                let r = 34.0_f64.min(hf * 0.12).max(20.0);

                cr.set_antialias(cairo::Antialias::Default);
                skin::draw_glass_surface(
                    cr,
                    cx - r,
                    cy - r,
                    r * 2.0,
                    r * 2.0,
                    r,
                    Color::rgba(255, 255, 255, 22),
                    0.34,
                );

                // Pure white play triangle
                cr.new_path();
                cr.move_to(cx - r * 0.24, cy - r * 0.36);
                cr.line_to(cx + r * 0.4, cy);
                cr.line_to(cx - r * 0.24, cy + r * 0.36);
                cr.close_path();
                skin::WHITE.apply(cr);
                let _ = cr.fill();

                // Subtle white top arc
                cr.new_path();
                cr.arc(cx, cy, r - 1.0, -PI * 0.65, -PI * 0.15);
                Color::rgba(255, 255, 255, 175).apply(cr);
                cr.set_line_width(1.4);
                let _ = cr.stroke();

                let title_font = skin::modern_hud_font(24, pango::Weight::Medium);
                let name_lo = skin::make_layout(cr, APP_NAME, &title_font);
                skin::draw_text_center(
                    cr,
                    &name_lo,
                    0.0,
                    cy + r + 14.0,
                    wf,
                    30.0,
                    Color::rgba(255, 255, 255, 238),
                );

                let audio = d.audio_title.borrow();
                let hint = if !audio.is_empty() {
                    audio.as_str()
                } else {
                    "Drop media here or press F3 to open"
                };
                if w > 80 {
                    let h_font = skin::modern_ui_font(12, pango::Weight::Normal);
                    let h_lo = skin::make_layout(cr, hint, &h_font);
                    h_lo.set_width((w - 40).max(1) * pango::SCALE);
                    h_lo.set_ellipsize(pango::EllipsizeMode::Middle);
                    h_lo.set_single_paragraph_mode(true);
                    h_lo.set_alignment(pango::Alignment::Center);
                    Color::rgba(255, 255, 255, 138).apply(cr);
                    cr.move_to(20.0, cy + r + 46.0);
                    pangocairo::functions::show_layout(cr, &h_lo);
                }
                return;
            }

            skin::fill_rect(cr, 0.0, 0.0, wf, hf, skin::VIDEO_BG);
            let scale = (wf / 400.0).min(hf / 150.0).clamp(0.35, 1.0);
            skin::draw_logo(cr, wf / 2.0, hf / 2.0, scale, APP_NAME);
            let title = d.audio_title.borrow();
            if !title.is_empty() && w > 24 {
                let font = skin::ui_font(13, false);
                let layout = skin::make_layout(cr, &title, &font);
                layout.set_width((w - 20).max(1) * pango::SCALE);
                layout.set_ellipsize(pango::EllipsizeMode::Middle);
                layout.set_single_paragraph_mode(true);
                layout.set_alignment(pango::Alignment::Center);
                skin::TEXT_DIM.apply(cr);
                cr.move_to(10.0, hf / 2.0 + 44.0 * scale);
                pangocairo::functions::show_layout(cr, &layout);
            }
        });

        this
    }

    pub fn set_ui_style(&self, style: UiStyle) {
        if self.ui_style.replace(style) != style {
            self.widget.queue_draw();
        }
    }

    pub fn set_audio_title(&self, title: &str) {
        if *self.audio_title.borrow() != title {
            *self.audio_title.borrow_mut() = title.to_string();
            self.widget.queue_draw();
        }
    }
}
