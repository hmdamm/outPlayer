//! Safe facade around one `libmpv` core, with cached observed properties and async callbacks.

pub mod events;
#[allow(unsafe_code)]
pub mod ffi;
pub mod render;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::ffi::{CStr, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::constants::{APP_NAME, ENV_LOGLEVEL, ENV_NO_GPU_WORKAROUNDS};
use crate::logging;
use crate::settings::Settings;

use events::NodeArena;
pub use events::{MpvEvent, MpvValue};
use ffi::{
    LibMpv, MPV_EVENT_COMMAND_REPLY, MPV_EVENT_END_FILE, MPV_EVENT_FILE_LOADED,
    MPV_EVENT_GET_PROPERTY_REPLY, MPV_EVENT_LOG_MESSAGE, MPV_EVENT_NONE,
    MPV_EVENT_PLAYBACK_RESTART, MPV_EVENT_PROPERTY_CHANGE, MPV_EVENT_SHUTDOWN,
    MPV_EVENT_START_FILE, MPV_EVENT_VIDEO_RECONFIG, MPV_FORMAT_DOUBLE, MPV_FORMAT_FLAG,
    MPV_FORMAT_INT64, MPV_FORMAT_NODE, MPV_FORMAT_STRING, MpvEventEndFile, MpvEventLogMessage,
    MpvEventProperty, MpvHandle, reset_lc_numeric_c, to_cstring,
};

/// Exact 23 properties observed in the original `engine.py`.
pub const OBSERVED: &[&str] = &[
    "time-pos",
    "duration",
    "pause",
    "volume",
    "mute",
    "speed",
    "track-list",
    "chapter-list",
    "media-title",
    "path",
    "idle-active",
    "eof-reached",
    "hwdec-current",
    "video-params",
    "sub-delay",
    "audio-delay",
    "sub-visibility",
    "paused-for-cache",
    "cache-buffering-state",
    "demuxer-cache-time",
    "ab-loop-a",
    "ab-loop-b",
    "seeking",
];

/// Additional properties observed so the GUI never needs blocking `mpv_get_property` calls (Bug #10).
const EXTRA_OBSERVED: &[&str] = &[
    "chapter",
    "secondary-sid",
    "video-rotate",
    "deinterlace",
    "audio-device",
    "audio-device-list",
    "sub-scale",
    "sub-pos",
    "brightness",
    "contrast",
    "saturation",
    "hue",
    "gamma",
    "sub-codepage",
    "hwdec",
    "file-size",
    "file-format",
    "container-fps",
    "estimated-vf-fps",
    "video-bitrate",
    "audio-params",
    "avsync",
    "frame-drop-count",
    "decoder-frame-drop-count",
    "vo-delayed-frame-count",
    "sub-text",
];

const RESET_ON_NEXT_FILE: &str = "sub-delay,audio-delay,video-zoom,video-pan-x,video-pan-y,\
video-rotate,video-aspect-override,ab-loop-a,ab-loop-b";

const SUB_FILE_PATHS: &str = "sub:subs:Sub:Subs:subtitles:Subtitles";

struct WakeupState {
    pending: AtomicBool,
    tx: async_channel::Sender<()>,
}

unsafe extern "C" fn wakeup_trampoline(ctx: *mut c_void) {
    if ctx.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: pointer stays alive until `Engine::shutdown()` clears the callback and destroys the handle.
        let state = unsafe { &*(ctx as *const WakeupState) };
        if !state.pending.swap(true, Ordering::AcqRel) {
            let _ = state.tx.try_send(());
        }
    }));
}

type CommandReplyFn = Box<dyn FnOnce(i32)>;
type GetReplyFn = Box<dyn FnOnce(i32, MpvValue)>;

pub struct Engine {
    lib: Arc<LibMpv>,
    handle: Cell<*mut MpvHandle>,
    wakeup: Cell<*mut WakeupState>,
    alive: Cell<bool>,
    verbose: bool,
    pub log_lines: RefCell<VecDeque<String>>,
    pub gl_renderer: RefCell<String>,
    pub cache: RefCell<HashMap<String, MpvValue>>,
    pub mpv_version: String,
    pub ffmpeg_version: String,
    next_reply_id: Cell<u64>,
    cmd_replies: RefCell<HashMap<u64, CommandReplyFn>>,
    get_replies: RefCell<HashMap<u64, GetReplyFn>>,
}

impl Engine {
    /// Creates and initializes a libmpv core. Must be called on the GTK main thread.
    pub fn new(
        settings: &Settings,
        silent: bool,
        verbose: bool,
    ) -> Result<(Rc<Self>, async_channel::Receiver<()>), String> {
        let lib = LibMpv::load()?;
        // GTK switches LC_NUMERIC to the user's locale; libmpv refuses to start unless it is "C".
        reset_lc_numeric_c();

        let (tx, rx) = async_channel::bounded(4);
        let wakeup_box = Box::new(WakeupState {
            pending: AtomicBool::new(false),
            tx,
        });
        let wakeup_ptr = Box::into_raw(wakeup_box);

        let handle = match Self::create_and_init(&lib, settings, silent, verbose) {
            Ok(h) => h,
            Err(e) => {
                // SAFETY: never handed to mpv or already destroyed; free the wakeup box.
                unsafe {
                    drop(Box::from_raw(wakeup_ptr));
                }
                return Err(e);
            }
        };

        // Install wakeup callback before observing properties.
        // SAFETY: `wakeup_ptr` outlives the handle; cleared in `shutdown()` before freeing.
        unsafe {
            (lib.set_wakeup_callback)(handle, Some(wakeup_trampoline), wakeup_ptr as *mut c_void);
        }

        let level = std::env::var(ENV_LOGLEVEL)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| if verbose { "v" } else { "warn" }.to_string());
        let level_c = to_cstring(&level);
        // SAFETY: valid initialized handle and NUL-terminated level string.
        unsafe {
            (lib.request_log_messages)(handle, level_c.as_ptr());
        }

        for name in OBSERVED.iter().chain(EXTRA_OBSERVED.iter()) {
            let cname = to_cstring(name);
            // SAFETY: valid initialized handle and NUL-terminated property name.
            unsafe {
                (lib.observe_property)(handle, 0, cname.as_ptr(), MPV_FORMAT_NODE);
            }
        }

        let mpv_version =
            Self::read_string_raw(&lib, handle, "mpv-version").unwrap_or_else(|| "?".to_string());
        let ffmpeg_version = Self::read_string_raw(&lib, handle, "ffmpeg-version")
            .unwrap_or_else(|| "?".to_string());

        let engine = Rc::new(Self {
            lib,
            handle: Cell::new(handle),
            wakeup: Cell::new(wakeup_ptr),
            alive: Cell::new(true),
            verbose,
            log_lines: RefCell::new(VecDeque::with_capacity(200)),
            gl_renderer: RefCell::new(String::new()),
            cache: RefCell::new(HashMap::new()),
            mpv_version,
            ffmpeg_version,
            next_reply_id: Cell::new(1),
            cmd_replies: RefCell::new(HashMap::new()),
            get_replies: RefCell::new(HashMap::new()),
        });

        Ok((engine, rx))
    }

    fn create_and_init(
        lib: &Arc<LibMpv>,
        settings: &Settings,
        silent: bool,
        _verbose: bool,
    ) -> Result<*mut MpvHandle, String> {
        let try_init = |include_optional: bool| -> Result<*mut MpvHandle, (i32, String)> {
            // SAFETY: `LC_NUMERIC` was reset to `"C"` immediately before.
            let handle = unsafe { (lib.create)() };
            if handle.is_null() {
                return Err((-2, "mpv_create() returned null".to_string()));
            }
            let vol = settings.volume.clamp(0, 100).to_string();
            let sub_size = settings.sub_size.to_string();
            let sub_pos = settings.sub_pos.to_string();
            let mut opts: Vec<(&str, &str)> = vec![
                ("vo", "libmpv"),
                ("idle", "yes"),
                ("keep-open", "yes"),
                ("osd-level", "0"),
                ("input-default-bindings", "no"),
                ("input-vo-keyboard", "no"),
                ("hwdec", Self::hwdec_value(settings.hwdec, "")),
                ("hr-seek", "yes"),
                ("volume-max", "100"),
                ("volume", &vol),
                ("mute", if settings.mute { "yes" } else { "no" }),
                ("audio-client-name", APP_NAME),
                ("screenshot-format", "png"),
                ("sub-auto", &settings.sub_auto),
                ("sub-file-paths", SUB_FILE_PATHS),
                ("sub-codepage", &settings.sub_codepage),
                ("sub-font-size", &sub_size),
                ("sub-bold", if settings.sub_bold { "yes" } else { "no" }),
                ("sub-pos", &sub_pos),
                (
                    "sub-visibility",
                    if settings.sub_visible { "yes" } else { "no" },
                ),
                ("sub-fix-timing", "yes"),
                ("slang", &settings.preferred_sub_lang),
                ("alang", &settings.preferred_audio_lang),
                ("audio-display", "embedded-first"),
                ("demuxer-max-bytes", "64MiB"),
                ("demuxer-max-back-bytes", "16MiB"),
                ("reset-on-next-file", RESET_ON_NEXT_FILE),
            ];
            if include_optional {
                opts.push(("osc", "no"));
                opts.push(("ytdl", "yes"));
            }
            if !settings.sub_font.is_empty() {
                opts.push(("sub-font", &settings.sub_font));
            }
            if silent {
                opts.push(("ao", "null"));
            }

            for (k, v) in opts {
                let ck = to_cstring(k);
                let cv = to_cstring(v);
                // SAFETY: handle is uninitialized and both strings are NUL-terminated.
                let rc = unsafe { (lib.set_option_string)(handle, ck.as_ptr(), cv.as_ptr()) };
                if rc < 0 {
                    if include_optional && (k == "osc" || k == "ytdl") {
                        // SAFETY: clean up failed handle before retry.
                        unsafe { (lib.terminate_destroy)(handle) };
                        return Err((rc, format!("optional option {k}={v}: {}", lib.err_msg(rc))));
                    }
                    log::warn!("mpv option {k}={v} rejected: {}", lib.err_msg(rc));
                }
            }

            // SAFETY: options are configured; initialize core.
            let rc = unsafe { (lib.initialize)(handle) };
            if rc < 0 {
                // SAFETY: clean up failed handle.
                unsafe { (lib.terminate_destroy)(handle) };
                return Err((rc, format!("mpv_initialize failed: {}", lib.err_msg(rc))));
            }
            Ok(handle)
        };

        match try_init(true) {
            Ok(h) => Ok(h),
            Err((_code, first_err)) => {
                log::warn!("Retrying libmpv init without optional osc/ytdl ({first_err})");
                try_init(false).map_err(|(_, e)| e)
            }
        }
    }

    fn read_string_raw(lib: &Arc<LibMpv>, handle: *mut MpvHandle, name: &str) -> Option<String> {
        let cname = to_cstring(name);
        // SAFETY: valid initialized handle; returned pointer freed with `mpv_free`.
        let ptr = unsafe { (lib.get_property_string)(handle, cname.as_ptr()) };
        if ptr.is_null() {
            return None;
        }
        // SAFETY: pointer returned by `mpv_get_property_string` is NUL-terminated.
        let s = unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: must free with `mpv_free`.
        unsafe { (lib.free)(ptr as *mut c_void) };
        Some(s)
    }

    pub fn raw_handle(&self) -> *mut MpvHandle {
        self.handle.get()
    }

    pub fn lib(&self) -> &Arc<LibMpv> {
        &self.lib
    }

    pub fn is_alive(&self) -> bool {
        self.alive.get() && !self.handle.get().is_null()
    }

    pub fn hwdec_value(enabled: bool, gl_renderer: &str) -> &'static str {
        if !enabled {
            return "no";
        }
        if gl_renderer.to_ascii_lowercase().contains("nvidia") {
            "nvdec-copy,vaapi-copy,auto-copy-safe"
        } else {
            "vaapi-copy,nvdec-copy,auto-copy-safe"
        }
    }

    /// Avoids lookup-table scalers on Mesa's Intel driver (fixes horizontal black stripes).
    pub fn apply_renderer_workarounds(&self, renderer: &str) {
        *self.gl_renderer.borrow_mut() = renderer.to_string();
        if std::env::var_os(ENV_NO_GPU_WORKAROUNDS).is_some_and(|v| !v.is_empty() && v != "0") {
            return;
        }
        if !renderer.to_ascii_lowercase().contains("intel") {
            return;
        }
        for (opt, val) in [
            ("scale", "bicubic_fast"),
            ("cscale", "bicubic_fast"),
            ("dscale", "bilinear"),
            ("correct-downscaling", "no"),
        ] {
            self.set_str(opt, val);
        }
    }

    pub fn push_log(&self, line: String) {
        logging::push_ring_line(&line);
        let mut ring = self.log_lines.borrow_mut();
        if ring.len() >= 200 {
            ring.pop_front();
        }
        if self.verbose {
            eprintln!("{line}");
        }
        ring.push_back(line);
    }

    /// Drains all pending mpv events without blocking. Call from the GLib main loop.
    pub fn drain_events(&self) -> Vec<MpvEvent> {
        let mut out = Vec::new();
        let wakeup = self.wakeup.get();
        if !wakeup.is_null() {
            // SAFETY: wakeup state stays valid until `shutdown()`.
            unsafe {
                (*wakeup).pending.store(false, Ordering::Release);
            }
        }
        let handle = self.handle.get();
        if !self.alive.get() || handle.is_null() {
            return out;
        }

        loop {
            // SAFETY: valid handle, timeout=0.0 is non-blocking; event valid until next `wait_event`.
            let ev_ptr = unsafe { (self.lib.wait_event)(handle, 0.0) };
            if ev_ptr.is_null() {
                break;
            }
            // SAFETY: pointer returned by `mpv_wait_event` is valid.
            let ev = unsafe { &*ev_ptr };
            match ev.event_id {
                MPV_EVENT_NONE => break,
                MPV_EVENT_SHUTDOWN => {
                    out.push(MpvEvent::Shutdown);
                    break;
                }
                MPV_EVENT_FILE_LOADED => out.push(MpvEvent::FileLoaded),
                MPV_EVENT_START_FILE => out.push(MpvEvent::StartFile),
                MPV_EVENT_PLAYBACK_RESTART => out.push(MpvEvent::PlaybackRestart),
                MPV_EVENT_VIDEO_RECONFIG => out.push(MpvEvent::VideoReconfig),
                MPV_EVENT_END_FILE => {
                    let (reason, error) = if ev.data.is_null() {
                        (0, 0)
                    } else {
                        // SAFETY: `ev.data` points to `MpvEventEndFile` for `MPV_EVENT_END_FILE`.
                        let ef = unsafe { &*(ev.data as *const MpvEventEndFile) };
                        (ef.reason, ef.error)
                    };
                    out.push(MpvEvent::EndFile { reason, error });
                }
                MPV_EVENT_LOG_MESSAGE => {
                    if !ev.data.is_null() {
                        // SAFETY: `ev.data` points to `MpvEventLogMessage` for `MPV_EVENT_LOG_MESSAGE`.
                        let msg = unsafe { &*(ev.data as *const MpvEventLogMessage) };
                        let level = cstr_lossy(msg.level);
                        let prefix = cstr_lossy(msg.prefix);
                        let text = cstr_lossy(msg.text).trim().to_string();
                        self.push_log(format!("[{level}] {prefix}: {text}"));
                        out.push(MpvEvent::LogMessage {
                            level,
                            prefix,
                            text,
                        });
                    }
                }
                MPV_EVENT_PROPERTY_CHANGE => {
                    if !ev.data.is_null() {
                        // SAFETY: `ev.data` points to `MpvEventProperty` for `MPV_EVENT_PROPERTY_CHANGE`.
                        let prop = unsafe { &*(ev.data as *const MpvEventProperty) };
                        let name = cstr_lossy(prop.name);
                        // SAFETY: `prop.data` matches `prop.format`.
                        let value = unsafe { MpvValue::from_property_data(prop.format, prop.data) };
                        self.cache.borrow_mut().insert(name.clone(), value.clone());
                        if OBSERVED.contains(&name.as_str()) {
                            out.push(MpvEvent::PropertyChange { name, value });
                        }
                    }
                }
                MPV_EVENT_COMMAND_REPLY => {
                    let reply_id = ev.reply_userdata;
                    let error = ev.error;
                    if let Some(cb) = self.cmd_replies.borrow_mut().remove(&reply_id) {
                        cb(error);
                    }
                    out.push(MpvEvent::CommandReply { reply_id, error });
                }
                MPV_EVENT_GET_PROPERTY_REPLY => {
                    let reply_id = ev.reply_userdata;
                    let error = ev.error;
                    let value = if error >= 0 && !ev.data.is_null() {
                        // SAFETY: `ev.data` points to `MpvEventProperty`.
                        let prop = unsafe { &*(ev.data as *const MpvEventProperty) };
                        // SAFETY: `prop.data` matches `prop.format`.
                        unsafe { MpvValue::from_property_data(prop.format, prop.data) }
                    } else {
                        MpvValue::None
                    };
                    if let Some(cb) = self.get_replies.borrow_mut().remove(&reply_id) {
                        cb(error, value.clone());
                    }
                    out.push(MpvEvent::GetPropertyReply {
                        reply_id,
                        error,
                        value,
                    });
                }
                _ => {}
            }
        }
        out
    }

    pub fn cached(&self, name: &str) -> MpvValue {
        self.cache
            .borrow()
            .get(name)
            .cloned()
            .unwrap_or(MpvValue::None)
    }

    pub fn cached_f64(&self, name: &str, default: f64) -> f64 {
        self.cached(name).as_f64().unwrap_or(default)
    }

    pub fn cached_i64(&self, name: &str, default: i64) -> i64 {
        self.cached(name).as_i64().unwrap_or(default)
    }

    pub fn cached_bool(&self, name: &str, default: bool) -> bool {
        self.cached(name).as_bool().unwrap_or(default)
    }

    pub fn cached_str(&self, name: &str) -> Option<String> {
        self.cached(name).as_str().map(str::to_string)
    }

    /// Sets a property asynchronously via string value and optimistically updates cache.
    pub fn set_str(&self, name: &str, value: &str) -> bool {
        if !self.is_alive() {
            return false;
        }
        let cname = to_cstring(name);
        let cval = to_cstring(value);
        let mut ptr = cval.as_ptr() as *mut c_char;
        // SAFETY: valid handle; `mpv_set_property_async` copies the string before returning.
        let rc = unsafe {
            (self.lib.set_property_async)(
                self.handle.get(),
                0,
                cname.as_ptr(),
                MPV_FORMAT_STRING,
                (&mut ptr as *mut *mut c_char) as *mut c_void,
            )
        };
        if rc < 0 {
            self.push_log(format!("[set] {name}={value:?}: {}", self.lib.err_msg(rc)));
            return false;
        }
        self.cache
            .borrow_mut()
            .insert(name.to_string(), MpvValue::String(value.to_string()));
        true
    }

    pub fn set_bool(&self, name: &str, value: bool) -> bool {
        if !self.is_alive() {
            return false;
        }
        let cname = to_cstring(name);
        let mut flag: i32 = i32::from(value);
        // SAFETY: valid handle; libmpv reads `flag` synchronously before returning.
        let rc = unsafe {
            (self.lib.set_property_async)(
                self.handle.get(),
                0,
                cname.as_ptr(),
                MPV_FORMAT_FLAG,
                (&mut flag as *mut i32) as *mut c_void,
            )
        };
        if rc < 0 {
            self.push_log(format!("[set] {name}={value}: {}", self.lib.err_msg(rc)));
            return false;
        }
        self.cache
            .borrow_mut()
            .insert(name.to_string(), MpvValue::Flag(value));
        true
    }

    pub fn set_i64(&self, name: &str, value: i64) -> bool {
        if !self.is_alive() {
            return false;
        }
        let cname = to_cstring(name);
        let mut v = value;
        // SAFETY: valid handle; libmpv reads `v` synchronously before returning.
        let rc = unsafe {
            (self.lib.set_property_async)(
                self.handle.get(),
                0,
                cname.as_ptr(),
                MPV_FORMAT_INT64,
                (&mut v as *mut i64) as *mut c_void,
            )
        };
        if rc < 0 {
            self.push_log(format!("[set] {name}={value}: {}", self.lib.err_msg(rc)));
            return false;
        }
        self.cache
            .borrow_mut()
            .insert(name.to_string(), MpvValue::Int64(value));
        true
    }

    pub fn set_f64(&self, name: &str, value: f64) -> bool {
        if !self.is_alive() {
            return false;
        }
        let cname = to_cstring(name);
        let mut v = value;
        // SAFETY: valid handle; libmpv reads `v` synchronously before returning.
        let rc = unsafe {
            (self.lib.set_property_async)(
                self.handle.get(),
                0,
                cname.as_ptr(),
                MPV_FORMAT_DOUBLE,
                (&mut v as *mut f64) as *mut c_void,
            )
        };
        if rc < 0 {
            self.push_log(format!("[set] {name}={value}: {}", self.lib.err_msg(rc)));
            return false;
        }
        self.cache
            .borrow_mut()
            .insert(name.to_string(), MpvValue::Double(value));
        true
    }

    /// Synchronous string property set (used only when an immediate ordering guarantee is needed).
    pub fn set_str_sync(&self, name: &str, value: &str) -> bool {
        if !self.is_alive() {
            return false;
        }
        let cname = to_cstring(name);
        let cval = to_cstring(value);
        // SAFETY: valid handle and NUL-terminated C strings.
        let rc = unsafe {
            (self.lib.set_property_string)(self.handle.get(), cname.as_ptr(), cval.as_ptr())
        };
        if rc < 0 {
            self.push_log(format!("[set] {name}={value:?}: {}", self.lib.err_msg(rc)));
            return false;
        }
        self.cache
            .borrow_mut()
            .insert(name.to_string(), MpvValue::String(value.to_string()));
        true
    }

    pub fn add_f64(&self, name: &str, delta: f64, lo: f64, hi: f64) -> f64 {
        let next = (self.cached_f64(name, 0.0) + delta).clamp(lo, hi);
        self.set_f64(name, next);
        next
    }

    pub fn add_i64(&self, name: &str, delta: i64, lo: i64, hi: i64) -> i64 {
        let next = (self.cached_i64(name, 0) + delta).clamp(lo, hi);
        self.set_i64(name, next);
        next
    }

    pub fn get_property_async<F>(&self, name: &str, cb: F)
    where
        F: FnOnce(i32, MpvValue) + 'static,
    {
        if !self.is_alive() {
            cb(-3, MpvValue::None);
            return;
        }
        let id = self.next_reply_id.get();
        self.next_reply_id.set(id.wrapping_add(1).max(1));
        self.get_replies.borrow_mut().insert(id, Box::new(cb));
        let cname = to_cstring(name);
        // SAFETY: valid handle and NUL-terminated property name.
        let rc = unsafe {
            (self.lib.get_property_async)(self.handle.get(), id, cname.as_ptr(), MPV_FORMAT_NODE)
        };
        if rc < 0
            && let Some(cb) = self.get_replies.borrow_mut().remove(&id)
        {
            cb(rc, MpvValue::None);
        }
    }

    pub fn cmd(&self, args: &[&str]) -> bool {
        self.cmd_with_reply(args, |_| {})
    }

    pub fn cmd_with_reply<F>(&self, args: &[&str], cb: F) -> bool
    where
        F: FnOnce(i32) + 'static,
    {
        if !self.is_alive() {
            cb(-3);
            return false;
        }
        let id = self.next_reply_id.get();
        self.next_reply_id.set(id.wrapping_add(1).max(1));
        self.cmd_replies.borrow_mut().insert(id, Box::new(cb));

        let cstrings: Vec<_> = args.iter().map(|a| to_cstring(a)).collect();
        let mut ptrs: Vec<*const c_char> = cstrings.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(ptr::null());

        // SAFETY: `ptrs` is NULL-terminated and remains valid for the synchronous copy inside `mpv_command_async`.
        let rc = unsafe { (self.lib.command_async)(self.handle.get(), id, ptrs.as_mut_ptr()) };
        if rc < 0 {
            self.push_log(format!("[cmd] {args:?}: {}", self.lib.err_msg(rc)));
            if let Some(cb) = self.cmd_replies.borrow_mut().remove(&id) {
                cb(rc);
            }
            return false;
        }
        true
    }

    /// Loads a file or URL using the `mpv_command_node_async` map form (works on every mpv >= 0.35).
    pub fn load(&self, path: &str, start: Option<f64>) -> bool {
        if !self.is_alive() {
            return false;
        }
        let mut entries = vec![
            ("name".to_string(), MpvValue::String("loadfile".to_string())),
            ("url".to_string(), MpvValue::String(path.to_string())),
            ("flags".to_string(), MpvValue::String("replace".to_string())),
        ];
        if let Some(secs) = start
            && secs.is_finite()
            && secs > 0.0
        {
            entries.push((
                "options".to_string(),
                MpvValue::Map(vec![(
                    "start".to_string(),
                    MpvValue::String(format!("{secs:.2}")),
                )]),
            ));
        }

        let map_val = MpvValue::Map(entries);
        let mut arena = NodeArena::default();
        let mut root_node = arena.build(&map_val);
        // SAFETY: `arena` keeps all transitively referenced pointers alive during the synchronous copy in `mpv_command_node_async`.
        let rc = unsafe { (self.lib.command_node_async)(self.handle.get(), 0, &mut root_node) };
        if rc < 0 {
            self.push_log(format!(
                "[load] {path:?} start={start:?}: {}",
                self.lib.err_msg(rc)
            ));
            return false;
        }
        true
    }

    pub fn shutdown(&self) {
        if !self.alive.replace(false) {
            return;
        }
        self.cmd_replies.borrow_mut().clear();
        self.get_replies.borrow_mut().clear();
        let handle = self.handle.replace(ptr::null_mut());
        if !handle.is_null() {
            // SAFETY: clear callback before destroying handle so no thread can dereference `wakeup` after free.
            unsafe {
                (self.lib.set_wakeup_callback)(handle, None, ptr::null_mut());
                (self.lib.terminate_destroy)(handle);
            }
        }
        let wakeup = self.wakeup.replace(ptr::null_mut());
        if !wakeup.is_null() {
            // SAFETY: handle is destroyed so wakeup callback can no longer run.
            unsafe {
                drop(Box::from_raw(wakeup));
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn cstr_lossy(ptr: *const c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        // SAFETY: caller provides valid NUL-terminated C string from libmpv event.
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }
}
