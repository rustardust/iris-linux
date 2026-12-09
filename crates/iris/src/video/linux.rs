//! Linux video surface.
//!
//! GPUI's Linux backends cannot host a native child surface under the UI the way
//! macOS (`CAOpenGLLayer`) or Windows (DirectComposition) can. Instead this
//! backend renders mpv frames with the OpenGL render API into an offscreen EGL
//! pbuffer owned by a dedicated worker thread, reads them back as BGRA, and the
//! viewport paints the latest frame through GPUI as a `RenderImage`.
//!
//! The render context is created synchronously during `attach` so that it exists
//! before the first `loadfile`; mpv refuses to initialise `vo=libmpv` otherwise.

use std::ffi::{c_char, c_int, c_void};
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use gpui::RenderImage;
use iris_core::player::VideoRecoveryHandle;
use iris_mpv::RenderHandle;
use iris_mpv::render::RenderContext;

use super::{VideoReset, VideoSurfaceBackend};

/// Largest surface we are willing to read back, in physical pixels.
const MAX_DIM: i32 = 4096;

// ---- minimal EGL / GL FFI (Mesa and any EGL 1.5 implementation) ----

type EGLDisplay = *mut c_void;
type EGLConfig = *mut c_void;
type EGLSurface = *mut c_void;
type EGLContext = *mut c_void;

const EGL_FALSE: u32 = 0;
const EGL_OPENGL_API: u32 = 0x30A2;
const EGL_PBUFFER_BIT: i32 = 0x0001;
const EGL_OPENGL_BIT: i32 = 0x0008;
const EGL_SURFACE_TYPE: i32 = 0x3033;
const EGL_RENDERABLE_TYPE: i32 = 0x3040;
const EGL_RED_SIZE: i32 = 0x3024;
const EGL_GREEN_SIZE: i32 = 0x3023;
const EGL_BLUE_SIZE: i32 = 0x3022;
const EGL_ALPHA_SIZE: i32 = 0x3021;
const EGL_WIDTH: i32 = 0x3057;
const EGL_HEIGHT: i32 = 0x3056;
const EGL_NONE: i32 = 0x3038;
const EGL_CONTEXT_MAJOR_VERSION: i32 = 0x3098;
const EGL_CONTEXT_MINOR_VERSION: i32 = 0x30FB;
const GL_BGRA: u32 = 0x80E1;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_COLOR_BUFFER_BIT: u32 = 0x4000;

#[link(name = "EGL")]
unsafe extern "C" {
    fn eglGetDisplay(native_display: *mut c_void) -> EGLDisplay;
    fn eglInitialize(dpy: EGLDisplay, major: *mut c_int, minor: *mut c_int) -> u32;
    fn eglChooseConfig(
        dpy: EGLDisplay,
        attrib_list: *const i32,
        configs: *mut EGLConfig,
        config_size: c_int,
        num_config: *mut c_int,
    ) -> u32;
    fn eglCreatePbufferSurface(
        dpy: EGLDisplay,
        config: EGLConfig,
        attrib_list: *const i32,
    ) -> EGLSurface;
    fn eglBindAPI(api: u32) -> u32;
    fn eglCreateContext(
        dpy: EGLDisplay,
        config: EGLConfig,
        share_context: EGLContext,
        attrib_list: *const i32,
    ) -> EGLContext;
    fn eglMakeCurrent(dpy: EGLDisplay, draw: EGLSurface, read: EGLSurface, ctx: EGLContext) -> u32;
    fn eglGetProcAddress(name: *const c_char) -> *mut c_void;
    fn eglDestroySurface(dpy: EGLDisplay, surface: EGLSurface) -> u32;
    fn eglDestroyContext(dpy: EGLDisplay, ctx: EGLContext) -> u32;
    fn eglTerminate(dpy: EGLDisplay) -> u32;
    fn eglGetError() -> i32;
}

#[link(name = "GL")]
unsafe extern "C" {
    fn glViewport(x: c_int, y: c_int, width: c_int, height: c_int);
    fn glFinish();
    fn glReadPixels(
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
        format: u32,
        type_: u32,
        pixels: *mut c_void,
    );
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: u32);
}

unsafe extern "C" fn mpv_get_proc_address(_ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: forwards the symbol name to EGL; Mesa resolves core GL entry points too.
    unsafe { eglGetProcAddress(name) }
}

/// An offscreen EGL OpenGL surface sized to the current video rect.
struct GlSurface {
    display: EGLDisplay,
    config: EGLConfig,
    surface: EGLSurface,
    context: EGLContext,
    size: (i32, i32),
}

impl GlSurface {
    fn new(width: i32, height: i32) -> Result<Self, String> {
        // SAFETY: standard EGL setup sequence; every failure path is checked.
        unsafe {
            let display = eglGetDisplay(ptr::null_mut());
            if display.is_null() {
                return Err("eglGetDisplay returned no display".into());
            }
            let (mut major, mut minor) = (0, 0);
            if eglInitialize(display, &mut major, &mut minor) == EGL_FALSE {
                return Err(format!("eglInitialize failed (0x{:x})", eglGetError()));
            }
            let attribs = [
                EGL_SURFACE_TYPE,
                EGL_PBUFFER_BIT,
                EGL_RENDERABLE_TYPE,
                EGL_OPENGL_BIT,
                EGL_RED_SIZE,
                8,
                EGL_GREEN_SIZE,
                8,
                EGL_BLUE_SIZE,
                8,
                EGL_ALPHA_SIZE,
                8,
                EGL_NONE,
            ];
            let mut config: EGLConfig = ptr::null_mut();
            let mut count = 0;
            if eglChooseConfig(display, attribs.as_ptr(), &mut config, 1, &mut count) == EGL_FALSE
                || count < 1
            {
                eglTerminate(display);
                return Err("no suitable EGL config (pbuffer+OpenGL)".into());
            }
            let surface = create_pbuffer(display, config, width, height);
            if surface.is_null() {
                eglTerminate(display);
                return Err(format!(
                    "eglCreatePbufferSurface failed (0x{:x})",
                    eglGetError()
                ));
            }
            eglBindAPI(EGL_OPENGL_API);
            let ctx_attribs = [
                EGL_CONTEXT_MAJOR_VERSION,
                3,
                EGL_CONTEXT_MINOR_VERSION,
                0,
                EGL_NONE,
            ];
            let mut context =
                eglCreateContext(display, config, ptr::null_mut(), ctx_attribs.as_ptr());
            if context.is_null() {
                let fallback = [EGL_NONE];
                context = eglCreateContext(display, config, ptr::null_mut(), fallback.as_ptr());
            }
            if context.is_null() {
                eglDestroySurface(display, surface);
                eglTerminate(display);
                return Err(format!("eglCreateContext failed (0x{:x})", eglGetError()));
            }
            if eglMakeCurrent(display, surface, surface, context) == EGL_FALSE {
                eglDestroyContext(display, context);
                eglDestroySurface(display, surface);
                eglTerminate(display);
                return Err(format!("eglMakeCurrent failed (0x{:x})", eglGetError()));
            }
            Ok(Self {
                display,
                config,
                surface,
                context,
                size: (width, height),
            })
        }
    }

    /// Recreates the pbuffer when the target size changes. A fresh pbuffer is
    /// simpler and safer than resizing one, and only happens on window resize.
    fn resize(&mut self, width: i32, height: i32) -> Result<(), String> {
        if self.size == (width, height) {
            return Ok(());
        }
        // SAFETY: all handles come from this surface's EGL setup and are replaced atomically below.
        unsafe {
            let surface = create_pbuffer(self.display, self.config, width, height);
            if surface.is_null() {
                return Err(format!(
                    "eglCreatePbufferSurface({width}x{height}) failed (0x{:x})",
                    eglGetError()
                ));
            }
            eglMakeCurrent(
                self.display,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            );
            let old = std::mem::replace(&mut self.surface, surface);
            eglDestroySurface(self.display, old);
            if eglMakeCurrent(self.display, self.surface, self.surface, self.context) == EGL_FALSE {
                return Err(format!(
                    "eglMakeCurrent(resize) failed (0x{:x})",
                    eglGetError()
                ));
            }
            self.size = (width, height);
            Ok(())
        }
    }
}

unsafe fn create_pbuffer(
    display: EGLDisplay,
    config: EGLConfig,
    width: i32,
    height: i32,
) -> EGLSurface {
    let attribs = [EGL_WIDTH, width, EGL_HEIGHT, height, EGL_NONE];
    // SAFETY: `display`/`config` are valid EGL handles.
    unsafe { eglCreatePbufferSurface(display, config, attribs.as_ptr()) }
}

impl Drop for GlSurface {
    fn drop(&mut self) {
        // SAFETY: tearing down the handles created by `GlSurface::new` exactly once.
        unsafe {
            eglMakeCurrent(
                self.display,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            );
            eglDestroyContext(self.display, self.context);
            eglDestroySurface(self.display, self.surface);
            eglTerminate(self.display);
        }
    }
}

// ---- shared state and the render worker ----

struct FrameSlot {
    seq: u64,
    image: Option<Arc<RenderImage>>,
}

struct Shared {
    /// Logical client rect of the video area, in points.
    rect: Mutex<(f64, f64, f64, f64)>,
    scale: Mutex<f64>,
    frame: Mutex<FrameSlot>,
    stop: AtomicBool,
}

pub(crate) struct LinuxVideoSurface {
    shared: Arc<Shared>,
    /// Signalled by the worker after each published frame. Capacity is one so a
    /// slow UI just coalesces repaints instead of queueing them.
    frame_rx: Mutex<Option<futures::channel::mpsc::Receiver<()>>>,
    wake: Sender<()>,
    worker: Option<JoinHandle<()>>,
    _mpv: RenderHandle,
    _recovery: VideoRecoveryHandle,
    _reset_tx: futures::channel::mpsc::UnboundedSender<VideoReset>,
}

impl VideoSurfaceBackend for LinuxVideoSurface {
    fn take_frame_notifications(&self) -> Option<futures::channel::mpsc::Receiver<()>> {
        self.frame_rx.lock().ok()?.take()
    }

    fn frame_snapshot(&self) -> Option<(u64, Arc<RenderImage>)> {
        let slot = self.shared.frame.lock().ok()?;
        Some((slot.seq, slot.image.clone()?))
    }

    fn attach(
        _window: &gpui::Window,
        mpv: RenderHandle,
        recovery: VideoRecoveryHandle,
    ) -> anyhow::Result<(Self, UnboundedReceiver<VideoReset>)> {
        let (reset_tx, reset_rx) = unbounded();
        let (wake, wake_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        let (frame_tx, frame_rx) = futures::channel::mpsc::channel::<()>(1);
        let shared = Arc::new(Shared {
            rect: Mutex::new((0.0, 0.0, 16.0, 9.0)),
            scale: Mutex::new(1.0),
            frame: Mutex::new(FrameSlot {
                seq: 0,
                image: None,
            }),
            stop: AtomicBool::new(false),
        });
        let worker_shared = Arc::clone(&shared);
        let mut worker_frame_tx = frame_tx;
        let update_wake = wake.clone();
        let worker_mpv = mpv.clone();
        let worker =
            iris_base::rt::spawn_thread(iris_base::rt::ThreadRole::VideoSurface, move || {
                let mut gl = match GlSurface::new(16, 9) {
                    Ok(gl) => gl,
                    Err(err) => {
                        let _ = ready_tx.send(Err(err));
                        return;
                    }
                };
                // SAFETY: the EGL context is current and `mpv_get_proc_address`
                // resolves GL symbols for it.
                let mut ctx = match unsafe {
                    RenderContext::new_gl(worker_mpv, mpv_get_proc_address, ptr::null_mut())
                } {
                    Ok(ctx) => ctx,
                    Err(err) => {
                        let _ = ready_tx.send(Err(format!("mpv render context: {err}")));
                        return;
                    }
                };
                ctx.set_update_callback(move || {
                    let _ = update_wake.send(());
                });
                if ready_tx.send(Ok(())).is_err() {
                    return;
                }
                let mut buf: Vec<u8> = Vec::new();
                let mut last_size = (0i32, 0i32);
                let mut rendered_once = false;
                loop {
                    match wake_rx.recv_timeout(Duration::from_millis(200)) {
                        Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                    if worker_shared.stop.load(Ordering::Relaxed) {
                        break;
                    }
                    // SAFETY: the EGL context created above is current on this thread.
                    let flags = unsafe { ctx.update() };
                    let (_, _, lw, lh) = match worker_shared.rect.lock() {
                        Ok(rect) => *rect,
                        Err(_) => break,
                    };
                    let scale = worker_shared.scale.lock().map(|s| *s).unwrap_or(1.0);
                    let scale = if scale.is_finite() && scale > 0.0 {
                        scale
                    } else {
                        1.0
                    };
                    let w = (lw * scale).round().clamp(0.0, MAX_DIM as f64) as i32;
                    let h = (lh * scale).round().clamp(0.0, MAX_DIM as f64) as i32;
                    if w < 2 || h < 2 {
                        continue;
                    }
                    let new_frame = flags & RenderContext::UPDATE_FRAME != 0;
                    let size_changed = (w, h) != last_size;
                    if !new_frame && !(size_changed && rendered_once) {
                        continue;
                    }
                    if let Err(err) = gl.resize(w, h) {
                        log::warn!("linux video: {err}");
                        continue;
                    }
                    // SAFETY: pbuffer + context are current, and `render_gl` targets FBO 0.
                    let rendered = unsafe {
                        glViewport(0, 0, w, h);
                        glClearColor(0.0, 0.0, 0.0, 1.0);
                        glClear(GL_COLOR_BUFFER_BIT);
                        // mpv writes the frame with GL's bottom-left origin and
                        // `glReadPixels` reads rows bottom-up, so a plain read
                        // already yields a top-down image; flipping here would
                        // mirror the picture vertically.
                        ctx.render_gl(0, w, h, false, false)
                    };
                    if let Err(err) = rendered {
                        log::debug!("linux video: render_gl failed: {err}");
                        continue;
                    }
                    let stride = w as usize * 4;
                    let needed = stride * h as usize;
                    if buf.len() != needed {
                        buf.resize(needed, 0);
                    }
                    // SAFETY: the framebuffer is `w x h` and `buf` holds `w*h*4` bytes.
                    unsafe {
                        glFinish();
                        glReadPixels(
                            0,
                            0,
                            w,
                            h,
                            GL_BGRA,
                            GL_UNSIGNED_BYTE,
                            buf.as_mut_ptr().cast(),
                        );
                    }
                    for px in buf.chunks_exact_mut(4) {
                        px[3] = 255;
                    }
                    let Some(image) = image::RgbaImage::from_raw(w as u32, h as u32, buf.clone())
                    else {
                        continue;
                    };
                    let render = Arc::new(RenderImage::new([image::Frame::new(image)]));
                    last_size = (w, h);
                    rendered_once = true;
                    if let Ok(mut slot) = worker_shared.frame.lock() {
                        slot.seq = slot.seq.wrapping_add(1);
                        slot.image = Some(render);
                    }
                    let _ = worker_frame_tx.try_send(());
                    // SAFETY: same current context; tells mpv the frame was presented.
                    ctx.report_swap();
                }
            })?;
        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(())) => {}
            Ok(Err(err)) => anyhow::bail!("linux video init failed: {err}"),
            Err(_) => anyhow::bail!("linux video init timed out"),
        }
        Ok((
            Self {
                shared,
                frame_rx: Mutex::new(Some(frame_rx)),
                wake,
                worker: Some(worker),
                _mpv: mpv,
                _recovery: recovery,
                _reset_tx: reset_tx,
            },
            reset_rx,
        ))
    }

    fn request_redraw(&self) {}

    fn set_frame(&self, x: f64, y: f64, w: f64, h: f64) {
        if let Ok(mut rect) = self.shared.rect.lock() {
            *rect = (x, y, w, h);
        }
        let _ = self.wake.send(());
    }

    fn set_scale(&mut self, scale: f64) {
        if let Ok(mut current) = self.shared.scale.lock() {
            *current = scale;
        }
        let _ = self.wake.send(());
    }

    #[cfg(any(debug_assertions, feature = "devtools"))]
    fn debug_force_device_reset(&self) -> bool {
        false
    }
}

impl Drop for LinuxVideoSurface {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        let _ = self.wake.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
