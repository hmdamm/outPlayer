//! Infuse-for-Mac inspired translucent glassmorphism floating HUD widgets:
//! - `ModernVignette`: subtle edge scrims keeping glass controls legible over bright video
//! - `ModernTopBar`: floating frosted capsule with macOS traffic lights, pin pill, title & actions
//! - `ModernBottomDeck`: centered frosted glass control dock with capsule seek bar, circular
//!   play/pause, skip ±10s, volume slider, codec glass pills, and quick track/settings buttons

use std::cell::{Cell, RefCell};
use std::f64::consts::PI;
use std::rc::Rc;

use cairo::Context;
use gtk4::prelude::*;

use crate::skin::{self, Color};
use crate::util::fmt_time;

const TOP_BAR_H: f64 = 38.0;
const TOP_BAR_R: f64 = 14.0;
const DECK_R: f64 = 22.0;

// -- Subtle top/bottom vignette behind floating glass bars --------------------------------------

pub struct ModernVignette {
    pub widget: gtk4::DrawingArea,
}

impl ModernVignette {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        widget.set_can_target(false);
        widget.set_can_focus(false);
        widget.set_focusable(false);
        widget.set_visible(false);
        widget.set_draw_func(|_, cr, w, h| {
            let wf = f64::from(w);
            let hf = f64::from(h);
            let top_h = 92.0_f64.min(hf * 0.3);
            let top_grad = cairo::LinearGradient::new(0.0, 0.0, 0.0, top_h);
            top_grad.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 0.42);
            top_grad.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.0);
            cr.rectangle(0.0, 0.0, wf, top_h);
            let _ = cr.set_source(&top_grad);
            let _ = cr.fill();

            let bot_h = 160.0_f64.min(hf * 0.42);
            let bot_grad = cairo::LinearGradient::new(0.0, hf - bot_h, 0.0, hf);
            bot_grad.add_color_stop_rgba(0.0, 0.0, 0.0, 0.0, 0.0);
            bot_grad.add_color_stop_rgba(1.0, 0.0, 0.0, 0.0, 0.56);
            cr.rectangle(0.0, hf - bot_h, wf, bot_h);
            let _ = cr.set_source(&bot_grad);
            let _ = cr.fill();
        });
        Rc::new(Self { widget })
    }
}

// -- Clean thin SF-Symbols-style vector glyphs for Modern HUD -----------------------------------

fn draw_modern_glyph(cr: &Context, kind: &str, cx: f64, cy: f64, color: Color) {
    let _ = cr.save();
    cr.set_antialias(cairo::Antialias::Default);
    color.apply(cr);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);

    match kind {
        "play" => {
            cr.new_path();
            cr.move_to(cx - 4.5, cy - 6.8);
            cr.line_to(cx + 6.8, cy);
            cr.line_to(cx - 4.5, cy + 6.8);
            cr.close_path();
            let _ = cr.fill();
        }
        "pause" => {
            skin::fill_rounded_rect(cr, cx - 5.2, cy - 6.2, 3.6, 12.4, 1.3, color);
            skin::fill_rounded_rect(cr, cx + 1.6, cy - 6.2, 3.6, 12.4, 1.3, color);
        }
        "prev" => {
            skin::fill_rounded_rect(cr, cx - 6.0, cy - 4.8, 1.8, 9.6, 0.9, color);
            cr.new_path();
            cr.move_to(cx + 4.8, cy - 4.6);
            cr.line_to(cx - 2.6, cy);
            cr.line_to(cx + 4.8, cy + 4.6);
            cr.close_path();
            let _ = cr.fill();
        }
        "next" => {
            cr.new_path();
            cr.move_to(cx - 4.8, cy - 4.6);
            cr.line_to(cx + 2.6, cy);
            cr.line_to(cx - 4.8, cy + 4.6);
            cr.close_path();
            let _ = cr.fill();
            skin::fill_rounded_rect(cr, cx + 4.2, cy - 4.8, 1.8, 9.6, 0.9, color);
        }
        "back10" | "fwd10" => {
            let dir = if kind == "fwd10" { 1.0 } else { -1.0 };
            let _ = cr.save();
            cr.translate(cx, cy);
            cr.scale(dir, 1.0);
            cr.set_line_width(1.4);
            cr.new_path();
            cr.arc(0.0, 1.0, 6.8, -PI * 0.45, PI * 1.15);
            let _ = cr.stroke();
            // Symmetric SF-Symbols arrowhead at top of ring
            cr.new_path();
            cr.move_to(-1.2, -7.8);
            cr.line_to(1.8, -5.8);
            cr.line_to(-1.2, -3.7);
            let _ = cr.stroke();
            let _ = cr.restore();
            // "10" label centered cleanly inside ring
            let font = skin::modern_hud_font(7, pango::Weight::Bold);
            let lo = skin::make_layout(cr, "10", &font);
            skin::draw_text_center(cr, &lo, cx - 7.0, cy - 3.6, 14.0, 9.6, color);
        }
        "vol_high" | "vol_low" | "vol_mute" => {
            cr.new_path();
            cr.move_to(cx - 6.2, cy - 2.2);
            cr.line_to(cx - 3.2, cy - 2.2);
            cr.line_to(cx - 0.2, cy - 5.0);
            cr.line_to(cx - 0.2, cy + 5.0);
            cr.line_to(cx - 3.2, cy + 2.2);
            cr.line_to(cx - 6.2, cy + 2.2);
            cr.close_path();
            let _ = cr.fill();
            cr.set_line_width(1.4);
            if kind == "vol_mute" {
                cr.new_path();
                cr.move_to(cx + 2.4, cy - 2.5);
                cr.line_to(cx + 6.8, cy + 2.5);
                cr.move_to(cx + 6.8, cy - 2.5);
                cr.line_to(cx + 2.4, cy + 2.5);
                let _ = cr.stroke();
            } else {
                cr.new_path();
                cr.arc(cx + 0.6, cy, 3.0, -0.8, 0.8);
                let _ = cr.stroke();
                if kind == "vol_high" {
                    cr.new_path();
                    cr.arc(cx + 0.6, cy, 5.6, -0.78, 0.78);
                    let _ = cr.stroke();
                }
            }
        }
        "open" => {
            cr.new_path();
            cr.move_to(cx, cy - 4.8);
            cr.line_to(cx + 5.0, cy + 0.6);
            cr.line_to(cx - 5.0, cy + 0.6);
            cr.close_path();
            let _ = cr.fill();
            skin::fill_rounded_rect(cr, cx - 5.0, cy + 2.6, 10.0, 2.0, 1.0, color);
        }
        "subtitles" => {
            skin::stroke_rounded_rect(cr, cx - 6.8, cy - 4.8, 13.6, 9.6, 2.4, 1.35, color);
            cr.set_line_width(1.4);
            cr.new_path();
            cr.move_to(cx - 4.0, cy - 1.0);
            cr.line_to(cx + 0.4, cy - 1.0);
            cr.move_to(cx + 2.0, cy - 1.0);
            cr.line_to(cx + 4.0, cy - 1.0);
            cr.move_to(cx - 4.0, cy + 2.0);
            cr.line_to(cx - 1.2, cy + 2.0);
            cr.move_to(cx + 0.4, cy + 2.0);
            cr.line_to(cx + 4.0, cy + 2.0);
            let _ = cr.stroke();
        }
        "audio" => {
            cr.set_line_width(1.4);
            cr.new_path();
            cr.move_to(cx - 5.5, cy - 1.8);
            cr.line_to(cx - 5.5, cy + 1.8);
            cr.move_to(cx - 2.7, cy - 4.6);
            cr.line_to(cx - 2.7, cy + 4.6);
            cr.move_to(cx, cy - 2.8);
            cr.line_to(cx, cy + 2.8);
            cr.move_to(cx + 2.7, cy - 5.2);
            cr.line_to(cx + 2.7, cy + 5.2);
            cr.move_to(cx + 5.5, cy - 2.0);
            cr.line_to(cx + 5.5, cy + 2.0);
            let _ = cr.stroke();
        }
        "sliders" => {
            cr.set_line_width(1.3);
            for (dy, kx) in [(-4.0, 2.2), (0.0, -2.5), (4.0, 1.2)] {
                cr.new_path();
                cr.move_to(cx - 6.0, cy + dy);
                cr.line_to(cx + 6.0, cy + dy);
                let _ = cr.stroke();
                cr.new_path();
                cr.arc(cx + kx, cy + dy, 1.9, 0.0, 2.0 * PI);
                let _ = cr.fill();
            }
        }
        "playlist" => {
            cr.set_line_width(1.4);
            for dy in [-4.0, 0.0, 4.0] {
                cr.new_path();
                cr.move_to(cx - 5.8, cy + dy);
                cr.line_to(cx + 5.8, cy + dy);
                let _ = cr.stroke();
            }
        }
        "dots" => {
            for dx in [-4.8, 0.0, 4.8] {
                cr.new_path();
                cr.arc(cx + dx, cy, 1.45, 0.0, 2.0 * PI);
                let _ = cr.fill();
            }
        }
        "pin" => {
            cr.set_line_width(1.3);
            cr.new_path();
            cr.move_to(cx - 2.8, cy - 4.8);
            cr.line_to(cx + 2.8, cy - 4.8);
            cr.line_to(cx + 2.0, cy - 0.5);
            cr.line_to(cx + 4.2, cy + 1.2);
            cr.line_to(cx - 4.2, cy + 1.2);
            cr.line_to(cx - 2.0, cy - 0.5);
            cr.close_path();
            let _ = cr.fill();
            cr.new_path();
            cr.move_to(cx, cy + 1.2);
            cr.line_to(cx, cy + 5.6);
            let _ = cr.stroke();
        }
        "fullscreen" | "fullscreen_exit" => {
            cr.set_line_width(1.45);
            if kind == "fullscreen" {
                cr.new_path();
                cr.move_to(cx - 5.2, cy - 1.6);
                cr.line_to(cx - 5.2, cy - 5.0);
                cr.line_to(cx - 1.8, cy - 5.0);
                cr.move_to(cx + 5.2, cy + 1.6);
                cr.line_to(cx + 5.2, cy + 5.0);
                cr.line_to(cx + 1.8, cy + 5.0);
                let _ = cr.stroke();
            } else {
                cr.new_path();
                cr.move_to(cx - 1.8, cy - 5.0);
                cr.line_to(cx - 1.8, cy - 1.6);
                cr.line_to(cx - 5.2, cy - 1.6);
                cr.move_to(cx + 1.8, cy + 5.0);
                cr.line_to(cx + 1.8, cy + 1.6);
                cr.line_to(cx + 5.2, cy + 1.6);
                let _ = cr.stroke();
            }
        }
        _ => {}
    }

    let _ = cr.restore();
}

// -- Floating Top Glass Bar ---------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum TopHit {
    None,
    Close,
    Minimize,
    Maximize,
    Pin,
    Menu,
    Fullscreen,
    Playlist,
}

type DragStartCb = Box<dyn Fn(f64, f64, u32)>;
type HoverCb = Box<dyn Fn(Option<f64>, i32)>;

#[derive(Default)]
struct TopCallbacks {
    close: Option<Box<dyn Fn()>>,
    minimize: Option<Box<dyn Fn()>>,
    maximize: Option<Box<dyn Fn()>>,
    pin: Option<Box<dyn Fn()>>,
    menu: Option<Box<dyn Fn(i32, i32)>>,
    fullscreen: Option<Box<dyn Fn()>>,
    playlist: Option<Box<dyn Fn()>>,
    double_click: Option<Box<dyn Fn()>>,
    drag_started: Option<DragStartCb>,
    context: Option<Box<dyn Fn(f64, f64)>>,
}

pub struct ModernTopBar {
    pub widget: gtk4::DrawingArea,
    title: RefCell<String>,
    pinned: Cell<bool>,
    fullscreen: Cell<bool>,
    maximized: Cell<bool>,
    playlist_active: Cell<bool>,
    hover: Cell<TopHit>,
    traffic_hover: Cell<bool>,
    pointer_inside: Cell<bool>,
    press_pos: Cell<Option<(f64, f64)>>,
    callbacks: RefCell<TopCallbacks>,
}

impl ModernTopBar {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        widget.set_content_height(TOP_BAR_H as i32);
        widget.set_can_focus(false);
        widget.set_focusable(false);
        widget.set_visible(false);

        let this = Rc::new(Self {
            widget,
            title: RefCell::new("Outplayer".to_string()),
            pinned: Cell::new(false),
            fullscreen: Cell::new(false),
            maximized: Cell::new(false),
            playlist_active: Cell::new(false),
            hover: Cell::new(TopHit::None),
            traffic_hover: Cell::new(false),
            pointer_inside: Cell::new(false),
            press_pos: Cell::new(None),
            callbacks: RefCell::new(TopCallbacks::default()),
        });

        let d = Rc::clone(&this);
        this.widget.set_draw_func(move |_, cr, w, h| {
            d.draw(cr, f64::from(w), f64::from(h));
        });

        let motion = gtk4::EventControllerMotion::new();
        let mm = Rc::clone(&this);
        motion.connect_motion(move |_, x, y| {
            mm.pointer_inside.set(true);
            let w = f64::from(mm.widget.width());
            let hit = mm.hit_test(x, y, w);
            let th = (10.0..76.0).contains(&x) && (8.0..30.0).contains(&y);
            if hit != mm.hover.get() || th != mm.traffic_hover.get() {
                mm.hover.set(hit);
                mm.traffic_hover.set(th);
                let tip = match hit {
                    TopHit::Close => Some("Close"),
                    TopHit::Minimize => Some("Minimize"),
                    TopHit::Maximize => Some("Maximize / Restore"),
                    TopHit::Pin => Some("Always on Top"),
                    TopHit::Menu => Some("Menu"),
                    TopHit::Fullscreen => Some("Full Screen (Enter)"),
                    TopHit::Playlist => Some("Playlist (F6)"),
                    TopHit::None => None,
                };
                mm.widget.set_tooltip_text(tip);
                mm.widget.queue_draw();
            }
        });
        let ml = Rc::clone(&this);
        motion.connect_leave(move |_| {
            ml.pointer_inside.set(false);
            ml.hover.set(TopHit::None);
            ml.traffic_hover.set(false);
            ml.press_pos.set(None);
            ml.widget.queue_draw();
        });
        this.widget.add_controller(motion);

        let click = gtk4::GestureClick::new();
        click.set_button(0);
        let cp = Rc::clone(&this);
        click.connect_pressed(move |g, n_press, x, y| {
            let btn = g.current_button();
            let w = f64::from(cp.widget.width());
            let hit = cp.hit_test(x, y, w);
            if btn == 3 {
                if let Some(cb) = cp.callbacks.borrow().context.as_ref() {
                    cb(x, y);
                }
                return;
            }
            if btn != 1 {
                return;
            }
            if hit != TopHit::None {
                cp.press_pos.set(None);
                match hit {
                    TopHit::Close => {
                        if let Some(cb) = cp.callbacks.borrow().close.as_ref() {
                            cb();
                        }
                    }
                    TopHit::Minimize => {
                        if let Some(cb) = cp.callbacks.borrow().minimize.as_ref() {
                            cb();
                        }
                    }
                    TopHit::Maximize => {
                        if let Some(cb) = cp.callbacks.borrow().maximize.as_ref() {
                            cb();
                        }
                    }
                    TopHit::Pin => {
                        if let Some(cb) = cp.callbacks.borrow().pin.as_ref() {
                            cb();
                        }
                    }
                    TopHit::Menu => {
                        let ax = (w - 84.0).max(16.0) as i32;
                        if let Some(cb) = cp.callbacks.borrow().menu.as_ref() {
                            cb(ax, TOP_BAR_H as i32 + 4);
                        }
                    }
                    TopHit::Fullscreen => {
                        if let Some(cb) = cp.callbacks.borrow().fullscreen.as_ref() {
                            cb();
                        }
                    }
                    TopHit::Playlist => {
                        if let Some(cb) = cp.callbacks.borrow().playlist.as_ref() {
                            cb();
                        }
                    }
                    TopHit::None => {}
                }
                return;
            }
            if n_press == 2 {
                cp.press_pos.set(None);
                if let Some(cb) = cp.callbacks.borrow().double_click.as_ref() {
                    cb();
                }
            } else {
                cp.press_pos.set(Some((x, y)));
            }
        });
        let cr_rel = Rc::clone(&this);
        click.connect_released(move |_, _, _, _| {
            cr_rel.press_pos.set(None);
        });
        this.widget.add_controller(click);

        let drag = gtk4::GestureDrag::new();
        drag.set_button(1);
        let du = Rc::clone(&this);
        drag.connect_drag_update(move |g, ox, oy| {
            let Some((sx, sy)) = du.press_pos.get() else {
                return;
            };
            if ox.hypot(oy) > 4.0 {
                du.press_pos.set(None);
                let ts = g.current_event_time();
                if let Some(cb) = du.callbacks.borrow().drag_started.as_ref() {
                    cb(sx, sy, ts);
                }
            }
        });
        let de = Rc::clone(&this);
        drag.connect_drag_end(move |_, _, _| de.press_pos.set(None));
        this.widget.add_controller(drag);

        this
    }

    fn hit_test(&self, x: f64, y: f64, w: f64) -> TopHit {
        if !(0.0..TOP_BAR_H).contains(&y) {
            return TopHit::None;
        }
        let cy = TOP_BAR_H / 2.0;
        if (x - 20.0).hypot(y - cy) <= 8.5 {
            return TopHit::Close;
        }
        if (x - 40.0).hypot(y - cy) <= 8.5 {
            return TopHit::Minimize;
        }
        if (x - 60.0).hypot(y - cy) <= 8.5 {
            return TopHit::Maximize;
        }
        if (82.0..108.0).contains(&x) && (6.0..TOP_BAR_H - 6.0).contains(&y) {
            return TopHit::Pin;
        }
        if (w - 36.0..w - 8.0).contains(&x) && (5.0..TOP_BAR_H - 5.0).contains(&y) {
            return TopHit::Playlist;
        }
        if (w - 68.0..w - 40.0).contains(&x) && (5.0..TOP_BAR_H - 5.0).contains(&y) {
            return TopHit::Fullscreen;
        }
        if (w - 100.0..w - 72.0).contains(&x) && (5.0..TOP_BAR_H - 5.0).contains(&y) {
            return TopHit::Menu;
        }
        TopHit::None
    }

    fn draw(&self, cr: &Context, w: f64, h: f64) {
        if w < 60.0 || h < 16.0 {
            return;
        }
        skin::draw_glass_surface(
            cr,
            0.0,
            0.0,
            w,
            h,
            TOP_BAR_R,
            skin::MODERN_GLASS_TOP_BG,
            0.19,
        );
        let cy = h / 2.0;
        let show_glyphs = self.traffic_hover.get();

        // Monochrome Black & White window control circles
        let controls = [
            (20.0, TopHit::Close, "close"),
            (40.0, TopHit::Minimize, "min"),
            (60.0, TopHit::Maximize, "max"),
        ];
        cr.set_antialias(cairo::Antialias::Default);
        let cur_hover = self.hover.get();
        for (lx, hit, kind) in controls {
            let hovered = cur_hover == hit;
            cr.new_path();
            cr.arc(lx, cy, 6.5, 0.0, 2.0 * PI);
            if hovered {
                skin::MODERN_CTRL_HOVER.apply(cr);
            } else {
                skin::MODERN_CTRL_BG.apply(cr);
            }
            let _ = cr.fill();
            cr.new_path();
            cr.arc(lx, cy, 6.2, 0.0, 2.0 * PI);
            Color::rgba(255, 255, 255, if hovered { 255 } else { 88 }).apply(cr);
            cr.set_line_width(0.8);
            let _ = cr.stroke();
            if show_glyphs || hovered {
                if hovered {
                    skin::BLACK.apply(cr);
                } else {
                    Color::rgba(255, 255, 255, 200).apply(cr);
                }
                cr.set_line_width(1.2);
                cr.set_line_cap(cairo::LineCap::Round);
                cr.new_path();
                match kind {
                    "close" => {
                        cr.move_to(lx - 2.3, cy - 2.3);
                        cr.line_to(lx + 2.3, cy + 2.3);
                        cr.move_to(lx + 2.3, cy - 2.3);
                        cr.line_to(lx - 2.3, cy + 2.3);
                    }
                    "min" => {
                        cr.move_to(lx - 2.6, cy);
                        cr.line_to(lx + 2.6, cy);
                    }
                    _ => {
                        cr.move_to(lx - 2.4, cy);
                        cr.line_to(lx + 2.4, cy);
                        if !self.maximized.get() {
                            cr.move_to(lx, cy - 2.4);
                            cr.line_to(lx, cy + 2.4);
                        }
                    }
                }
                let _ = cr.stroke();
            }
        }

        // Subtle divider
        skin::fill_rect(
            cr,
            74.0,
            11.0,
            1.0,
            h - 22.0,
            Color::rgba(255, 255, 255, 38),
        );

        // Pin pill (strict monochrome: inverted white pill when active)
        let pin_active = self.pinned.get();
        let pin_hover = self.hover.get() == TopHit::Pin;
        if pin_active || pin_hover {
            skin::fill_rounded_rect(
                cr,
                82.0,
                6.0,
                26.0,
                h - 12.0,
                8.0,
                if pin_active {
                    skin::WHITE
                } else {
                    skin::MODERN_PILL_HOVER
                },
            );
        }
        draw_modern_glyph(
            cr,
            "pin",
            95.0,
            cy,
            if pin_active {
                skin::BLACK
            } else if pin_hover {
                skin::WHITE
            } else {
                skin::MODERN_TEXT_DIM
            },
        );

        // Right action pills
        let right_btns = [
            (w - 100.0, TopHit::Menu, "dots", false),
            (
                w - 68.0,
                TopHit::Fullscreen,
                if self.fullscreen.get() {
                    "fullscreen_exit"
                } else {
                    "fullscreen"
                },
                self.fullscreen.get(),
            ),
            (
                w - 36.0,
                TopHit::Playlist,
                "playlist",
                self.playlist_active.get(),
            ),
        ];
        for (bx, hit, glyph, active) in right_btns {
            let hovered = self.hover.get() == hit;
            if active || hovered {
                skin::fill_rounded_rect(
                    cr,
                    bx,
                    5.0,
                    28.0,
                    h - 10.0,
                    8.0,
                    if active {
                        skin::WHITE
                    } else {
                        skin::MODERN_PILL_HOVER
                    },
                );
            }
            draw_modern_glyph(
                cr,
                glyph,
                bx + 14.0,
                cy,
                if active {
                    skin::BLACK
                } else if hovered {
                    skin::WHITE
                } else {
                    skin::MODERN_TEXT
                },
            );
        }

        // Centered media title (formal HUD display font)
        let title_left = 116.0;
        let title_right = (w - 110.0).max(title_left + 10.0);
        let avail = title_right - title_left;
        if avail > 20.0 {
            let font = skin::modern_hud_font(13, pango::Weight::Medium);
            let title = self.title.borrow();
            let lo = skin::make_layout(cr, &format!("\u{200E}{title}"), &font);
            lo.set_auto_dir(false);
            lo.set_width((avail * f64::from(pango::SCALE)) as i32);
            lo.set_ellipsize(pango::EllipsizeMode::Middle);
            lo.set_single_paragraph_mode(true);
            lo.set_alignment(pango::Alignment::Center);
            let (_, lh) = lo.pixel_size();
            let ty = (h - f64::from(lh)) / 2.0;
            Color::rgba(0, 0, 0, 110).apply(cr);
            cr.move_to(title_left, ty + 1.0);
            pangocairo::functions::show_layout(cr, &lo);
            skin::MODERN_TEXT.apply(cr);
            cr.move_to(title_left, ty);
            pangocairo::functions::show_layout(cr, &lo);
        }
    }

    pub fn is_interacting(&self) -> bool {
        self.pointer_inside.get()
    }

    pub fn set_title(&self, title: &str) {
        if *self.title.borrow() != title {
            *self.title.borrow_mut() = title.to_string();
            self.widget.queue_draw();
        }
    }

    pub fn set_pinned(&self, pinned: bool) {
        if self.pinned.replace(pinned) != pinned {
            self.widget.queue_draw();
        }
    }

    pub fn set_fullscreen(&self, fs: bool) {
        if self.fullscreen.replace(fs) != fs {
            self.widget.queue_draw();
        }
    }

    pub fn set_maximized(&self, max: bool) {
        if self.maximized.replace(max) != max {
            self.widget.queue_draw();
        }
    }

    pub fn set_playlist_active(&self, active: bool) {
        if self.playlist_active.replace(active) != active {
            self.widget.queue_draw();
        }
    }

    pub fn on_close<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().close = Some(Box::new(f));
    }
    pub fn on_minimize<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().minimize = Some(Box::new(f));
    }
    pub fn on_maximize<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().maximize = Some(Box::new(f));
    }
    pub fn on_pin<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().pin = Some(Box::new(f));
    }
    pub fn on_menu<F: Fn(i32, i32) + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().menu = Some(Box::new(f));
    }
    pub fn on_fullscreen<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().fullscreen = Some(Box::new(f));
    }
    pub fn on_playlist<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().playlist = Some(Box::new(f));
    }
    pub fn on_double_click<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().double_click = Some(Box::new(f));
    }
    pub fn on_drag_started<F: Fn(f64, f64, u32) + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().drag_started = Some(Box::new(f));
    }
    pub fn on_context<F: Fn(f64, f64) + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().context = Some(Box::new(f));
    }
}

// -- Floating Bottom Glass Control Deck ---------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum DeckHit {
    None,
    Seek,
    TimeToggle,
    Mute,
    Volume,
    Prev,
    Back10,
    Play,
    Fwd10,
    Next,
    Open,
    Subtitles,
    Audio,
    Settings,
    Playlist,
}

#[derive(Default)]
struct DeckCallbacks {
    seek: Option<Box<dyn Fn(f64, bool)>>,
    hover: Option<HoverCb>,
    seek_wheel: Option<Box<dyn Fn(i32)>>,
    volume: Option<Box<dyn Fn(i32)>>,
    mute: Option<Box<dyn Fn()>>,
    vol_wheel: Option<Box<dyn Fn(i32)>>,
    time_click: Option<Box<dyn Fn()>>,
    prev: Option<Box<dyn Fn()>>,
    back10: Option<Box<dyn Fn()>>,
    play: Option<Box<dyn Fn()>>,
    fwd10: Option<Box<dyn Fn()>>,
    next: Option<Box<dyn Fn()>>,
    open: Option<Box<dyn Fn()>>,
    open_folder: Option<Box<dyn Fn()>>,
    sub_menu: Option<Box<dyn Fn(i32, i32)>>,
    audio_menu: Option<Box<dyn Fn(i32, i32)>>,
    settings: Option<Box<dyn Fn()>>,
    preferences: Option<Box<dyn Fn()>>,
    playlist: Option<Box<dyn Fn()>>,
}

#[derive(Clone, Copy)]
struct DeckGeom {
    seek_x: f64,
    seek_w: f64,
    seek_cy: f64,
    time_right_x: f64,
    mute_cx: f64,
    vol_x: f64,
    vol_w: f64,
    row_cy: f64,
    show_badges: bool,
    badges_x: f64,
    prev_cx: f64,
    back_cx: f64,
    play_cx: f64,
    fwd_cx: f64,
    next_cx: f64,
    open_cx: f64,
    sub_cx: f64,
    aud_cx: f64,
    gear_cx: f64,
    list_cx: f64,
}

impl DeckGeom {
    fn compute(w: f64, h: f64) -> Self {
        let time_pad = 68.0;
        let seek_x = time_pad + 8.0;
        let seek_w = (w - 2.0 * (time_pad + 8.0)).max(60.0);
        let seek_cy = 25.0;
        let row_cy = (h - 30.0).max(52.0);
        let mute_cx = 28.0;
        let vol_x = 44.0;
        let vol_w = if w >= 560.0 {
            64.0
        } else if w >= 420.0 {
            48.0
        } else {
            0.0
        };
        let show_badges = w >= 560.0;
        let badges_x = vol_x + vol_w + 10.0;

        let mid = w / 2.0;
        let step = if w >= 420.0 { 36.0 } else { 30.0 };
        let play_cx = mid;
        let back_cx = mid - step;
        let prev_cx = mid - step * 1.92;
        let fwd_cx = mid + step;
        let next_cx = mid + step * 1.92;

        let list_cx = w - 26.0;
        let gear_cx = w - 56.0;
        let aud_cx = w - 86.0;
        let sub_cx = w - 116.0;
        let open_cx = w - 146.0;

        Self {
            seek_x,
            seek_w,
            seek_cy,
            time_right_x: w - time_pad + 4.0,
            mute_cx,
            vol_x,
            vol_w,
            row_cy,
            show_badges,
            badges_x,
            prev_cx,
            back_cx,
            play_cx,
            fwd_cx,
            next_cx,
            open_cx,
            sub_cx,
            aud_cx,
            gear_cx,
            list_cx,
        }
    }
}

pub struct ModernBottomDeck {
    pub widget: gtk4::DrawingArea,
    playing: Cell<bool>,
    position: Cell<f64>,
    duration: Cell<f64>,
    cache_time: Cell<f64>,
    chapters: RefCell<Vec<f64>>,
    ab_a: Cell<Option<f64>>,
    ab_b: Cell<Option<f64>>,
    show_remaining: Cell<bool>,
    volume: Cell<i32>,
    muted: Cell<bool>,
    vcodec: RefCell<String>,
    acodec: RefCell<String>,
    hwdec: Cell<bool>,
    speed: Cell<f64>,
    playlist_active: Cell<bool>,
    hover: Cell<DeckHit>,
    dragging_seek: Cell<bool>,
    dragging_vol: Cell<bool>,
    pointer_inside: Cell<bool>,
    last_drawn_sec: Cell<i64>,
    last_drawn_px: Cell<i32>,
    callbacks: RefCell<DeckCallbacks>,
}

impl ModernBottomDeck {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        widget.set_content_height(90);
        widget.set_can_focus(false);
        widget.set_focusable(false);
        widget.set_visible(false);

        let this = Rc::new(Self {
            widget,
            playing: Cell::new(false),
            position: Cell::new(0.0),
            duration: Cell::new(0.0),
            cache_time: Cell::new(0.0),
            chapters: RefCell::new(Vec::new()),
            ab_a: Cell::new(None),
            ab_b: Cell::new(None),
            show_remaining: Cell::new(false),
            volume: Cell::new(100),
            muted: Cell::new(false),
            vcodec: RefCell::new(String::new()),
            acodec: RefCell::new(String::new()),
            hwdec: Cell::new(false),
            speed: Cell::new(1.0),
            playlist_active: Cell::new(false),
            hover: Cell::new(DeckHit::None),
            dragging_seek: Cell::new(false),
            dragging_vol: Cell::new(false),
            pointer_inside: Cell::new(false),
            last_drawn_sec: Cell::new(-1),
            last_drawn_px: Cell::new(-1),
            callbacks: RefCell::new(DeckCallbacks::default()),
        });

        let d = Rc::clone(&this);
        this.widget.set_draw_func(move |_, cr, w, h| {
            d.draw(cr, f64::from(w), f64::from(h));
        });

        let motion = gtk4::EventControllerMotion::new();
        let mm = Rc::clone(&this);
        motion.connect_motion(move |_, x, y| {
            mm.pointer_inside.set(true);
            let w = f64::from(mm.widget.width());
            let h = f64::from(mm.widget.height());
            let geom = DeckGeom::compute(w, h);
            let hit = mm.hit_test(x, y, &geom);
            if mm.dragging_seek.get() {
                mm.emit_seek_at(x, &geom, false);
                return;
            }
            if mm.dragging_vol.get() {
                mm.emit_vol_at(x, &geom);
                return;
            }
            if hit != mm.hover.get() {
                mm.hover.set(hit);
                let tip = match hit {
                    DeckHit::TimeToggle => Some("Toggle Remaining Time"),
                    DeckHit::Mute => Some("Mute / Unmute (M)"),
                    DeckHit::Prev => Some("Previous (PgUp)"),
                    DeckHit::Back10 => Some("Back 10s"),
                    DeckHit::Play => Some("Play / Pause (Space)"),
                    DeckHit::Fwd10 => Some("Forward 10s"),
                    DeckHit::Next => Some("Next (PgDn)"),
                    DeckHit::Open => Some("Open File (F3)"),
                    DeckHit::Subtitles => Some("Subtitles"),
                    DeckHit::Audio => Some("Audio Tracks"),
                    DeckHit::Settings => Some("Control Panel (F7)"),
                    DeckHit::Playlist => Some("Playlist (F6)"),
                    DeckHit::Seek | DeckHit::Volume | DeckHit::None => None,
                };
                mm.widget.set_tooltip_text(tip);
                mm.widget.queue_draw();
            }
            if hit == DeckHit::Seek && mm.duration.get() > 0.0 {
                let frac = ((x - geom.seek_x) / geom.seek_w).clamp(0.0, 1.0);
                let secs = frac * mm.duration.get();
                if let Some(cb) = mm.callbacks.borrow().hover.as_ref() {
                    cb(Some(secs), x as i32);
                }
            } else if let Some(cb) = mm.callbacks.borrow().hover.as_ref() {
                cb(None, 0);
            }
        });
        let ml = Rc::clone(&this);
        motion.connect_leave(move |_| {
            ml.pointer_inside.set(false);
            if !ml.dragging_seek.get() && !ml.dragging_vol.get() {
                ml.hover.set(DeckHit::None);
                ml.widget.queue_draw();
            }
            if let Some(cb) = ml.callbacks.borrow().hover.as_ref() {
                cb(None, 0);
            }
        });
        this.widget.add_controller(motion);

        let click = gtk4::GestureClick::new();
        click.set_button(0);
        let cp = Rc::clone(&this);
        click.connect_pressed(move |g, _, x, y| {
            let btn = g.current_button();
            let w = f64::from(cp.widget.width());
            let h = f64::from(cp.widget.height());
            let geom = DeckGeom::compute(w, h);
            let hit = cp.hit_test(x, y, &geom);
            if btn == 3 {
                match hit {
                    DeckHit::Open => {
                        if let Some(cb) = cp.callbacks.borrow().open_folder.as_ref() {
                            cb();
                        }
                    }
                    DeckHit::Settings => {
                        if let Some(cb) = cp.callbacks.borrow().preferences.as_ref() {
                            cb();
                        }
                    }
                    _ => {}
                }
                return;
            }
            if btn != 1 {
                return;
            }
            match hit {
                DeckHit::Seek => {
                    cp.dragging_seek.set(true);
                    cp.emit_seek_at(x, &geom, false);
                }
                DeckHit::Volume => {
                    cp.dragging_vol.set(true);
                    cp.emit_vol_at(x, &geom);
                }
                DeckHit::TimeToggle => {
                    if let Some(cb) = cp.callbacks.borrow().time_click.as_ref() {
                        cb();
                    }
                }
                DeckHit::Mute => {
                    if let Some(cb) = cp.callbacks.borrow().mute.as_ref() {
                        cb();
                    }
                }
                DeckHit::Prev => {
                    if let Some(cb) = cp.callbacks.borrow().prev.as_ref() {
                        cb();
                    }
                }
                DeckHit::Back10 => {
                    if let Some(cb) = cp.callbacks.borrow().back10.as_ref() {
                        cb();
                    }
                }
                DeckHit::Play => {
                    if let Some(cb) = cp.callbacks.borrow().play.as_ref() {
                        cb();
                    }
                }
                DeckHit::Fwd10 => {
                    if let Some(cb) = cp.callbacks.borrow().fwd10.as_ref() {
                        cb();
                    }
                }
                DeckHit::Next => {
                    if let Some(cb) = cp.callbacks.borrow().next.as_ref() {
                        cb();
                    }
                }
                DeckHit::Open => {
                    if let Some(cb) = cp.callbacks.borrow().open.as_ref() {
                        cb();
                    }
                }
                DeckHit::Subtitles => {
                    if let Some(cb) = cp.callbacks.borrow().sub_menu.as_ref() {
                        cb(geom.sub_cx as i32, (geom.row_cy - 18.0) as i32);
                    }
                }
                DeckHit::Audio => {
                    if let Some(cb) = cp.callbacks.borrow().audio_menu.as_ref() {
                        cb(geom.aud_cx as i32, (geom.row_cy - 18.0) as i32);
                    }
                }
                DeckHit::Settings => {
                    if let Some(cb) = cp.callbacks.borrow().settings.as_ref() {
                        cb();
                    }
                }
                DeckHit::Playlist => {
                    if let Some(cb) = cp.callbacks.borrow().playlist.as_ref() {
                        cb();
                    }
                }
                DeckHit::None => {}
            }
        });
        let cr_rel = Rc::clone(&this);
        click.connect_released(move |_, _, x, _| {
            let w = f64::from(cr_rel.widget.width());
            let h = f64::from(cr_rel.widget.height());
            let geom = DeckGeom::compute(w, h);
            if cr_rel.dragging_seek.replace(false) {
                cr_rel.emit_seek_at(x, &geom, true);
                cr_rel.widget.queue_draw();
            }
            if cr_rel.dragging_vol.replace(false) {
                cr_rel.widget.queue_draw();
            }
        });
        this.widget.add_controller(click);

        let drag = gtk4::GestureDrag::new();
        drag.set_button(1);
        let du = Rc::clone(&this);
        drag.connect_drag_update(move |g, ox, _| {
            let Some((sx, _)) = g.start_point() else {
                return;
            };
            let w = f64::from(du.widget.width());
            let h = f64::from(du.widget.height());
            let geom = DeckGeom::compute(w, h);
            if du.dragging_seek.get() {
                du.emit_seek_at(sx + ox, &geom, false);
            } else if du.dragging_vol.get() {
                du.emit_vol_at(sx + ox, &geom);
            }
        });
        let de = Rc::clone(&this);
        drag.connect_drag_end(move |g, ox, _| {
            let w = f64::from(de.widget.width());
            let h = f64::from(de.widget.height());
            let geom = DeckGeom::compute(w, h);
            if de.dragging_seek.replace(false)
                && let Some((sx, _)) = g.start_point()
            {
                de.emit_seek_at(sx + ox, &geom, true);
            }
            de.dragging_vol.set(false);
            de.widget.queue_draw();
        });
        this.widget.add_controller(drag);

        let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
        let sw = Rc::clone(&this);
        scroll.connect_scroll(move |_, _, dy| {
            let dir = if dy < 0.0 { 1 } else { -1 };
            match sw.hover.get() {
                DeckHit::Mute | DeckHit::Volume => {
                    if let Some(cb) = sw.callbacks.borrow().vol_wheel.as_ref() {
                        cb(dir);
                    }
                    glib::Propagation::Stop
                }
                DeckHit::Seek => {
                    if let Some(cb) = sw.callbacks.borrow().seek_wheel.as_ref() {
                        cb(dir);
                    }
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        this.widget.add_controller(scroll);

        this
    }

    fn emit_seek_at(&self, x: f64, geom: &DeckGeom, exact: bool) {
        let dur = self.duration.get();
        if dur <= 0.0 {
            return;
        }
        let frac = ((x - geom.seek_x) / geom.seek_w).clamp(0.0, 1.0);
        let secs = frac * dur;
        self.position.set(secs);
        self.widget.queue_draw();
        if let Some(cb) = self.callbacks.borrow().seek.as_ref() {
            cb(secs, exact);
        }
    }

    fn emit_vol_at(&self, x: f64, geom: &DeckGeom) {
        if geom.vol_w <= 0.0 {
            return;
        }
        let frac = ((x - geom.vol_x) / geom.vol_w).clamp(0.0, 1.0);
        let vol = (frac * 100.0).round() as i32;
        self.volume.set(vol);
        self.muted.set(false);
        self.widget.queue_draw();
        if let Some(cb) = self.callbacks.borrow().volume.as_ref() {
            cb(vol);
        }
    }

    fn hit_test(&self, x: f64, y: f64, g: &DeckGeom) -> DeckHit {
        if (g.seek_y_lo()..g.seek_y_hi()).contains(&y)
            && x >= g.seek_x - 4.0
            && x <= g.seek_x + g.seek_w + 4.0
        {
            return DeckHit::Seek;
        }
        if (g.seek_y_lo()..g.seek_y_hi()).contains(&y) && x >= g.time_right_x - 2.0 {
            return DeckHit::TimeToggle;
        }
        if (y - g.row_cy).abs() > 21.0 {
            return DeckHit::None;
        }
        if (x - g.play_cx).hypot(y - g.row_cy) <= 20.0 {
            return DeckHit::Play;
        }
        if (x - g.back_cx).abs() <= 16.0 {
            return DeckHit::Back10;
        }
        if (x - g.fwd_cx).abs() <= 16.0 {
            return DeckHit::Fwd10;
        }
        if (x - g.prev_cx).abs() <= 15.0 {
            return DeckHit::Prev;
        }
        if (x - g.next_cx).abs() <= 15.0 {
            return DeckHit::Next;
        }
        if (x - g.mute_cx).abs() <= 14.0 {
            return DeckHit::Mute;
        }
        if g.vol_w > 0.0 && x >= g.vol_x - 3.0 && x <= g.vol_x + g.vol_w + 3.0 {
            return DeckHit::Volume;
        }
        if (x - g.list_cx).abs() <= 14.0 {
            return DeckHit::Playlist;
        }
        if (x - g.gear_cx).abs() <= 14.0 {
            return DeckHit::Settings;
        }
        if g.aud_cx > g.next_cx + 22.0 && (x - g.aud_cx).abs() <= 14.0 {
            return DeckHit::Audio;
        }
        if g.sub_cx > g.next_cx + 22.0 && (x - g.sub_cx).abs() <= 14.0 {
            return DeckHit::Subtitles;
        }
        if g.open_cx > g.next_cx + 22.0 && (x - g.open_cx).abs() <= 14.0 {
            return DeckHit::Open;
        }
        DeckHit::None
    }

    fn draw(&self, cr: &Context, w: f64, h: f64) {
        if w < 180.0 || h < 60.0 {
            return;
        }
        skin::draw_glass_surface(cr, 0.0, 0.0, w, h, DECK_R, skin::MODERN_GLASS_BG, 0.21);
        let g = DeckGeom::compute(w, h);
        let hover = self.hover.get();
        let dur = self.duration.get();
        let pos = self.position.get();

        // -- Top row: elapsed time + capsule seek track + total/remaining time --
        let t_font = skin::modern_hud_font(11, pango::Weight::Medium);
        let cur_txt = fmt_time(pos);
        let cur_lo = skin::make_tabular_layout(cr, &cur_txt, &t_font);
        skin::draw_text_right_vcenter(
            cr,
            &cur_lo,
            14.0,
            g.seek_cy - 10.0,
            50.0,
            20.0,
            skin::MODERN_TEXT,
        );

        let end_txt = if dur > 0.0 && self.show_remaining.get() {
            format!("-{}", fmt_time((dur - pos).max(0.0)))
        } else {
            fmt_time(dur)
        };
        let end_lo = skin::make_tabular_layout(cr, &end_txt, &t_font);
        skin::draw_text_vcenter(
            cr,
            &end_lo,
            g.time_right_x,
            g.seek_cy - 10.0,
            20.0,
            if hover == DeckHit::TimeToggle {
                skin::WHITE
            } else {
                skin::MODERN_TEXT_DIM
            },
        );

        let seek_hot = hover == DeckHit::Seek || self.dragging_seek.get();
        let track_h = if seek_hot { 7.0 } else { 4.5 };
        let ty = g.seek_cy - track_h / 2.0;
        let tr = track_h / 2.0;

        // Trough
        skin::fill_rounded_rect(
            cr,
            g.seek_x,
            ty,
            g.seek_w,
            track_h,
            tr,
            Color::rgba(255, 255, 255, 56),
        );

        if dur > 0.0 {
            // Buffer fill
            let cache_frac = (self.cache_time.get() / dur).clamp(0.0, 1.0);
            if cache_frac > 0.0 {
                skin::fill_rounded_rect(
                    cr,
                    g.seek_x,
                    ty,
                    (g.seek_w * cache_frac).max(track_h),
                    track_h,
                    tr,
                    Color::rgba(255, 255, 255, 92),
                );
            }

            // A-B loop span (monochrome white band)
            if let Some(a) = self.ab_a.get() {
                let ax = g.seek_x + g.seek_w * (a / dur).clamp(0.0, 1.0);
                if let Some(b) = self.ab_b.get() {
                    let bx = g.seek_x + g.seek_w * (b / dur).clamp(0.0, 1.0);
                    let (lo, hi) = (ax.min(bx), ax.max(bx));
                    skin::fill_rounded_rect(
                        cr,
                        lo,
                        ty - 1.0,
                        (hi - lo).max(2.0),
                        track_h + 2.0,
                        tr,
                        Color::rgba(255, 255, 255, 118),
                    );
                }
            }

            // Played progress fill (crisp pure white)
            let frac = (pos / dur).clamp(0.0, 1.0);
            let fill_w = g.seek_w * frac;
            if fill_w > 0.5 {
                skin::fill_rounded_rect(
                    cr,
                    g.seek_x,
                    ty,
                    fill_w.max(track_h),
                    track_h,
                    tr,
                    Color::rgba(255, 255, 255, 245),
                );
            }

            // Chapter ticks
            for &ch_time in self.chapters.borrow().iter() {
                let cf = (ch_time / dur).clamp(0.0, 1.0);
                let cx = g.seek_x + g.seek_w * cf;
                skin::fill_rect(cr, cx, ty, 1.5, track_h, Color::rgba(0, 0, 0, 180));
            }

            // Circular thumb knob with dark halo for crisp contrast on bright scenes
            let kx = g.seek_x + fill_w;
            let kr = if seek_hot { 6.2 } else { 4.4 };
            cr.set_antialias(cairo::Antialias::Default);
            cr.new_path();
            cr.arc(kx, g.seek_cy, kr + 1.5, 0.0, 2.0 * PI);
            Color::rgba(0, 0, 0, 155).apply(cr);
            let _ = cr.fill();
            cr.new_path();
            cr.arc(kx, g.seek_cy, kr, 0.0, 2.0 * PI);
            skin::WHITE.apply(cr);
            let _ = cr.fill();
        }

        // -- Bottom row: volume + codec pills | centered transport | quick actions --
        let cy = g.row_cy;
        let muted = self.muted.get() || self.volume.get() == 0;
        let vol_icon = if muted {
            "vol_mute"
        } else if self.volume.get() < 50 {
            "vol_low"
        } else {
            "vol_high"
        };
        if hover == DeckHit::Mute {
            skin::fill_rounded_rect(
                cr,
                g.mute_cx - 13.0,
                cy - 13.0,
                26.0,
                26.0,
                8.0,
                skin::MODERN_PILL_HOVER,
            );
        }
        draw_modern_glyph(
            cr,
            vol_icon,
            g.mute_cx,
            cy,
            if muted {
                skin::MODERN_TEXT_DIM
            } else {
                skin::MODERN_TEXT
            },
        );

        if g.vol_w > 0.0 {
            let vh = if hover == DeckHit::Volume || self.dragging_vol.get() {
                5.0
            } else {
                3.5
            };
            let vy = cy - vh / 2.0;
            skin::fill_rounded_rect(
                cr,
                g.vol_x,
                vy,
                g.vol_w,
                vh,
                vh / 2.0,
                Color::rgba(255, 255, 255, 58),
            );
            let vfrac = if self.muted.get() {
                0.0
            } else {
                (f64::from(self.volume.get()) / 100.0).clamp(0.0, 1.0)
            };
            if vfrac > 0.0 {
                skin::fill_rounded_rect(
                    cr,
                    g.vol_x,
                    vy,
                    (g.vol_w * vfrac).max(vh),
                    vh,
                    vh / 2.0,
                    skin::WHITE.with_alpha(0.92),
                );
            }
            let kx = g.vol_x + g.vol_w * vfrac;
            cr.new_path();
            cr.arc(
                kx,
                cy,
                if hover == DeckHit::Volume || self.dragging_vol.get() {
                    5.0
                } else {
                    3.5
                },
                0.0,
                2.0 * PI,
            );
            skin::WHITE.apply(cr);
            let _ = cr.fill();
        }

        // Frosted codec / HW / speed pills (clipped safely before prev button)
        if g.show_badges {
            let max_x = g.prev_cx - 22.0;
            let mut bx = g.badges_x;
            let bfont = skin::modern_hud_font(9, pango::Weight::Semibold);
            let mut pills: Vec<(String, bool)> = Vec::new();
            let vc = self.vcodec.borrow().clone();
            if !vc.is_empty() {
                pills.push((vc, false));
            }
            let ac = self.acodec.borrow().clone();
            if !ac.is_empty() {
                pills.push((ac, false));
            }
            if self.hwdec.get() {
                pills.push(("HW".to_string(), true));
            }
            let spd = self.speed.get();
            if (spd - 1.0).abs() > 0.01 {
                pills.push((
                    format!("{spd:.2}x")
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_string()
                        + if (spd * 10.0).fract().abs() < 0.01 && spd.fract().abs() < 0.01 {
                            "x"
                        } else {
                            ""
                        },
                    true,
                ));
            }
            for (txt, accent) in pills {
                let lo = skin::make_layout(cr, &txt, &bfont);
                let pw = skin::text_width(&lo) + 10.0;
                if bx + pw > max_x {
                    break;
                }
                skin::fill_rounded_rect(
                    cr,
                    bx,
                    cy - 8.5,
                    pw,
                    17.0,
                    5.0,
                    if accent {
                        skin::WHITE
                    } else {
                        skin::MODERN_PILL_BG
                    },
                );
                skin::stroke_rounded_rect(
                    cr,
                    bx + 0.5,
                    cy - 8.0,
                    pw - 1.0,
                    16.0,
                    5.0,
                    0.75,
                    if accent {
                        skin::WHITE
                    } else {
                        Color::rgba(255, 255, 255, 68)
                    },
                );
                skin::draw_text_center(
                    cr,
                    &lo,
                    bx,
                    cy - 8.5,
                    pw,
                    17.0,
                    if accent {
                        skin::BLACK
                    } else {
                        skin::MODERN_TEXT
                    },
                );
                bx += pw + 4.0;
            }
        }

        // Center transport buttons
        let transport = [
            (g.prev_cx, DeckHit::Prev, "prev", 14.0),
            (g.back_cx, DeckHit::Back10, "back10", 15.0),
            (g.fwd_cx, DeckHit::Fwd10, "fwd10", 15.0),
            (g.next_cx, DeckHit::Next, "next", 14.0),
        ];
        for (cx, hit, glyph, rad) in transport {
            if hover == hit {
                cr.new_path();
                cr.arc(cx, cy, rad, 0.0, 2.0 * PI);
                skin::MODERN_PILL_HOVER.apply(cr);
                let _ = cr.fill();
            }
            draw_modern_glyph(
                cr,
                glyph,
                cx,
                cy,
                if hover == hit {
                    skin::WHITE
                } else {
                    skin::MODERN_TEXT
                },
            );
        }

        // Hero circular monochrome Play/Pause button (inverts to crisp white + black glyph on hover)
        let play_hot = hover == DeckHit::Play;
        cr.new_path();
        cr.arc(g.play_cx, cy, 19.0, 0.0, 2.0 * PI);
        if play_hot {
            skin::WHITE.apply(cr);
        } else {
            Color::rgba(255, 255, 255, 48).apply(cr);
        }
        let _ = cr.fill();
        cr.new_path();
        cr.arc(g.play_cx, cy, 18.5, 0.0, 2.0 * PI);
        Color::rgba(255, 255, 255, if play_hot { 255 } else { 116 }).apply(cr);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
        draw_modern_glyph(
            cr,
            if self.playing.get() { "pause" } else { "play" },
            g.play_cx + if self.playing.get() { 0.0 } else { 1.0 },
            cy,
            if play_hot { skin::BLACK } else { skin::WHITE },
        );

        // Right quick-action glass buttons
        let actions = [
            (g.open_cx, DeckHit::Open, "open", false),
            (g.sub_cx, DeckHit::Subtitles, "subtitles", false),
            (g.aud_cx, DeckHit::Audio, "audio", false),
            (g.gear_cx, DeckHit::Settings, "sliders", false),
            (
                g.list_cx,
                DeckHit::Playlist,
                "playlist",
                self.playlist_active.get(),
            ),
        ];
        for (ax, hit, glyph, active) in actions {
            if ax <= g.next_cx + 22.0 && !matches!(hit, DeckHit::Playlist | DeckHit::Settings) {
                continue;
            }
            let hovered = hover == hit;
            if active || hovered {
                skin::fill_rounded_rect(
                    cr,
                    ax - 13.0,
                    cy - 13.0,
                    26.0,
                    26.0,
                    8.0,
                    if active {
                        skin::WHITE
                    } else {
                        skin::MODERN_PILL_HOVER
                    },
                );
            }
            draw_modern_glyph(
                cr,
                glyph,
                ax,
                cy,
                if active {
                    skin::BLACK
                } else if hovered {
                    skin::WHITE
                } else {
                    skin::MODERN_TEXT
                },
            );
        }
    }

    pub fn is_interacting(&self) -> bool {
        self.pointer_inside.get() || self.dragging_seek.get() || self.dragging_vol.get()
    }

    pub fn seek_track_y(&self) -> i32 {
        18
    }

    pub fn set_playing(&self, playing: bool) {
        if self.playing.replace(playing) != playing {
            self.widget.queue_draw();
        }
    }

    pub fn set_progress(
        &self,
        pos: f64,
        dur: f64,
        cache: f64,
        chapters: Option<Vec<f64>>,
        ab_a: Option<f64>,
        ab_b: Option<f64>,
    ) {
        if !self.dragging_seek.get() {
            self.position.set(pos);
        }
        self.duration.set(dur);
        self.cache_time.set(cache);
        if let Some(ch) = chapters {
            *self.chapters.borrow_mut() = ch;
        }
        self.ab_a.set(ab_a);
        self.ab_b.set(ab_b);
        self.last_drawn_sec.set(-1);
        self.last_drawn_px.set(-1);
        self.widget.queue_draw();
    }

    pub fn set_position(&self, pos: f64) {
        if self.dragging_seek.get() {
            return;
        }
        self.position.set(pos);
        if !self.widget.is_visible() {
            return;
        }
        let sec = pos.max(0.0) as i64;
        let dur = self.duration.get();
        let seek_w = (f64::from(self.widget.width()) - 152.0).max(60.0);
        let px = if dur > 0.0 {
            ((pos / dur).clamp(0.0, 1.0) * seek_w).round() as i32
        } else {
            -1
        };
        if sec != self.last_drawn_sec.get() || px != self.last_drawn_px.get() {
            self.last_drawn_sec.set(sec);
            self.last_drawn_px.set(px);
            self.widget.queue_draw();
        }
    }

    pub fn set_duration(&self, dur: f64) {
        self.duration.set(dur);
        self.last_drawn_sec.set(-1);
        self.last_drawn_px.set(-1);
        if self.widget.is_visible() {
            self.widget.queue_draw();
        }
    }

    pub fn set_cache(&self, cache: f64) {
        self.cache_time.set(cache);
        self.widget.queue_draw();
    }

    pub fn set_chapters(&self, chapters: Vec<f64>) {
        *self.chapters.borrow_mut() = chapters;
        self.widget.queue_draw();
    }

    pub fn set_ab(&self, a: Option<f64>, b: Option<f64>) {
        self.ab_a.set(a);
        self.ab_b.set(b);
        self.widget.queue_draw();
    }

    pub fn set_show_remaining(&self, rem: bool) {
        if self.show_remaining.replace(rem) != rem {
            self.last_drawn_sec.set(-1);
            self.widget.queue_draw();
        }
    }

    pub fn set_volume(&self, vol: i32, mute: bool) {
        self.volume.set(vol);
        self.muted.set(mute);
        self.widget.queue_draw();
    }

    pub fn set_badges(&self, vcodec: &str, acodec: &str, hwdec: bool, speed: f64) {
        *self.vcodec.borrow_mut() = vcodec.to_string();
        *self.acodec.borrow_mut() = acodec.to_string();
        self.hwdec.set(hwdec);
        self.speed.set(speed);
        self.widget.queue_draw();
    }

    pub fn set_playlist_active(&self, active: bool) {
        if self.playlist_active.replace(active) != active {
            self.widget.queue_draw();
        }
    }

    pub fn on_seek<F: Fn(f64, bool) + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().seek = Some(Box::new(f));
    }
    pub fn on_hover<F: Fn(Option<f64>, i32) + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().hover = Some(Box::new(f));
    }
    pub fn on_seek_wheel<F: Fn(i32) + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().seek_wheel = Some(Box::new(f));
    }
    pub fn on_volume<F: Fn(i32) + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().volume = Some(Box::new(f));
    }
    pub fn on_mute<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().mute = Some(Box::new(f));
    }
    pub fn on_vol_wheel<F: Fn(i32) + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().vol_wheel = Some(Box::new(f));
    }
    pub fn on_time_click<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().time_click = Some(Box::new(f));
    }
    pub fn on_prev<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().prev = Some(Box::new(f));
    }
    pub fn on_back10<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().back10 = Some(Box::new(f));
    }
    pub fn on_play<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().play = Some(Box::new(f));
    }
    pub fn on_fwd10<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().fwd10 = Some(Box::new(f));
    }
    pub fn on_next<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().next = Some(Box::new(f));
    }
    pub fn on_open<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().open = Some(Box::new(f));
    }
    pub fn on_open_folder<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().open_folder = Some(Box::new(f));
    }
    pub fn on_sub_menu<F: Fn(i32, i32) + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().sub_menu = Some(Box::new(f));
    }
    pub fn on_audio_menu<F: Fn(i32, i32) + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().audio_menu = Some(Box::new(f));
    }
    pub fn on_settings<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().settings = Some(Box::new(f));
    }
    pub fn on_preferences<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().preferences = Some(Box::new(f));
    }
    pub fn on_playlist<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().playlist = Some(Box::new(f));
    }
}

impl DeckGeom {
    fn seek_y_lo(&self) -> f64 {
        self.seek_cy - 12.0
    }
    fn seek_y_hi(&self) -> f64 {
        self.seek_cy + 12.0
    }
}
