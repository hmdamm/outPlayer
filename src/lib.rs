//! Outplayer core library.

#![deny(unsafe_code)]

pub mod app;
pub mod constants;
pub mod dialogs;
pub mod inhibit;
pub mod input;
pub mod layout;
pub mod logging;
pub mod menus;
#[allow(unsafe_code)]
pub mod mpv;
pub mod playlist;
pub mod prober;
pub mod screenshot;
pub mod settings;
pub mod skin;
pub mod util;
pub mod widgets;
#[cfg(feature = "x11")]
pub mod x11;
