//! Domain change / side-effect descriptors.
//!
//! These types used to describe the outcome of a plugin command batch. The plugin
//! runtime has been removed, so every producer now returns an empty batch; the types are
//! kept so orchestration code and presentation code can share one vocabulary.

use std::time::Duration;

use iris_api::v2::{ErrorCode, Id};
use iris_core::catalog::{QueueItem, QueueOrder, SidebarMode};
use iris_core::locale::UiLocale;

/// Canonical fallback title for remote media without a resolved name.
pub const DEFAULT_PLUGIN_MEDIA_TITLE: &str = "插件媒体";

/// Localized user-facing description for a protocol-2 [`ErrorCode`].
pub const fn error_code_label(code: ErrorCode) -> &'static str {
    crate::i18n::error_code_label(UiLocale::ZhHans, code)
}

/// Locale-parameterized user-facing description for a protocol-2 [`ErrorCode`].
pub const fn error_code_label_for(locale: UiLocale, code: ErrorCode) -> &'static str {
    crate::i18n::error_code_label(locale, code)
}

/// UI slots invalidated by a domain command batch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DirtySlots {
    pub sidebar: bool,
    pub status: bool,
    pub toolbar: bool,
    pub overlay: bool,
    pub theme: bool,
    pub presets: bool,
    pub modal: bool,
    pub sources: bool,
}

impl DirtySlots {
    pub const fn all() -> Self {
        Self {
            sidebar: true,
            status: true,
            toolbar: true,
            overlay: true,
            theme: true,
            presets: true,
            modal: true,
            sources: true,
        }
    }

    pub fn merge(&mut self, other: Self) {
        self.sidebar |= other.sidebar;
        self.status |= other.status;
        self.toolbar |= other.toolbar;
        self.overlay |= other.overlay;
        self.theme |= other.theme;
        self.presets |= other.presets;
        self.modal |= other.modal;
        self.sources |= other.sources;
    }
}

/// Pure domain change summary.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PluginDomainChanges {
    pub locations_reloaded: bool,
    pub catalog_changed: bool,
    pub favorites_changed: bool,
    pub theme_changed: bool,
    pub presets_changed: bool,
    pub modal_changed: bool,
    pub consent_changed: bool,
    pub close_overlays: bool,
    pub stream_meta_cleared: bool,
    pub playback_changed: bool,
    pub timeline_changed: bool,
    pub track_changed: bool,
    pub lut_changed: bool,
    pub overlay_changed: bool,
    pub annotations_changed: bool,
    pub uninstalled_changed: bool,
}

impl PluginDomainChanges {
    pub const fn merge(self, other: Self) -> Self {
        Self {
            locations_reloaded: self.locations_reloaded || other.locations_reloaded,
            catalog_changed: self.catalog_changed || other.catalog_changed,
            favorites_changed: self.favorites_changed || other.favorites_changed,
            theme_changed: self.theme_changed || other.theme_changed,
            presets_changed: self.presets_changed || other.presets_changed,
            modal_changed: self.modal_changed || other.modal_changed,
            consent_changed: self.consent_changed || other.consent_changed,
            close_overlays: self.close_overlays || other.close_overlays,
            stream_meta_cleared: self.stream_meta_cleared || other.stream_meta_cleared,
            playback_changed: self.playback_changed || other.playback_changed,
            timeline_changed: self.timeline_changed || other.timeline_changed,
            track_changed: self.track_changed || other.track_changed,
            lut_changed: self.lut_changed || other.lut_changed,
            overlay_changed: self.overlay_changed || other.overlay_changed,
            annotations_changed: self.annotations_changed || other.annotations_changed,
            uninstalled_changed: self.uninstalled_changed || other.uninstalled_changed,
        }
    }
}

/// Minimal ordered side effects emitted alongside a domain batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginSideEffect {
    ShowToast {
        message: String,
        is_error: bool,
    },
    ShowOsd {
        message: String,
    },
    FocusSidebar {
        open: Option<bool>,
        mode: Option<SidebarMode>,
    },
    CopyToClipboard {
        text: String,
    },
    SetAlwaysOnTop {
        enabled: bool,
    },
    QueueRemove {
        index: u32,
    },
    QueueClear,
    QueuePlayIndex {
        index: u32,
    },
    SetQueueOrder {
        order: QueueOrder,
    },
    QueueAdd {
        items: Vec<QueueItem>,
        play_next: bool,
    },
    SwitchVariant {
        variant_id: String,
    },
    StepMedia {
        delta: isize,
        wrap: bool,
    },
    TakeScreenshot,
    ToggleFullscreen,
    OpenExternalUrl(String),
    ScheduleBrowseTimeout {
        request_id: Id,
        timeout: Duration,
    },
    ScheduleResolveTimeout {
        request_id: Id,
        timeout: Duration,
    },
    MediaResolveStarted,
    MediaLoadCancelled,
    MediaOpenSucceeded,
    MediaOpenFailed {
        show_toast: bool,
    },
    PlaybackStopped,
    ScheduleOverlayWake {
        delay: Duration,
    },
    ClearOverlayWake,
    ClearOwnerGlyphs(String),
    ClearAllGlyphs,
    ResetThumbnails,
}

/// Complete domain delta and ordered side-effect batch.
#[derive(Default, Debug)]
pub struct PluginBatchOutcome {
    pub dirty_slots: DirtySlots,
    pub status_changed: bool,
    pub domain: PluginDomainChanges,
    pub effects: Vec<PluginSideEffect>,
}

impl PluginBatchOutcome {
    pub fn merge(&mut self, mut other: Self) {
        self.dirty_slots.merge(other.dirty_slots);
        self.status_changed |= other.status_changed;
        self.domain = self.domain.merge(other.domain);
        self.effects.append(&mut other.effects);
    }

    pub fn push_toast(&mut self, message: impl Into<String>, is_error: bool) {
        self.effects.push(PluginSideEffect::ShowToast {
            message: message.into(),
            is_error,
        });
    }
}

/// Outcome of routing a user-submitted stream URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenUrlOutcome {
    ResolvedByPlugin,
    OpenDirect { url: String },
    ValidationError(String),
}
