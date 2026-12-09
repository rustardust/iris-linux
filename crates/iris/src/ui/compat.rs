//! Inert presentation adapters for the retired plugin runtime.
//!
//! The Wasm plugin host, registry, installer, consent flow, source browsing, themes,
//! overlays and diagnostics have been removed from this Linux build. These methods keep
//! the surrounding window shell compiling and behaving as if no plugin ever contributed
//! anything: queries return empty/false, mutations are no-ops.

use std::sync::Arc;

use gpui::{Context, RenderImage, SharedString, Window};
use iris_app::{PluginBatchOutcome, PluginController, PluginSideEffect};
use iris_core::media_uri::MediaUri;

use super::WindowShell;
use crate::assets::Icon;

impl WindowShell {
    pub(in crate::ui) fn plugins(&self) -> &PluginController {
        self.app.plugins()
    }

    pub(super) fn has_active_modal(&self) -> bool {
        self.has_host_consent()
            || self.overlays.settings_open
            || self.overlays.palette_open
            || self.overlays.dialog.is_some()
            || self.plugins().active_modal().is_some()
    }

    /// Single source of truth for any overlay that blocks background playback / workspace shortcuts.
    pub(super) fn has_blocking_overlay(&self) -> bool {
        self.has_active_modal()
            || self.overlays.context_menu.is_some()
            || self.overlays.popover.is_some()
            || self.app_menu_visible()
    }

    pub(super) fn sidebar_is_visible(&self) -> bool {
        if self.is_fullscreen() {
            self.overlays.dir_popup.is_open()
        } else {
            self.settings().directory_open
        }
    }

    pub(super) const fn has_host_consent(&self) -> bool {
        false
    }

    /// Applies a (now always empty) plugin domain batch: only show queued toasts.
    pub(in crate::ui) fn apply_plugin_outcome(
        &mut self,
        outcome: PluginBatchOutcome,
        _window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        for effect in outcome.effects {
            if let PluginSideEffect::ShowToast { message, is_error } = effect {
                self.push_plugin_toast(message, is_error);
            }
        }
        self.notify_ui(cx);
    }

    fn push_plugin_toast(&mut self, message: String, is_error: bool) {
        let _ = (message, is_error);
    }

    pub(in crate::ui) fn sync_view_timer(&mut self, cx: &mut Context<Self>) {
        self.notify_ui(cx);
    }

    pub(in crate::ui) fn sync_overlay_clock(&mut self) {}

    pub(in crate::ui) fn update_overlay_window(&mut self, _cx: &mut Context<Self>) {}

    pub(in crate::ui) fn step_timed_overlay_frame(&mut self, _cx: &mut Context<Self>) {}

    pub(in crate::ui) fn reconcile_enhancements(&mut self, _cx: &mut Context<Self>) {}

    pub(in crate::ui) fn broadcast_workspace_changed_now(
        &mut self,
        _window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.notify_ui(cx);
    }

    pub(in crate::ui) fn broadcast_queue_changed_now(
        &mut self,
        _window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.notify_ui(cx);
    }

    pub(in crate::ui) fn advance_plugin_media(&mut self, _cx: &mut Context<Self>) -> bool {
        true
    }

    pub(in crate::ui) fn advance_plugin_seek(&mut self, _cx: &mut Context<Self>) {}

    pub(in crate::ui) fn announce_plugin_media_if_loaded(&mut self, _cx: &mut Context<Self>) {}

    pub(in crate::ui) fn close_plugin_browse(&mut self) {}

    pub(super) fn submit_active_plugin_modal(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    pub(super) fn cancel_active_plugin_modal(
        &mut self,
        _window: Option<&mut Window>,
        _cx: &mut Context<Self>,
    ) {
    }

    pub(super) fn approve_host_consent(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    pub(super) fn cancel_host_consent(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    pub(super) fn invoke_plugin_command(
        &mut self,
        _plugin_id: &str,
        _command_id: &str,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    pub(super) fn invoke_plugin_action(
        &mut self,
        _plugin_id: &str,
        _action_id: &str,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn invoke_plugin_source_entry_action(
        &mut self,
        _plugin_id: &str,
        _source_id: &str,
        _folder_id: Option<String>,
        _entry_id: &str,
        _action_id: &str,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }

    pub(in crate::ui) fn review_plugin_path(
        &mut self,
        _path: std::path::PathBuf,
        _window: Option<&mut Window>,
        _cx: &mut Context<Self>,
    ) {
    }

    pub(in crate::ui) fn reload_plugins(&mut self, _cx: &mut Context<Self>) {}

    pub(in crate::ui) fn clear_plugin_sidebar_runtime(
        &mut self,
        _plugin_id: &str,
        _window: Option<&mut Window>,
        _cx: &mut Context<Self>,
    ) {
    }

    pub(in crate::ui) fn open_user_url(
        &mut self,
        _url: &str,
        _selected: &str,
        _cx: &mut Context<Self>,
    ) -> bool {
        false
    }

    pub(in crate::ui) fn copy_markers_markdown(&mut self, _cx: &mut Context<Self>) {}

    pub(in crate::ui) fn copy_markers_ffmetadata(&mut self, _cx: &mut Context<Self>) {}

    pub(in crate::ui) fn refresh_annotations(&mut self, cx: &mut Context<Self>) {
        self.notify_ui(cx);
    }

    /// Applies a local annotation edit directly against the owner-side store.
    pub(in crate::ui) fn native_annotation(
        &mut self,
        edit: Option<iris_core::store::AnnotationEdit>,
        cx: &mut Context<Self>,
    ) {
        let Some(edit) = edit else { return };
        let Some(uri) = self.playback_view().current_media_uri() else {
            return;
        };
        if !self.playback_view().may_share_current_identity() {
            return;
        }
        let Some(target) = self.app.annotation_target() else {
            return;
        };
        let result = target.transact(
            Some((std::slice::from_ref(&uri), &edit)),
            "host",
            |_, _| Ok(std::sync::Arc::new(()) as std::sync::Arc<dyn std::any::Any + Send + Sync>),
            || Ok(()),
        );
        if let Ok(snapshot) = result
            && self.app.apply_annotation_snapshot(snapshot)
        {
            self.refresh_annotations(cx);
        }
    }

    pub(in crate::ui) fn next_quick_marker_id(&self, position_ms: u64) -> String {
        format!("mark-{position_ms}")
    }

    pub(in crate::ui) fn request_plugin_thumbnails(
        &mut self,
        _uris: Vec<MediaUri>,
        _cx: &mut Context<Self>,
    ) {
    }

    pub(in crate::ui) fn cached_plugin_thumbnail(
        &self,
        _uri: &MediaUri,
    ) -> Option<Arc<RenderImage>> {
        None
    }

    pub(in crate::ui) const fn needs_plugin_thumbnail(&self, _uri: &MediaUri) -> bool {
        false
    }

    pub(in crate::ui) fn evict_plugin_inline_svgs(
        &mut self,
        _plugin_id: &str,
        _window: Option<&mut Window>,
        _cx: &mut Context<Self>,
    ) {
    }

    pub(in crate::ui) fn plugin_source_icon(&self, _plugin_id: &str, _source_id: &str) -> Icon {
        Icon::Puzzle
    }

    pub(in crate::ui) fn plugin_source_badge(
        &self,
        _plugin_id: &str,
        _source_id: &str,
    ) -> SharedString {
        SharedString::default()
    }

    /// Returns the dock's logical available width normalized to 1.0× UI scale.
    pub(in crate::ui) fn plugin_slot_norm_width(&self, window: Option<&Window>) -> f32 {
        use iris_api::DockMode;
        use iris_core::settings::ResolvedChromeStyle;

        let raw_w = self
            .chrome
            .probes
            .dock_bounds
            .get()
            .map(|b| f32::from(b.size.width))
            .filter(|w| w.is_finite() && *w > 0.)
            .or_else(|| window.map(|w| self.dock_available_width(w)))
            .unwrap_or_else(|| {
                let total = self
                    .chrome
                    .geometry
                    .last_window_size()
                    .map_or(960., |(w, _)| w);
                let base = if !self.is_fullscreen() && self.settings().directory_open {
                    (total - self.settings().directory_width).max(0.)
                } else {
                    total
                };
                let shell = self.effective_shell_config();
                match shell.dock {
                    DockMode::FloatingAutoHide | DockMode::BottomHover => {
                        let margin = shell.dock_margin.unwrap_or(12.);
                        let inner = (base - margin * 2.).max(0.);
                        match shell.floating_dock_max_width {
                            Some(max_w) if max_w <= 0. => inner,
                            Some(max_w) => inner.min(max_w),
                            None if shell.chrome_style == ResolvedChromeStyle::Floating => {
                                inner.min(760.)
                            }
                            None => inner,
                        }
                    }
                    DockMode::Docked | DockMode::Hidden => base,
                }
            });
        let scale = self.settings().ui_font_scale;
        let scale = if scale.is_finite() {
            scale.clamp(
                iris_core::settings::MIN_UI_FONT_SCALE,
                iris_core::settings::MAX_UI_FONT_SCALE,
            )
        } else {
            1.0
        };
        if raw_w.is_finite() {
            raw_w.max(0.) / scale
        } else {
            0.
        }
    }
}
