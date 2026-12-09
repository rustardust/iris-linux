//! Read-only catalog source metadata.
//!
//! Remote `MediaSource` browsing was provided by the plugin runtime, which has been
//! removed. The [`ActiveSource`] enum and its payload survive only so presentation code
//! can keep matching on a type instead of special-casing the absence of remote sources;
//! every catalog is now local (`ActiveSource::Local`).

use iris_api::StreamVariant;
use iris_api::v2::source::{BreadcrumbItem, PlaylistEntry};
use iris_core::media_uri::MediaUri;

/// Remote plugin `MediaSource` browsing state. Retained as an inert data type; the
/// plugin runtime that produced it no longer exists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginSourceView {
    pub plugin_id: String,
    pub plugin_name: String,
    pub source_id: String,
    pub source_name: String,
    pub supports_search: bool,
    pub auth_command_id: Option<String>,
    pub folder_id: Option<String>,
    pub parent_id: Option<String>,
    pub title: String,
    pub breadcrumbs: Vec<BreadcrumbItem>,
    pub next_page: Option<String>,
    pub authenticated: bool,
    pub auth_hint: Option<String>,
    pub loading: bool,
    pub error: Option<String>,
    /// Trimmed remote search query that produced the current server-side page set, if any.
    pub remote_search_query: Option<String>,
}

/// Tracks which media source is currently browsed in the catalog Files view.
///
/// Only [`ActiveSource::Local`] is ever constructed now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ActiveSource {
    #[default]
    Local,
    Plugin(Box<PluginSourceView>),
}

impl ActiveSource {
    pub fn is_local(&self) -> bool {
        matches!(self, Self::Local)
    }

    pub fn display_badge(&self) -> Option<String> {
        match self {
            Self::Local => None,
            Self::Plugin(ps) => Some(format!("{} · {}", ps.plugin_name, ps.source_name)),
        }
    }
}

/// Metadata for a currently playing remote stream with switchable quality variants.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActiveStreamMeta {
    pub plugin_id: Option<String>,
    pub source_id: Option<String>,
    pub entry_id: Option<String>,
    pub variants: Vec<StreamVariant>,
    pub active_variant: Option<String>,
}

impl ActiveStreamMeta {
    pub fn matches_source(&self, pid: Option<&str>, sid: Option<&str>) -> bool {
        pid.is_none_or(|p| self.plugin_id.as_deref() == Some(p))
            && sid.is_none_or(|s| self.source_id.as_deref() == Some(s))
    }
}

/// Resolves the playlist entry that matches the current playback source/entry pair.
pub fn resolve_playlist_current(
    playlist: &[PlaylistEntry],
    playback_source_id: Option<&str>,
    playback_entry_id: Option<&str>,
    requested: Option<(&str, &str)>,
) -> Option<(String, String)> {
    if playlist.is_empty() {
        return None;
    }
    if let (Some(sid), Some(eid)) = (playback_source_id, playback_entry_id)
        && playlist
            .iter()
            .any(|p| p.source_id == sid && p.entry_id == eid)
    {
        return Some((sid.to_owned(), eid.to_owned()));
    }
    if let Some(eid) = playback_entry_id {
        if let Some((req_sid, _)) = requested
            && playlist
                .iter()
                .any(|p| p.source_id == req_sid && p.entry_id == eid)
        {
            return Some((req_sid.to_owned(), eid.to_owned()));
        }
        if let Some(p) = playlist.iter().find(|p| p.entry_id == eid) {
            return Some((p.source_id.clone(), p.entry_id.clone()));
        }
    }
    if let Some((req_sid, req_eid)) = requested
        && playlist
            .iter()
            .any(|p| p.source_id == req_sid && p.entry_id == req_eid)
    {
        return Some((req_sid.to_owned(), req_eid.to_owned()));
    }
    playlist
        .first()
        .map(|p| (p.source_id.clone(), p.entry_id.clone()))
}

/// Finds the playlist index matching the current playback target.
pub fn find_plugin_playlist_index(
    playlist: &[PlaylistEntry],
    playlist_plugin_id: &str,
    stream_plugin_id: Option<&str>,
    playlist_current: Option<&(String, String)>,
    current_uri: Option<&MediaUri>,
) -> Option<usize> {
    if playlist.len() <= 1 {
        return None;
    }
    match current_uri {
        Some(MediaUri::Local(_)) => return None,
        Some(MediaUri::Plugin { plugin_id, .. }) if plugin_id != playlist_plugin_id => {
            return None;
        }
        Some(MediaUri::HttpUrl(_)) | None if stream_plugin_id != Some(playlist_plugin_id) => {
            return None;
        }
        _ => {}
    }
    let (sid, eid) = playlist_current?;
    playlist
        .iter()
        .position(|p| &p.source_id == sid && &p.entry_id == eid)
}

/// Returns the trimmed remote search query when the source supports server-side search.
pub fn remote_search_query(supports_search: bool, raw: &str) -> Option<String> {
    supports_search
        .then(|| raw.trim())
        .filter(|q| !q.is_empty())
        .map(str::to_owned)
}

/// Returns whether a playback error toast should be suppressed while a load is pending.
pub const fn should_suppress_playback_error_toast(
    media_load_pending: bool,
    scoped_released: bool,
) -> bool {
    media_load_pending || scoped_released
}

/// Returns whether playback progress should be persisted under the current policy.
pub const fn should_record_progress(resume_playback: bool, scoped_released: bool) -> bool {
    resume_playback && !scoped_released
}
