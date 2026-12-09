//! Small native window, power, gesture, media-key and thumbnail helpers,
//! isolated by operating system.

mod linux;

pub(crate) use linux::{
    MediaKeyBridge, PinchMonitor, SleepPreventer, active_display_bounds, begin_window_drag,
    exit_fullscreen_unmaximized, is_cursor_inside_window, is_window_maximized,
    mark_app_menus_dirty, prepare_set_window_bounds, set_always_on_top, sync_app_menus,
    sync_fullscreen_shell, sync_traffic_lights, sync_window_appearance, sync_window_aspect_lock,
    sync_window_icon, titlebar_double_click, toggle_fullscreen, toggle_maximize,
};

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::RenderImage;
use image::ImageDecoder as _;
use iris_core::locale::UiLocale;

pub(crate) const IS_MACOS: bool = false;

pub(crate) const fn reveal_in_file_manager_label(locale: UiLocale) -> &'static str {
    if IS_MACOS {
        locale.pick("在访达中显示", "Reveal in Finder")
    } else {
        locale.pick("在资源管理器中显示", "Show in Explorer")
    }
}

/// Detects the active system locale tag (e.g. `zh-Hans-CN`, `en-US`) with an
/// `IRIS_LOCALE` override and standard POSIX environment fallback.
pub(crate) fn system_locale_tag() -> Option<String> {
    if let Ok(explicit) = std::env::var("IRIS_LOCALE") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_owned());
        }
    }
    iris_core::locale::detect_env_locale_tag()
}

/// Active monitor geometry in the same logical coordinates as `gpui::Window::bounds()`,
/// plus system-bar insets (`menu bar` / `Dock` on macOS, `rcWork` taskbar insets on Windows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DisplayWorkBounds {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
    pub(crate) top_inset: f32,
    pub(crate) left_inset: f32,
    pub(crate) right_inset: f32,
    pub(crate) bottom_inset: f32,
}

impl DisplayWorkBounds {
    /// Returns the usable screen work rectangle excluding system bars (menu bar / Dock / taskbar).
    pub(crate) fn usable_work_rect(self) -> iris_app::WorkRect {
        let left = self.left_inset.max(0.0);
        let top = self.top_inset.max(0.0);
        let right = self.right_inset.max(0.0);
        let bottom = self.bottom_inset.max(0.0);
        iris_app::WorkRect {
            x: self.x + left,
            y: self.y + top,
            w: (self.w - left - right).max(iris_app::MIN_WINDOW_SIZE.0),
            h: (self.h - top - bottom).max(iris_app::MIN_WINDOW_SIZE.1),
        }
    }
}

/// Interactive window resize aspect-ratio constraint for fit-to-video windowed playback.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WindowAspectLock {
    /// Effective displayed video aspect ratio (`width / height`, strictly positive & finite).
    pub(crate) aspect: f32,
    /// Non-video horizontal chrome width in logical points (e.g. docked sidebar).
    pub(crate) chrome_w: f32,
    /// Non-video vertical chrome height in logical points (e.g. docked titlebar + dock).
    pub(crate) chrome_h: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PinchEvent {
    pub(crate) delta: f64,
    pub(crate) position: [f64; 2],
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum MediaKey {
    Play,
    Pause,
    Toggle,
    Next,
    Prev,
    Seek(f64),
}

#[allow(dead_code)]
pub(crate) struct NowPlaying<'a> {
    pub(crate) title: std::borrow::Cow<'a, str>,
    pub(crate) is_video: bool,
    pub(crate) state: &'a iris_core::player::PlaybackState,
}

/// Default folder for saved screenshots (`XDG_PICTURES_DIR`, `~/Pictures`, `~/Desktop`, `$HOME`).
pub(crate) fn default_screenshot_dir() -> PathBuf {
    if let Some(pictures) = std::env::var_os("XDG_PICTURES_DIR") {
        let pictures = PathBuf::from(pictures);
        if pictures.is_dir() {
            return pictures;
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let pics = PathBuf::from(&home).join("Pictures");
        if pics.is_dir() {
            return pics;
        }
        let desktop = PathBuf::from(&home).join("Desktop");
        if desktop.is_dir() {
            return desktop;
        }
        return PathBuf::from(home);
    }
    std::env::temp_dir()
}

/// Decodes a compact straight-BGRA `RenderImage` thumbnail entirely in memory.
pub(crate) fn decode_thumbnail(path: &Path, max_dim: u32) -> Option<Arc<RenderImage>> {
    let max_dim = max_dim.clamp(1, 2048);
    decode_thumbnail_fallback(path, max_dim)
}

const MAX_SOURCE_DIM: u32 = 16_384;

fn valid_thumbnail_source(width: u64, height: u64) -> bool {
    let limit = u64::from(MAX_SOURCE_DIM);
    (1..=limit).contains(&width) && (1..=limit).contains(&height) && width * height <= 100_000_000
}

/// Bounded cross-platform thumbnail decoder fallback with EXIF orientation support.
fn decode_thumbnail_fallback(path: &Path, max_dim: u32) -> Option<Arc<RenderImage>> {
    const MAX_BYTES: u64 = 128 * 1024 * 1024;
    let mut reader = image::ImageReader::open(path).ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_BYTES);
    limits.max_image_width = Some(MAX_SOURCE_DIM);
    limits.max_image_height = Some(MAX_SOURCE_DIM);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if !valid_thumbnail_source(width.into(), height.into()) {
        return None;
    }
    limits.reserve(decoder.total_bytes()).ok()?;
    decoder.set_limits(limits).ok()?;
    let img = image::DynamicImage::from_decoder(decoder).ok()?;
    let thumb = apply_exif_orientation(
        img.thumbnail(max_dim, max_dim),
        iris_core::photo::exif_orientation(path),
    );
    let mut rgba = thumb.into_rgba8();
    for px in rgba.as_chunks_mut::<4>().0 {
        px.swap(0, 2); // GPUI RenderImage expects straight BGRA.
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(rgba)])))
}

pub(crate) fn apply_exif_orientation(
    img: image::DynamicImage,
    orientation: u16,
) -> image::DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}
