//! Source switching, plugin browse coordination, pinned bookmark actions,
//! cross-source [`PlayQueue`] stepping, direct stream validation, and external
//! path batch planning (including single-instance IPC deliveries).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use iris_base::net::http_client::validate_stream_url;
use iris_core::bookmarks::PinnedBookmark;
use iris_core::catalog::{CatalogItem, QueueItem, QueueOrder, SidebarMode};
use iris_core::library::{self, Entry, Kind};
use iris_core::media_uri::MediaUri;
use iris_core::player::RemoteMediaRequest;
use iris_core::settings::Settings;

use super::CatalogController;
use crate::playback::SessionPort;

/// Resolved target action when opening a [`PinnedBookmark`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BookmarkAction {
    OpenLocal(PathBuf),
    Unavailable,
    OpenDirectStream { url: String, title: Option<String> },
}

/// Validated target for `open_direct_stream_url`.
#[derive(Clone, Debug)]
pub enum DirectStreamTarget {
    Empty,
    LocalPath(PathBuf),
    InvalidScheme,
    Remote(Box<RemoteMediaRequest>),
}

/// Planned media action for an external path batch (`open_paths` / single-instance IPC).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenMediaBatchAction {
    None,
    SinglePath(PathBuf),
    MultiQueue(Vec<PathBuf>),
}

/// Deterministic partition of dropped, CLI, Finder `on_open_urls`, or Windows single-instance IPC paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenBatchPlan {
    pub package_to_review: Option<PathBuf>,
    pub media_action: OpenMediaBatchAction,
    pub subtitles: Vec<PathBuf>,
}

/// Outcome of unified `Prev` / `Next` navigation across `PlayQueue`, plugin playlists, and active catalog.
#[derive(Debug)]
pub enum StepAction {
    OpenMediaUri {
        uri: MediaUri,
        title: Option<String>,
    },
    OpenCatalogItem(CatalogItem),
    EndOfQueue,
    EndOfList,
    Noop,
}

/// Partitions an external path batch into at most one `.irisplugin` package, media paths, and subtitles.
pub fn plan_open_paths(paths: Vec<PathBuf>) -> OpenBatchPlan {
    let (packages, mut media_paths): (Vec<_>, Vec<_>) = paths.into_iter().partition(|p| {
        p.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("irisplugin"))
    });
    let package_to_review = packages.into_iter().next();
    media_paths.retain(|path| !path.as_os_str().is_empty());
    let subtitles: Vec<PathBuf> = media_paths
        .extract_if(.., |path| library::is_subtitle(path))
        .collect();
    let media_action = match media_paths.as_slice() {
        [] => OpenMediaBatchAction::None,
        [single] => OpenMediaBatchAction::SinglePath(single.clone()),
        _ => OpenMediaBatchAction::MultiQueue(media_paths),
    };
    OpenBatchPlan {
        package_to_review,
        media_action,
        subtitles,
    }
}

/// Resolves local filesystem paths into playable [`QueueItem`]s (safe symlink/verbatim resolution).
pub fn resolve_queue_paths(paths: Vec<PathBuf>) -> Vec<QueueItem> {
    paths
        .into_iter()
        .map(|p| library::safe_resolve_path(&p))
        .filter_map(library::entry_from_path)
        .map(|e| QueueItem::from_local_entry(&e))
        .collect()
}

/// Parses and validates a user-supplied direct stream URL or local path fallback.
pub fn parse_direct_stream_input(raw_url: &str, title: Option<String>) -> DirectStreamTarget {
    parse_direct_stream_input_for(iris_core::locale::UiLocale::ZhHans, raw_url, title)
}

/// Locale-parameterized variant of [`parse_direct_stream_input`].
pub fn parse_direct_stream_input_for(
    locale: iris_core::locale::UiLocale,
    raw_url: &str,
    title: Option<String>,
) -> DirectStreamTarget {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return DirectStreamTarget::Empty;
    }
    if !trimmed.contains("://") {
        return DirectStreamTarget::LocalPath(PathBuf::from(trimmed));
    }
    let Ok(parsed) = validate_stream_url(trimmed) else {
        return DirectStreamTarget::InvalidScheme;
    };
    let clean_url = parsed.to_string();
    let fallback_title = locale.pick("网络媒体", "Network Media");
    let name = title.unwrap_or_else(|| {
        parsed
            .path_segments()
            .and_then(|mut s| s.rfind(|seg| !seg.is_empty()))
            .map(str::to_owned)
            .unwrap_or_else(|| parsed.host_str().unwrap_or(fallback_title).to_owned())
    });
    let kind = library::kind_of(Path::new(&name)).unwrap_or(Kind::Video);
    DirectStreamTarget::Remote(Box::new(RemoteMediaRequest {
        uri: MediaUri::HttpUrl(clean_url.clone()),
        title: name,
        playback_url: clean_url,
        headers: BTreeMap::new(),
        kind,
        is_live: false,
        photo: None,
        subtitles: Vec::new(),
    }))
}

/// Returns `true` when `Prev` / `Next` (`delta`) can step `queue` to an entry different from `current`.
pub fn can_step_queue(
    queue: &iris_core::catalog::PlayQueue,
    current: Option<&MediaUri>,
    delta: isize,
) -> bool {
    match current {
        Some(current) => queue
            .step_with_order(current, delta, true)
            .is_some_and(|next| &next.uri != current),
        None => !queue.is_empty(),
    }
}

impl CatalogController {
    /// Stops any remote browsing and rebuilds local rows.
    pub fn browse_local_source(
        &mut self,
        current_uri: Option<&MediaUri>,
        current_local: Option<&Path>,
    ) {
        self.bump_dir_generation();
        self.built_rows_key = None;
        self.sidebar_mode = SidebarMode::Files;
        self.rebuild_rows(current_uri, current_local);
    }

    /// Submits the current `search_query` by filtering the local/cached rows in place.
    pub fn submit_directory_search(&mut self, current_uri: Option<&MediaUri>) {
        if self
            .built_rows_key
            .as_ref()
            .is_some_and(|k| k.filter == self.filter && k.search_query == self.search_query)
        {
            self.sync_current_selection(current_uri);
        } else {
            self.filter_rows(current_uri);
        }
    }

    /// Clears `search_query` and re-filters local rows.
    pub fn clear_directory_search(&mut self, current_uri: Option<&MediaUri>) {
        self.clear_search_query(current_uri);
    }

    /// Returns the bookmark `id` if the currently browsed local folder is pinned.
    pub fn current_location_bookmark_id(&self) -> Option<&str> {
        let folder = self.local_dir.folder()?;
        self.locations
            .bookmarks
            .iter()
            .find(|b| {
                b.folder_id.is_none()
                    && matches!(&b.uri, MediaUri::Local(p) if p.as_path() == folder)
            })
            .map(|b| b.id.as_str())
    }

    /// Pins the currently browsed local folder to `locations.json`.
    pub fn pin_current_location(&mut self) -> Result<PinnedBookmark, &'static str> {
        let Some(folder) = self.local_dir.folder().map(Path::to_path_buf) else {
            return Err(self
                .locale
                .pick("当前未打开本地文件夹", "No local folder is currently open"));
        };
        let name = folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| folder.display().to_string());
        Ok(self.pin_bookmark(name, MediaUri::Local(folder), None))
    }

    /// Adds or updates a pinned bookmark with a deterministic `bm-{n}` identifier and saves `locations.json`.
    pub fn pin_bookmark(
        &mut self,
        name: String,
        uri: MediaUri,
        folder_id: Option<String>,
    ) -> PinnedBookmark {
        let id = (1..)
            .map(|n| format!("bm-{n}"))
            .find(|id| !self.locations.bookmarks.iter().any(|bm| &bm.id == id))
            .expect("finite bookmark list");
        let bookmark = PinnedBookmark {
            id,
            name,
            uri,
            folder_id,
        };
        self.locations.add_bookmark(bookmark.clone());
        bookmark
    }

    pub fn remove_bookmark(&mut self, id: &str) -> bool {
        self.locations.remove_bookmark(id)
    }

    pub fn reload_locations(&mut self) {
        self.locations.reload();
    }

    /// Prepares `sidebar_mode` for opening `bm` and returns the concrete action to execute.
    pub fn prepare_open_bookmark(&mut self, bm: &PinnedBookmark) -> BookmarkAction {
        match &bm.uri {
            MediaUri::Local(path) => {
                self.bump_dir_generation();
                self.built_rows_key = None;
                self.sidebar_mode = SidebarMode::Files;
                BookmarkAction::OpenLocal(path.clone())
            }
            MediaUri::Plugin { .. } => BookmarkAction::Unavailable,
            MediaUri::HttpUrl(url) => BookmarkAction::OpenDirectStream {
                url: url.clone(),
                title: Some(bm.name.clone()),
            },
        }
    }

    pub fn push_queue_item(&mut self, item: QueueItem) -> bool {
        self.queue.push(item)
    }

    pub fn extend_queue_with_idle_check(
        &mut self,
        items: Vec<QueueItem>,
        player_idle: bool,
    ) -> (usize, Option<QueueItem>) {
        let first = items.first().cloned();
        let added = self.queue.extend(items);
        let auto_open = if player_idle { first } else { None };
        (added, auto_open)
    }

    pub fn extend_queue_from_catalog(&mut self) -> usize {
        self.queue.extend_catalog(&self.items)
    }

    pub fn replace_queue_from_entries(&mut self, entries: &[Entry]) {
        self.queue.replace_from_entries(entries);
    }

    pub fn remove_queue_uri(&mut self, uri: &MediaUri) -> bool {
        self.queue.remove(uri)
    }

    pub fn remove_queue_at(&mut self, index: usize) -> Option<QueueItem> {
        self.queue.remove_at(index)
    }

    pub fn clear_queue(&mut self) {
        self.queue.clear();
    }

    pub fn move_queue_item(&mut self, from: usize, to: usize) -> bool {
        self.queue.move_item(from, to)
    }

    pub fn insert_queue_next(&mut self, current: Option<&MediaUri>, item: QueueItem) -> usize {
        self.queue.insert_next(current, item)
    }

    pub fn queue_order(&self) -> QueueOrder {
        self.queue.order()
    }

    pub fn set_queue_order(&mut self, order: QueueOrder) {
        self.queue.set_order(order);
    }

    pub fn cycle_queue_order(&mut self) -> QueueOrder {
        self.queue.cycle_order()
    }

    /// Returns `true` when the persisted `PlayQueue` owns or anchors the active media item
    /// (or when idle with a non-empty queue).
    pub fn is_queue_active(&self, current: Option<&MediaUri>) -> bool {
        !self.queue.is_empty() && current.is_none_or(|u| self.queue.owns_or_anchored(u))
    }

    pub fn can_step_media(&self, current: Option<&MediaUri>, delta: isize) -> bool {
        if self.is_queue_active(current) {
            return can_step_queue(&self.queue, current, delta);
        }
        self.playable_count > 1
    }

    /// Unified `Prev` / `Next` navigation: steps `PlayQueue` first when active,
    /// then playable `CatalogItem`s in the active view.
    pub fn step<P: SessionPort>(
        &mut self,
        _player: &mut P,
        _settings: &Settings,
        current: Option<&MediaUri>,
        delta: isize,
        wrap: bool,
        _now: Instant,
    ) -> StepAction {
        if self.is_queue_active(current) {
            let next_q = if let Some(u) = current {
                self.queue.step_with_order(u, delta, wrap).cloned()
            } else {
                self.queue.first_for_step(delta).cloned()
            };
            return match next_q {
                Some(q) => StepAction::OpenMediaUri {
                    uri: q.uri,
                    title: Some(q.title),
                },
                None => StepAction::EndOfQueue,
            };
        }

        let len = self.playable_indices.len();
        if len == 0 {
            return StepAction::Noop;
        }
        let cur_ix = current.and_then(|u| self.uri_slots().get(u)?.playable_pos);
        let next_ix = match cur_ix {
            Some(i) => {
                let raw = i as isize + delta;
                if wrap {
                    Some(raw.rem_euclid(len as isize) as usize)
                } else if raw >= 0 && (raw as usize) < len {
                    Some(raw as usize)
                } else {
                    None
                }
            }
            None => Some(if delta < 0 { len - 1 } else { 0 }),
        };
        match next_ix {
            Some(ix) => StepAction::OpenCatalogItem(self.items[self.playable_indices[ix]].clone()),
            None => StepAction::EndOfList,
        }
    }
}
