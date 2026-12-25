//! `gtk::GLArea` host rendering libmpv's OpenGL render API output.
//!
//! Uses `eglGetProcAddress` when the current GL context is EGL (Wayland and modern X11),
//! falling back to `glXGetProcAddressARB` otherwise. All GL and GTK calls stay on the GUI thread.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;
use std::rc::Rc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use gtk4::prelude::*;
use libloading::Library;

use super::Engine;
use super::ffi::{
    MPV_RENDER_API_TYPE_OPENGL, MPV_RENDER_PARAM_API_TYPE, MPV_RENDER_PARAM_FLIP_Y,
    MPV_RENDER_PARAM_INVALID, MPV_RENDER_PARAM_OPENGL_FBO, MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
    MPV_RENDER_UPDATE_FRAME, MpvOpenglFbo, MpvOpenglInitParams, MpvRenderContext, MpvRenderParam,
};

const GL_RENDERER: c_uint = 0x1F01;
const GL_FRAMEBUFFER_BINDING: c_uint = 0x8CA6;
const GL_FRAMEBUFFER: c_uint = 0x8D40;
const GL_VIEWPORT: c_uint = 0x0BA2;
#[cfg(feature = "e2e")]
const GL_RGBA: c_uint = 0x1908;
#[cfg(feature = "e2e")]
const GL_UNSIGNED_BYTE: c_uint = 0x1401;

type GlGetStringFn = unsafe extern "C" fn(name: c_uint) -> *const u8;
type GlGetIntegervFn = unsafe extern "C" fn(pname: c_uint, data: *mut c_int);
type GlBindFramebufferFn = unsafe extern "C" fn(target: c_uint, framebuffer: c_uint);
type GlGetErrorFn = unsafe extern "C" fn() -> c_uint;
#[cfg(feature = "e2e")]
type GlReadPixelsFn = unsafe extern "C" fn(
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    format: c_uint,
    pixel_type: c_uint,
    pixels: *mut c_void,
);

type EglGetCurrentContextFn = unsafe extern "C" fn() -> *mut c_void;
type EglGetProcAddressFn = unsafe extern "C" fn(name: *const c_char) -> *mut c_void;
type GlxGetProcAddressFn = unsafe extern "C" fn(name: *const c_char) -> *mut c_void;

struct GlLoaders {
    _egl: Option<Library>,
    _gl: Option<Library>,
    egl_get_current_context: Option<EglGetCurrentContextFn>,
    egl_get_proc_address: Option<EglGetProcAddressFn>,
    glx_get_proc_address: Option<GlxGetProcAddressFn>,
}

// SAFETY: loaded libraries and read-only function pointers are immutable after initialization.
unsafe impl Send for GlLoaders {}
// SAFETY: same as above.
unsafe impl Sync for GlLoaders {}

static GL_LOADERS: OnceLock<GlLoaders> = OnceLock::new();

fn loaders() -> &'static GlLoaders {
    GL_LOADERS.get_or_init(|| {
        // SAFETY: loading standard system EGL/GL libraries for proc address lookup.
        let egl = unsafe { Library::new("libEGL.so.1") }.ok();
        // SAFETY: loading standard system GL library as fallback for GLX contexts.
        let gl = unsafe { Library::new("libGL.so.1") }.ok();

        let egl_get_current_context = egl.as_ref().and_then(|l| {
            // SAFETY: matches EGL spec signature.
            unsafe { l.get::<EglGetCurrentContextFn>(b"eglGetCurrentContext\0") }
                .ok()
                .map(|s| *s)
        });
        let egl_get_proc_address = egl.as_ref().and_then(|l| {
            // SAFETY: matches EGL spec signature.
            unsafe { l.get::<EglGetProcAddressFn>(b"eglGetProcAddress\0") }
                .ok()
                .map(|s| *s)
        });
        let glx_get_proc_address = gl.as_ref().and_then(|l| {
            // SAFETY: matches GLX_ARB_get_proc_address signature.
            unsafe { l.get::<GlxGetProcAddressFn>(b"glXGetProcAddressARB\0") }
                .ok()
                .map(|s| *s)
        });

        GlLoaders {
            _egl: egl,
            _gl: gl,
            egl_get_current_context,
            egl_get_proc_address,
            glx_get_proc_address,
        }
    })
}

unsafe extern "C" fn get_proc_address(_ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    if name.is_null() {
        return ptr::null_mut();
    }
    catch_unwind(AssertUnwindSafe(|| {
        let l = loaders();
        // SAFETY: querying EGL current context on the GUI thread where the GLArea context is current.
        let using_egl = l
            .egl_get_current_context
            .is_some_and(|f| !unsafe { f() }.is_null());
        if using_egl && let Some(get_proc) = l.egl_get_proc_address {
            // SAFETY: `name` is a valid NUL-terminated GL symbol name.
            let p = unsafe { get_proc(name) };
            if !p.is_null() {
                return p;
            }
        }
        if let Some(get_proc) = l.glx_get_proc_address {
            // SAFETY: `name` is a valid NUL-terminated GL symbol name.
            let p = unsafe { get_proc(name) };
            if !p.is_null() {
                return p;
            }
        }
        // Fallback: look up directly via EGL/GL library symbols.
        if let Some(get_proc) = l.egl_get_proc_address {
            // SAFETY: `name` is a valid NUL-terminated GL symbol name.
            let p = unsafe { get_proc(name) };
            if !p.is_null() {
                return p;
            }
        }
        ptr::null_mut()
    }))
    .unwrap_or(ptr::null_mut())
}

fn load_gl_fn(name: &CStr) -> *mut c_void {
    // SAFETY: `name` is a static NUL-terminated GL function name; context is current.
    unsafe { get_proc_address(ptr::null_mut(), name.as_ptr()) }
}

struct RenderWakeup {
    pending: AtomicBool,
    tx: async_channel::Sender<()>,
}

unsafe extern "C" fn render_update_trampoline(ctx: *mut c_void) {
    if ctx.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: pointer stays valid until `release()` clears callback and frees render context.
        let state = unsafe { &*(ctx as *const RenderWakeup) };
        if !state.pending.swap(true, Ordering::AcqRel) {
            let _ = state.tx.try_send(());
        }
    }));
}

pub struct MpvGlArea {
    pub area: gtk4::GLArea,
    engine: Rc<Engine>,
    ctx: Cell<*mut MpvRenderContext>,
    wakeup: Cell<*mut RenderWakeup>,
    closed: Cell<bool>,
    ready_cb: RefCell<Option<Box<dyn Fn()>>>,
    gl_get_integerv: Cell<Option<GlGetIntegervFn>>,
    gl_bind_framebuffer: Cell<Option<GlBindFramebufferFn>>,
    gl_get_error: Cell<Option<GlGetErrorFn>>,
    #[cfg(feature = "e2e")]
    gl_read_pixels: Cell<Option<GlReadPixelsFn>>,
}

impl MpvGlArea {
    pub fn new(engine: Rc<Engine>) -> Rc<Self> {
        let area = gtk4::GLArea::new();
        area.set_auto_render(false);
        area.set_has_depth_buffer(false);
        area.set_has_stencil_buffer(false);
        area.set_hexpand(true);
        area.set_vexpand(true);
        area.set_can_focus(false);
        area.set_can_target(false);

        let self_rc = Rc::new(Self {
            area,
            engine,
            ctx: Cell::new(ptr::null_mut()),
            wakeup: Cell::new(ptr::null_mut()),
            closed: Cell::new(false),
            ready_cb: RefCell::new(None),
            gl_get_integerv: Cell::new(None),
            gl_bind_framebuffer: Cell::new(None),
            gl_get_error: Cell::new(None),
            #[cfg(feature = "e2e")]
            gl_read_pixels: Cell::new(None),
        });

        let r_realize = Rc::clone(&self_rc);
        self_rc.area.connect_realize(move |_| {
            r_realize.on_realize();
        });

        let r_render = Rc::clone(&self_rc);
        self_rc.area.connect_render(move |_, _| {
            r_render.on_render();
            glib::Propagation::Stop
        });

        let r_resize = Rc::clone(&self_rc);
        self_rc.area.connect_resize(move |_, _, _| {
            if !r_resize.closed.get() && !r_resize.ctx.get().is_null() {
                r_resize.area.queue_render();
            }
        });

        let r_scale = Rc::clone(&self_rc);
        self_rc.area.connect_scale_factor_notify(move |_| {
            if !r_scale.closed.get() && !r_scale.ctx.get().is_null() {
                r_scale.area.queue_render();
            }
        });

        let r_unrealize = Rc::clone(&self_rc);
        self_rc.area.connect_unrealize(move |_| {
            r_unrealize.release();
        });

        self_rc
    }

    pub fn set_on_ready<F: Fn() + 'static>(&self, f: F) {
        *self.ready_cb.borrow_mut() = Some(Box::new(f));
    }

    fn on_realize(self: &Rc<Self>) {
        if self.closed.get() || !self.ctx.get().is_null() || !self.engine.is_alive() {
            return;
        }
        self.area.make_current();
        if let Some(err) = self.area.error() {
            let msg = format!("GLArea context error: {err}");
            log::error!("{msg}");
            self.engine.push_log(msg);
            return;
        }

        // Resolve core GL helper functions while the context is current.
        let get_str_ptr = load_gl_fn(c"glGetString");
        let get_int_ptr = load_gl_fn(c"glGetIntegerv");
        let bind_fbo_ptr = load_gl_fn(c"glBindFramebuffer");
        let get_err_ptr = load_gl_fn(c"glGetError");
        if !get_int_ptr.is_null() {
            // SAFETY: pointer returned by `get_proc_address` for `glGetIntegerv`.
            let f: GlGetIntegervFn = unsafe { std::mem::transmute(get_int_ptr) };
            self.gl_get_integerv.set(Some(f));
        }
        if !bind_fbo_ptr.is_null() {
            // SAFETY: pointer returned by `get_proc_address` for `glBindFramebuffer`.
            let f: GlBindFramebufferFn = unsafe { std::mem::transmute(bind_fbo_ptr) };
            self.gl_bind_framebuffer.set(Some(f));
        }
        if !get_err_ptr.is_null() {
            // SAFETY: pointer returned by `get_proc_address` for `glGetError`.
            let f: GlGetErrorFn = unsafe { std::mem::transmute(get_err_ptr) };
            self.gl_get_error.set(Some(f));
        }
        #[cfg(feature = "e2e")]
        {
            let read_px_ptr = load_gl_fn(c"glReadPixels");
            if !read_px_ptr.is_null() {
                // SAFETY: pointer returned by `get_proc_address` for `glReadPixels`.
                let f: GlReadPixelsFn = unsafe { std::mem::transmute(read_px_ptr) };
                self.gl_read_pixels.set(Some(f));
            }
        }

        let renderer = if !get_str_ptr.is_null() {
            // SAFETY: pointer returned by `get_proc_address` for `glGetString`.
            let gl_get_string: GlGetStringFn = unsafe { std::mem::transmute(get_str_ptr) };
            // SAFETY: valid current GL context.
            let p = unsafe { gl_get_string(GL_RENDERER) };
            if p.is_null() {
                String::new()
            } else {
                // SAFETY: `glGetString(GL_RENDERER)` returns a static NUL-terminated string.
                unsafe { CStr::from_ptr(p as *const c_char) }
                    .to_string_lossy()
                    .into_owned()
            }
        } else {
            String::new()
        };

        let mut init_params = MpvOpenglInitParams {
            get_proc_address: Some(get_proc_address),
            get_proc_address_ctx: ptr::null_mut(),
        };
        let mut params = [
            MpvRenderParam {
                param_type: MPV_RENDER_PARAM_API_TYPE,
                data: MPV_RENDER_API_TYPE_OPENGL.as_ptr() as *mut c_void,
            },
            MpvRenderParam {
                param_type: MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                data: (&mut init_params as *mut MpvOpenglInitParams) as *mut c_void,
            },
            MpvRenderParam {
                param_type: MPV_RENDER_PARAM_INVALID,
                data: ptr::null_mut(),
            },
        ];

        let mut ctx_ptr: *mut MpvRenderContext = ptr::null_mut();
        // SAFETY: GL context is current, engine handle is valid, params array is terminated with INVALID.
        let rc = unsafe {
            (self.engine.lib().render_context_create)(
                &mut ctx_ptr,
                self.engine.raw_handle(),
                params.as_mut_ptr(),
            )
        };
        if rc < 0 || ctx_ptr.is_null() {
            let msg = format!(
                "mpv_render_context_create failed: {}",
                self.engine.lib().err_msg(rc)
            );
            log::error!("{msg}");
            self.engine.push_log(msg);
            return;
        }
        self.ctx.set(ctx_ptr);

        let (tx, rx) = async_channel::bounded::<()>(2);
        let wake_ptr = Box::into_raw(Box::new(RenderWakeup {
            pending: AtomicBool::new(false),
            tx,
        }));
        self.wakeup.set(wake_ptr);

        // SAFETY: `wake_ptr` outlives `ctx_ptr`; cleared in `release()`.
        unsafe {
            (self.engine.lib().render_context_set_update_callback)(
                ctx_ptr,
                Some(render_update_trampoline),
                wake_ptr as *mut c_void,
            );
        }

        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            while rx.recv().await.is_ok() {
                let Some(this) = weak.upgrade() else {
                    break;
                };
                if this.closed.get() {
                    break;
                }
                let wake = this.wakeup.get();
                if !wake.is_null() {
                    // SAFETY: `wake` is valid while not closed.
                    unsafe {
                        (*wake).pending.store(false, Ordering::Release);
                    }
                }
                let ctx = this.ctx.get();
                if !ctx.is_null() {
                    // SAFETY: `ctx` is valid until `release()`.
                    let flags = unsafe { (this.engine.lib().render_context_update)(ctx) };
                    if (flags & MPV_RENDER_UPDATE_FRAME) != 0 {
                        this.area.queue_render();
                    }
                }
            }
        });

        // Re-apply GPU-specific hwdec priority and Mesa Intel scaler workaround once renderer is known.
        let current_hwdec = self
            .engine
            .cached_str("hwdec")
            .unwrap_or_else(|| "no".to_string());
        if current_hwdec != "no" {
            self.engine
                .set_str("hwdec", Engine::hwdec_value(true, &renderer));
        }
        self.engine.apply_renderer_workarounds(&renderer);
        self.engine
            .push_log(format!("[info] gl: renderer={renderer}"));

        if let Some(cb) = self.ready_cb.borrow().as_ref() {
            cb();
        }
    }

    fn on_render(&self) {
        let ctx = self.ctx.get();
        if self.closed.get() || ctx.is_null() {
            return;
        }
        let mut fbo_id: c_int = 0;
        let scale = self.area.scale_factor().max(1);
        let mut w = (self.area.width() * scale).max(1);
        let mut h = (self.area.height() * scale).max(1);

        if let Some(gl_get_int) = self.gl_get_integerv.get() {
            // SAFETY: valid current GL context.
            unsafe {
                gl_get_int(GL_FRAMEBUFFER_BINDING, &mut fbo_id);
                let mut vp = [0_i32; 4];
                gl_get_int(GL_VIEWPORT, vp.as_mut_ptr());
                if vp[2] > 0 && vp[3] > 0 {
                    w = vp[2];
                    h = vp[3];
                }
            }
        }

        let mut fbo = MpvOpenglFbo {
            fbo: fbo_id,
            w,
            h,
            internal_format: 0,
        };
        let mut flip_y: c_int = 1;
        let mut params = [
            MpvRenderParam {
                param_type: MPV_RENDER_PARAM_OPENGL_FBO,
                data: (&mut fbo as *mut MpvOpenglFbo) as *mut c_void,
            },
            MpvRenderParam {
                param_type: MPV_RENDER_PARAM_FLIP_Y,
                data: (&mut flip_y as *mut c_int) as *mut c_void,
            },
            MpvRenderParam {
                param_type: MPV_RENDER_PARAM_INVALID,
                data: ptr::null_mut(),
            },
        ];

        // SAFETY: GL context is current and `ctx` is valid.
        unsafe {
            let rc = (self.engine.lib().render_context_render)(ctx, params.as_mut_ptr());
            if rc < 0 {
                log::warn!(
                    "mpv_render_context_render failed: {}",
                    self.engine.lib().err_msg(rc)
                );
            }
            // Restore GTK's framebuffer binding.
            if let Some(bind_fbo) = self.gl_bind_framebuffer.get() {
                bind_fbo(GL_FRAMEBUFFER, fbo_id as c_uint);
            }
            if let Some(get_err) = self.gl_get_error.get() {
                let err = get_err();
                if err != 0 {
                    log::debug!("GL error after mpv render: 0x{err:x}");
                }
            }
            (self.engine.lib().render_context_report_swap)(ctx);
        }
    }

    pub fn is_ready(&self) -> bool {
        !self.ctx.get().is_null() && !self.closed.get()
    }

    /// Reads the current rendered framebuffer as RGBA bytes `(width, height, data)` for e2e checks.
    #[cfg(feature = "e2e")]
    pub fn grab_rgba_framebuffer(&self) -> Option<(u32, u32, Vec<u8>)> {
        let ctx = self.ctx.get();
        if self.closed.get() || ctx.is_null() {
            return None;
        }
        let read_px = self.gl_read_pixels.get()?;
        self.area.make_current();
        self.area.attach_buffers();
        self.on_render();
        let scale = self.area.scale_factor().max(1);
        let w = (self.area.width() * scale).max(1) as usize;
        let h = (self.area.height() * scale).max(1) as usize;
        let mut buf = vec![0_u8; w * h * 4];
        // SAFETY: GL context is current and `buf` holds `w * h * 4` bytes matching `GL_RGBA`/`GL_UNSIGNED_BYTE`.
        unsafe {
            read_px(
                0,
                0,
                w as c_int,
                h as c_int,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                buf.as_mut_ptr() as *mut c_void,
            );
        }
        Some((w as u32, h as u32, buf))
    }

    pub fn release(&self) {
        let ctx = self.ctx.replace(ptr::null_mut());
        if !ctx.is_null() {
            if self.area.is_realized() {
                self.area.make_current();
            }
            // SAFETY: clear update callback before freeing render context with GL context current.
            unsafe {
                (self.engine.lib().render_context_set_update_callback)(ctx, None, ptr::null_mut());
                (self.engine.lib().render_context_free)(ctx);
            }
        }
        let wake = self.wakeup.replace(ptr::null_mut());
        if !wake.is_null() {
            // SAFETY: render callback is cleared and context is freed.
            unsafe {
                drop(Box::from_raw(wake));
            }
        }
    }

    pub fn shutdown(&self) {
        if self.closed.replace(true) {
            return;
        }
        self.release();
    }
}
