//! Open URL modal dialog (`Ctrl+U`).

use std::rc::Rc;

use gtk4::prelude::*;

use crate::util::is_url;

pub fn show_url_dialog<F, C>(parent: &gtk4::ApplicationWindow, on_accept: F, on_close: C)
where
    F: Fn(String, bool) + 'static,
    C: Fn() + 'static,
{
    let win = gtk4::Window::builder()
        .transient_for(parent)
        .modal(true)
        .title("Open URL")
        .default_width(480)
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

    let lbl = gtk4::Label::new(Some("Address:"));
    lbl.set_xalign(0.0);
    vbox.append(&lbl);

    let entry = gtk4::Entry::new();
    vbox.append(&entry);

    // Pre-fill single-line URL from clipboard asynchronously.
    if let Some(display) = gdk4::Display::default() {
        let entry_c = entry.clone();
        display
            .clipboard()
            .read_text_async(gio::Cancellable::NONE, move |res| {
                if let Ok(Some(text)) = res {
                    let trimmed = text.trim();
                    if is_url(trimmed) && !trimmed.contains('\n') && entry_c.text().is_empty() {
                        entry_c.set_text(trimmed);
                        entry_c.select_region(0, -1);
                    }
                }
            });
    }

    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    row.set_halign(gtk4::Align::End);
    let open_btn = gtk4::Button::with_label("Open");
    open_btn.add_css_class("default-btn");
    let add_btn = gtk4::Button::with_label("Add to Playlist");
    let cancel_btn = gtk4::Button::with_label("Cancel");
    row.append(&open_btn);
    row.append(&add_btn);
    row.append(&cancel_btn);
    vbox.append(&row);

    win.set_child(Some(&vbox));

    let on_accept = Rc::new(on_accept);
    let submit = |append: bool| {
        let win_c = win.clone();
        let entry_c = entry.clone();
        let cb = Rc::clone(&on_accept);
        move || {
            let text = entry_c.text().trim().to_string();
            if !text.is_empty() {
                cb(text, append);
                win_c.close();
            }
        }
    };

    let s_open = Rc::new(submit(false));
    let s_open2 = Rc::clone(&s_open);
    open_btn.connect_clicked(move |_| s_open());
    entry.connect_activate(move |_| s_open2());

    let s_add = submit(true);
    add_btn.connect_clicked(move |_| s_add());

    let win_cancel = win.clone();
    cancel_btn.connect_clicked(move |_| win_cancel.close());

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
    entry.grab_focus();
}
