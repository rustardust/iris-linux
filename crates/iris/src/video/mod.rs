//! Platform video surfaces. Each one puts mpv's picture *under* the GPUI
//! window content, so GPUI can paint panels and overlays on top of it.
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use anyhow::Result;
use futures::channel::mpsc::UnboundedReceiver;
use iris_app::VideoAttachSlot;
use iris_core::player::VideoRecoveryHandle;
use iris_mpv::RenderHandle;

/// Notification emitted after a GPU surface reset and rebuild completes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct VideoReset {
    /// True when the video worker captured the active video track and queued `restore_vid`.
    pub(crate) restored_vid: bool,
}

/// Shared contract implemented by the Linux EGL/GL video surface backend.
pub(super) trait VideoSurfaceBackend: Sized {
    fn attach(
        window: &gpui::Window,
        mpv: RenderHandle,
        recovery: VideoRecoveryHandle,
    ) -> Result<(Self, UnboundedReceiver<VideoReset>)>;

    #[allow(dead_code)]
    fn request_redraw(&self);

    fn set_frame(&self, x: f64, y: f64, w: f64, h: f64);

    fn set_scale(&mut self, scale: f64);

    /// Latest CPU-rendered frame, ready to paint through GPUI.
    fn frame_snapshot(&self) -> Option<(u64, std::sync::Arc<gpui::RenderImage>)> {
        None
    }

    /// Receiver signalled after each published frame so the UI can repaint the
    /// composited image itself.
    fn take_frame_notifications(&self) -> Option<futures::channel::mpsc::Receiver<()>> {
        None
    }
}

mod linux;

type PlatformVideoSurface = linux::LinuxVideoSurface;

struct SurfaceAdapter<B: VideoSurfaceBackend>(B);

impl<B: VideoSurfaceBackend> SurfaceAdapter<B> {
    fn set_frame(&self, x: f64, y: f64, w: f64, h: f64) {
        self.0.set_frame(x, y, w, h);
    }

    fn set_scale(&mut self, scale: f64) {
        self.0.set_scale(scale);
    }

    fn frame_snapshot(&self) -> Option<(u64, std::sync::Arc<gpui::RenderImage>)> {
        self.0.frame_snapshot()
    }

    fn take_frame_notifications(&self) -> Option<futures::channel::mpsc::Receiver<()>> {
        self.0.take_frame_notifications()
    }
}

pub(crate) struct VideoSurface(SurfaceAdapter<PlatformVideoSurface>);

impl VideoSurface {
    pub(crate) fn set_frame(&self, x: f64, y: f64, w: f64, h: f64) {
        self.0.set_frame(x, y, w, h);
    }

    pub(crate) fn set_scale(&mut self, scale: f64) {
        self.0.set_scale(scale);
    }

    /// Latest CPU-rendered video/photo frame, ready to paint through GPUI.
    pub(crate) fn frame_snapshot(&self) -> Option<(u64, std::sync::Arc<gpui::RenderImage>)> {
        self.0.frame_snapshot()
    }

    /// Receiver signalled after each published frame.
    pub(crate) fn take_frame_notifications(&self) -> Option<futures::channel::mpsc::Receiver<()>> {
        self.0.take_frame_notifications()
    }
}

pub(crate) fn attach(
    window: &gpui::Window,
    slot: VideoAttachSlot<'_>,
) -> Result<(VideoSurface, UnboundedReceiver<VideoReset>)> {
    let session = slot.session();
    let (backend, rx) =
        PlatformVideoSurface::attach(window, session.render_handle(), session.video_recovery())?;
    Ok((VideoSurface(SurfaceAdapter(backend)), rx))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use anyhow::Result;
    use futures::channel::mpsc::{UnboundedReceiver, unbounded};
    use iris_core::player::VideoRecoveryHandle;
    use iris_mpv::RenderHandle;

    use super::{SurfaceAdapter, VideoReset, VideoSurfaceBackend};

    #[derive(Default)]
    struct MockBackend {
        redraws: Cell<u32>,
        frame: Cell<[f64; 4]>,
        scale: f64,
    }

    impl VideoSurfaceBackend for MockBackend {
        fn attach(
            _window: &gpui::Window,
            _mpv: RenderHandle,
            _recovery: VideoRecoveryHandle,
        ) -> Result<(Self, UnboundedReceiver<VideoReset>)> {
            Ok((Self::default(), unbounded().1))
        }

        fn request_redraw(&self) {
            self.redraws.set(self.redraws.get() + 1);
        }

        fn set_frame(&self, x: f64, y: f64, w: f64, h: f64) {
            self.frame.set([x, y, w, h]);
            self.request_redraw();
        }

        fn set_scale(&mut self, scale: f64) {
            self.scale = scale;
            self.request_redraw();
        }
    }

    #[test]
    fn video_surface_delegates_through_shared_backend_trait() {
        let mut surface = SurfaceAdapter(MockBackend::default());
        surface.set_frame(10.0, 20.0, 1280.0, 720.0);
        surface.set_scale(1.75);
        assert_eq!(surface.0.frame.get(), [10.0, 20.0, 1280.0, 720.0]);
        assert_eq!(surface.0.scale, 1.75);
        assert_eq!(surface.0.redraws.get(), 2);
    }
}
