//! Playlist panel built on `gtk::ListView` + `gio::ListStore` for smooth 10,000+ row recycling.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;

use glib::Object;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;

use crate::prober::DurationProber;
use crate::skin;
use crate::util::{fmt_time, is_url, natural_cmp, title_of};
use crate::widgets::IconButton;

pub const ROW_H: i32 = 22;
pub const HEADER_H: i32 = 26;
pub const FOOTER_H: i32 = 27;

#[derive(Debug, Clone)]
pub struct PlaylistEntry {
    pub id: u64,
    pub path: String,
    pub title: String,
    pub duration: f64,
}

mod imp {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    pub struct PlaylistRowObject {
        pub id: Cell<u64>,
        pub index: Cell<u32>,
        pub path: RefCell<String>,
        pub title: RefCell<String>,
        pub duration: Cell<f64>,
        pub is_current: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PlaylistRowObject {
        const NAME: &'static str = "OutplayerPlaylistRowObject";
        type Type = super::PlaylistRowObject;
        type ParentType = Object;
    }

    impl ObjectImpl for PlaylistRowObject {}
}

glib::wrapper! {
    pub struct PlaylistRowObject(ObjectSubclass<imp::PlaylistRowObject>);
}

impl PlaylistRowObject {
    pub fn new(
        id: u64,
        index: u32,
        path: &str,
        title: &str,
        duration: f64,
        is_current: bool,
    ) -> Self {
        let obj: Self = Object::new();
        let i = obj.imp();
        i.id.set(id);
        i.index.set(index);
        *i.path.borrow_mut() = path.to_string();
        *i.title.borrow_mut() = title.to_string();
        i.duration.set(duration);
        i.is_current.set(is_current);
        obj
    }

    pub fn id(&self) -> u64 {
        self.imp().id.get()
    }

    pub fn path(&self) -> String {
        self.imp().path.borrow().clone()
    }

    pub fn title(&self) -> String {
        self.imp().title.borrow().clone()
    }

    pub fn duration(&self) -> f64 {
        self.imp().duration.get()
    }

    pub fn set_duration(&self, d: f64) {
        self.imp().duration.set(d);
    }

    pub fn is_current(&self) -> bool {
        self.imp().is_current.get()
    }

    pub fn set_current(&self, cur: bool) {
        self.imp().is_current.set(cur);
    }

    pub fn index(&self) -> u32 {
        self.imp().index.get()
    }

    pub fn set_index(&self, idx: u32) {
        self.imp().index.set(idx);
    }
}

struct TextButton {
    widget: gtk4::DrawingArea,
    width: i32,
    hover: Cell<bool>,
    ui_style: Cell<skin::UiStyle>,
    on_click: RefCell<Option<Box<dyn Fn()>>>,
}

impl TextButton {
    fn new(text: &str) -> Rc<Self> {
        let widget = gtk4::DrawingArea::new();
        let font = skin::ui_font(12, false);
        let layout = widget.create_pango_layout(Some(text));
        layout.set_font_description(Some(&font));
        let (lw, _) = layout.pixel_size();
        let width = lw + 20;
        widget.set_content_width(width);
        widget.set_content_height(FOOTER_H - 1);
        widget.set_size_request(width, FOOTER_H - 1);
        widget.set_can_focus(false);
        widget.set_focusable(false);

        let label = text.to_string();
        let this = Rc::new(Self {
            widget,
            width,
            hover: Cell::new(false),
            ui_style: Cell::new(skin::UiStyle::Classic),
            on_click: RefCell::new(None),
        });
        let d = Rc::clone(&this);
        this.widget.set_draw_func(move |_, cr, w, h| {
            let wf = f64::from(w);
            let hf = f64::from(h);
            let hover = d.hover.get();
            if d.ui_style.get() == skin::UiStyle::Modern {
                if hover {
                    skin::fill_rounded_rect(
                        cr,
                        3.0,
                        3.0,
                        (wf - 6.0).max(0.0),
                        (hf - 6.0).max(0.0),
                        7.0,
                        skin::MODERN_PILL_HOVER,
                    );
                }
            } else {
                skin::fill_rect(
                    cr,
                    0.0,
                    0.0,
                    wf,
                    hf,
                    if hover { skin::BG_HOVER } else { skin::BG },
                );
            }
            let font = if d.ui_style.get() == skin::UiStyle::Modern {
                skin::modern_ui_font(12, pango::Weight::Medium)
            } else {
                skin::ui_font(12, false)
            };
            let lo = skin::make_layout(cr, &label, &font);
            skin::draw_text_center(
                cr,
                &lo,
                0.0,
                0.0,
                wf,
                hf,
                if hover { skin::TEXT_BRIGHT } else { skin::TEXT },
            );
        });

        let motion = gtk4::EventControllerMotion::new();
        let me = Rc::clone(&this);
        motion.connect_enter(move |_, _, _| {
            me.hover.set(true);
            me.widget.queue_draw();
        });
        let ml = Rc::clone(&this);
        motion.connect_leave(move |_| {
            ml.hover.set(false);
            ml.widget.queue_draw();
        });
        this.widget.add_controller(motion);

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

    fn on_click<F: Fn() + 'static>(&self, f: F) {
        *self.on_click.borrow_mut() = Some(Box::new(f));
    }

    fn set_ui_style(&self, style: skin::UiStyle) {
        if self.ui_style.replace(style) != style {
            self.widget.queue_draw();
        }
    }
}

/// Pure-Rust step calculation (Bug #15 fix: handles `current_row == None` cleanly).
pub fn compute_step(
    count: usize,
    current_row: Option<usize>,
    direction: isize,
    repeat: &str,
    shuffle: bool,
) -> Option<usize> {
    if count == 0 {
        return None;
    }
    if shuffle && count > 1 {
        let pick = fastrand::usize(0..count);
        if let Some(cur) = current_row
            && pick == cur
        {
            return Some((pick + 1) % count);
        }
        return Some(pick);
    }
    let cur = match current_row {
        Some(r) => r as isize,
        None => {
            return if direction >= 0 {
                Some(0)
            } else {
                Some(count - 1)
            };
        }
    };
    let nxt = cur + direction;
    if nxt >= 0 && (nxt as usize) < count {
        return Some(nxt as usize);
    }
    if repeat == "all" {
        return Some(nxt.rem_euclid(count as isize) as usize);
    }
    None
}

#[derive(Default)]
struct Callbacks {
    play_row: Option<Box<dyn Fn(usize)>>,
    add_files: Option<Box<dyn Fn()>>,
    add_folder: Option<Box<dyn Fn()>>,
    add_url: Option<Box<dyn Fn()>>,
    close: Option<Box<dyn Fn()>>,
    repeat_click: Option<Box<dyn Fn()>>,
    shuffle_click: Option<Box<dyn Fn()>>,
    changed: Option<Box<dyn Fn()>>,
    menu_closed: Option<Box<dyn Fn()>>,
}

pub struct PlaylistPanel {
    pub widget: gtk4::Overlay,
    inner_box: gtk4::Box,
    glass_bg: gtk4::DrawingArea,
    header_draw: gtk4::DrawingArea,
    footer_bg: gtk4::DrawingArea,
    close_btn: Rc<IconButton>,
    footer_box: gtk4::Fixed,
    add_btn: Rc<TextButton>,
    del_btn: Rc<TextButton>,
    sort_btn: Rc<TextButton>,
    pub repeat_btn: Rc<IconButton>,
    pub shuffle_btn: Rc<IconButton>,
    pub list_view: gtk4::ListView,
    scrolled: gtk4::ScrolledWindow,
    store: gio::ListStore,
    selection: gtk4::MultiSelection,
    entries: RefCell<Vec<PlaylistEntry>>,
    durations_cache: RefCell<HashMap<String, f64>>,
    current_id: Cell<Option<u64>>,
    next_id: Cell<u64>,
    prober: RefCell<DurationProber>,
    repeat_mode: RefCell<String>,
    ui_style: Cell<skin::UiStyle>,
    callbacks: RefCell<Callbacks>,
    active_popover: RefCell<Option<gtk4::PopoverMenu>>,
    last_footer_w: Cell<i32>,
}

impl PlaylistPanel {
    pub fn new() -> Rc<Self> {
        let widget = gtk4::Overlay::new();
        widget.set_can_focus(false);
        widget.set_focusable(false);
        widget.set_overflow(gtk4::Overflow::Hidden);

        let glass_bg = gtk4::DrawingArea::new();
        glass_bg.set_can_target(false);
        glass_bg.set_can_focus(false);
        glass_bg.set_focusable(false);
        widget.set_child(Some(&glass_bg));

        let inner_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        inner_box.set_can_focus(false);
        inner_box.set_focusable(false);
        widget.add_overlay(&inner_box);
        widget.set_measure_overlay(&inner_box, false);

        // Header
        let header_box = gtk4::Overlay::new();
        header_box.set_size_request(-1, HEADER_H + 1);
        let header_draw = gtk4::DrawingArea::new();
        header_draw.set_content_height(HEADER_H + 1);
        header_draw.set_size_request(-1, HEADER_H + 1);
        let close_btn = IconButton::new(
            "close",
            26,
            HEADER_H,
            "Close playlist (F6)",
            Some(skin::ICON_DIM),
        );
        close_btn.set_flat(true);
        close_btn.widget.set_halign(gtk4::Align::End);
        close_btn.widget.set_valign(gtk4::Align::Start);
        header_box.set_child(Some(&header_draw));
        header_box.add_overlay(&close_btn.widget);

        // ListView
        let store = gio::ListStore::new::<PlaylistRowObject>();
        let selection = gtk4::MultiSelection::new(Some(store.clone()));
        let factory = gtk4::SignalListItemFactory::new();

        factory.connect_setup(|_, obj| {
            let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
                return;
            };
            let da = gtk4::DrawingArea::new();
            da.set_content_height(ROW_H);
            da.set_size_request(-1, ROW_H);
            item.set_child(Some(&da));
        });

        let list_view = gtk4::ListView::new(Some(selection.clone()), Some(factory.clone()));
        list_view.add_css_class("outplayer-playlist");
        list_view.set_single_click_activate(false);

        let scrolled = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .vexpand(true)
            .hexpand(true)
            .child(&list_view)
            .build();

        // Footer (Overlay prevents footer_bg from locking minimum width)
        let footer_overlay = gtk4::Overlay::new();
        footer_overlay.set_size_request(0, FOOTER_H);
        footer_overlay.set_overflow(gtk4::Overflow::Hidden);
        let footer_bg = gtk4::DrawingArea::new();
        footer_bg.set_content_height(FOOTER_H);
        footer_bg.set_size_request(0, FOOTER_H);
        footer_bg.set_hexpand(true);
        footer_overlay.set_child(Some(&footer_bg));

        let footer_box = gtk4::Fixed::new();
        footer_box.set_size_request(0, FOOTER_H);
        footer_box.set_overflow(gtk4::Overflow::Hidden);
        footer_overlay.add_overlay(&footer_box);
        footer_overlay.set_measure_overlay(&footer_box, false);

        let add_btn = TextButton::new("Add");
        let del_btn = TextButton::new("Del");
        let sort_btn = TextButton::new("Sort");
        let repeat_btn = IconButton::new(
            "repeat",
            28,
            FOOTER_H - 1,
            "Repeat: off",
            Some(skin::ICON_DIM),
        );
        let shuffle_btn =
            IconButton::new("shuffle", 28, FOOTER_H - 1, "Shuffle", Some(skin::ICON_DIM));

        let mut fx = 0.0;
        for b in [&add_btn, &del_btn, &sort_btn] {
            footer_box.put(&b.widget, fx, 1.0);
            fx += f64::from(b.width + 1);
        }
        footer_box.put(&repeat_btn.widget, 0.0, 1.0);
        footer_box.put(&shuffle_btn.widget, 0.0, 1.0);

        inner_box.append(&header_box);
        inner_box.append(&scrolled);
        inner_box.append(&footer_overlay);

        let (prober, probe_rx) = DurationProber::new();

        let this = Rc::new(Self {
            widget,
            inner_box,
            glass_bg,
            header_draw,
            footer_bg,
            close_btn,
            footer_box,
            add_btn,
            del_btn,
            sort_btn,
            repeat_btn,
            shuffle_btn,
            list_view,
            scrolled,
            store,
            selection,
            entries: RefCell::new(Vec::new()),
            durations_cache: RefCell::new(HashMap::new()),
            current_id: Cell::new(None),
            next_id: Cell::new(1),
            prober: RefCell::new(prober),
            repeat_mode: RefCell::new("off".to_string()),
            ui_style: Cell::new(skin::UiStyle::Classic),
            callbacks: RefCell::new(Callbacks::default()),
            active_popover: RefCell::new(None),
            last_footer_w: Cell::new(0),
        });

        let g_this = Rc::clone(&this);
        this.glass_bg.set_draw_func(move |_, cr, w, h| {
            let wf = f64::from(w);
            let hf = f64::from(h);
            if g_this.ui_style.get() == skin::UiStyle::Modern {
                skin::draw_glass_surface(
                    cr,
                    0.0,
                    0.0,
                    wf,
                    hf,
                    18.0,
                    skin::MODERN_GLASS_DRAWER_BG,
                    0.2,
                );
            } else {
                skin::fill_rect(cr, 0.0, 0.0, wf, hf, skin::PANEL);
            }
        });

        // Header painting
        let h_this = Rc::clone(&this);
        this.header_draw.set_draw_func(move |_, cr, w, _h| {
            let wf = f64::from(w);
            let modern = h_this.ui_style.get() == skin::UiStyle::Modern;
            let font = if modern {
                skin::modern_hud_font(13, pango::Weight::Medium)
            } else {
                skin::ui_font(12, false)
            };
            let label = "Playlist";
            let lbl_lo = skin::make_layout(cr, label, &font);
            let label_w = skin::text_width(&lbl_lo) + 24.0;
            if modern {
                skin::fill_rect(
                    cr,
                    10.0,
                    f64::from(HEADER_H),
                    (wf - 20.0).max(0.0),
                    1.0,
                    skin::Color::rgba(255, 255, 255, 28),
                );
                skin::draw_text_vcenter(
                    cr,
                    &lbl_lo,
                    14.0,
                    0.0,
                    f64::from(HEADER_H),
                    skin::MODERN_TEXT,
                );
            } else {
                skin::fill_rect(cr, 0.0, 0.0, wf, f64::from(HEADER_H), skin::BG);
                skin::fill_rect(cr, 0.0, f64::from(HEADER_H), wf, 1.0, skin::LINE);
                skin::fill_rect(cr, 0.0, 0.0, label_w, f64::from(HEADER_H), skin::PANEL);
                skin::fill_rect(cr, 0.0, f64::from(HEADER_H - 2), label_w, 2.0, skin::ACCENT);
                skin::fill_rect(cr, label_w, 0.0, 1.0, f64::from(HEADER_H), skin::LINE);
                skin::draw_text_center(
                    cr,
                    &lbl_lo,
                    0.0,
                    0.0,
                    label_w,
                    f64::from(HEADER_H - 1),
                    skin::TEXT_BRIGHT,
                );
            }

            let entries = h_this.entries.borrow();
            let count = entries.len();
            if count > 0 {
                let total: f64 = entries.iter().map(|e| e.duration).sum();
                let mut info = format!("{count} item{}", if count == 1 { "" } else { "s" });
                if total > 0.0 {
                    info.push_str(&format!("  ·  {}", fmt_time(total)));
                }
                let info_font = if modern {
                    skin::modern_ui_font(11, pango::Weight::Medium)
                } else {
                    skin::ui_font(11, false)
                };
                let info_lo = skin::make_layout(cr, &info, &info_font);
                skin::draw_text_vcenter(
                    cr,
                    &info_lo,
                    if modern {
                        label_w + 4.0
                    } else {
                        label_w + 10.0
                    },
                    0.0,
                    f64::from(HEADER_H - 1),
                    if modern {
                        skin::MODERN_TEXT_DIM
                    } else {
                        skin::TEXT_DIM
                    },
                );
            }
        });

        // Footer background dividers
        let add_w = this.add_btn.width;
        let del_w = this.del_btn.width;
        let sort_w = this.sort_btn.width;
        let fb_this = Rc::clone(&this);
        this.footer_bg.set_draw_func(move |_, cr, w, h| {
            let wf = f64::from(w);
            let hf = f64::from(h);
            if fb_this.ui_style.get() == skin::UiStyle::Modern {
                skin::fill_rect(
                    cr,
                    10.0,
                    0.0,
                    (wf - 20.0).max(0.0),
                    1.0,
                    skin::Color::rgba(255, 255, 255, 28),
                );
                return;
            }
            skin::fill_rect(cr, 0.0, 0.0, wf, hf, skin::BG);
            skin::fill_rect(cr, 0.0, 0.0, wf, 1.0, skin::LINE);
            let mut x = 0;
            for bw in [add_w, del_w, sort_w] {
                x += bw;
                skin::fill_rect(
                    cr,
                    f64::from(x),
                    1.0,
                    1.0,
                    f64::from(FOOTER_H - 1),
                    skin::LINE,
                );
                x += 1;
            }
        });

        // Factory bind (+ internal drag-reordering controllers)
        let f_this = Rc::clone(&this);
        factory.connect_bind(move |_, obj| {
            let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
                return;
            };
            let Some(row_obj) = item.item().and_downcast::<PlaylistRowObject>() else {
                return;
            };
            let Some(da) = item.child().and_downcast::<gtk4::DrawingArea>() else {
                return;
            };
            let path = row_obj.path();
            da.set_tooltip_text(Some(&path));
            let row_clone = row_obj.clone();
            let this_ref = Rc::clone(&f_this);
            da.set_draw_func(move |_, cr, w, h| {
                let wf = f64::from(w);
                let hf = f64::from(h);
                let cur = this_ref.current_id.get() == Some(row_clone.id());
                let modern = this_ref.ui_style.get() == skin::UiStyle::Modern;
                let accent = if modern { skin::WHITE } else { skin::ACCENT };
                if cur && modern {
                    skin::fill_rounded_rect(
                        cr,
                        2.0,
                        4.0,
                        2.5,
                        (hf - 8.0).max(4.0),
                        1.25,
                        skin::WHITE,
                    );
                }
                let font = if modern {
                    skin::modern_ui_font(
                        12,
                        if cur {
                            pango::Weight::Semibold
                        } else {
                            pango::Weight::Normal
                        },
                    )
                } else {
                    skin::ui_font(12, false)
                };
                let mut right = wf - 8.0;
                let dur = row_clone.duration();
                if dur > 0.0 {
                    let dur_text = fmt_time(dur);
                    let dur_lo = skin::make_layout(cr, &dur_text, &font);
                    let dw = skin::text_width(&dur_lo);
                    skin::draw_text_vcenter(
                        cr,
                        &dur_lo,
                        right - dw,
                        0.0,
                        hf,
                        if cur { accent } else { skin::TEXT_DIM },
                    );
                    right -= dw + 10.0;
                }
                let idx_num = row_clone.index() + 1;
                let num_text = format!("{idx_num}.");
                let num_lo = skin::make_layout(cr, &num_text, &font);
                let ref_lo = skin::make_layout(cr, "00.", &font);
                let num_w = skin::text_width(&ref_lo).max(skin::text_width(&num_lo));
                skin::draw_text_right_vcenter(
                    cr,
                    &num_lo,
                    8.0,
                    0.0,
                    num_w,
                    hf,
                    if cur { accent } else { skin::TEXT_DIM },
                );
                let left = 8.0 + num_w + 7.0;
                let title = row_clone.title();
                let room = (right - left).max(10.0);
                let t_lo = skin::make_layout(cr, &format!("\u{200E}{title}"), &font);
                t_lo.set_auto_dir(false);
                t_lo.set_alignment(pango::Alignment::Left);
                t_lo.set_width((room * f64::from(pango::SCALE)) as i32);
                t_lo.set_ellipsize(pango::EllipsizeMode::End);
                t_lo.set_single_paragraph_mode(true);
                skin::draw_text_vcenter(
                    cr,
                    &t_lo,
                    left,
                    0.0,
                    hf,
                    if cur {
                        accent
                    } else if modern {
                        skin::MODERN_TEXT
                    } else {
                        skin::TEXT
                    },
                );
            });
            // Drag-source for internal row reordering
            let drag = gtk4::DragSource::new();
            drag.set_actions(gdk4::DragAction::MOVE);
            let row_src = row_obj.clone();
            drag.connect_prepare(move |_, _, _| {
                let payload = format!("outplayer-pl-row:{}", row_src.index());
                Some(gdk4::ContentProvider::for_value(&payload.to_value()))
            });
            da.add_controller(drag);

            let drop_t = gtk4::DropTarget::new(String::static_type(), gdk4::DragAction::MOVE);
            let row_dst = row_obj.clone();
            let this_drop = Rc::clone(&f_this);
            drop_t.connect_drop(move |_, val, _, _| {
                if let Ok(s) = val.get::<String>()
                    && let Some(rest) = s.strip_prefix("outplayer-pl-row:")
                    && let Ok(from) = rest.parse::<usize>()
                {
                    let to = row_dst.index() as usize;
                    this_drop.move_row(from, to);
                    return true;
                }
                false
            });
            da.add_controller(drop_t);
            da.queue_draw();
        });

        // Double-click / activate row
        let act_this = Rc::clone(&this);
        this.list_view.connect_activate(move |_, pos| {
            if let Some(cb) = act_this.callbacks.borrow().play_row.as_ref() {
                cb(pos as usize);
            }
        });

        // Buttons
        let cb_close = Rc::clone(&this);
        this.close_btn.on_click(move || {
            if let Some(cb) = cb_close.callbacks.borrow().close.as_ref() {
                cb();
            }
        });
        let cb_rep = Rc::clone(&this);
        this.repeat_btn.on_click(move || {
            if let Some(cb) = cb_rep.callbacks.borrow().repeat_click.as_ref() {
                cb();
            }
        });
        let cb_shuf = Rc::clone(&this);
        this.shuffle_btn.on_click(move || {
            if let Some(cb) = cb_shuf.callbacks.borrow().shuffle_click.as_ref() {
                cb();
            }
        });
        let cb_add = Rc::clone(&this);
        this.add_btn.on_click(move || cb_add.show_add_menu());
        let cb_del = Rc::clone(&this);
        this.del_btn.on_click(move || cb_del.show_del_menu());
        let cb_sort = Rc::clone(&this);
        this.sort_btn.on_click(move || cb_sort.show_sort_menu());

        // Right-click context menu on list view
        let rclick = gtk4::GestureClick::new();
        rclick.set_button(3);
        let rc_this = Rc::clone(&this);
        rclick.connect_pressed(move |_, _, x, y| {
            let row_opt = rc_this.row_at_y(y);
            rc_this.show_context_menu(x, y, row_opt);
        });
        this.list_view.add_controller(rclick);

        // Keyboard handling inside playlist list view
        let kc = gtk4::EventControllerKey::new();
        let k_this = Rc::clone(&this);
        kc.connect_key_pressed(move |_, key, _code, state| {
            let ctrl = state.contains(gdk4::ModifierType::CONTROL_MASK);
            let alt = state.contains(gdk4::ModifierType::ALT_MASK);
            match key {
                gdk4::Key::Return | gdk4::Key::KP_Enter if !ctrl && !alt => {
                    if let Some(r) = k_this.first_selected_row()
                        && let Some(cb) = k_this.callbacks.borrow().play_row.as_ref()
                    {
                        cb(r);
                    }
                    glib::Propagation::Stop
                }
                gdk4::Key::Delete => {
                    k_this.remove_selected();
                    glib::Propagation::Stop
                }
                gdk4::Key::Escape => {
                    k_this.selection.unselect_all();
                    if let Some(cb) = k_this.callbacks.borrow().menu_closed.as_ref() {
                        cb();
                    }
                    glib::Propagation::Stop
                }
                gdk4::Key::a | gdk4::Key::A if ctrl && !alt => {
                    k_this.selection.select_all();
                    glib::Propagation::Stop
                }
                gdk4::Key::Up
                | gdk4::Key::Down
                | gdk4::Key::Home
                | gdk4::Key::End
                | gdk4::Key::Page_Up
                | gdk4::Key::Page_Down
                    if !ctrl && !alt =>
                {
                    glib::Propagation::Proceed
                }
                _ => glib::Propagation::Proceed,
            }
        });
        this.list_view.add_controller(kc);

        // Duration probe results receiver
        let weak = Rc::downgrade(&this);
        glib::spawn_future_local(async move {
            while let Ok((generation, path, dur)) = probe_rx.recv().await {
                let Some(this) = weak.upgrade() else {
                    break;
                };
                if this.prober.borrow().generation() == generation {
                    this.set_duration(&path, dur);
                }
            }
        });

        this
    }

    pub fn relayout_footer(&self, width: i32) {
        let w = width.max(1);
        if self.last_footer_w.replace(w) == w {
            return;
        }
        self.footer_box
            .move_(&self.shuffle_btn.widget, f64::from(w - 28), 1.0);
        self.footer_box
            .move_(&self.repeat_btn.widget, f64::from(w - 57), 1.0);
    }

    pub fn move_row(&self, from: usize, to: usize) {
        {
            let mut entries = self.entries.borrow_mut();
            move_vec_item(&mut entries, from, to);
        }
        self.rebuild_store_keeping_current();
        self.refresh();
    }

    fn row_at_y(&self, y: f64) -> Option<usize> {
        let row = (y / f64::from(ROW_H)) as usize;
        if row < self.entries.borrow().len() {
            Some(row)
        } else {
            None
        }
    }

    fn first_selected_row(&self) -> Option<usize> {
        let bs = self.selection.selection();
        if bs.is_empty() {
            None
        } else {
            Some(bs.minimum() as usize)
        }
    }

    pub fn count(&self) -> usize {
        self.entries.borrow().len()
    }

    pub fn path(&self, row: usize) -> Option<String> {
        self.entries.borrow().get(row).map(|e| e.path.clone())
    }

    pub fn paths(&self) -> Vec<String> {
        self.entries
            .borrow()
            .iter()
            .map(|e| e.path.clone())
            .collect()
    }

    pub fn current_row(&self) -> Option<usize> {
        let cid = self.current_id.get()?;
        self.entries.borrow().iter().position(|e| e.id == cid)
    }

    pub fn set_items(&self, paths: &[String]) {
        self.prober.borrow().clear();
        self.current_id.set(None);
        let mut new_entries = Vec::with_capacity(paths.len());
        let mut objs = Vec::with_capacity(paths.len());
        let dcache = self.durations_cache.borrow();
        let mut to_probe = Vec::new();
        for (i, path) in paths.iter().enumerate() {
            let id = self.next_id.get();
            self.next_id.set(id + 1);
            let title = title_of(path);
            let dur = dcache.get(path).copied().unwrap_or(0.0);
            if dur <= 0.0 && !is_url(path) {
                to_probe.push(path.clone());
            }
            new_entries.push(PlaylistEntry {
                id,
                path: path.clone(),
                title: title.clone(),
                duration: dur,
            });
            objs.push(PlaylistRowObject::new(
                id, i as u32, path, &title, dur, false,
            ));
        }
        drop(dcache);
        *self.entries.borrow_mut() = new_entries;
        self.store.splice(0, self.store.n_items(), &objs);
        if !to_probe.is_empty() {
            self.prober.borrow().enqueue(&to_probe, false);
        }
        self.refresh();
    }

    /// Appends paths using batched `splice` so 10,000 entries insert in milliseconds.
    pub fn add(&self, paths: &[String]) -> usize {
        let first = self.entries.borrow().len();
        let mut objs = Vec::with_capacity(paths.len());
        let mut to_probe = Vec::new();
        {
            let mut entries = self.entries.borrow_mut();
            let dcache = self.durations_cache.borrow();
            entries.reserve(paths.len());
            for (offset, path) in paths.iter().enumerate() {
                let id = self.next_id.get();
                self.next_id.set(id + 1);
                let title = title_of(path);
                let dur = dcache.get(path).copied().unwrap_or(0.0);
                if dur <= 0.0 && !is_url(path) {
                    to_probe.push(path.clone());
                }
                entries.push(PlaylistEntry {
                    id,
                    path: path.clone(),
                    title: title.clone(),
                    duration: dur,
                });
                objs.push(PlaylistRowObject::new(
                    id,
                    (first + offset) as u32,
                    path,
                    &title,
                    dur,
                    false,
                ));
            }
        }
        self.store.splice(first as u32, 0, &objs);
        if !to_probe.is_empty() {
            self.prober.borrow().enqueue(&to_probe, false);
        }
        self.refresh();
        first
    }

    pub fn set_current(&self, row: Option<usize>) {
        let prev_row = self.current_row();
        let id = row.and_then(|r| self.entries.borrow().get(r).map(|e| e.id));
        self.current_id.set(id);
        // O(1) update: notify only the previously active and newly active rows.
        if let Some(pr) = prev_row
            && Some(pr) != row
            && let Some(obj) = self
                .store
                .item(pr as u32)
                .and_downcast::<PlaylistRowObject>()
        {
            obj.set_current(false);
            self.store.items_changed(pr as u32, 1, 1);
        }
        if let Some(r) = row {
            if let Some(obj) = self
                .store
                .item(r as u32)
                .and_downcast::<PlaylistRowObject>()
            {
                obj.set_current(true);
                self.store.items_changed(r as u32, 1, 1);
            }
            let vadj = self.scrolled.vadjustment();
            let top = f64::from(r as i32 * ROW_H);
            let bot = top + f64::from(ROW_H);
            let cur = vadj.value();
            let page = vadj.page_size();
            if page > 0.0 {
                if top < cur {
                    vadj.set_value(top);
                } else if bot > cur + page {
                    vadj.set_value(bot - page);
                }
            }
        }
        self.header_draw.queue_draw();
    }

    pub fn set_duration(&self, path: &str, duration: f64) {
        if !duration.is_finite() || duration <= 0.0 {
            return;
        }
        self.durations_cache
            .borrow_mut()
            .insert(path.to_string(), duration);
        let mut changed = false;
        {
            let mut entries = self.entries.borrow_mut();
            for (idx, e) in entries.iter_mut().enumerate() {
                if e.path == path && e.duration <= 0.0 {
                    e.duration = duration;
                    if let Some(obj) = self
                        .store
                        .item(idx as u32)
                        .and_downcast::<PlaylistRowObject>()
                    {
                        obj.set_duration(duration);
                    }
                    changed = true;
                }
            }
        }
        if changed {
            self.header_draw.queue_draw();
        }
    }

    pub fn remove_selected(&self) {
        let bs = self.selection.selection();
        if bs.is_empty() {
            return;
        }
        let mut remove_set = HashSet::new();
        let (mut iter, mut first) = gtk4::BitsetIter::init_first(&bs).unzip();
        while let (Some(it), Some(pos)) = (iter.as_mut(), first) {
            remove_set.insert(pos as usize);
            first = it.next();
        }
        let cur_id = self.current_id.get();
        let mut entries = self.entries.borrow_mut();
        let mut idx = 0_usize;
        entries.retain(|e| {
            let keep = !remove_set.contains(&idx);
            if !keep && Some(e.id) == cur_id {
                self.current_id.set(None);
            }
            idx += 1;
            keep
        });
        drop(entries);
        self.rebuild_store_keeping_current();
        self.refresh();
    }

    pub fn remove_missing(&self) {
        let cur_id = self.current_id.get();
        let mut entries = self.entries.borrow_mut();
        entries.retain(|e| {
            let keep = is_url(&e.path) || Path::new(&e.path).exists();
            if !keep && Some(e.id) == cur_id {
                self.current_id.set(None);
            }
            keep
        });
        drop(entries);
        self.rebuild_store_keeping_current();
        self.refresh();
    }

    pub fn remove_duplicates(&self) {
        let cur_id = self.current_id.get();
        let mut seen = HashSet::new();
        let mut entries = self.entries.borrow_mut();
        entries.retain(|e| {
            if seen.insert(e.path.clone()) {
                true
            } else {
                // Bug #14 fix: only clear current if this exact item ID is being removed.
                if Some(e.id) == cur_id {
                    self.current_id.set(None);
                }
                false
            }
        });
        drop(entries);
        self.rebuild_store_keeping_current();
        self.refresh();
    }

    pub fn clear(&self) {
        self.prober.borrow().clear();
        self.entries.borrow_mut().clear();
        self.current_id.set(None);
        self.store.remove_all();
        self.refresh();
    }

    pub fn sort_by(&self, key: &str) {
        {
            let mut entries = self.entries.borrow_mut();
            match key {
                "name" => entries.sort_by(|a, b| natural_cmp(&a.title, &b.title)),
                "path" => entries.sort_by(|a, b| natural_cmp(&a.path, &b.path)),
                "duration" => entries.sort_by(|a, b| {
                    a.duration
                        .partial_cmp(&b.duration)
                        .unwrap_or(std::cmp::Ordering::Equal)
                }),
                "reverse" => entries.reverse(),
                "random" => fastrand::shuffle(&mut entries),
                _ => return,
            }
        }
        // Bug #14 fix: `current_id` stays attached to the exact entry across any sort!
        self.rebuild_store_keeping_current();
        self.refresh();
    }

    fn rebuild_store_keeping_current(&self) {
        let entries = self.entries.borrow();
        let cur_id = self.current_id.get();
        let objs: Vec<PlaylistRowObject> = entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                PlaylistRowObject::new(
                    e.id,
                    i as u32,
                    &e.path,
                    &e.title,
                    e.duration,
                    Some(e.id) == cur_id,
                )
            })
            .collect();
        self.store.splice(0, self.store.n_items(), &objs);
    }

    pub fn step(&self, direction: isize, repeat: &str, shuffle: bool) -> Option<usize> {
        compute_step(self.count(), self.current_row(), direction, repeat, shuffle)
    }

    pub fn set_modes(&self, repeat: &str, shuffle: bool) {
        *self.repeat_mode.borrow_mut() = repeat.to_string();
        self.repeat_btn.set_checked(repeat != "off");
        let tip = match repeat {
            "one" => "Repeat: current file",
            "all" => "Repeat: playlist",
            _ => "Repeat: off",
        };
        self.repeat_btn.set_tooltip(tip);
        self.shuffle_btn.set_checked(shuffle);
    }

    fn refresh(&self) {
        self.header_draw.queue_draw();
        if let Some(cb) = self.callbacks.borrow().changed.as_ref() {
            cb();
        }
    }

    pub fn shutdown(&self) {
        self.prober.borrow_mut().shutdown();
    }

    // -- callbacks registration ----------------------------------------------------------------
    pub fn set_ui_style(&self, style: skin::UiStyle) {
        if self.ui_style.replace(style) == style {
            return;
        }
        let modern = style == skin::UiStyle::Modern;
        if modern {
            self.list_view.add_css_class("modern-glass");
            self.scrolled.add_css_class("modern-glass-scroll");
            self.inner_box.set_margin_top(4);
            self.inner_box.set_margin_bottom(4);
            self.inner_box.set_margin_start(4);
            self.inner_box.set_margin_end(4);
        } else {
            self.list_view.remove_css_class("modern-glass");
            self.scrolled.remove_css_class("modern-glass-scroll");
            self.inner_box.set_margin_top(0);
            self.inner_box.set_margin_bottom(0);
            self.inner_box.set_margin_start(0);
            self.inner_box.set_margin_end(0);
        }
        self.close_btn.set_ui_style(style);
        self.repeat_btn.set_ui_style(style);
        self.shuffle_btn.set_ui_style(style);
        self.add_btn.set_ui_style(style);
        self.del_btn.set_ui_style(style);
        self.sort_btn.set_ui_style(style);
        self.glass_bg.queue_draw();
        self.header_draw.queue_draw();
        self.footer_bg.queue_draw();
        self.list_view.queue_draw();
    }

    pub fn on_play_row<F: Fn(usize) + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().play_row = Some(Box::new(f));
    }
    pub fn on_add_files<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().add_files = Some(Box::new(f));
    }
    pub fn on_add_folder<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().add_folder = Some(Box::new(f));
    }
    pub fn on_add_url<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().add_url = Some(Box::new(f));
    }
    pub fn on_close<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().close = Some(Box::new(f));
    }
    pub fn on_repeat_click<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().repeat_click = Some(Box::new(f));
    }
    pub fn on_shuffle_click<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().shuffle_click = Some(Box::new(f));
    }
    pub fn on_changed<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().changed = Some(Box::new(f));
    }
    pub fn on_menu_closed<F: Fn() + 'static>(&self, f: F) {
        self.callbacks.borrow_mut().menu_closed = Some(Box::new(f));
    }

    // -- popup menus ---------------------------------------------------------------------------
    fn attach_and_popup(
        self: &Rc<Self>,
        menu: &gio::Menu,
        group: &gio::SimpleActionGroup,
        anchor: &impl IsA<gtk4::Widget>,
        pos: gtk4::PositionType,
        rect: Option<&gdk4::Rectangle>,
    ) {
        let prev = self.active_popover.borrow_mut().take();
        if let Some(prev) = prev {
            prev.popdown();
            prev.unparent();
        }
        let popover = gtk4::PopoverMenu::from_model_full(menu, gtk4::PopoverMenuFlags::NESTED);
        popover.set_has_arrow(false);
        popover.set_offset(0, 0);
        popover.add_css_class("outplayer-menu");
        if self.ui_style.get() == skin::UiStyle::Modern {
            popover.add_css_class("outplayer-modern");
        }
        popover.set_position(pos);
        popover.insert_action_group("pl", Some(group));
        popover.set_parent(anchor);
        if let Some(r) = rect {
            popover.set_pointing_to(Some(r));
        }
        let weak = Rc::downgrade(self);
        popover.connect_closed(move |_| {
            if let Some(this) = weak.upgrade() {
                this.active_popover.borrow_mut().take();
                if let Some(cb) = this.callbacks.borrow().menu_closed.as_ref() {
                    cb();
                }
            }
        });
        *self.active_popover.borrow_mut() = Some(popover.clone());
        popover.popup();
    }

    fn show_add_menu(self: &Rc<Self>) {
        let menu = gio::Menu::new();
        let group = gio::SimpleActionGroup::new();
        let add = |label: &str, name: &str, f: Box<dyn Fn()>| {
            let act = gio::SimpleAction::new(name, None);
            act.connect_activate(move |_, _| f());
            group.add_action(&act);
            menu.append(Some(label), Some(&format!("pl.{name}")));
        };
        let t1 = Rc::clone(self);
        add(
            "Add Files...",
            "add_files",
            Box::new(move || {
                if let Some(cb) = t1.callbacks.borrow().add_files.as_ref() {
                    cb();
                }
            }),
        );
        let t2 = Rc::clone(self);
        add(
            "Add Folder...",
            "add_folder",
            Box::new(move || {
                if let Some(cb) = t2.callbacks.borrow().add_folder.as_ref() {
                    cb();
                }
            }),
        );
        let t3 = Rc::clone(self);
        add(
            "Add URL...",
            "add_url",
            Box::new(move || {
                if let Some(cb) = t3.callbacks.borrow().add_url.as_ref() {
                    cb();
                }
            }),
        );
        self.attach_and_popup(
            &menu,
            &group,
            &self.add_btn.widget,
            gtk4::PositionType::Top,
            None,
        );
    }

    fn show_del_menu(self: &Rc<Self>) {
        let menu = gio::Menu::new();
        let group = gio::SimpleActionGroup::new();
        let sec1 = gio::Menu::new();
        let sec2 = gio::Menu::new();
        let add = |target: &gio::Menu, label: &str, name: &str, f: Box<dyn Fn()>| {
            let act = gio::SimpleAction::new(name, None);
            act.connect_activate(move |_, _| f());
            group.add_action(&act);
            target.append(Some(label), Some(&format!("pl.{name}")));
        };
        let t1 = Rc::clone(self);
        add(
            &sec1,
            "Remove Selected",
            "rm_sel",
            Box::new(move || t1.remove_selected()),
        );
        let t2 = Rc::clone(self);
        add(
            &sec1,
            "Remove Missing Files",
            "rm_miss",
            Box::new(move || t2.remove_missing()),
        );
        let t3 = Rc::clone(self);
        add(
            &sec1,
            "Remove Duplicates",
            "rm_dup",
            Box::new(move || t3.remove_duplicates()),
        );
        let t4 = Rc::clone(self);
        add(
            &sec2,
            "Clear Playlist",
            "clear",
            Box::new(move || t4.clear()),
        );
        menu.append_section(None, &sec1);
        menu.append_section(None, &sec2);
        self.attach_and_popup(
            &menu,
            &group,
            &self.del_btn.widget,
            gtk4::PositionType::Top,
            None,
        );
    }

    fn show_sort_menu(self: &Rc<Self>) {
        let menu = gio::Menu::new();
        let group = gio::SimpleActionGroup::new();
        let sec1 = gio::Menu::new();
        let sec2 = gio::Menu::new();
        let add = |target: &gio::Menu, label: &str, name: &str, key: &'static str| {
            let act = gio::SimpleAction::new(name, None);
            let t = Rc::clone(self);
            act.connect_activate(move |_, _| t.sort_by(key));
            group.add_action(&act);
            target.append(Some(label), Some(&format!("pl.{name}")));
        };
        add(&sec1, "By Name", "sort_name", "name");
        add(&sec1, "By Path", "sort_path", "path");
        add(&sec1, "By Duration", "sort_dur", "duration");
        add(&sec2, "Reverse", "sort_rev", "reverse");
        add(&sec2, "Randomize", "sort_rand", "random");
        menu.append_section(None, &sec1);
        menu.append_section(None, &sec2);
        self.attach_and_popup(
            &menu,
            &group,
            &self.sort_btn.widget,
            gtk4::PositionType::Top,
            None,
        );
    }

    fn show_context_menu(self: &Rc<Self>, x: f64, y: f64, row_opt: Option<usize>) {
        let menu = gio::Menu::new();
        let group = gio::SimpleActionGroup::new();

        let add = |target: &gio::Menu, label: &str, name: &str, enabled: bool, f: Box<dyn Fn()>| {
            let act = gio::SimpleAction::new(name, None);
            act.set_enabled(enabled);
            act.connect_activate(move |_, _| f());
            group.add_action(&act);
            target.append(Some(label), Some(&format!("pl.{name}")));
        };

        let s_play = gio::Menu::new();
        let t_play = Rc::clone(self);
        add(
            &s_play,
            "Play",
            "ctx_play",
            row_opt.is_some(),
            Box::new(move || {
                if let Some(r) = row_opt
                    && let Some(cb) = t_play.callbacks.borrow().play_row.as_ref()
                {
                    cb(r);
                }
            }),
        );
        menu.append_section(None, &s_play);

        let s_add = gio::Menu::new();
        let t1 = Rc::clone(self);
        add(
            &s_add,
            "Add Files...",
            "ctx_add_f",
            true,
            Box::new(move || {
                if let Some(cb) = t1.callbacks.borrow().add_files.as_ref() {
                    cb();
                }
            }),
        );
        let t2 = Rc::clone(self);
        add(
            &s_add,
            "Add Folder...",
            "ctx_add_d",
            true,
            Box::new(move || {
                if let Some(cb) = t2.callbacks.borrow().add_folder.as_ref() {
                    cb();
                }
            }),
        );
        let t3 = Rc::clone(self);
        add(
            &s_add,
            "Add URL...",
            "ctx_add_u",
            true,
            Box::new(move || {
                if let Some(cb) = t3.callbacks.borrow().add_url.as_ref() {
                    cb();
                }
            }),
        );
        menu.append_section(None, &s_add);

        let s_rm = gio::Menu::new();
        let has_sel = !self.selection.selection().is_empty();
        let t4 = Rc::clone(self);
        add(
            &s_rm,
            "Remove",
            "ctx_rm",
            has_sel,
            Box::new(move || t4.remove_selected()),
        );
        let t5 = Rc::clone(self);
        add(
            &s_rm,
            "Remove Missing Files",
            "ctx_rm_miss",
            true,
            Box::new(move || t5.remove_missing()),
        );
        let t6 = Rc::clone(self);
        add(
            &s_rm,
            "Remove Duplicates",
            "ctx_rm_dup",
            true,
            Box::new(move || t6.remove_duplicates()),
        );
        let t7 = Rc::clone(self);
        add(
            &s_rm,
            "Clear Playlist",
            "ctx_clear",
            true,
            Box::new(move || t7.clear()),
        );
        menu.append_section(None, &s_rm);

        let s_sort = gio::Menu::new();
        let sort_sub = gio::Menu::new();
        let ss1 = gio::Menu::new();
        let ss2 = gio::Menu::new();
        for (lbl, name, key) in [
            ("Name", "ctx_sn", "name"),
            ("Path", "ctx_sp", "path"),
            ("Duration", "ctx_sd", "duration"),
        ] {
            let t = Rc::clone(self);
            add(&ss1, lbl, name, true, Box::new(move || t.sort_by(key)));
        }
        let tr = Rc::clone(self);
        add(
            &ss2,
            "Reverse Order",
            "ctx_sr",
            true,
            Box::new(move || tr.sort_by("reverse")),
        );
        sort_sub.append_section(None, &ss1);
        sort_sub.append_section(None, &ss2);
        s_sort.append_submenu(Some("Sort By"), &sort_sub);
        menu.append_section(None, &s_sort);

        let s_file = gio::Menu::new();
        let path_opt = row_opt.and_then(|r| self.path(r));
        let is_local = path_opt.as_ref().is_some_and(|p| !is_url(p));
        let p_copy = path_opt.clone();
        add(
            &s_file,
            "Copy Path",
            "ctx_copy",
            p_copy.is_some(),
            Box::new(move || {
                if let Some(p) = &p_copy
                    && let Some(d) = gdk4::Display::default()
                {
                    d.clipboard().set_text(p);
                }
            }),
        );
        let t_fm = Rc::clone(self);
        add(
            &s_file,
            "Show in File Manager",
            "ctx_fm",
            is_local,
            Box::new(move || {
                if let Some(p) = &path_opt
                    && let Some(parent) = Path::new(p).parent()
                {
                    let file = gio::File::for_path(parent);
                    let launcher = gtk4::FileLauncher::new(Some(&file));
                    let win = t_fm.widget.root().and_downcast::<gtk4::Window>();
                    launcher.launch(win.as_ref(), gio::Cancellable::NONE, |_| {});
                }
            }),
        );
        menu.append_section(None, &s_file);

        let rect = gdk4::Rectangle::new(x as i32, y as i32, 1, 1);
        self.attach_and_popup(
            &menu,
            &group,
            &self.list_view,
            gtk4::PositionType::Bottom,
            Some(&rect),
        );
    }
}

fn move_vec_item<T>(items: &mut Vec<T>, from: usize, to: usize) {
    if from == to || from >= items.len() || to >= items.len() {
        return;
    }
    let item = items.remove(from);
    items.insert(to, item);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_move_vec_item() {
        let mut v = vec!["a", "b", "c", "d"];
        move_vec_item(&mut v, 0, 2);
        assert_eq!(v, vec!["b", "c", "a", "d"]);
        move_vec_item(&mut v, 3, 1);
        assert_eq!(v, vec!["b", "d", "c", "a"]);
        move_vec_item(&mut v, 99, 0);
        assert_eq!(v, vec!["b", "d", "c", "a"]);
    }

    #[test]
    fn test_compute_step_bug15() {
        assert_eq!(compute_step(0, None, 1, "off", false), None);
        assert_eq!(compute_step(3, None, 1, "off", false), Some(0));
        assert_eq!(compute_step(3, None, -1, "off", false), Some(2));
        assert_eq!(compute_step(3, Some(2), 1, "off", false), None);
        assert_eq!(compute_step(3, Some(2), 1, "all", false), Some(0));
        assert_eq!(compute_step(3, Some(0), -1, "all", false), Some(2));
        let pick = compute_step(5, Some(2), 1, "off", true).unwrap();
        assert_ne!(pick, 2);
        assert!(pick < 5);
    }
}
