//! Read-only text dialog used for Playback/System Info (`Ctrl+F1`) and About (`F1`).

use gtk4::prelude::*;

pub fn show_text_dialog<C>(
    parent: &gtk4::ApplicationWindow,
    title: &str,
    text: &str,
    mono: bool,
    size: (i32, i32),
    on_close: C,
) where
    C: Fn() + 'static,
{
    let win = gtk4::Window::builder()
        .transient_for(parent)
        .modal(true)
        .title(title)
        .default_width(size.0)
        .default_height(size.1)
        .build();
    win.add_css_class("outplayer-dialog");
    if parent.has_css_class("outplayer-modern") {
        win.add_css_class("outplayer-modern");
    }

    let vbox = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    vbox.set_margin_top(12);
    vbox.set_margin_bottom(12);
    vbox.set_margin_start(12);
    vbox.set_margin_end(12);

    let view = gtk4::TextView::new();
    view.set_editable(false);
    view.set_cursor_visible(false);
    view.set_monospace(mono);
    if mono {
        view.add_css_class("mono");
    } else {
        view.set_wrap_mode(gtk4::WrapMode::WordChar);
    }
    view.buffer().set_text(text);

    let scrolled = gtk4::ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .child(&view)
        .build();
    vbox.append(&scrolled);

    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let copy_btn = gtk4::Button::with_label("Copy All");
    let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    let close_btn = gtk4::Button::with_label("Close");
    close_btn.add_css_class("default-btn");
    row.append(&copy_btn);
    row.append(&spacer);
    row.append(&close_btn);
    vbox.append(&row);

    win.set_child(Some(&vbox));

    let view_c = view.clone();
    copy_btn.connect_clicked(move |_| {
        let buf = view_c.buffer();
        let start = buf.start_iter();
        let end = buf.end_iter();
        let content = buf.text(&start, &end, false);
        if let Some(display) = gdk4::Display::default() {
            display.clipboard().set_text(&content);
        }
    });

    let win_close = win.clone();
    close_btn.connect_clicked(move |_| win_close.close());

    let kc = gtk4::EventControllerKey::new();
    let win_esc = win.clone();
    kc.connect_key_pressed(move |_, key, _, _| {
        if key == gdk4::Key::Escape {
            win_esc.close();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    win.add_controller(kc);

    win.connect_close_request(move |_| {
        on_close();
        glib::Propagation::Proceed
    });

    win.present();
    close_btn.grab_focus();
}
