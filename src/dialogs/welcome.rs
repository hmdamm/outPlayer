//! First-launch UI/UX style chooser dialog: Classic PotPlayer Style vs Modern iOS/macOS Style
//! (Infuse-inspired glassmorphism).

use std::cell::Cell;
use std::f64::consts::PI;
use std::rc::Rc;

use cairo::Context;
use gtk4::prelude::*;

use crate::skin::{self, Color, UiStyle};

fn draw_classic_preview(cr: &Context, w: f64, h: f64) {
    cr.set_antialias(cairo::Antialias::Default);
    // Outer frame
    skin::fill_rounded_rect(cr, 0.0, 0.0, w, h, 8.0, Color::hex(0x000000));
    skin::fill_rounded_rect(cr, 2.0, 2.0, w - 4.0, h - 4.0, 6.0, Color::hex(0x1e1e1e));

    let pw = 74.0;
    let cw = w - 4.0 - pw - 1.0;

    // Title bar
    skin::fill_rect(cr, 2.0, 2.0, cw, 16.0, Color::hex(0x1e1e1e));
    skin::fill_rect(cr, 2.0, 18.0, cw, 1.0, Color::hex(0x000000));
    skin::fill_rect(cr, 8.0, 7.0, 28.0, 5.0, Color::rgba(255, 255, 255, 110));
    skin::fill_rect(cr, 44.0, 7.0, 60.0, 5.0, Color::rgba(255, 255, 255, 55));
    for i in 0..3 {
        skin::fill_rect(
            cr,
            cw - 12.0 - f64::from(i) * 11.0,
            7.0,
            6.0,
            5.0,
            Color::rgba(255, 255, 255, 120),
        );
    }

    // Video area (subtle cinema frame)
    let vy = 19.0;
    let vh = h - 19.0 - 34.0;
    let vid = cairo::LinearGradient::new(2.0, vy, 2.0 + cw, vy + vh);
    vid.add_color_stop_rgb(0.0, 0.09, 0.11, 0.15);
    vid.add_color_stop_rgb(0.6, 0.16, 0.14, 0.18);
    vid.add_color_stop_rgb(1.0, 0.06, 0.07, 0.09);
    cr.rectangle(2.0, vy, cw, vh);
    let _ = cr.set_source(&vid);
    let _ = cr.fill();

    // Subtle Persian subtitle bar hint
    let sy = vy + vh - 16.0;
    skin::fill_rounded_rect(
        cr,
        cw * 0.25,
        sy,
        cw * 0.5,
        4.5,
        2.0,
        Color::rgba(255, 255, 255, 210),
    );

    // Seek bar
    let ky = vy + vh;
    skin::fill_rect(cr, 2.0, ky, cw, 1.0, Color::hex(0x000000));
    skin::fill_rect(cr, 2.0, ky + 1.0, cw, 10.0, Color::hex(0x1e1e1e));
    skin::fill_rect(cr, 8.0, ky + 5.0, cw - 42.0, 2.0, Color::hex(0x000000));
    skin::fill_rect(cr, 8.0, ky + 5.0, (cw - 42.0) * 0.45, 2.0, skin::ACCENT);
    cr.new_path();
    cr.arc(8.0 + (cw - 42.0) * 0.45, ky + 6.0, 3.0, 0.0, 2.0 * PI);
    skin::WHITE.apply(cr);
    let _ = cr.fill();
    skin::fill_rect(cr, cw - 28.0, ky + 5.0, 22.0, 2.0, Color::hex(0x555555));

    // Bottom control bar
    let cy = ky + 11.0;
    skin::fill_rect(cr, 2.0, cy, cw, 1.0, Color::hex(0x000000));
    skin::fill_rect(cr, 2.0, cy + 1.0, cw, 20.0, Color::hex(0x1e1e1e));
    for i in 0..5 {
        let bx = 10.0 + f64::from(i) * 16.0;
        let col = if i == 0 {
            skin::WHITE
        } else {
            Color::rgba(255, 255, 255, 130)
        };
        skin::fill_rounded_rect(cr, bx, cy + 7.0, 8.0, 8.0, 1.5, col);
    }
    skin::fill_rounded_rect(
        cr,
        cw - 48.0,
        cy + 8.0,
        16.0,
        6.0,
        1.0,
        Color::hex(0x4a4a4a),
    );
    skin::fill_rounded_rect(cr, cw - 28.0, cy + 8.0, 18.0, 6.0, 1.0, skin::ACCENT);

    // Docked playlist
    let px = 2.0 + cw;
    skin::fill_rect(cr, px, 2.0, 1.0, h - 4.0, Color::hex(0x000000));
    skin::fill_rect(cr, px + 1.0, 2.0, pw, h - 4.0, Color::hex(0x191919));
    skin::fill_rect(cr, px + 1.0, 2.0, pw, 16.0, Color::hex(0x1e1e1e));
    skin::fill_rect(cr, px + 1.0, 16.0, 32.0, 2.0, skin::ACCENT);
    skin::fill_rect(cr, px + 1.0, 18.0, pw, 1.0, Color::hex(0x000000));
    for i in 0..6 {
        let ry = 25.0 + f64::from(i) * 14.0;
        if i == 1 {
            skin::fill_rect(cr, px + 1.0, ry - 3.0, pw, 12.0, Color::hex(0x3a3a3a));
        }
        skin::fill_rect(
            cr,
            px + 7.0,
            ry,
            if i % 2 == 0 { 46.0 } else { 58.0 },
            4.5,
            if i == 1 {
                skin::ACCENT
            } else {
                Color::rgba(255, 255, 255, 95)
            },
        );
    }
}

fn draw_modern_preview(cr: &Context, w: f64, h: f64) {
    cr.set_antialias(cairo::Antialias::Default);
    skin::rounded_rect_path(cr, 0.0, 0.0, w, h, 8.0);
    let _ = cr.save();
    cr.clip();

    // Pure monochrome Black & White cinema backdrop
    let bg = cairo::LinearGradient::new(0.0, 0.0, w, h);
    bg.add_color_stop_rgb(0.0, 0.03, 0.03, 0.03);
    bg.add_color_stop_rgb(0.45, 0.14, 0.14, 0.14);
    bg.add_color_stop_rgb(0.8, 0.24, 0.24, 0.24);
    bg.add_color_stop_rgb(1.0, 0.05, 0.05, 0.05);
    cr.rectangle(0.0, 0.0, w, h);
    let _ = cr.set_source(&bg);
    let _ = cr.fill();

    // Soft white monochrome bokeh orbs visible behind glass panels
    let orb1 = cairo::RadialGradient::new(w * 0.28, h * 0.65, 2.0, w * 0.28, h * 0.65, 86.0);
    orb1.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.42);
    orb1.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.0);
    cr.rectangle(0.0, 0.0, w, h);
    let _ = cr.set_source(&orb1);
    let _ = cr.fill();

    let orb2 = cairo::RadialGradient::new(w * 0.78, h * 0.28, 2.0, w * 0.78, h * 0.28, 72.0);
    orb2.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.30);
    orb2.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.0);
    cr.rectangle(0.0, 0.0, w, h);
    let _ = cr.set_source(&orb2);
    let _ = cr.fill();

    // Floating translucent glass top bar
    skin::draw_glass_surface(
        cr,
        8.0,
        8.0,
        w - 92.0,
        20.0,
        7.0,
        Color::rgba(8, 8, 8, 178),
        0.32,
    );
    for lx in [16.0, 25.0, 34.0] {
        cr.new_path();
        cr.arc(lx, 18.0, 2.8, 0.0, 2.0 * PI);
        Color::rgba(255, 255, 255, 190).apply(cr);
        let _ = cr.fill();
    }
    skin::fill_rounded_rect(
        cr,
        (w - 92.0) * 0.42,
        15.5,
        42.0,
        4.5,
        2.0,
        Color::rgba(255, 255, 255, 220),
    );

    // Floating translucent glass playlist drawer on right
    let px = w - 76.0;
    skin::draw_glass_surface(
        cr,
        px,
        8.0,
        68.0,
        h - 16.0,
        9.0,
        Color::rgba(8, 8, 8, 194),
        0.30,
    );
    skin::fill_rounded_rect(
        cr,
        px + 7.0,
        15.0,
        30.0,
        4.5,
        2.0,
        Color::rgba(255, 255, 255, 225),
    );
    for i in 0..5 {
        let ry = 28.0 + f64::from(i) * 18.0;
        if i == 1 {
            skin::fill_rounded_rect(
                cr,
                px + 5.0,
                ry - 4.0,
                58.0,
                13.0,
                4.0,
                Color::rgba(255, 255, 255, 48),
            );
        }
        skin::fill_rounded_rect(
            cr,
            px + 9.0,
            ry,
            if i % 2 == 0 { 38.0 } else { 46.0 },
            4.5,
            2.0,
            if i == 1 {
                skin::WHITE
            } else {
                Color::rgba(255, 255, 255, 130)
            },
        );
    }

    // Subtle Persian subtitle hint above glass deck
    let deck_avail = w - 88.0;
    skin::fill_rounded_rect(
        cr,
        deck_avail * 0.24,
        h - 62.0,
        deck_avail * 0.52,
        4.5,
        2.0,
        Color::rgba(255, 255, 255, 235),
    );

    // Floating translucent glass bottom control deck
    let dw = deck_avail - 24.0;
    let dx = 16.0;
    let dy = h - 49.0;
    let dh = 40.0;
    skin::draw_glass_surface(cr, dx, dy, dw, dh, 11.0, Color::rgba(8, 8, 8, 178), 0.34);

    // Pure white capsule seek bar inside deck
    let sx = dx + 12.0;
    let sw = dw - 24.0;
    skin::fill_rounded_rect(
        cr,
        sx,
        dy + 9.0,
        sw,
        3.5,
        1.8,
        Color::rgba(255, 255, 255, 72),
    );
    skin::fill_rounded_rect(cr, sx, dy + 9.0, sw * 0.52, 3.5, 1.8, skin::WHITE);
    cr.new_path();
    cr.arc(sx + sw * 0.52, dy + 10.75, 3.4, 0.0, 2.0 * PI);
    skin::WHITE.apply(cr);
    let _ = cr.fill();

    // Circular frosted play/pause button
    let pcx = dx + dw / 2.0;
    let pcy = dy + 26.5;
    cr.new_path();
    cr.arc(pcx, pcy, 9.0, 0.0, 2.0 * PI);
    Color::rgba(255, 255, 255, 58).apply(cr);
    let _ = cr.fill();
    cr.new_path();
    cr.arc(pcx, pcy, 8.7, 0.0, 2.0 * PI);
    Color::rgba(255, 255, 255, 140).apply(cr);
    cr.set_line_width(0.8);
    let _ = cr.stroke();
    cr.new_path();
    cr.move_to(pcx - 2.2, pcy - 3.6);
    cr.line_to(pcx + 3.8, pcy);
    cr.line_to(pcx - 2.2, pcy + 3.6);
    cr.close_path();
    skin::WHITE.apply(cr);
    let _ = cr.fill();

    // Flanking mini pills
    for ox in [-22.0, -38.0, 22.0, 38.0] {
        cr.new_path();
        cr.arc(pcx + ox, pcy, 3.0, 0.0, 2.0 * PI);
        Color::rgba(255, 255, 255, 160).apply(cr);
        let _ = cr.fill();
    }
    skin::fill_rounded_rect(
        cr,
        dx + 12.0,
        pcy - 2.5,
        26.0,
        5.0,
        2.5,
        Color::rgba(255, 255, 255, 115),
    );

    let _ = cr.restore();
    skin::stroke_rounded_rect(
        cr,
        0.5,
        0.5,
        w - 1.0,
        h - 1.0,
        8.0,
        1.0,
        Color::rgba(255, 255, 255, 42),
    );
}

fn make_style_card(
    style: UiStyle,
    title: &str,
    badge: &str,
    desc: &str,
) -> (gtk4::Box, gtk4::DrawingArea) {
    let card = gtk4::Box::new(gtk4::Orientation::Vertical, 9);
    card.add_css_class("style-card");
    card.set_hexpand(true);
    card.set_cursor_from_name(Some("pointer"));

    let preview = gtk4::DrawingArea::new();
    preview.set_content_width(276);
    preview.set_content_height(152);
    preview.set_hexpand(true);
    preview.set_draw_func(move |_, cr, w, h| {
        let wf = f64::from(w);
        let hf = f64::from(h);
        match style {
            UiStyle::Classic => draw_classic_preview(cr, wf, hf),
            UiStyle::Modern => draw_modern_preview(cr, wf, hf),
        }
    });
    card.append(&preview);

    let head = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let title_lbl = gtk4::Label::new(Some(title));
    title_lbl.add_css_class("style-card-title");
    title_lbl.set_xalign(0.0);
    title_lbl.set_hexpand(true);
    let badge_lbl = gtk4::Label::new(Some(badge));
    badge_lbl.add_css_class("style-card-badge");
    head.append(&title_lbl);
    head.append(&badge_lbl);
    card.append(&head);

    let desc_lbl = gtk4::Label::new(Some(desc));
    desc_lbl.add_css_class("style-card-desc");
    desc_lbl.set_xalign(0.0);
    desc_lbl.set_wrap(true);
    card.append(&desc_lbl);

    let radio = gtk4::DrawingArea::new();
    radio.set_content_width(18);
    radio.set_content_height(18);
    radio.set_halign(gtk4::Align::End);
    radio.set_visible(false);

    (card, radio)
}

pub fn show_welcome_dialog<P, C>(
    parent: &gtk4::ApplicationWindow,
    initial: UiStyle,
    on_preview: P,
    on_choose: C,
) where
    P: Fn(UiStyle) + 'static,
    C: Fn(UiStyle) + 'static,
{
    let win = gtk4::Window::builder()
        .transient_for(parent)
        .modal(true)
        .title("Welcome to Outplayer")
        .resizable(false)
        .default_width(668)
        .build();
    win.add_css_class("outplayer-welcome");

    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 16);
    outer.set_margin_top(22);
    outer.set_margin_bottom(18);
    outer.set_margin_start(22);
    outer.set_margin_end(22);

    // Header
    let header = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    header.set_halign(gtk4::Align::Center);
    let icon = gtk4::DrawingArea::new();
    icon.set_content_width(40);
    icon.set_content_height(40);
    icon.set_draw_func(|_, cr, w, h| {
        skin::draw_app_icon(cr, f64::from(w.min(h)));
    });
    let title_col = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    let heading = gtk4::Label::new(Some("Choose Your Interface"));
    heading.add_css_class("welcome-title");
    heading.set_xalign(0.0);
    let sub = gtk4::Label::new(Some(
        "Pick the experience you prefer. You can switch anytime in Preferences → General.",
    ));
    sub.add_css_class("welcome-subtitle");
    sub.set_xalign(0.0);
    title_col.append(&heading);
    title_col.append(&sub);
    header.append(&icon);
    header.append(&title_col);
    outer.append(&header);

    // Cards row
    let cards = gtk4::Box::new(gtk4::Orientation::Horizontal, 14);
    cards.set_homogeneous(true);

    let (classic_card, _) = make_style_card(
        UiStyle::Classic,
        "Classic PotPlayer Style",
        "Compact",
        "Traditional sharp dark chrome, compact minimal menus, and classic yellow seek bar.",
    );
    let (modern_card, _) = make_style_card(
        UiStyle::Modern,
        "Modern iOS/macOS Style",
        "Glassmorphism",
        "Infuse-inspired translucent glass controls floating seamlessly over your video.",
    );

    cards.append(&classic_card);
    cards.append(&modern_card);
    outer.append(&cards);

    // Footer button
    let footer = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    let tip = gtk4::Label::new(Some("Default subtitle font: IRANSansX Medium, size 44"));
    tip.add_css_class("welcome-subtitle");
    tip.set_xalign(0.0);
    tip.set_hexpand(true);
    let continue_btn = gtk4::Button::with_label("Continue");
    continue_btn.add_css_class("primary-btn");
    continue_btn.set_size_request(118, 32);
    footer.append(&tip);
    footer.append(&continue_btn);
    outer.append(&footer);

    win.set_child(Some(&outer));

    let selected = Rc::new(Cell::new(initial));
    let committed = Rc::new(Cell::new(false));
    let on_preview = Rc::new(on_preview);
    let on_choose = Rc::new(on_choose);

    let update_cards = {
        let cc = classic_card.clone();
        let mc = modern_card.clone();
        move |st: UiStyle| {
            cc.remove_css_class("selected-classic");
            mc.remove_css_class("selected-modern");
            match st {
                UiStyle::Classic => cc.add_css_class("selected-classic"),
                UiStyle::Modern => mc.add_css_class("selected-modern"),
            }
        }
    };
    update_cards(initial);

    let attach_click = |card: &gtk4::Box, st: UiStyle| {
        let click = gtk4::GestureClick::new();
        click.set_button(1);
        let sel = Rc::clone(&selected);
        let prev = Rc::clone(&on_preview);
        let choose = Rc::clone(&on_choose);
        let comm = Rc::clone(&committed);
        let upd = update_cards.clone();
        let win_c = win.clone();
        click.connect_pressed(move |_, n_press, _, _| {
            sel.set(st);
            upd(st);
            prev(st);
            if n_press >= 2 && !comm.replace(true) {
                choose(st);
                win_c.close();
            }
        });
        card.add_controller(click);
    };
    attach_click(&classic_card, UiStyle::Classic);
    attach_click(&modern_card, UiStyle::Modern);

    {
        let sel = Rc::clone(&selected);
        let choose = Rc::clone(&on_choose);
        let comm = Rc::clone(&committed);
        let win_ok = win.clone();
        continue_btn.connect_clicked(move |_| {
            if !comm.replace(true) {
                choose(sel.get());
            }
            win_ok.close();
        });
    }

    let kc = gtk4::EventControllerKey::new();
    {
        let sel = Rc::clone(&selected);
        let choose = Rc::clone(&on_choose);
        let comm = Rc::clone(&committed);
        let prev = Rc::clone(&on_preview);
        let upd = update_cards.clone();
        let win_k = win.clone();
        kc.connect_key_pressed(move |_, key, _, _| match key {
            gdk4::Key::Left => {
                sel.set(UiStyle::Classic);
                upd(UiStyle::Classic);
                prev(UiStyle::Classic);
                glib::Propagation::Stop
            }
            gdk4::Key::Right => {
                sel.set(UiStyle::Modern);
                upd(UiStyle::Modern);
                prev(UiStyle::Modern);
                glib::Propagation::Stop
            }
            gdk4::Key::Return | gdk4::Key::KP_Enter | gdk4::Key::Escape => {
                if !comm.replace(true) {
                    choose(sel.get());
                }
                win_k.close();
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        });
    }
    win.add_controller(kc);

    {
        let sel = Rc::clone(&selected);
        let choose = Rc::clone(&on_choose);
        let comm = Rc::clone(&committed);
        win.connect_close_request(move |_| {
            if !comm.replace(true) {
                choose(sel.get());
            }
            glib::Propagation::Proceed
        });
    }

    win.present();
}
