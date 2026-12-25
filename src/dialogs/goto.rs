//! Go to Time modal dialog (`G`).

use gtk4::prelude::*;

use crate::util::{fmt_time, parse_time};

pub fn show_goto_dialog<F, C>(
    parent: &gtk4::ApplicationWindow,
    position: f64,
    duration: f64,
    on_accept: F,
    on_close: C,
) where
    F: Fn(f64) + 'static,
    C: Fn() + 'static,
{
    let win = gtk4::Window::builder()
        .transient_for(parent)
        .modal(true)
        .title("Go to Time")
        .resizable(false)
        .default_width(320)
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

    let prompt = gtk4::Label::new(Some("Time (HH:MM:SS, MM:SS, seconds or NN%):"));
    prompt.set_xalign(0.0);
    vbox.append(&prompt);

    let entry = gtk4::Entry::new();
    entry.set_text(&fmt_time(position));
    entry.select_region(0, -1);
    vbox.append(&entry);

    let hint = gtk4::Label::new(Some(&format!(
        "Current: {} / {}",
        fmt_time(position),
        fmt_time(duration)
    )));
    hint.add_css_class("dim-hint");
    hint.set_xalign(0.0);
    vbox.append(&hint);

    let buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    buttons.set_halign(gtk4::Align::End);
    let ok = gtk4::Button::with_label("OK");
    ok.add_css_class("default-btn");
    let cancel = gtk4::Button::with_label("Cancel");
    buttons.append(&ok);
    buttons.append(&cancel);
    vbox.append(&buttons);

    win.set_child(Some(&vbox));

    let win_ok = win.clone();
    let entry_ok = entry.clone();
    let accept_fn = std::rc::Rc::new(move || {
        let dur_opt = (duration > 0.0).then_some(duration);
        if let Some(val) = parse_time(&entry_ok.text(), dur_opt) {
            let clamped = if duration > 0.0 {
                val.clamp(0.0, duration)
            } else {
                val.max(0.0)
            };
            on_accept(clamped);
            win_ok.close();
        } else {
            entry_ok.grab_focus();
            entry_ok.select_region(0, -1);
        }
    });

    let a1 = accept_fn.clone();
    ok.connect_clicked(move |_| a1());
    let a2 = accept_fn.clone();
    entry.connect_activate(move |_| a2());

    let win_cancel = win.clone();
    cancel.connect_clicked(move |_| win_cancel.close());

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
    entry.select_region(0, -1);
}
