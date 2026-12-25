//! Hand-written dynamic FFI bindings to `libmpv.so.2` (client + render APIs) and libc helpers.
//!
//! Only symbols from `/usr/include/mpv/{client,render,render_gl}.h` (API 2.x, mpv >= 0.35) are used.

use std::ffi::{CStr, CString, c_char, c_double, c_int, c_void};
use std::path::PathBuf;
use std::sync::Arc;

use libloading::Library;

use crate::constants::ENV_LIBMPV;

#[repr(C)]
pub struct MpvHandle {
    _private: [u8; 0],
}

#[repr(C)]
pub struct MpvRenderContext {
    _private: [u8; 0],
}

pub type MpvFormat = c_int;
pub const MPV_FORMAT_NONE: MpvFormat = 0;
pub const MPV_FORMAT_STRING: MpvFormat = 1;
pub const MPV_FORMAT_FLAG: MpvFormat = 3;
pub const MPV_FORMAT_INT64: MpvFormat = 4;
pub const MPV_FORMAT_DOUBLE: MpvFormat = 5;
pub const MPV_FORMAT_NODE: MpvFormat = 6;
pub const MPV_FORMAT_NODE_ARRAY: MpvFormat = 7;
pub const MPV_FORMAT_NODE_MAP: MpvFormat = 8;
pub const MPV_FORMAT_BYTE_ARRAY: MpvFormat = 9;

pub type MpvEventId = c_int;
pub const MPV_EVENT_NONE: MpvEventId = 0;
pub const MPV_EVENT_SHUTDOWN: MpvEventId = 1;
pub const MPV_EVENT_LOG_MESSAGE: MpvEventId = 2;
pub const MPV_EVENT_GET_PROPERTY_REPLY: MpvEventId = 3;
pub const MPV_EVENT_SET_PROPERTY_REPLY: MpvEventId = 4;
pub const MPV_EVENT_COMMAND_REPLY: MpvEventId = 5;
pub const MPV_EVENT_START_FILE: MpvEventId = 6;
pub const MPV_EVENT_END_FILE: MpvEventId = 7;
pub const MPV_EVENT_FILE_LOADED: MpvEventId = 8;
pub const MPV_EVENT_VIDEO_RECONFIG: MpvEventId = 17;
pub const MPV_EVENT_PLAYBACK_RESTART: MpvEventId = 21;
pub const MPV_EVENT_PROPERTY_CHANGE: MpvEventId = 22;

pub const MPV_END_FILE_REASON_EOF: c_int = 0;
pub const MPV_END_FILE_REASON_STOP: c_int = 2;
pub const MPV_END_FILE_REASON_QUIT: c_int = 3;
pub const MPV_END_FILE_REASON_ERROR: c_int = 4;
pub const MPV_END_FILE_REASON_REDIRECT: c_int = 5;

pub const MPV_RENDER_PARAM_INVALID: c_int = 0;
pub const MPV_RENDER_PARAM_API_TYPE: c_int = 1;
pub const MPV_RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
pub const MPV_RENDER_PARAM_OPENGL_FBO: c_int = 3;
pub const MPV_RENDER_PARAM_FLIP_Y: c_int = 4;

pub const MPV_RENDER_UPDATE_FRAME: u64 = 1 << 0;

pub const MPV_RENDER_API_TYPE_OPENGL: &CStr = c"opengl";

#[repr(C)]
#[derive(Copy, Clone)]
pub union MpvNodeUnion {
    pub string: *mut c_char,
    pub flag: c_int,
    pub int64: i64,
    pub double_: c_double,
    pub list: *mut MpvNodeList,
    pub ba: *mut MpvByteArray,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct MpvNode {
    pub u: MpvNodeUnion,
    pub format: MpvFormat,
}

impl Default for MpvNode {
    fn default() -> Self {
        Self {
            u: MpvNodeUnion { int64: 0 },
            format: MPV_FORMAT_NONE,
        }
    }
}

#[repr(C)]
pub struct MpvNodeList {
    pub num: c_int,
    pub values: *mut MpvNode,
    pub keys: *mut *mut c_char,
}

#[repr(C)]
pub struct MpvByteArray {
    pub data: *mut c_void,
    pub size: usize,
}

#[repr(C)]
pub struct MpvEvent {
    pub event_id: MpvEventId,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct MpvEventProperty {
    pub name: *const c_char,
    pub format: MpvFormat,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct MpvEventLogMessage {
    pub prefix: *const c_char,
    pub level: *const c_char,
    pub text: *const c_char,
    pub log_level: c_int,
}

#[repr(C)]
pub struct MpvEventEndFile {
    pub reason: c_int,
    pub error: c_int,
    pub playlist_entry_id: i64,
    pub playlist_insert_id: i64,
    pub playlist_insert_num_entries: c_int,
}

#[repr(C)]
pub struct MpvRenderParam {
    pub param_type: c_int,
    pub data: *mut c_void,
}

#[repr(C)]
pub struct MpvOpenglInitParams {
    pub get_proc_address:
        Option<unsafe extern "C" fn(ctx: *mut c_void, name: *const c_char) -> *mut c_void>,
    pub get_proc_address_ctx: *mut c_void,
}

#[repr(C)]
pub struct MpvOpenglFbo {
    pub fbo: c_int,
    pub w: c_int,
    pub h: c_int,
    pub internal_format: c_int,
}

pub type WakeupCallback = unsafe extern "C" fn(ctx: *mut c_void);
pub type RenderUpdateCallback = unsafe extern "C" fn(ctx: *mut c_void);

/// Dynamically loaded libmpv function table. Kept alive via `Arc` for as long as any handle exists.
pub struct LibMpv {
    _lib: Library,
    pub client_api_version: unsafe extern "C" fn() -> u64,
    pub error_string: unsafe extern "C" fn(error: c_int) -> *const c_char,
    pub create: unsafe extern "C" fn() -> *mut MpvHandle,
    pub initialize: unsafe extern "C" fn(ctx: *mut MpvHandle) -> c_int,
    pub terminate_destroy: unsafe extern "C" fn(ctx: *mut MpvHandle),
    pub set_option_string: unsafe extern "C" fn(
        ctx: *mut MpvHandle,
        name: *const c_char,
        data: *const c_char,
    ) -> c_int,
    pub set_property_string: unsafe extern "C" fn(
        ctx: *mut MpvHandle,
        name: *const c_char,
        data: *const c_char,
    ) -> c_int,
    pub set_property_async: unsafe extern "C" fn(
        ctx: *mut MpvHandle,
        reply_userdata: u64,
        name: *const c_char,
        format: MpvFormat,
        data: *mut c_void,
    ) -> c_int,
    pub get_property_string:
        unsafe extern "C" fn(ctx: *mut MpvHandle, name: *const c_char) -> *mut c_char,
    pub get_property_async: unsafe extern "C" fn(
        ctx: *mut MpvHandle,
        reply_userdata: u64,
        name: *const c_char,
        format: MpvFormat,
    ) -> c_int,
    pub observe_property: unsafe extern "C" fn(
        ctx: *mut MpvHandle,
        reply_userdata: u64,
        name: *const c_char,
        format: MpvFormat,
    ) -> c_int,
    pub command_async: unsafe extern "C" fn(
        ctx: *mut MpvHandle,
        reply_userdata: u64,
        args: *mut *const c_char,
    ) -> c_int,
    pub command_node_async:
        unsafe extern "C" fn(ctx: *mut MpvHandle, reply_userdata: u64, args: *mut MpvNode) -> c_int,
    pub wait_event: unsafe extern "C" fn(ctx: *mut MpvHandle, timeout: c_double) -> *mut MpvEvent,
    pub set_wakeup_callback:
        unsafe extern "C" fn(ctx: *mut MpvHandle, cb: Option<WakeupCallback>, d: *mut c_void),
    pub request_log_messages:
        unsafe extern "C" fn(ctx: *mut MpvHandle, min_level: *const c_char) -> c_int,
    pub free: unsafe extern "C" fn(data: *mut c_void),
    pub render_context_create: unsafe extern "C" fn(
        res: *mut *mut MpvRenderContext,
        mpv: *mut MpvHandle,
        params: *mut MpvRenderParam,
    ) -> c_int,
    pub render_context_set_update_callback: unsafe extern "C" fn(
        ctx: *mut MpvRenderContext,
        callback: Option<RenderUpdateCallback>,
        callback_ctx: *mut c_void,
    ),
    pub render_context_update: unsafe extern "C" fn(ctx: *mut MpvRenderContext) -> u64,
    pub render_context_render:
        unsafe extern "C" fn(ctx: *mut MpvRenderContext, params: *mut MpvRenderParam) -> c_int,
    pub render_context_report_swap: unsafe extern "C" fn(ctx: *mut MpvRenderContext),
    pub render_context_free: unsafe extern "C" fn(ctx: *mut MpvRenderContext),
}

// SAFETY: libmpv API calls are documented thread-safe on distinct handles and the library table is immutable after load.
unsafe impl Send for LibMpv {}
// SAFETY: same as above; all function pointers are read-only once loaded.
unsafe impl Sync for LibMpv {}

impl LibMpv {
    pub fn load() -> Result<Arc<Self>, String> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(custom) = std::env::var_os(ENV_LIBMPV)
            && !custom.is_empty()
        {
            candidates.push(PathBuf::from(custom));
        }
        candidates.push(PathBuf::from("libmpv.so.2"));
        candidates.push(PathBuf::from("libmpv.so"));

        let mut last_err = String::new();
        let lib = candidates
            .into_iter()
            .find_map(|cand| {
                // SAFETY: loading a user-specified or standard system libmpv shared object.
                match unsafe { Library::new(&cand) } {
                    Ok(lib) => Some(lib),
                    Err(e) => {
                        last_err = format!("{}: {e}", cand.display());
                        None
                    }
                }
            })
            .ok_or_else(|| format!("Could not load libmpv ({last_err})"))?;

        macro_rules! sym {
            ($name:literal) => {{
                // SAFETY: symbol names and signatures match libmpv client.h / render.h API 2.x.
                let s = unsafe { lib.get($name) }
                    .map_err(|e| format!("Missing libmpv symbol {:?}: {e}", $name))?;
                *s
            }};
        }

        let table = Self {
            client_api_version: sym!(b"mpv_client_api_version\0"),
            error_string: sym!(b"mpv_error_string\0"),
            create: sym!(b"mpv_create\0"),
            initialize: sym!(b"mpv_initialize\0"),
            terminate_destroy: sym!(b"mpv_terminate_destroy\0"),
            set_option_string: sym!(b"mpv_set_option_string\0"),
            set_property_string: sym!(b"mpv_set_property_string\0"),
            set_property_async: sym!(b"mpv_set_property_async\0"),
            get_property_string: sym!(b"mpv_get_property_string\0"),
            get_property_async: sym!(b"mpv_get_property_async\0"),
            observe_property: sym!(b"mpv_observe_property\0"),
            command_async: sym!(b"mpv_command_async\0"),
            command_node_async: sym!(b"mpv_command_node_async\0"),
            wait_event: sym!(b"mpv_wait_event\0"),
            set_wakeup_callback: sym!(b"mpv_set_wakeup_callback\0"),
            request_log_messages: sym!(b"mpv_request_log_messages\0"),
            free: sym!(b"mpv_free\0"),
            render_context_create: sym!(b"mpv_render_context_create\0"),
            render_context_set_update_callback: sym!(b"mpv_render_context_set_update_callback\0"),
            render_context_update: sym!(b"mpv_render_context_update\0"),
            render_context_render: sym!(b"mpv_render_context_render\0"),
            render_context_report_swap: sym!(b"mpv_render_context_report_swap\0"),
            render_context_free: sym!(b"mpv_render_context_free\0"),
            _lib: lib,
        };

        // Check ABI version (major == 2 for libmpv.so.2, mpv >= 0.35).
        // SAFETY: `mpv_client_api_version` has no preconditions.
        let ver = unsafe { (table.client_api_version)() };
        let major = ver >> 16;
        if major < 2 {
            return Err(format!(
                "Unsupported libmpv API version {major}.{} (need >= 2.0 / mpv >= 0.35)",
                ver & 0xffff
            ));
        }

        Ok(Arc::new(table))
    }

    pub fn err_msg(&self, code: c_int) -> String {
        // SAFETY: `mpv_error_string` returns a static NUL-terminated string for any integer.
        let ptr = unsafe { (self.error_string)(code) };
        if ptr.is_null() {
            return format!("mpv error {code}");
        }
        // SAFETY: pointer returned by `mpv_error_string` is valid static C string.
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }
}

/// Resets `LC_NUMERIC` to `"C"` as required by `mpv_create()` after GTK initialization.
pub fn reset_lc_numeric_c() {
    // SAFETY: called on the main thread before creating libmpv handles; `"C"` is a static C string.
    unsafe {
        libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
    }
}

/// Sets an environment variable before GTK/GLib initializes threads (e.g. `GDK_BACKEND`).
pub fn set_env_pre_init(key: &str, value: &str) {
    // SAFETY: called synchronously at the start of `main()` before spawning any threads or calling `gtk::init`.
    unsafe {
        std::env::set_var(key, value);
    }
}

/// Helper to build a CString safely without panicking on embedded NUL bytes.
pub fn to_cstring(s: &str) -> CString {
    CString::new(s).unwrap_or_else(|_| {
        let cleaned: Vec<u8> = s.bytes().filter(|&b| b != 0).collect();
        CString::new(cleaned).unwrap_or_default()
    })
}
