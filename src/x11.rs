//! X11-only window extras: always-on-top (`_NET_WM_STATE_ABOVE`) and window position persistence.
//!
//! GTK 4 intentionally omits these APIs; on X11 we downcast `gdk::Surface` to `X11Surface` and
//! send standard EWMH messages through pure-Rust `x11rb`.

use gdk4::prelude::*;
use gtk4::prelude::NativeExt;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageData, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, EventMask,
};
use x11rb::rust_connection::RustConnection;

const NET_WM_STATE_REMOVE: u32 = 0;
const NET_WM_STATE_ADD: u32 = 1;

fn xid_of(win: &gtk4::ApplicationWindow) -> Option<u32> {
    let surface = win.surface()?;
    let x11_surface = surface.downcast::<gdk4_x11::X11Surface>().ok()?;
    let xid = x11_surface.xid();
    u32::try_from(xid).ok()
}

fn connect() -> Option<(RustConnection, u32)> {
    let (conn, screen_num) = RustConnection::connect(None).ok()?;
    let root = conn.setup().roots.get(screen_num)?.root;
    Some((conn, root))
}

fn intern(conn: &RustConnection, name: &[u8]) -> Option<u32> {
    let reply = conn.intern_atom(false, name).ok()?.reply().ok()?;
    Some(reply.atom)
}

/// Sends a `_NET_WM_STATE` client message to toggle `_NET_WM_STATE_ABOVE` without recreating the window.
pub fn set_above(win: &gtk4::ApplicationWindow, above: bool) -> bool {
    let Some(xid) = xid_of(win) else {
        return false;
    };
    let Some((conn, root)) = connect() else {
        return false;
    };
    let Some(net_wm_state) = intern(&conn, b"_NET_WM_STATE") else {
        return false;
    };
    let Some(net_wm_state_above) = intern(&conn, b"_NET_WM_STATE_ABOVE") else {
        return false;
    };

    let action = if above {
        NET_WM_STATE_ADD
    } else {
        NET_WM_STATE_REMOVE
    };
    let data = ClientMessageData::from([action, net_wm_state_above, 0, 1, 0]);
    let event = ClientMessageEvent::new(32, xid, net_wm_state, data);
    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    if conn.send_event(false, root, mask, event).is_err() {
        return false;
    }
    conn.flush().is_ok()
}

/// Returns the root-relative `(x, y)` coordinates of the X11 window.
pub fn get_position(win: &gtk4::ApplicationWindow) -> Option<(i32, i32)> {
    let xid = xid_of(win)?;
    let (conn, root) = connect()?;
    let geom = conn.get_geometry(xid).ok()?.reply().ok()?;
    let tr = conn
        .translate_coordinates(xid, root, 0_i16, 0_i16)
        .ok()?
        .reply()
        .ok()?;
    let _ = geom;
    Some((i32::from(tr.dst_x), i32::from(tr.dst_y)))
}

/// Moves the X11 window to `(x, y)` if it falls inside an active monitor geometry.
pub fn set_position(win: &gtk4::ApplicationWindow, x: i32, y: i32) -> bool {
    let Some(xid) = xid_of(win) else {
        return false;
    };
    // Guard against restoring off-screen after monitor unplug.
    if let Some(display) = gdk4::Display::default() {
        let monitors = display.monitors();
        let mut visible = false;
        for i in 0..monitors.n_items() {
            if let Some(obj) = monitors.item(i)
                && let Ok(mon) = obj.downcast::<gdk4::Monitor>()
            {
                let g = mon.geometry();
                if x >= g.x() - 64
                    && y >= g.y() - 64
                    && x < g.x() + g.width()
                    && y < g.y() + g.height()
                {
                    visible = true;
                    break;
                }
            }
        }
        if monitors.n_items() > 0 && !visible {
            return false;
        }
    }
    let Some((conn, _)) = connect() else {
        return false;
    };
    let aux = ConfigureWindowAux::new().x(x).y(y);
    let _ = conn.configure_window(xid, &aux);
    conn.flush().is_ok()
}

/// Reads whether `_NET_WM_STATE_ABOVE` is currently set (used by automated tests).
pub fn is_above(win: &gtk4::ApplicationWindow) -> bool {
    let Some(xid) = xid_of(win) else {
        return false;
    };
    let Some((conn, _)) = connect() else {
        return false;
    };
    let Some(net_wm_state) = intern(&conn, b"_NET_WM_STATE") else {
        return false;
    };
    let Some(above) = intern(&conn, b"_NET_WM_STATE_ABOVE") else {
        return false;
    };
    let Ok(cookie) = conn.get_property(false, xid, net_wm_state, AtomEnum::ATOM, 0, 32) else {
        return false;
    };
    let Ok(reply) = cookie.reply() else {
        return false;
    };
    reply
        .value32()
        .is_some_and(|mut atoms| atoms.any(|a| a == above))
}
