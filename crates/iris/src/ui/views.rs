//! Shared GPUI view helpers: `model_listener` adapter and pure domain-to-repaint
//! predicates guarding unnecessary frame invalidation (e.g. hidden fullscreen chrome).

use gpui::{App, Context, Entity, Window};
use iris_app::PlaybackDomainChanges;
use iris_core::library::Kind;

use super::WindowShell;

/// Bridges any GPUI element/action callback onto `Entity<WindowShell>` regardless of the rendering view.
pub(in crate::ui) fn model_listener<E: 'static>(
    model: &Entity<WindowShell>,
    f: impl Fn(&mut WindowShell, &E, &mut Window, &mut Context<WindowShell>) + 'static,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
    let weak = model.downgrade();
    move |ev, window, cx| {
        let _ = weak.update(cx, |this, cx| f(this, ev, window, cx));
    }
}

/// Pure predicate deciding whether a playback session update batch requires repainting the window.
pub(in crate::ui) const fn should_repaint_playback(
    changes: &PlaybackDomainChanges,
    timeline_ticked: bool,
    stats_refreshed: bool,
    dock_visible: bool,
    settings_open: bool,
    popover_open: bool,
) -> bool {
    let is_audio = matches!(changes.media_kind, Some(Kind::Audio));
    changes.loaded_or_reconfigured
        || changes.other_session_changed
        || changes.buffering_changed
        || (changes.audio_devices_changed && settings_open)
        || changes.ended_settled
        || changes.error_surfaced
        || changes.duration_changed
        || changes.pause_or_speed_changed
        || changes.seeked
        || changes.audio_track_changed
        || changes.subtitle_track_changed
        || changes.volume_changed
        || stats_refreshed
        || (timeline_ticked && (dock_visible || is_audio))
        || (popover_open && changes.affects_transport_popover())
}

#[cfg(test)]
mod tests {
    use super::should_repaint_playback;
    use iris_app::PlaybackDomainChanges;
    use iris_core::library::Kind;
    #[test]
    fn playback_repaint_skips_hidden_fullscreen_ticks_and_closed_settings_device_hotplug() {
        let idle_video = PlaybackDomainChanges {
            media_kind: Some(Kind::Video),
            ..Default::default()
        };
        // Fullscreen video with chrome hidden: timeline tick causes zero repaints.
        assert!(!should_repaint_playback(
            &idle_video,
            true,
            false,
            false,
            false,
            false
        ));
        // Visible dock or active stats overlay still repaints.
        assert!(should_repaint_playback(
            &idle_video,
            true,
            false,
            true,
            false,
            false
        ));
        assert!(should_repaint_playback(
            &idle_video,
            false,
            true,
            false,
            false,
            false
        ));

        // Audio viewport card reflects timeline even when dock chrome is hidden.
        let idle_audio = PlaybackDomainChanges {
            media_kind: Some(Kind::Audio),
            ..Default::default()
        };
        assert!(should_repaint_playback(
            &idle_audio,
            true,
            false,
            false,
            false,
            false
        ));

        // Audio device hotplug only repaints when Settings or a transport popover is open.
        let devices = PlaybackDomainChanges {
            audio_devices_changed: true,
            ..idle_video
        };
        assert!(!should_repaint_playback(
            &devices, false, false, true, false, false
        ));
        assert!(should_repaint_playback(
            &devices, false, false, false, true, false
        ));
        assert!(should_repaint_playback(
            &devices, false, false, false, false, true
        ));
    }
}
