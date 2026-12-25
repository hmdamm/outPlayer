//! Skin: colors, metrics, Pango font helpers, Cairo vector glyphs, idle logo, and app icon.

use std::f64::consts::PI;

use cairo::Context;
use pango::FontDescription;
use pangocairo::functions as pc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UiStyle {
    #[default]
    Classic,
    Modern,
}

impl UiStyle {
    pub fn from_str_lossy(s: &str) -> Self {
        if s.eq_ignore_ascii_case("modern") {
            Self::Modern
        } else {
            Self::Classic
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Modern => "modern",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Color {
    pub const fn hex(rgb: u32) -> Self {
        Self {
            r: ((rgb >> 16) & 0xff) as f64 / 255.0,
            g: ((rgb >> 8) & 0xff) as f64 / 255.0,
            b: (rgb & 0xff) as f64 / 255.0,
            a: 1.0,
        }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r: r as f64 / 255.0,
            g: g as f64 / 255.0,
            b: b as f64 / 255.0,
            a: a as f64 / 255.0,
        }
    }

    pub const fn with_alpha(self, alpha: f64) -> Self {
        Self { a: alpha, ..self }
    }

    pub fn apply(self, cr: &Context) {
        cr.set_source_rgba(self.r, self.g, self.b, self.a);
    }
}

// -- colors (exact values from skin.py) ---------------------------------------------------------
pub const BG: Color = Color::hex(0x1e1e1e);
pub const BG_HOVER: Color = Color::hex(0x2c2c2c);
pub const BG_PRESS: Color = Color::hex(0x141414);
pub const VIDEO_BG: Color = Color::hex(0x101010);
pub const LINE: Color = Color::hex(0x000000);
pub const ACCENT: Color = Color::hex(0xfae100);
pub const KNOB: Color = Color::hex(0xf0f0f0);
pub const ICON: Color = Color::hex(0xf0f0f0);
pub const ICON_HOVER: Color = Color::hex(0xffffff);
pub const ICON_DIM: Color = Color::hex(0x777777);
pub const ICON_OFF: Color = Color::hex(0x4a4a4a);
pub const TEXT: Color = Color::hex(0xc5c5c5);
pub const TEXT_BRIGHT: Color = Color::hex(0xf0f0f0);
pub const TEXT_DIM: Color = Color::hex(0x777777);
pub const LOGO: Color = Color::hex(0x333333);
pub const PANEL: Color = Color::hex(0x191919);
pub const PANEL_ALT: Color = Color::hex(0x1e1e1e);
pub const SELECT: Color = Color::hex(0x3a3a3a);
pub const DANGER: Color = Color::hex(0xe04a3f);
pub const BUFFER: Color = Color::hex(0x4a4a4a);
pub const CLOSE_HOVER: Color = Color::hex(0xff6a5e);
pub const BUBBLE_BG: Color = Color::hex(0x2b2b2b);
pub const OSD_INFO_BG: Color = Color::rgba(16, 16, 16, 200);
pub const OSD_STROKE: Color = Color::rgba(0, 0, 0, 225);
pub const OSD_INFO_TEXT: Color = Color::hex(0xe4e4e4);
pub const WHITE: Color = Color::hex(0xffffff);

// -- modern (strict monochrome Black & White glassmorphism) colors ------------------------------
pub const MODERN_ACCENT: Color = Color::hex(0xffffff);
pub const MODERN_ACCENT_LIGHT: Color = Color::hex(0xffffff);
pub const MODERN_ACCENT_SOFT: Color = Color::rgba(255, 255, 255, 52);
pub const MODERN_GLASS_BG: Color = Color::rgba(8, 8, 8, 178);
pub const MODERN_GLASS_TOP_BG: Color = Color::rgba(8, 8, 8, 172);
pub const MODERN_GLASS_DRAWER_BG: Color = Color::rgba(8, 8, 8, 198);
pub const MODERN_GLASS_BUBBLE_BG: Color = Color::rgba(10, 10, 10, 222);
pub const MODERN_GLASS_BORDER: Color = Color::rgba(255, 255, 255, 64);
pub const MODERN_GLASS_SPECULAR_TOP: Color = Color::rgba(255, 255, 255, 38);
pub const MODERN_GLASS_SPECULAR_BOT: Color = Color::rgba(255, 255, 255, 6);
pub const MODERN_PILL_BG: Color = Color::rgba(255, 255, 255, 22);
pub const MODERN_PILL_HOVER: Color = Color::rgba(255, 255, 255, 48);
pub const MODERN_PILL_PRESS: Color = Color::rgba(255, 255, 255, 28);
pub const MODERN_CTRL_BG: Color = Color::rgba(255, 255, 255, 42);
pub const MODERN_CTRL_HOVER: Color = Color::rgba(255, 255, 255, 232);
pub const MODERN_TEXT: Color = Color::rgba(255, 255, 255, 245);
pub const MODERN_TEXT_DIM: Color = Color::rgba(255, 255, 255, 168);
pub const BLACK: Color = Color::hex(0x000000);
pub const CLASSIC_CLOSE_BG: Color = Color::hex(0xc42b1c);

// -- metrics (logical px) -----------------------------------------------------------------------
pub const FRAME: i32 = 3;
pub const TITLE_H: i32 = 30;
pub const SEEK_H: i32 = 20;
pub const CTRL_H: i32 = 40;
pub const BTN_W: i32 = 40;
pub const VOLUME_W: i32 = 102;
pub const MENU_BTN_W: i32 = 88;
pub const TITLE_BTN_W: i32 = 28;
pub const MIN_W: i32 = 336;
pub const MIN_H: i32 = 250;
pub const DEFAULT_W: i32 = 806;
pub const DEFAULT_H: i32 = 546;
pub const DEFAULT_PLAYLIST_W: i32 = 280;

pub const UI_FONT_FAMILIES: &str =
    "Segoe UI, Noto Sans, Ubuntu Sans, Ubuntu, IRANSansX Medium, DejaVu Sans";
pub const MODERN_UI_FONT_FAMILIES: &str = "SF Pro Display, SF Pro Text, Red Hat Text, Red Hat Display, Cantarell, IRANSansX Medium, sans-serif";
pub const MODERN_HUD_FONT_FAMILIES: &str =
    "SF Pro Display, Red Hat Display, Red Hat Text, Montserrat, IRANSansX Medium, sans-serif";
pub const MONO_FONT_FAMILIES: &str = "DejaVu Sans Mono, Noto Sans Mono, Ubuntu Mono, monospace";
pub const MODERN_MONO_FONT_FAMILIES: &str = "SF Mono, Adwaita Mono, DejaVu Sans Mono, monospace";

thread_local! {
    static BASE_UI_FONT: FontDescription = FontDescription::from_string(UI_FONT_FAMILIES);
    static BASE_MODERN_UI_FONT: FontDescription = FontDescription::from_string(MODERN_UI_FONT_FAMILIES);
    static BASE_MODERN_HUD_FONT: FontDescription = FontDescription::from_string(MODERN_HUD_FONT_FAMILIES);
    static BASE_MONO_FONT: FontDescription = FontDescription::from_string(MONO_FONT_FAMILIES);
    static BASE_MODERN_MONO_FONT: FontDescription = FontDescription::from_string(MODERN_MONO_FONT_FAMILIES);
}

pub fn ui_font(px: i32, bold: bool) -> FontDescription {
    let mut desc = BASE_UI_FONT.with(Clone::clone);
    desc.set_absolute_size(f64::from(px) * f64::from(pango::SCALE));
    desc.set_weight(if bold {
        pango::Weight::Bold
    } else {
        pango::Weight::Normal
    });
    desc
}

pub fn modern_ui_font(px: i32, weight: pango::Weight) -> FontDescription {
    let mut desc = BASE_MODERN_UI_FONT.with(Clone::clone);
    desc.set_absolute_size(f64::from(px) * f64::from(pango::SCALE));
    desc.set_weight(weight);
    desc
}

pub fn modern_hud_font(px: i32, weight: pango::Weight) -> FontDescription {
    let mut desc = BASE_MODERN_HUD_FONT.with(Clone::clone);
    desc.set_absolute_size(f64::from(px) * f64::from(pango::SCALE));
    desc.set_weight(weight);
    desc
}

pub fn mono_font(px: i32) -> FontDescription {
    let mut desc = BASE_MONO_FONT.with(Clone::clone);
    desc.set_absolute_size(f64::from(px) * f64::from(pango::SCALE));
    desc
}

pub fn modern_mono_font(px: i32) -> FontDescription {
    let mut desc = BASE_MODERN_MONO_FONT.with(Clone::clone);
    desc.set_absolute_size(f64::from(px) * f64::from(pango::SCALE));
    desc.set_weight(pango::Weight::Medium);
    desc
}

/// Creates a Pango layout using OpenType tabular lining numerals so timestamps never jitter.
pub fn make_tabular_layout(cr: &Context, text: &str, font: &FontDescription) -> pango::Layout {
    let layout = make_layout(cr, text, font);
    let attrs = pango::AttrList::new();
    attrs.insert(pango::AttrFontFeatures::new("tnum=1, lnum=1"));
    layout.set_attributes(Some(&attrs));
    layout
}

pub fn make_layout(cr: &Context, text: &str, font: &FontDescription) -> pango::Layout {
    let layout = pc::create_layout(cr);
    layout.set_font_description(Some(font));
    layout.set_text(text);
    layout
}

/// Measures text width in logical pixels using a Cairo-backed Pango layout.
pub fn text_width(layout: &pango::Layout) -> f64 {
    let (w, _) = layout.pixel_size();
    f64::from(w)
}

/// Draws text aligned so its typographic baseline sits at `baseline_y` (matching Qt `drawText(QPointF)`).
pub fn draw_text_baseline(
    cr: &Context,
    layout: &pango::Layout,
    x: f64,
    baseline_y: f64,
    color: Color,
) {
    let baseline = f64::from(layout.baseline()) / f64::from(pango::SCALE);
    cr.save().ok();
    color.apply(cr);
    cr.move_to(x, baseline_y - baseline);
    pc::show_layout(cr, layout);
    cr.restore().ok();
}

/// Draws text centered vertically in `[y, y + h]`.
pub fn draw_text_vcenter(
    cr: &Context,
    layout: &pango::Layout,
    x: f64,
    y: f64,
    h: f64,
    color: Color,
) {
    let (_, lh) = layout.pixel_size();
    cr.save().ok();
    color.apply(cr);
    cr.move_to(x, y + (h - f64::from(lh)) / 2.0);
    pc::show_layout(cr, layout);
    cr.restore().ok();
}

/// Draws text centered horizontally and vertically in `(x, y, w, h)`.
pub fn draw_text_center(
    cr: &Context,
    layout: &pango::Layout,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    color: Color,
) {
    let (lw, lh) = layout.pixel_size();
    cr.save().ok();
    color.apply(cr);
    cr.move_to(x + (w - f64::from(lw)) / 2.0, y + (h - f64::from(lh)) / 2.0);
    pc::show_layout(cr, layout);
    cr.restore().ok();
}

/// Draws text right-aligned and vertically centered in `(x, y, w, h)`.
pub fn draw_text_right_vcenter(
    cr: &Context,
    layout: &pango::Layout,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    color: Color,
) {
    let (lw, lh) = layout.pixel_size();
    cr.save().ok();
    color.apply(cr);
    cr.move_to(x + w - f64::from(lw), y + (h - f64::from(lh)) / 2.0);
    pc::show_layout(cr, layout);
    cr.restore().ok();
}

pub fn fill_rect(cr: &Context, x: f64, y: f64, w: f64, h: f64, color: Color) {
    color.apply(cr);
    cr.rectangle(x, y, w, h);
    let _ = cr.fill();
}

pub fn rounded_rect_path(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    cr.new_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

pub fn fill_rounded_rect(cr: &Context, x: f64, y: f64, w: f64, h: f64, r: f64, color: Color) {
    rounded_rect_path(cr, x, y, w, h, r);
    color.apply(cr);
    let _ = cr.fill();
}

#[allow(clippy::too_many_arguments)]
pub fn stroke_rounded_rect(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    width: f64,
    color: Color,
) {
    rounded_rect_path(cr, x, y, w, h, r);
    color.apply(cr);
    cr.set_line_width(width);
    let _ = cr.stroke();
}

/// Draws a frosted-glass translucent panel (smoked fill + top specular sheen + luminous rim +
/// subtle outer hairline) so live video shines cleanly behind the control surface with zero GPU
/// blur overhead.
#[allow(clippy::too_many_arguments)]
pub fn draw_glass_surface(
    cr: &Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
    fill: Color,
    border_alpha: f64,
) {
    if w <= 2.0 || h <= 2.0 {
        return;
    }
    let _ = cr.save();
    cr.set_antialias(cairo::Antialias::Default);

    // Crisp dark outer hairline keeps edges clean even over pure-white video frames
    stroke_rounded_rect(
        cr,
        x + 0.5,
        y + 0.5,
        w - 1.0,
        h - 1.0,
        r,
        1.1,
        Color::rgba(0, 0, 0, 185),
    );

    // Base neutral pure-black translucent glass tint
    let ix = x + 1.0;
    let iy = y + 1.0;
    let iw = (w - 2.0).max(0.0);
    let ih = (h - 2.0).max(0.0);
    let ir = (r - 1.0).max(0.0);
    fill_rounded_rect(cr, ix, iy, iw, ih, ir, fill);

    // Subtle neutral white specular sheen gradient
    let sheen = cairo::LinearGradient::new(ix, iy, ix, iy + ih);
    sheen.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.13);
    sheen.add_color_stop_rgba(0.28, 1.0, 1.0, 1.0, 0.032);
    sheen.add_color_stop_rgba(0.84, 1.0, 1.0, 1.0, 0.0);
    sheen.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.025);
    rounded_rect_path(cr, ix, iy, iw, ih, ir);
    let _ = cr.set_source(&sheen);
    let _ = cr.fill();

    // Crisp luminous white rim keeps edges clean even over pure-black video frames
    let rim = cairo::LinearGradient::new(ix, iy, ix, iy + ih);
    rim.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, (border_alpha * 1.55).min(0.56));
    rim.add_color_stop_rgba(0.32, 1.0, 1.0, 1.0, (border_alpha * 1.15).min(0.38));
    rim.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, border_alpha * 0.68);
    rounded_rect_path(
        cr,
        ix + 0.5,
        iy + 0.5,
        iw - 1.0,
        ih - 1.0,
        (ir - 0.5).max(0.0),
    );
    let _ = cr.set_source(&rim);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    // Subtle top inner specular hairline
    if iw > ir * 2.0 + 6.0 {
        let hx0 = ix + ir + 2.0;
        let hx1 = ix + iw - ir - 2.0;
        let spec = cairo::LinearGradient::new(hx0, iy + 1.5, hx1, iy + 1.5);
        spec.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.0);
        spec.add_color_stop_rgba(0.25, 1.0, 1.0, 1.0, 0.28);
        spec.add_color_stop_rgba(0.75, 1.0, 1.0, 1.0, 0.28);
        spec.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 0.0);
        cr.new_path();
        cr.move_to(hx0, iy + 1.5);
        cr.line_to(hx1, iy + 1.5);
        let _ = cr.set_source(&spec);
        cr.set_line_width(0.8);
        let _ = cr.stroke();
    }

    let _ = cr.restore();
}

/// Coordinate-for-coordinate Cairo port of `skin.draw_icon`.
pub fn draw_icon(cr: &Context, name: &str, cx: f64, cy: f64, color: Color) {
    let _ = cr.save();
    let rect = |x: f64, y: f64, w: f64, h: f64| {
        fill_rect(cr, cx + x, cy + y, w, h, color);
    };
    let faint = |x: f64, y: f64, w: f64, h: f64, alpha: f64| {
        fill_rect(cr, cx + x, cy + y, w, h, color.with_alpha(alpha));
    };
    let poly = |pts: &[(f64, f64)]| {
        if let Some((first, rest)) = pts.split_first() {
            cr.set_antialias(cairo::Antialias::Default);
            cr.new_path();
            cr.move_to(cx + first.0, cy + first.1);
            for (x, y) in rest {
                cr.line_to(cx + x, cy + y);
            }
            cr.close_path();
            color.apply(cr);
            let _ = cr.fill();
            cr.set_antialias(cairo::Antialias::None);
        }
    };
    cr.set_antialias(cairo::Antialias::None);

    match name {
        "play" => poly(&[
            (-3.0, -5.0),
            (-1.28, -5.0),
            (5.6, 0.0),
            (-1.28, 5.0),
            (-3.0, 5.0),
        ]),
        "pause" => {
            rect(-4.0, -5.0, 3.0, 10.0);
            rect(1.0, -5.0, 3.0, 10.0);
        }
        "stop" => {
            cr.set_antialias(cairo::Antialias::Default);
            fill_rounded_rect(cr, cx - 4.0, cy - 4.0, 8.0, 8.0, 0.8, color);
        }
        "prev" => {
            rect(-4.0, -4.0, 2.0, 8.0);
            poly(&[
                (4.25, -4.0),
                (3.05, -4.0),
                (-2.55, 0.0),
                (3.05, 4.0),
                (4.25, 4.0),
            ]);
        }
        "next" => {
            poly(&[
                (-4.25, -4.0),
                (-3.05, -4.0),
                (2.55, 0.0),
                (-3.05, 4.0),
                (-4.25, 4.0),
            ]);
            rect(2.0, -4.0, 2.0, 8.0);
        }
        "eject" => {
            poly(&[
                (0.0, -4.2),
                (4.0, -0.2),
                (4.0, 1.36),
                (-4.0, 1.36),
                (-4.0, -0.2),
            ]);
            rect(-4.0, 3.0, 8.0, 1.0);
        }
        "menu" => {
            for dy in [-4.0, 0.0, 4.0] {
                rect(-6.0, dy, 12.0, 1.0);
            }
        }
        "gear" => {
            cr.set_antialias(cairo::Antialias::Default);
            let teeth = 8;
            let (r_out, r_in) = (7.0_f64, 5.0_f64);
            let half = PI / f64::from(teeth);
            cr.new_path();
            for i in 0..teeth {
                let base = 2.0 * PI * f64::from(i) / f64::from(teeth);
                for (radius, delta) in [
                    (r_in, -half * 0.62),
                    (r_out, -half * 0.36),
                    (r_out, half * 0.36),
                    (r_in, half * 0.62),
                ] {
                    let angle = base + delta;
                    let px = cx + radius * angle.cos();
                    let py = cy + radius * angle.sin();
                    if i == 0 && delta == -half * 0.62 {
                        cr.move_to(px, py);
                    } else {
                        cr.line_to(px, py);
                    }
                }
            }
            cr.close_path();
            // Subtract center hole using even-odd fill rule.
            cr.new_sub_path();
            cr.arc(cx, cy, 2.1, 0.0, 2.0 * PI);
            cr.set_fill_rule(cairo::FillRule::EvenOdd);
            color.apply(cr);
            let _ = cr.fill();
        }
        "volume" | "volume_low" | "volume_mute" => {
            rect(-5.0, -2.0, 3.0, 4.0);
            rect(-6.0, -1.0, 1.0, 2.0);
            faint(-6.0, -2.0, 1.0, 1.0, 0.3);
            faint(-6.0, 1.0, 1.0, 1.0, 0.3);
            rect(-2.0, -3.0, 1.0, 6.0);
            rect(-1.0, -4.0, 2.0, 8.0);
            faint(0.0, -5.0, 1.0, 1.0, 0.45);
            faint(0.0, 4.0, 1.0, 1.0, 0.45);
            if name == "volume_mute" {
                for i in 0..5 {
                    let fi = f64::from(i);
                    rect(2.0 + fi, -2.0 + fi, 1.0, 1.0);
                    rect(6.0 - fi, -2.0 + fi, 1.0, 1.0);
                }
            } else {
                rect(2.0, -2.0, 1.0, 4.0);
                if name == "volume" {
                    rect(4.0, -3.0, 1.0, 6.0);
                }
            }
        }
        "pin" => {
            cr.set_antialias(cairo::Antialias::Default);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_line_join(cairo::LineJoin::Round);
            color.apply(cr);
            cr.set_line_width(1.2);
            cr.new_path();
            cr.move_to(cx - 2.5, cy - 4.5);
            cr.line_to(cx + 2.5, cy - 4.5);
            cr.line_to(cx + 1.8, cy - 0.5);
            cr.line_to(cx + 3.8, cy + 1.2);
            cr.line_to(cx - 3.8, cy + 1.2);
            cr.line_to(cx - 1.8, cy - 0.5);
            cr.close_path();
            let _ = cr.stroke();
            cr.new_path();
            cr.move_to(cx, cy + 1.2);
            cr.line_to(cx, cy + 5.2);
            let _ = cr.stroke();
        }
        "minimize" => {
            cr.set_antialias(cairo::Antialias::Default);
            cr.set_line_cap(cairo::LineCap::Round);
            color.apply(cr);
            cr.set_line_width(1.25);
            cr.new_path();
            cr.move_to(cx - 5.0, cy + 0.5);
            cr.line_to(cx + 5.0, cy + 0.5);
            let _ = cr.stroke();
        }
        "maximize" => {
            cr.set_antialias(cairo::Antialias::Default);
            stroke_rounded_rect(cr, cx - 4.5, cy - 4.5, 9.0, 9.0, 1.2, 1.25, color);
        }
        "restore" => {
            cr.set_antialias(cairo::Antialias::Default);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_line_join(cairo::LineJoin::Round);
            stroke_rounded_rect(cr, cx - 4.5, cy - 2.5, 7.0, 7.0, 1.0, 1.2, color);
            color.apply(cr);
            cr.set_line_width(1.2);
            cr.new_path();
            cr.move_to(cx - 2.2, cy - 2.5);
            cr.line_to(cx - 2.2, cy - 4.0);
            cr.arc(cx - 1.2, cy - 3.5, 1.0, PI, 1.5 * PI);
            cr.line_to(cx + 3.5, cy - 4.5);
            cr.arc(cx + 3.5, cy - 3.5, 1.0, -0.5 * PI, 0.0);
            cr.line_to(cx + 4.5, cy + 1.5);
            cr.arc(cx + 3.5, cy + 1.5, 1.0, 0.0, 0.5 * PI);
            cr.line_to(cx + 2.5, cy + 2.5);
            let _ = cr.stroke();
        }
        "fullscreen" => {
            cr.set_antialias(cairo::Antialias::Default);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_line_join(cairo::LineJoin::Round);
            color.apply(cr);
            cr.set_line_width(1.25);
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                cr.new_path();
                cr.move_to(cx + sx * 1.8, cy + sy * 4.5);
                cr.line_to(cx + sx * 4.5, cy + sy * 4.5);
                cr.line_to(cx + sx * 4.5, cy + sy * 1.8);
                let _ = cr.stroke();
            }
        }
        "fullscreen_exit" => {
            cr.set_antialias(cairo::Antialias::Default);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_line_join(cairo::LineJoin::Round);
            color.apply(cr);
            cr.set_line_width(1.25);
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                cr.new_path();
                cr.move_to(cx + sx * 4.5, cy + sy * 1.8);
                cr.line_to(cx + sx * 1.8, cy + sy * 1.8);
                cr.line_to(cx + sx * 1.8, cy + sy * 4.5);
                let _ = cr.stroke();
            }
        }
        "close" => {
            cr.set_antialias(cairo::Antialias::Default);
            cr.set_line_cap(cairo::LineCap::Round);
            color.apply(cr);
            cr.set_line_width(1.3);
            cr.new_path();
            cr.move_to(cx - 4.3, cy - 4.3);
            cr.line_to(cx + 4.3, cy + 4.3);
            cr.move_to(cx + 4.3, cy - 4.3);
            cr.line_to(cx - 4.3, cy + 4.3);
            let _ = cr.stroke();
        }
        "chevron" => {
            for i in 0..4 {
                let fi = f64::from(i);
                rect(-3.0 + fi, fi, 1.0, 1.0);
                rect(3.0 - fi, fi, 1.0, 1.0);
            }
        }
        "repeat" => {
            cr.set_antialias(cairo::Antialias::Default);
            let _ = cr.save();
            cr.translate(cx, cy);
            cr.scale(5.0, 4.0);
            cr.new_path();
            cr.arc_negative(0.0, 0.0, 1.0, -40.0 * PI / 180.0, -320.0 * PI / 180.0);
            let _ = cr.restore();
            color.apply(cr);
            cr.set_line_width(1.4);
            let _ = cr.stroke();
            poly(&[(2.0, -6.5), (6.5, -4.0), (2.0, -1.5)]);
        }
        "shuffle" => {
            cr.set_antialias(cairo::Antialias::Default);
            color.apply(cr);
            cr.set_line_width(1.3);
            cr.set_line_cap(cairo::LineCap::Butt);
            for pts in [
                [(-6.0, -3.0), (-2.0, -3.0), (2.0, 3.0), (6.0, 3.0)],
                [(-6.0, 3.0), (-2.0, 3.0), (2.0, -3.0), (6.0, -3.0)],
            ] {
                cr.new_path();
                cr.move_to(cx + pts[0].0, cy + pts[0].1);
                for (x, y) in &pts[1..] {
                    cr.line_to(cx + x, cy + y);
                }
                let _ = cr.stroke();
            }
        }
        _ => {}
    }

    let _ = cr.restore();
}

/// Idle-screen watermark: a dark disc with a play triangle, and "Outplayer" beside it.
pub fn draw_logo(cr: &Context, cx: f64, cy: f64, scale: f64, text: &str) {
    let font = ui_font(46, false);
    let layout = make_layout(cr, text, &font);
    let (ink, _) = layout.extents();
    let p_scale = f64::from(pango::SCALE);
    let bounds_w = f64::from(ink.width()) / p_scale;
    let bounds_left = f64::from(ink.x()) / p_scale;
    let baseline = f64::from(layout.baseline()) / p_scale;

    let sx = 0.893 * scale;
    let sy = 0.935 * scale;
    let radius = 32.0 * scale;
    let gap = 15.0 * scale;
    let left = (cx - (2.0 * radius + gap + bounds_w * sx) / 2.0).round();
    let dcx = left + radius;
    let dcy = cy + scale;

    let _ = cr.save();
    cr.set_antialias(cairo::Antialias::Default);

    // Outer dark disc
    cr.new_path();
    cr.arc(dcx, dcy, radius, 0.0, 2.0 * PI);
    LOGO.apply(cr);
    let _ = cr.fill();

    // Cut-out play triangle
    cr.new_path();
    cr.move_to(dcx - 9.2 * scale, dcy - 14.7 * scale);
    cr.line_to(dcx - 9.2 * scale, dcy + 14.7 * scale);
    cr.line_to(dcx + 15.3 * scale, dcy);
    cr.close_path();
    VIDEO_BG.apply(cr);
    let _ = cr.fill();

    // Condensed application name
    cr.translate(
        left + 2.0 * radius + gap - bounds_left * sx,
        dcy + 14.7 * scale,
    );
    cr.scale(sx, sy);
    cr.move_to(0.0, -baseline);
    LOGO.apply(cr);
    pc::layout_path(cr, &layout);
    let _ = cr.fill();

    let _ = cr.restore();
}

/// Scalable SVG source for the Outplayer application icon (dark rounded tile + bold yellow "O"
/// ring with centered play triangle).
pub const APP_ICON_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="512" height="512">
  <rect x="6" y="6" width="88" height="88" rx="20" ry="20" fill="#1e1e1e"/>
  <circle cx="50" cy="50" r="26" fill="none" stroke="#fae100" stroke-width="11"/>
  <polygon points="43,37 43,63 65,50" fill="#fae100"/>
</svg>
"##;

/// Draws the Outplayer application icon directly using Cairo onto any square surface of size `size`.
pub fn draw_app_icon(cr: &Context, size: f64) {
    let _ = cr.save();
    cr.set_antialias(cairo::Antialias::Default);
    cr.scale(size / 100.0, size / 100.0);
    fill_rounded_rect(cr, 6.0, 6.0, 88.0, 88.0, 20.0, BG);

    // Bold yellow "O" ring
    cr.new_path();
    cr.arc(50.0, 50.0, 26.0, 0.0, 2.0 * PI);
    ACCENT.apply(cr);
    cr.set_line_width(11.0);
    let _ = cr.stroke();

    // Centered play triangle
    cr.new_path();
    cr.move_to(43.0, 37.0);
    cr.line_to(43.0, 63.0);
    cr.line_to(65.0, 50.0);
    cr.close_path();
    ACCENT.apply(cr);
    let _ = cr.fill();

    let _ = cr.restore();
}
