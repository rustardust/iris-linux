//! Inert application-layer adapters for the retired plugin runtime.
//!
//! Every helper here used to drive the Wasm plugin controller. With plugins gone these
//! are no-ops returning empty domain batches so the window shell keeps compiling.

use std::path::PathBuf;
use std::time::Instant;

use iris_api::v2::ErrorCode;

use super::AppModel;
use crate::events::PluginBatchOutcome;
use crate::playback::SessionPort;

impl<S: SessionPort> AppModel<S> {
    pub fn annotation_target(&self) -> Option<iris_core::store::AnnotationTarget> {
        self.catalog().annotation_target().ok()
    }

    pub fn apply_annotation_snapshot(
        &mut self,
        snapshot: iris_core::store::AnnotationSnapshot,
    ) -> bool {
        self.catalog_mut()
            .apply_annotation_snapshot(snapshot)
            .is_ok()
    }

    pub fn maybe_tick_plugins(&mut self, _now: Instant) -> PluginBatchOutcome {
        PluginBatchOutcome::default()
    }

    pub fn set_window_fullscreen(&mut self, _fullscreen: bool) {}

    pub fn broadcast_plugin_state_changed(&mut self, _now: Instant) -> PluginBatchOutcome {
        PluginBatchOutcome::default()
    }

    pub fn broadcast_plugin_media_closed(&mut self, _now: Instant) -> PluginBatchOutcome {
        PluginBatchOutcome::default()
    }

    pub fn broadcast_plugin_media_ended(&mut self, _now: Instant) -> PluginBatchOutcome {
        PluginBatchOutcome::default()
    }

    pub fn broadcast_plugin_seeked(&mut self, _position: f64, _now: Instant) -> PluginBatchOutcome {
        PluginBatchOutcome::default()
    }

    pub fn broadcast_plugin_workspace_changed(&mut self, _now: Instant) -> PluginBatchOutcome {
        PluginBatchOutcome::default()
    }

    pub fn broadcast_plugin_queue_changed(&mut self, _now: Instant) -> PluginBatchOutcome {
        PluginBatchOutcome::default()
    }

    pub fn clear_plugin_modal_error(&mut self) {}

    pub fn install_plugin_from_github(
        &mut self,
        _raw_spec: &str,
    ) -> Result<PluginBatchOutcome, String> {
        Err("插件系统已移除".to_owned())
    }

    pub fn browse_plugin_source(
        &mut self,
        _plugin_id: &str,
        _source_id: &str,
        _folder_id: Option<String>,
        _next_page: Option<String>,
        _query: Option<String>,
        _now: Instant,
    ) -> (bool, PluginBatchOutcome) {
        (false, PluginBatchOutcome::default())
    }

    pub fn refresh_plugin_source(
        &mut self,
        _plugin_id: &str,
        _source_id: &str,
        _query: String,
        _supports_search: bool,
        _now: Instant,
    ) -> Option<(bool, PluginBatchOutcome)> {
        None
    }

    pub fn manage_plugin_source(
        &mut self,
        _plugin_id: &str,
        _source_id: &str,
        _action: iris_api::SourceManageAction,
        _now: Instant,
    ) -> PluginBatchOutcome {
        PluginBatchOutcome::default()
    }

    pub fn resolve_plugin_entry(
        &mut self,
        _plugin_id: &str,
        _source_id: &str,
        _entry_id: &str,
        _title: Option<String>,
        _variant: Option<String>,
        _now: Instant,
    ) -> PluginBatchOutcome {
        PluginBatchOutcome::default()
    }

    pub fn switch_stream_variant(
        &mut self,
        _variant_id: &str,
        _now: Instant,
    ) -> Option<PluginBatchOutcome> {
        None
    }

    pub fn debug_dev_review_path(
        &mut self,
        _path: PathBuf,
    ) -> (Result<iris_api::v2::Id, ErrorCode>, PluginBatchOutcome) {
        (Err(ErrorCode::Unsupported), PluginBatchOutcome::default())
    }

    pub fn debug_dev_reload_plugin(
        &mut self,
        _plugin_id: &str,
        _path: Option<PathBuf>,
    ) -> (Result<(), ErrorCode>, PluginBatchOutcome) {
        (Err(ErrorCode::Unsupported), PluginBatchOutcome::default())
    }
}
