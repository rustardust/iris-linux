//! Inert plugin surface state.
//!
//! The Wasm plugin runtime, registry, installer, theme grants and source browsing were
//! removed from Iris. What remains is a small read-only surface so presentation code can
//! query “are there any plugin-provided toolbar buttons / overlays / themes?” and always
//! receive an empty answer. No plugin is ever loaded.

use std::sync::Arc;

use iris_api::v2::Capability;
use iris_api::v2::source::SourceDescriptor;
use iris_api::{
    CommandSpec, OverlayNode, PluginModal, SidebarPanel, SourceProviderSpec, StatusBadge,
    ThemeMode, ToolbarButton, UiThemeSpec,
};
use iris_core::locale::UiLocale;
use iris_core::preset::WorkspacePreset;

use crate::sources::ActiveStreamMeta;

/// Lifecycle state of an installed plugin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PluginStatus {
    #[default]
    Disabled,
    Ready,
}

/// Installed plugin description (always empty now).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub enabled: bool,
    pub status: PluginStatus,
}

/// One timed overlay cue (no plugin can publish any).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OverlayCue;

/// A rendered overlay frame (no plugin can publish any).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OverlayFrame {
    pub cues: Vec<OverlayCue>,
}

/// A plugin-contributed theme entry shown in theme pickers (always empty now).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginThemeOption {
    pub plugin_id: String,
    pub theme_id: String,
    pub display_name: String,
    pub preferred_chrome_style: Option<iris_core::settings::ResolvedChromeStyle>,
}

/// Maps a plugin-provided [`ChromeStyle`] hint to the host [`ResolvedChromeStyle`].
pub const fn api_to_resolved_chrome_style(
    style: iris_api::ChromeStyle,
) -> iris_core::settings::ResolvedChromeStyle {
    use iris_api::ChromeStyle;
    use iris_core::settings::ResolvedChromeStyle;
    match style {
        ChromeStyle::Standard => ResolvedChromeStyle::Standard,
        ChromeStyle::Floating => ResolvedChromeStyle::Floating,
        ChromeStyle::DualRow => ResolvedChromeStyle::DualRow,
        ChromeStyle::Minimal => ResolvedChromeStyle::Minimal,
    }
}

/// Why a plugin theme is or is not selectable (always [`PluginThemeStatus::Unavailable`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PluginThemeStatus {
    #[default]
    Unavailable,
    Active,
    Available,
    Disabled,
    PermissionDenied,
}

/// Kind of registry entry (kept for settings copy that still mentions registries).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistryKind {
    Plugin,
    Theme,
    Source,
    Tool,
}

/// Coarse capability group used by the deleted capability audit summary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditCapabilityGroup {
    Network,
    PlaybackControl,
    AnnotationsWrite,
    UiTheme,
    MediaSource,
}

/// Diagnostic log source for the deleted plugin diagnostics viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticSource {
    GuestLog,
    HostError,
    QuotaDenied,
    Lifecycle,
}

/// Lightweight summary of an active plugin theme's layout hints (always `None`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActiveThemeSummary {
    pub mode: Option<ThemeMode>,
    pub preferred_chrome_style: Option<iris_api::ChromeStyle>,
    pub shell: Option<iris_api::UiShellSpec>,
}

/// Diagnostic record used by the in-app debug console.
#[derive(Clone, Debug, Default)]
pub struct PluginLogEntry {
    pub message: String,
}

/// Snapshot of plugin diagnostics (always empty).
#[derive(Clone, Debug, Default)]
pub struct PluginDiagnosticsSnapshot {
    pub entries: Vec<PluginLogEntry>,
}

/// Inert plugin surface state.
#[derive(Default)]
pub struct PluginController {
    locale: UiLocale,
    stream_meta: Option<ActiveStreamMeta>,
    theme_summary: ActiveThemeSummary,
}

impl PluginController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_locale(&mut self, locale: UiLocale) {
        self.locale = locale;
    }

    pub const fn locale(&self) -> UiLocale {
        self.locale
    }

    pub fn shutdown(&self) {}

    /// No scoped grants can be released because no plugin ever ran.
    pub const fn scoped_released(&self) -> bool {
        false
    }

    pub fn list(&self) -> &[PluginInfo] {
        &[]
    }

    pub const fn is_ready(&self, _plugin_id: &str) -> bool {
        false
    }

    pub const fn has_sidebar_panels(&self) -> bool {
        false
    }

    pub const fn has_host_consent(&self) -> bool {
        false
    }

    pub const fn has_state_listeners(&self) -> bool {
        false
    }

    pub const fn is_github_installing(&self) -> bool {
        false
    }

    pub const fn has_pending_resolve(&self) -> bool {
        false
    }

    pub fn active_modal(&self) -> Option<(&str, &PluginModal)> {
        None
    }

    pub fn sidebar_panels(&self) -> &[SidebarPanel] {
        &[]
    }

    pub fn toolbar_buttons(&self) -> Vec<(&str, &ToolbarButton)> {
        Vec::new()
    }

    pub fn status_badges(&self) -> Vec<(&str, &StatusBadge)> {
        Vec::new()
    }

    pub fn source_providers(&self) -> Vec<(String, SourceProviderSpec)> {
        Vec::new()
    }

    pub fn media_sources(&self) -> Vec<(&str, &str, &SourceDescriptor)> {
        Vec::new()
    }

    pub fn commands(&self) -> Vec<(&str, &str, &CommandSpec)> {
        Vec::new()
    }

    pub fn overlay_nodes(&self) -> impl Iterator<Item = (&str, &OverlayNode)> {
        std::iter::empty()
    }

    pub fn overlay_frame(&self) -> Option<&Arc<OverlayFrame>> {
        None
    }

    pub fn source_filters(&self) -> &[iris_api::v2::source::SourceFilter] {
        &[]
    }

    pub fn active_theme(&self) -> Option<UiThemeSpec> {
        None
    }

    pub fn active_theme_summary(&self) -> Option<&ActiveThemeSummary> {
        None
    }

    pub fn select_theme(
        &mut self,
        _theme_id: &str,
    ) -> Result<Option<UiThemeSpec>, iris_api::v2::ErrorCode> {
        Ok(None)
    }

    pub fn selectable_plugin_themes(&self) -> Vec<PluginThemeOption> {
        Vec::new()
    }

    pub const fn plugin_theme_status(
        &self,
        _plugin_id: &str,
        _current_theme_id: &str,
    ) -> PluginThemeStatus {
        PluginThemeStatus::Unavailable
    }

    pub fn plugin_presets(&self) -> Vec<WorkspacePreset> {
        Vec::new()
    }

    pub fn plugin_preset_ids(&self) -> Vec<String> {
        Vec::new()
    }

    pub fn find_plugin_preset(&self, _id: &str) -> Option<WorkspacePreset> {
        None
    }

    pub fn find_plugin_preset_name(&self, _id: &str) -> Option<String> {
        None
    }

    pub fn clear_deferred_preset_activation(&mut self) {}

    pub fn active_stream_meta(&self) -> Option<&ActiveStreamMeta> {
        self.stream_meta.as_ref()
    }

    pub fn clear_active_stream_meta(&mut self) {
        self.stream_meta = None;
    }

    pub fn diagnostics(&self, _plugin_id: &str) -> PluginDiagnosticsSnapshot {
        PluginDiagnosticsSnapshot::default()
    }

    pub fn diagnostic_capability_label(_capability: Capability) -> &'static str {
        "—"
    }
}
