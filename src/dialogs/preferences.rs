//! Preferences modal dialog (`F5`): General, Playback, Subtitles, and Audio tabs.

use std::rc::Rc;

use gtk4::prelude::*;

use crate::constants::APP_NAME;
use crate::menus::ENCODINGS;
use crate::settings::Settings;

const SUB_AUTO_MODES: &[(&str, &str)] = &[
    ("Same name as the video", "exact"),
    ("Names containing the video name", "fuzzy"),
    ("Every subtitle in the folder", "all"),
    ("Do not load automatically", "no"),
];

const UI_STYLES: &[(&str, &str)] = &[
    ("Classic (PotPlayer Style)", "classic"),
    ("New (iOS/macOS Style)", "modern"),
];

pub fn show_preferences_dialog<A, C>(
    parent: &gtk4::ApplicationWindow,
    settings: &Settings,
    initial_tab: Option<&str>,
    on_apply: A,
    on_close: C,
) where
    A: Fn(Settings, bool) + 'static,
    C: Fn() + 'static,
{
    let win = gtk4::Window::builder()
        .transient_for(parent)
        .modal(true)
        .title("Preferences")
        .default_width(548)
        .build();
    win.add_css_class("outplayer-dialog");
    if settings.ui_style.eq_ignore_ascii_case("modern") || parent.has_css_class("outplayer-modern")
    {
        win.add_css_class("outplayer-modern");
    }

    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    outer.set_margin_top(8);
    outer.set_margin_bottom(8);
    outer.set_margin_start(8);
    outer.set_margin_end(8);

    let notebook = gtk4::Notebook::new();
    outer.append(&notebook);

    let make_grid = || {
        let g = gtk4::Grid::new();
        g.set_column_spacing(10);
        g.set_row_spacing(5);
        g.set_margin_top(10);
        g.set_margin_bottom(10);
        g.set_margin_start(10);
        g.set_margin_end(10);
        g
    };

    // -- General --
    let gen_grid = make_grid();
    let style_lbl = gtk4::Label::new(Some("Interface Style"));
    style_lbl.set_xalign(0.0);
    let style_labels: Vec<&str> = UI_STYLES.iter().map(|(l, _)| *l).collect();
    let ui_style_dd = gtk4::DropDown::from_strings(&style_labels);
    let style_idx = UI_STYLES
        .iter()
        .position(|(_, k)| k.eq_ignore_ascii_case(&settings.ui_style))
        .unwrap_or(0);
    ui_style_dd.set_selected(style_idx as u32);
    gen_grid.attach(&style_lbl, 0, 0, 1, 1);
    gen_grid.attach(&ui_style_dd, 1, 0, 1, 1);

    let autofit = gtk4::CheckButton::with_label("Resize the window to the video when a file opens");
    autofit.set_active(settings.autofit);
    gen_grid.attach(&autofit, 0, 1, 2, 1);

    let pct_lbl = gtk4::Label::new(Some("Largest window size (of the screen)"));
    pct_lbl.set_xalign(0.0);
    let autofit_pct = gtk4::SpinButton::with_range(30.0, 100.0, 1.0);
    autofit_pct.set_value(f64::from(settings.autofit_max_pct));
    let pct_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    pct_box.append(&autofit_pct);
    pct_box.append(&gtk4::Label::new(Some("%")));
    gen_grid.attach(&pct_lbl, 0, 2, 1, 1);
    gen_grid.attach(&pct_box, 1, 2, 1, 1);

    let resume = gtk4::CheckButton::with_label("Remember the playback position of each file");
    resume.set_active(settings.resume);
    gen_grid.attach(&resume, 0, 3, 2, 1);

    let use_x11 = gtk4::CheckButton::with_label(
        "Run through X11 (XWayland) - enables Always on Top (needs restart)",
    );
    use_x11.set_active(settings.use_x11);
    gen_grid.attach(&use_x11, 0, 4, 2, 1);

    let shot_lbl = gtk4::Label::new(Some("Screenshot folder"));
    shot_lbl.set_xalign(0.0);
    let shot_dir = gtk4::Entry::new();
    shot_dir.set_hexpand(true);
    shot_dir.set_text(&settings.screenshot_dir);
    shot_dir.set_placeholder_text(Some(&format!("~/Pictures/{APP_NAME}")));
    let browse = gtk4::Button::with_label("Browse...");
    let shot_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    shot_row.append(&shot_dir);
    shot_row.append(&browse);
    gen_grid.attach(&shot_lbl, 0, 5, 1, 1);
    gen_grid.attach(&shot_row, 1, 5, 1, 1);
    notebook.append_page(&gen_grid, Some(&gtk4::Label::new(Some("General"))));

    // Browse folder dialog
    let win_b = win.clone();
    let shot_b = shot_dir.clone();
    browse.connect_clicked(move |_| {
        let dialog = gtk4::FileDialog::builder()
            .title("Screenshot folder")
            .build();
        let cur = shot_b.text().to_string();
        if !cur.is_empty() {
            dialog.set_initial_folder(Some(&gio::File::for_path(cur)));
        }
        let s_out = shot_b.clone();
        dialog.select_folder(Some(&win_b), gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res
                && let Some(p) = file.path()
            {
                s_out.set_text(&p.to_string_lossy());
            }
        });
    });

    // -- Playback --
    let pb_grid = make_grid();
    let make_seek = |val: i32| {
        let sp = gtk4::SpinButton::with_range(1.0, 3600.0, 1.0);
        sp.set_value(f64::from(val));
        let hb = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        hb.append(&sp);
        hb.append(&gtk4::Label::new(Some("sec")));
        (sp, hb)
    };
    let (seek_small, ss_box) = make_seek(settings.seek_small);
    let (seek_medium, sm_box) = make_seek(settings.seek_medium);
    let (seek_large, sl_box) = make_seek(settings.seek_large);
    let (seek_huge, sh_box) = make_seek(settings.seek_huge);
    for (r, (lbl, bx)) in [
        ("Seek step: Left / Right", &ss_box),
        ("Seek step: Ctrl + Left / Right", &sm_box),
        ("Seek step: Shift + Left / Right", &sl_box),
        ("Seek step: Ctrl + Alt + Left / Right", &sh_box),
    ]
    .iter()
    .enumerate()
    {
        let l = gtk4::Label::new(Some(lbl));
        l.set_xalign(0.0);
        pb_grid.attach(&l, 0, r as i32, 1, 1);
        pb_grid.attach(*bx, 1, r as i32, 1, 1);
    }
    let vol_lbl = gtk4::Label::new(Some("Volume step"));
    vol_lbl.set_xalign(0.0);
    let volume_step = gtk4::SpinButton::with_range(1.0, 20.0, 1.0);
    volume_step.set_value(f64::from(settings.volume_step));
    let vol_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
    vol_box.append(&volume_step);
    vol_box.append(&gtk4::Label::new(Some("%")));
    pb_grid.attach(&vol_lbl, 0, 4, 1, 1);
    pb_grid.attach(&vol_box, 1, 4, 1, 1);

    let hwdec = gtk4::CheckButton::with_label("Use hardware video decoding when available");
    hwdec.set_active(settings.hwdec);
    pb_grid.attach(&hwdec, 0, 5, 2, 1);
    notebook.append_page(&pb_grid, Some(&gtk4::Label::new(Some("Playback"))));

    // -- Subtitles --
    let sub_grid = make_grid();
    let font_lbl = gtk4::Label::new(Some("Font"));
    font_lbl.set_xalign(0.0);
    let font_dialog = gtk4::FontDialog::new();
    let font_btn = gtk4::FontDialogButton::new(Some(font_dialog));
    font_btn.set_level(gtk4::FontLevel::Family);
    font_btn.set_use_size(false);
    font_btn.set_use_font(false);
    if !settings.sub_font.is_empty() {
        let fd = pango::FontDescription::from_string(&settings.sub_font);
        font_btn.set_font_desc(&fd);
    }
    let sub_font_default = gtk4::CheckButton::with_label("Use the default font");
    sub_font_default.set_active(settings.sub_font.is_empty());
    font_btn.set_sensitive(!settings.sub_font.is_empty());
    let fb_c = font_btn.clone();
    sub_font_default.connect_toggled(move |cb| fb_c.set_sensitive(!cb.is_active()));
    sub_grid.attach(&font_lbl, 0, 0, 1, 1);
    sub_grid.attach(&font_btn, 1, 0, 1, 1);
    sub_grid.attach(&sub_font_default, 1, 1, 1, 1);

    let size_lbl = gtk4::Label::new(Some("Size"));
    size_lbl.set_xalign(0.0);
    let sub_size = gtk4::SpinButton::with_range(10.0, 150.0, 1.0);
    sub_size.set_value(f64::from(settings.sub_size));
    sub_grid.attach(&size_lbl, 0, 2, 1, 1);
    sub_grid.attach(&sub_size, 1, 2, 1, 1);

    let sub_bold = gtk4::CheckButton::with_label("Bold");
    sub_bold.set_active(settings.sub_bold);
    sub_grid.attach(&sub_bold, 1, 3, 1, 1);

    let enc_lbl = gtk4::Label::new(Some("Text encoding for non-Unicode files"));
    enc_lbl.set_xalign(0.0);
    let enc_labels: Vec<&str> = ENCODINGS.iter().map(|(l, _)| *l).collect();
    let sub_codepage = gtk4::DropDown::from_strings(&enc_labels);
    let enc_idx = ENCODINGS
        .iter()
        .position(|(_, cp)| *cp == settings.sub_codepage)
        .unwrap_or(0);
    sub_codepage.set_selected(enc_idx as u32);
    sub_grid.attach(&enc_lbl, 0, 4, 1, 1);
    sub_grid.attach(&sub_codepage, 1, 4, 1, 1);

    let auto_lbl = gtk4::Label::new(Some("Load subtitles automatically"));
    auto_lbl.set_xalign(0.0);
    let auto_labels: Vec<&str> = SUB_AUTO_MODES.iter().map(|(l, _)| *l).collect();
    let sub_auto = gtk4::DropDown::from_strings(&auto_labels);
    let auto_idx = SUB_AUTO_MODES
        .iter()
        .position(|(_, m)| *m == settings.sub_auto)
        .unwrap_or(1);
    sub_auto.set_selected(auto_idx as u32);
    sub_grid.attach(&auto_lbl, 0, 5, 1, 1);
    sub_grid.attach(&sub_auto, 1, 5, 1, 1);

    let sl_lbl = gtk4::Label::new(Some("Preferred subtitle languages"));
    sl_lbl.set_xalign(0.0);
    let sub_lang = gtk4::Entry::new();
    sub_lang.set_hexpand(true);
    sub_lang.set_text(&settings.preferred_sub_lang);
    sub_lang.set_placeholder_text(Some("e.g. fa,per,en"));
    sub_grid.attach(&sl_lbl, 0, 6, 1, 1);
    sub_grid.attach(&sub_lang, 1, 6, 1, 1);
    notebook.append_page(&sub_grid, Some(&gtk4::Label::new(Some("Subtitles"))));

    // -- Audio --
    let aud_grid = make_grid();
    let al_lbl = gtk4::Label::new(Some("Preferred audio languages"));
    al_lbl.set_xalign(0.0);
    let audio_lang = gtk4::Entry::new();
    audio_lang.set_hexpand(true);
    audio_lang.set_text(&settings.preferred_audio_lang);
    audio_lang.set_placeholder_text(Some("e.g. en,fa"));
    aud_grid.attach(&al_lbl, 0, 0, 1, 1);
    aud_grid.attach(&audio_lang, 1, 0, 1, 1);
    notebook.append_page(&aud_grid, Some(&gtk4::Label::new(Some("Audio"))));

    if let Some(tab_name) = initial_tab {
        for i in 0..notebook.n_pages() {
            if let Some(page) = notebook.nth_page(Some(i))
                && let Some(lbl) = notebook.tab_label(&page).and_downcast::<gtk4::Label>()
                && lbl.text() == tab_name
            {
                notebook.set_current_page(Some(i));
                break;
            }
        }
    }

    // Buttons (matching original Qt order: Apply | Cancel | OK)
    let btn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    btn_row.set_halign(gtk4::Align::End);
    let apply_btn = gtk4::Button::with_label("Apply");
    let cancel_btn = gtk4::Button::with_label("Cancel");
    let ok_btn = gtk4::Button::with_label("OK");
    ok_btn.add_css_class("default-btn");
    btn_row.append(&apply_btn);
    btn_row.append(&cancel_btn);
    btn_row.append(&ok_btn);
    outer.append(&btn_row);

    win.set_child(Some(&outer));

    let base_settings = Rc::new(std::cell::RefCell::new(settings.clone()));
    let win_style = win.clone();
    let on_apply = Rc::new(on_apply);
    let apply_closure = Rc::new(move || {
        let mut s = base_settings.borrow_mut();
        let old_hwdec = s.hwdec;
        s.autofit = autofit.is_active();
        s.autofit_max_pct = autofit_pct.value().round() as i32;
        s.resume = resume.is_active();
        s.use_x11 = use_x11.is_active();
        s.screenshot_dir = shot_dir.text().trim().to_string();
        if let Some((_, key)) = UI_STYLES.get(ui_style_dd.selected() as usize) {
            s.ui_style = (*key).to_string();
            s.ui_style_chosen = true;
            if *key == "modern" {
                win_style.add_css_class("outplayer-modern");
            } else {
                win_style.remove_css_class("outplayer-modern");
            }
        }
        s.seek_small = seek_small.value().round() as i32;
        s.seek_medium = seek_medium.value().round() as i32;
        s.seek_large = seek_large.value().round() as i32;
        s.seek_huge = seek_huge.value().round() as i32;
        s.volume_step = volume_step.value().round() as i32;
        s.sub_font = if sub_font_default.is_active() {
            String::new()
        } else {
            font_btn
                .font_desc()
                .and_then(|fd| fd.family().map(|f| f.to_string()))
                .unwrap_or_default()
        };
        s.sub_size = sub_size.value().round() as i32;
        s.sub_bold = sub_bold.is_active();
        if let Some((_, cp)) = ENCODINGS.get(sub_codepage.selected() as usize) {
            s.sub_codepage = (*cp).to_string();
        }
        if let Some((_, m)) = SUB_AUTO_MODES.get(sub_auto.selected() as usize) {
            s.sub_auto = (*m).to_string();
        }
        s.preferred_sub_lang = sub_lang.text().trim().to_string();
        s.preferred_audio_lang = audio_lang.text().trim().to_string();
        s.hwdec = hwdec.is_active();
        s.mark_dirty();
        let hwdec_changed = old_hwdec != s.hwdec;
        on_apply(s.clone(), hwdec_changed);
    });

    let ac1 = Rc::clone(&apply_closure);
    apply_btn.connect_clicked(move |_| ac1());
    let ac2 = Rc::clone(&apply_closure);
    let win_ok = win.clone();
    ok_btn.connect_clicked(move |_| {
        ac2();
        win_ok.close();
    });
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
}
