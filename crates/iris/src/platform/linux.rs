//! Linux (Wayland/X11) platform helpers.
//!
//! GPUI owns the actual windowing via its Wayland/X11 backends. Everything that
//! the macOS and Windows builds implement through native window handles is
//! routed to the closest GPUI equivalent here; compositor-controlled features
//! (global window position, traffic lights, native media keys) degrade to
//! best-effort no-ops instead of blocking startup.

use futures::channel::mpsc::UnboundedReceiver;
use gpui::Window;

use super::{DisplayWorkBounds, MediaKey, PinchEvent, WindowAspectLock};

/// Detects the active system locale tag. Linux falls back to the POSIX
/// environment variables handled by `iris_core::locale::detect_env_locale_tag`.
pub(super) fn system_locale_tag() -> Option<String> {
    None
}

/// Wayland clients have no server-side traffic lights; the GPUI shell draws its
/// own window controls, so there is nothing to sync.
pub(crate) fn sync_traffic_lights(_window: &Window, _visible: bool, _titlebar_h: f32) {}

/// The GPUI Linux backend does not expose a hit-test query for the pointer.
/// Reporting `true` keeps the custom window chrome visible instead of hiding it
/// on a spurious "pointer left" detection.
pub(crate) fn is_cursor_inside_window(_window: &Window) -> bool {
    true
}

pub(crate) fn mark_app_menus_dirty() {}

pub(crate) fn sync_app_menus() {}

pub(crate) fn sync_window_icon(_window: &Window) {}

pub(crate) fn sync_window_appearance(_window: &Window, _dark: bool) {}

pub(crate) fn set_always_on_top(_window: &Window, _on: bool) {}

/// Keeps the display awake during playback by holding a `systemd-inhibit` lock.
#[derive(Default)]
pub(crate) struct SleepPreventer {
    child: Option<std::process::Child>,
}

impl SleepPreventer {
    pub(crate) fn new() -> Self {
        Self { child: None }
    }

    pub(crate) fn set_active(&mut self, active: bool) {
        if active && self.child.is_none() {
            if let Ok(child) = std::process::Command::new("systemd-inhibit")
                .args([
                    "--what=idle:sleep",
                    "--who=Iris",
                    "--why=Video playback",
                    "--mode=block",
                    "sleep",
                    "infinity",
                ])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
            {
                self.child = Some(child);
            }
        } else if !active
            && let Some(mut child) = self.child.take()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for SleepPreventer {
    fn drop(&mut self) {
        self.set_active(false);
    }
}

/// Native trackpad pinch is delivered by the Wayland compositor as discrete
/// axis events, which GPUI already routes to the viewport. No extra monitor is
/// needed.
pub(crate) struct PinchMonitor;

impl PinchMonitor {
    pub(crate) fn attach(_window: &Window) -> Option<(Self, UnboundedReceiver<PinchEvent>)> {
        None
    }
}

/// Media keys are handled through MPRIS in a later phase; the shell tolerates a
/// missing bridge and keeps on-screen controls authoritative.
pub(crate) struct MediaKeyBridge;

impl MediaKeyBridge {
    pub(crate) fn attach(_window: &Window) -> Option<(Self, UnboundedReceiver<MediaKey>)> {
        None
    }

    pub(crate) fn update_now_playing(&mut self, _now_playing: Option<super::NowPlaying<'_>>) {}
}

pub(crate) fn begin_window_drag(window: &Window) {
    window.start_window_move();
}

pub(crate) fn is_window_maximized(window: &Window) -> bool {
    window.is_maximized() || window.is_fullscreen()
}

pub(crate) fn toggle_maximize(window: &Window) {
    window.zoom_window();
}

pub(crate) fn toggle_fullscreen(window: &Window, _always_on_top: bool) {
    window.toggle_fullscreen();
}

/// Wayland does not allow clients to constrain interactive resizes to an
/// aspect ratio; the viewport keeps the picture letterboxed instead.
pub(crate) fn sync_window_aspect_lock(_window: &Window, _lock: Option<WindowAspectLock>) {}

pub(crate) fn exit_fullscreen_unmaximized(window: &Window) {
    if window.is_fullscreen() {
        window.toggle_fullscreen();
    }
}

/// Returns the compositor-provided display bounds when available. The caller
/// falls back to `Window::display` when this returns `None`.
pub(crate) fn active_display_bounds(_window: &Window) -> Option<DisplayWorkBounds> {
    None
}

/// Wayland compositors own window placement, so programmatic repositioning is
/// skipped. The shell keeps the current size and skips the bounds-apply step.
pub(crate) fn prepare_set_window_bounds(
    _window: &Window,
    _x: f32,
    _y: f32,
    _w: f32,
    _h: f32,
) -> Option<Box<dyn FnOnce()>> {
    None
}

pub(crate) fn sync_fullscreen_shell(
    _window: &Window,
    _fullscreen: bool,
    _always_on_top: bool,
) {
}

pub(crate) fn titlebar_double_click(window: &Window) {
    window.zoom_window();
}

#[cfg(any(debug_assertions, feature = "devtools"))]
pub(crate) fn synth_mouse(
    _window: &Window,
    _click: bool,
    _x: f64,
    _y: f64,
) -> Option<Box<dyn FnOnce()>> {
    None
}

#[cfg(any(debug_assertions, feature = "devtools"))]
pub(crate) fn snapshot_window(_window: &Window, _path: &std::path::Path) -> anyhow::Result<()> {
    anyhow::bail!("window snapshots are not implemented on Linux yet")
}
