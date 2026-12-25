//! Exact port of `Player._layout()`, `_chrome_extra()`, fullscreen edge logic, and subtitle margin.

use crate::skin::{
    CTRL_H, DEFAULT_H, DEFAULT_W, FRAME, MIN_H, MIN_W, SEEK_H, TITLE_H, UiStyle, VOLUME_W,
};

use std::cell::RefCell;

use gtk4::prelude::*;
use gtk4::subclass::prelude::*;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct PlayerCanvas {
        pub children: RefCell<Vec<gtk4::Widget>>,
        #[allow(clippy::type_complexity)]
        pub on_allocate: RefCell<Option<Box<dyn Fn(i32, i32)>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PlayerCanvas {
        const NAME: &'static str = "OutplayerCanvas";
        type Type = super::PlayerCanvas;
        type ParentType = gtk4::Widget;
    }

    impl ObjectImpl for PlayerCanvas {
        fn dispose(&self) {
            let children = std::mem::take(&mut *self.children.borrow_mut());
            for child in children {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for PlayerCanvas {
        fn measure(&self, orientation: gtk4::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            match orientation {
                gtk4::Orientation::Horizontal => (MIN_W, DEFAULT_W, -1, -1),
                gtk4::Orientation::Vertical => (MIN_H, DEFAULT_H, -1, -1),
                _ => (0, 0, -1, -1),
            }
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            if let Some(cb) = self.on_allocate.borrow().as_ref() {
                cb(width, height);
            }
        }

        fn snapshot(&self, snapshot: &gtk4::Snapshot) {
            let w = self.obj().width() as f32;
            let h = self.obj().height() as f32;
            snapshot.append_color(
                &gdk4::RGBA::new(0.0, 0.0, 0.0, 1.0),
                &graphene_rect(0.0, 0.0, w, h),
            );
            for child in self.children.borrow().iter() {
                if child.is_visible() {
                    self.obj().snapshot_child(child, snapshot);
                }
            }
        }
    }
}

fn graphene_rect(x: f32, y: f32, w: f32, h: f32) -> gtk4::graphene::Rect {
    gtk4::graphene::Rect::new(x, y, w, h)
}

glib::wrapper! {
    /// Custom GTK 4 container allocating children at exact pixel rects with no tick callback
    /// and a fixed minimum size (`336x250`) so the window can always shrink back down.
    pub struct PlayerCanvas(ObjectSubclass<imp::PlayerCanvas>)
        @extends gtk4::Widget,
        @implements gtk4::Accessible, gtk4::Buildable, gtk4::ConstraintTarget;
}

impl Default for PlayerCanvas {
    fn default() -> Self {
        Self::new()
    }
}

impl PlayerCanvas {
    pub fn new() -> Self {
        glib::Object::new()
    }

    pub fn add_child(&self, child: &impl IsA<gtk4::Widget>) {
        let w: gtk4::Widget = child.clone().upcast();
        w.set_parent(self);
        self.imp().children.borrow_mut().push(w);
    }

    pub fn set_on_allocate<F: Fn(i32, i32) + 'static>(&self, f: F) {
        *self.imp().on_allocate.borrow_mut() = Some(Box::new(f));
    }

    pub fn allocate_child(child: &impl IsA<gtk4::Widget>, r: Rect) {
        if !child.is_visible() {
            return;
        }
        let _ = child.measure(gtk4::Orientation::Horizontal, -1);
        let _ = child.measure(gtk4::Orientation::Vertical, -1);
        child.size_allocate(&gtk4::Allocation::new(r.x, r.y, r.w.max(0), r.h.max(0)), -1);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LayoutInput {
    pub width: i32,
    pub height: i32,
    pub playlist_width: i32,
    pub playlist_visible: bool,
    pub fullscreen: bool,
    pub maximized: bool,
    pub fs_top: bool,
    pub fs_bottom: bool,
    pub fs_right: bool,
    pub fs_pin: bool,
    pub ui_style: UiStyle,
    pub modern_hud_visible: bool,
    pub modern_top_slide: f64,
    pub modern_bottom_slide: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutRects {
    pub video_area: Rect,
    pub fs_top_bg: Rect,
    pub fs_bottom_bg: Rect,
    pub fs_right_bg: Rect,
    pub title: Rect,
    pub seek: Rect,
    pub volume: Rect,
    pub ctrl: Rect,
    pub modern_top: Rect,
    pub modern_bottom: Rect,
    pub playlist: Rect,
    pub show_fs_top_bg: bool,
    pub show_fs_bottom_bg: bool,
    pub show_fs_right_bg: bool,
    pub show_top: bool,
    pub show_bottom: bool,
    pub show_modern_top: bool,
    pub show_modern_bottom: bool,
    pub show_right: bool,
    pub sub_margin_y: i32,
    pub resizable: bool,
    /// Order: top, bottom, left, right, top-left, top-right, bottom-left, bottom-right.
    pub grips: [Rect; 8],
}

pub fn chrome_extra(playlist_visible: bool, playlist_width: i32) -> (i32, i32) {
    let w = 2 * FRAME
        + if playlist_visible {
            playlist_width + 1
        } else {
            0
        };
    let h = 2 * FRAME + TITLE_H + 1 + 1 + SEEK_H + 1 + CTRL_H;
    (w, h)
}

pub fn chrome_extra_for_style(
    ui_style: UiStyle,
    playlist_visible: bool,
    playlist_width: i32,
) -> (i32, i32) {
    match ui_style {
        UiStyle::Classic => chrome_extra(playlist_visible, playlist_width),
        UiStyle::Modern => (0, 0),
    }
}

pub fn compute_layout(inp: LayoutInput) -> LayoutRects {
    let w = inp.width.max(1);
    let h = inp.height.max(1);
    let pw = inp.playlist_width.max(140);
    let fs = inp.fullscreen;

    let resizable = !(fs || inp.maximized);
    let g = 5;
    let c = 12;
    let grips = [
        Rect::new(c, 0, (w - 2 * c).max(0), g),
        Rect::new(c, h - g, (w - 2 * c).max(0), g),
        Rect::new(0, c, g, (h - 2 * c).max(0)),
        Rect::new(w - g, c, g, (h - 2 * c).max(0)),
        Rect::new(0, 0, c, c),
        Rect::new(w - c, 0, c, c),
        Rect::new(0, h - c, c, c),
        Rect::new(w - c, h - c, c, c),
    ];

    if inp.ui_style == UiStyle::Modern {
        let show_right = inp.playlist_visible;
        let ts = if inp.modern_hud_visible {
            inp.modern_top_slide.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let bs = if inp.modern_hud_visible {
            inp.modern_bottom_slide.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let show_modern_top = ts > 0.01;
        let show_modern_bottom = bs > 0.01;
        let pw_clamped = pw.min((w - 24).max(140));
        let px = (w - pw_clamped - 12).max(12);
        let py = if ts > 0.25 { 58 } else { 12 };
        let ph = (h - py - 14).max(80);
        let playlist = Rect::new(px, py, pw_clamped, ph);

        let avail_w = if show_right { (px - 10).max(240) } else { w };
        let top_y = 12 - ((1.0 - ts) * 58.0).round() as i32;
        let modern_top = Rect::new(14, top_y, (avail_w - 28).max(200), 38);
        let deck_w = (avail_w - 36).clamp(300, 680).min((avail_w - 16).max(200));
        let deck_x = ((avail_w - deck_w) / 2).max(8);
        let deck_h = 90;
        let base_bottom_y = (h - deck_h - 18).max(56);
        let bottom_y = base_bottom_y + ((1.0 - bs) * 116.0).round() as i32;
        let modern_bottom = Rect::new(deck_x, bottom_y, deck_w, deck_h);
        let sub_margin_y = if bs > 0.5 {
            ((122.0 * 720.0) / f64::from(h.max(1))).round() as i32
        } else {
            28
        };

        return LayoutRects {
            video_area: Rect::new(0, 0, w, h),
            fs_top_bg: Rect::new(0, 0, 0, 0),
            fs_bottom_bg: Rect::new(0, 0, 0, 0),
            fs_right_bg: Rect::new(0, 0, 0, 0),
            title: Rect::new(0, 0, 0, 0),
            seek: Rect::new(0, 0, 0, 0),
            volume: Rect::new(0, 0, 0, 0),
            ctrl: Rect::new(0, 0, 0, 0),
            modern_top,
            modern_bottom,
            playlist,
            show_fs_top_bg: false,
            show_fs_bottom_bg: false,
            show_fs_right_bg: false,
            show_top: false,
            show_bottom: false,
            show_modern_top,
            show_modern_bottom,
            show_right,
            sub_margin_y,
            resizable,
            grips,
        };
    }

    let (
        video_area,
        fs_top_bg,
        fs_bottom_bg,
        fs_right_bg,
        title,
        seek,
        volume,
        ctrl,
        playlist,
        show_top,
        show_bottom,
        show_right,
    ) = if fs {
        let top = inp.fs_top;
        let bottom = inp.fs_bottom;
        let right = inp.fs_right || inp.fs_pin;
        let by = h - CTRL_H - 1 - SEEK_H - 1;
        let py = if top { TITLE_H + 1 } else { 0 };
        let ph = (h - py - if bottom { h - by } else { 0 }).max(0);
        (
            Rect::new(0, 0, w, h),
            Rect::new(0, 0, w, TITLE_H + 1),
            Rect::new(0, by, w, h - by),
            Rect::new(w - pw - 1, py, pw + 1, ph),
            Rect::new(0, 0, w, TITLE_H),
            Rect::new(0, by + 1, (w - VOLUME_W).max(1), SEEK_H),
            Rect::new(w - VOLUME_W, by + 1, VOLUME_W, SEEK_H),
            Rect::new(0, h - CTRL_H, w, CTRL_H),
            Rect::new(w - pw, py, pw, ph),
            top,
            bottom,
            right,
        )
    } else {
        let right = inp.playlist_visible;
        let x1 = w - FRAME - if right { pw + 1 } else { 0 };
        let cw = (x1 - FRAME).max(1);
        let vy = FRAME + TITLE_H + 1;
        let sy = h - FRAME - CTRL_H - 1 - SEEK_H;
        (
            Rect::new(FRAME, vy, cw, (sy - 1 - vy).max(1)),
            Rect::new(0, 0, 0, 0),
            Rect::new(0, 0, 0, 0),
            Rect::new(0, 0, 0, 0),
            Rect::new(FRAME, FRAME, cw, TITLE_H),
            Rect::new(FRAME, sy, (cw - VOLUME_W).max(1), SEEK_H),
            Rect::new(FRAME + cw - VOLUME_W, sy, VOLUME_W, SEEK_H),
            Rect::new(FRAME, h - FRAME - CTRL_H, cw, CTRL_H),
            Rect::new(x1 + 1, FRAME, pw, (h - 2 * FRAME).max(0)),
            true,
            true,
            right,
        )
    };

    let mut sub_margin_y = 22;
    if fs && show_bottom {
        sub_margin_y += ((SEEK_H + CTRL_H + 2) as f64 * 720.0 / f64::from(h.max(1))).round() as i32;
    }

    let resizable = !(fs || inp.maximized);
    let g = 5;
    let c = 12;
    let grips = [
        Rect::new(c, 0, (w - 2 * c).max(0), g),
        Rect::new(c, h - g, (w - 2 * c).max(0), g),
        Rect::new(0, c, g, (h - 2 * c).max(0)),
        Rect::new(w - g, c, g, (h - 2 * c).max(0)),
        Rect::new(0, 0, c, c),
        Rect::new(w - c, 0, c, c),
        Rect::new(0, h - c, c, c),
        Rect::new(w - c, h - c, c, c),
    ];

    LayoutRects {
        video_area,
        fs_top_bg,
        fs_bottom_bg,
        fs_right_bg,
        title,
        seek,
        volume,
        ctrl,
        modern_top: Rect::new(0, 0, 0, 0),
        modern_bottom: Rect::new(0, 0, 0, 0),
        playlist,
        show_fs_top_bg: fs && show_top,
        show_fs_bottom_bg: fs && show_bottom,
        show_fs_right_bg: fs && show_right,
        show_top,
        show_bottom,
        show_modern_top: false,
        show_modern_bottom: false,
        show_right,
        sub_margin_y,
        resizable,
        grips,
    }
}

/// Full-screen edge reveal hit test matching `Player._fs_mouse()`.
#[allow(clippy::too_many_arguments)]
pub fn fs_edge_state(
    px: i32,
    py: i32,
    width: i32,
    height: i32,
    playlist_width: i32,
    cur_top: bool,
    cur_bottom: bool,
    cur_right: bool,
) -> (bool, bool, bool) {
    let bottom_h = SEEK_H + CTRL_H + 2;
    let top = py <= if cur_top { TITLE_H } else { 2 };
    let bottom = py >= height - if cur_bottom { bottom_h } else { 4 };
    let right = px >= width - if cur_right { playlist_width } else { 2 } && !top && !bottom;
    (top, bottom, right)
}

/// Full-screen edge reveal hit test for Modern glassmorphism HUD bars with hysteresis.
#[allow(clippy::too_many_arguments)]
pub fn modern_fs_edge_state(
    _px: i32,
    py: i32,
    _width: i32,
    height: i32,
    cur_top: bool,
    cur_bottom: bool,
    top_busy: bool,
    bottom_busy: bool,
) -> (bool, bool) {
    let h = height.max(1);
    let top = top_busy || py <= if cur_top { 68 } else { 16 };
    let bottom = bottom_busy || py >= h - if cur_bottom { 138 } else { 24 };
    (top, bottom)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chrome_extra_matches_python() {
        assert_eq!(chrome_extra(false, 280), (6, 99));
        assert_eq!(chrome_extra(true, 280), (287, 99));
    }

    #[test]
    fn test_windowed_default_geometry() {
        let l = compute_layout(LayoutInput {
            width: 806,
            height: 546,
            playlist_width: 280,
            playlist_visible: false,
            fullscreen: false,
            maximized: false,
            fs_top: false,
            fs_bottom: false,
            fs_right: false,
            fs_pin: false,
            ui_style: UiStyle::Classic,
            modern_hud_visible: true,
            modern_top_slide: 1.0,
            modern_bottom_slide: 1.0,
        });
        assert_eq!(l.title, Rect::new(3, 3, 800, 30));
        assert_eq!(l.video_area, Rect::new(3, 34, 800, 447));
        assert_eq!(l.seek, Rect::new(3, 482, 698, 20));
        assert_eq!(l.volume, Rect::new(701, 482, 102, 20));
        assert_eq!(l.ctrl, Rect::new(3, 503, 800, 40));
        assert_eq!(l.sub_margin_y, 22);
        assert!(l.resizable);
        assert!(l.show_top && l.show_bottom && !l.show_right);
    }

    #[test]
    fn test_windowed_with_playlist() {
        let l = compute_layout(LayoutInput {
            width: 1087,
            height: 546,
            playlist_width: 280,
            playlist_visible: true,
            fullscreen: false,
            maximized: false,
            fs_top: false,
            fs_bottom: false,
            fs_right: false,
            fs_pin: false,
            ui_style: UiStyle::Classic,
            modern_hud_visible: true,
            modern_top_slide: 1.0,
            modern_bottom_slide: 1.0,
        });
        assert_eq!(l.title, Rect::new(3, 3, 800, 30));
        assert_eq!(l.playlist, Rect::new(804, 3, 280, 540));
        assert!(l.show_right);
    }

    #[test]
    fn test_fullscreen_geometry_and_sub_margin() {
        let l = compute_layout(LayoutInput {
            width: 1920,
            height: 1080,
            playlist_width: 280,
            playlist_visible: false,
            fullscreen: true,
            maximized: false,
            fs_top: true,
            fs_bottom: true,
            fs_right: true,
            fs_pin: false,
            ui_style: UiStyle::Classic,
            modern_hud_visible: true,
            modern_top_slide: 1.0,
            modern_bottom_slide: 1.0,
        });
        assert_eq!(l.video_area, Rect::new(0, 0, 1920, 1080));
        assert_eq!(l.title, Rect::new(0, 0, 1920, 30));
        assert_eq!(l.fs_bottom_bg, Rect::new(0, 1018, 1920, 62));
        assert_eq!(l.seek, Rect::new(0, 1019, 1818, 20));
        assert_eq!(l.volume, Rect::new(1818, 1019, 102, 20));
        assert_eq!(l.ctrl, Rect::new(0, 1040, 1920, 40));
        assert_eq!(l.playlist, Rect::new(1640, 31, 280, 987));
        assert_eq!(l.sub_margin_y, 22 + 41); // round(62 * 720 / 1080) = 41
        assert!(!l.resizable);
    }

    #[test]
    fn test_fs_edge_reveal() {
        assert_eq!(
            fs_edge_state(500, 2, 1920, 1080, 280, false, false, false),
            (true, false, false)
        );
        assert_eq!(
            fs_edge_state(500, 1076, 1920, 1080, 280, false, false, false),
            (false, true, false)
        );
        assert_eq!(
            fs_edge_state(1919, 500, 1920, 1080, 280, false, false, false),
            (false, false, true)
        );
        // Hysteresis while open
        assert_eq!(
            fs_edge_state(500, 25, 1920, 1080, 280, true, false, false),
            (true, false, false)
        );
        assert_eq!(
            fs_edge_state(500, 1030, 1920, 1080, 280, false, true, false),
            (false, true, false)
        );
    }

    #[test]
    fn test_modern_layout_full_bleed_and_hud_toggle() {
        let l = compute_layout(LayoutInput {
            width: 1000,
            height: 600,
            playlist_width: 280,
            playlist_visible: false,
            fullscreen: false,
            maximized: false,
            fs_top: false,
            fs_bottom: false,
            fs_right: false,
            fs_pin: false,
            ui_style: UiStyle::Modern,
            modern_hud_visible: true,
            modern_top_slide: 1.0,
            modern_bottom_slide: 1.0,
        });
        assert_eq!(l.video_area, Rect::new(0, 0, 1000, 600));
        assert!(l.show_modern_top && l.show_modern_bottom);
        assert!(!l.show_top && !l.show_bottom && !l.show_right);
        assert_eq!(l.modern_top, Rect::new(14, 12, 972, 38));
        assert_eq!(l.modern_bottom.w, 680);
        assert_eq!(l.modern_bottom.x, 160);
        assert_eq!(l.modern_bottom.y, 600 - 90 - 18);
        assert!(l.sub_margin_y > 100);

        let mid = compute_layout(LayoutInput {
            width: 1000,
            height: 600,
            playlist_width: 280,
            playlist_visible: false,
            fullscreen: true,
            maximized: false,
            fs_top: false,
            fs_bottom: false,
            fs_right: false,
            fs_pin: false,
            ui_style: UiStyle::Modern,
            modern_hud_visible: true,
            modern_top_slide: 0.0,
            modern_bottom_slide: 0.5,
        });
        assert!(!mid.show_modern_top && mid.show_modern_bottom);
        assert!(mid.modern_bottom.y > l.modern_bottom.y);

        let hidden = compute_layout(LayoutInput {
            width: 1000,
            height: 600,
            playlist_width: 280,
            playlist_visible: false,
            fullscreen: true,
            maximized: false,
            fs_top: false,
            fs_bottom: false,
            fs_right: false,
            fs_pin: false,
            ui_style: UiStyle::Modern,
            modern_hud_visible: false,
            modern_top_slide: 0.0,
            modern_bottom_slide: 0.0,
        });
        assert!(!hidden.show_modern_top && !hidden.show_modern_bottom);
        assert_eq!(hidden.sub_margin_y, 28);

        let pl = compute_layout(LayoutInput {
            width: 1000,
            height: 600,
            playlist_width: 280,
            playlist_visible: true,
            fullscreen: false,
            maximized: false,
            fs_top: false,
            fs_bottom: false,
            fs_right: false,
            fs_pin: false,
            ui_style: UiStyle::Modern,
            modern_hud_visible: true,
            modern_top_slide: 1.0,
            modern_bottom_slide: 1.0,
        });
        assert!(pl.show_right);
        assert_eq!(pl.playlist, Rect::new(708, 58, 280, 528));
        assert!(pl.modern_bottom.x + pl.modern_bottom.w < pl.playlist.x);
    }

    #[test]
    fn test_modern_fs_edge_state() {
        assert_eq!(
            modern_fs_edge_state(500, 500, 1920, 1080, false, false, false, false),
            (false, false)
        );
        assert_eq!(
            modern_fs_edge_state(500, 1060, 1920, 1080, false, false, false, false),
            (false, true)
        );
        // Hysteresis keeps bottom bar visible while pointer is inside deck zone
        assert_eq!(
            modern_fs_edge_state(500, 960, 1920, 1080, false, true, false, false),
            (false, true)
        );
        // Moving away hides bottom bar
        assert_eq!(
            modern_fs_edge_state(500, 600, 1920, 1080, false, true, false, false),
            (false, false)
        );
        // Top trigger & busy hold
        assert_eq!(
            modern_fs_edge_state(500, 10, 1920, 1080, false, false, false, false),
            (true, false)
        );
        assert_eq!(
            modern_fs_edge_state(500, 500, 1920, 1080, false, false, false, true),
            (false, true)
        );
    }
}
