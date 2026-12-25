//! Screen-saver inhibition via `gtk::Application::inhibit(IDLE)` (Bug #7 fix).
//!
//! Goes through `xdg-desktop-portal` / session manager so it works on GNOME Wayland, KDE, and Flatpak.

use std::cell::Cell;

use gtk4::prelude::*;

use crate::constants::APP_NAME;

pub struct Inhibitor {
    cookie: Cell<u32>,
}

impl Default for Inhibitor {
    fn default() -> Self {
        Self::new()
    }
}

impl Inhibitor {
    pub fn new() -> Self {
        Self {
            cookie: Cell::new(0),
        }
    }

    pub fn set(
        &self,
        app: Option<&gtk4::Application>,
        win: Option<&gtk4::ApplicationWindow>,
        on: bool,
    ) {
        let cur = self.cookie.get();
        if on && cur == 0 {
            if let Some(app) = app {
                let c = app.inhibit(
                    win,
                    gtk4::ApplicationInhibitFlags::IDLE,
                    Some(&format!("{APP_NAME}: Playing video")),
                );
                if c != 0 {
                    self.cookie.set(c);
                }
            }
        } else if !on && cur != 0 {
            if let Some(app) = app {
                app.uninhibit(cur);
            }
            self.cookie.set(0);
        }
    }

    pub fn is_active(&self) -> bool {
        self.cookie.get() != 0
    }
}
