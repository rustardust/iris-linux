//! Headless unit and cross-layer contract tests for [`super::AppModel`],
//! multi-domain appearance/catalog/playback coordination, two-phase native
//! shutdown ordering, narrow `devtools` diagnostics, and migrated app contracts.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use super::AppModel;
use crate::catalog::{CatalogController, StepAction};
use crate::playback::{
    EofOutcome, PlaybackOrchestrator, PlayerProgress, SessionPort, WindowShutdownCoordinator,
};
use crate::workbench::{StartupWorkbench, WindowStateSnapshot};
use anyhow::Result;
use iris_core::bookmarks::LocationStore;
use iris_core::catalog::{QueueItem, QueueOrder, SidebarMode};
use iris_core::library::{Kind, SortBy, SortOrder};
use iris_core::media_uri::MediaUri;
use iris_core::player::{
    Chapter, Command, ExternalTrack, MediaStats, MonitorLutFilter, PlaybackState, ScopedPlayback,
    SessionEvent, Track, TrackKind,
};
use iris_core::settings::{
    ChromeStylePreference, DEFAULT_UI_FONT_SCALE, Hwdec, OnEof, OsdAnchor, ResolvedChromeStyle,
    Settings, SubLang,
};
use iris_core::store::Store;

struct TempAppDir {
    path: PathBuf,
}

impl TempAppDir {
    fn new(tag: &str) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("iris-app-model-{tag}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp app dir");
        Self {
            path: iris_core::library::safe_resolve_path(&path),
        }
    }

    fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempAppDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

struct MockAppSession {
    state: PlaybackState,
    kind: Option<Kind>,
    local_path: Option<PathBuf>,
    title: Option<String>,
    private_identity: bool,
    has_scoped: bool,
    commands: Vec<String>,
    trace: Rc<RefCell<Vec<&'static str>>>,
    shutdown_count: Cell<usize>,
}

impl MockAppSession {
    fn new(local_path: PathBuf, trace: Rc<RefCell<Vec<&'static str>>>) -> Self {
        Self {
            state: PlaybackState {
                loaded: true,
                duration: 240.0,
                time_pos: 64.5,
                volume: 72.0,
                speed: 1.5,
                subs_visible: true,
                hwdec: "auto-safe".into(),
                ..Default::default()
            },
            kind: Some(Kind::Video),
            local_path: Some(local_path),
            title: Some("Sample Clip".into()),
            private_identity: false,
            has_scoped: false,
            commands: Vec::new(),
            trace,
            shutdown_count: Cell::new(0),
        }
    }
}

impl SessionPort for MockAppSession {
    type Update = SessionEvent;

    fn coalesce_updates(batch: Vec<SessionEvent>) -> Vec<SessionEvent> {
        batch
    }

    fn state(&self) -> &PlaybackState {
        &self.state
    }

    fn kind(&self) -> Option<Kind> {
        self.kind
    }

    fn current(&self) -> Option<&Path> {
        self.local_path.as_deref()
    }

    fn current_uri(&self) -> Option<&str> {
        None
    }

    fn current_media_uri(&self) -> Option<MediaUri> {
        self.local_path.clone().map(MediaUri::Local)
    }

    fn current_title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    fn may_share_current_identity(&self) -> bool {
        !self.private_identity
    }

    fn display_size(&self) -> (i64, i64) {
        (1920, 1080)
    }

    fn display_rotation(&self) -> u16 {
        0
    }

    fn display_flips(&self) -> (bool, bool) {
        (false, false)
    }

    fn tracks_of(&self, _kind: TrackKind) -> Vec<&Track> {
        Vec::new()
    }

    fn selected_track(&self, _kind: TrackKind) -> Option<&Track> {
        None
    }

    fn media_stats(&self) -> MediaStats {
        MediaStats::default()
    }

    fn refresh_dynamic_stats(&self, _stats: &mut MediaStats) {}

    fn apply_update<'a>(&mut self, update: &'a SessionEvent) -> Option<&'a SessionEvent> {
        if let SessionEvent::Ended(ended) = update {
            self.state.ended = *ended;
        }
        Some(update)
    }

    fn flush_deferred(&mut self) {}

    fn execute(&mut self, command: Command) -> Result<()> {
        let tag = match &command {
            Command::SetSpeed(sp) => {
                self.state.speed = *sp;
                format!("SetSpeed({sp:.2})")
            }
            Command::SetAspect(asp) => {
                self.state.aspect = *asp;
                format!("SetAspect({asp:?})")
            }
            Command::SetVolume(vol) => {
                self.state.volume = *vol;
                format!("SetVolume({vol:.1})")
            }
            Command::SetAudioDevice(dev) => format!("SetAudioDevice({dev})"),
            _ => "Command".into(),
        };
        self.commands.push(tag);
        Ok(())
    }

    fn set_hwdec(&mut self, hwdec: Hwdec) {
        self.commands.push(format!("hwdec:{hwdec:?}"));
    }

    fn set_sub_lang(&mut self, sub_lang: SubLang) {
        self.commands.push(format!("slang:{sub_lang:?}"));
    }

    fn set_sub_scale(&mut self, scale: f64) {
        self.commands.push(format!("sub_scale:{scale:.2}"));
    }

    fn set_on_eof_loop(&mut self, on_eof: OnEof) {
        self.commands.push(format!("on_eof:{on_eof:?}"));
    }

    fn apply_settings(&mut self, _settings: &Settings) {
        self.commands.push("apply_settings".into());
    }

    fn recover_unloaded_after_gpu_reset(
        &mut self,
        _settings: &Settings,
        _zoom: f64,
        _pan: [f64; 2],
    ) {
    }

    fn shutdown(&self) {
        self.shutdown_count.set(self.shutdown_count.get() + 1);
        self.trace.borrow_mut().push("session_shutdown");
    }

    fn has_scoped_stream(&self) -> bool {
        self.has_scoped
    }

    fn progress(&self) -> Option<PlayerProgress> {
        self.local_path.clone().map(|path| PlayerProgress::Local {
            path,
            pos: self.state.time_pos,
            dur: self.state.duration,
            eof: self.state.ended,
        })
    }

    fn open_scoped(
        &mut self,
        _scoped: Arc<ScopedPlayback>,
        _uri: MediaUri,
        _settings: &Settings,
        _resume: f64,
    ) -> Result<()> {
        self.has_scoped = true;
        Ok(())
    }

    fn set_private_identity(&mut self, private: bool) {
        self.private_identity = private;
    }

    fn stop(&mut self) -> Result<()> {
        self.state.loaded = false;
        Ok(())
    }

    fn release_scoped(&mut self) {
        if self.has_scoped {
            self.has_scoped = false;
            self.local_path = None;
            self.state.loaded = false;
        }
    }

    fn set_plugin_timeline(&mut self, _owner: String, _chapters: &[Chapter]) -> Result<()> {
        Ok(())
    }

    fn attach_plugin_track(&mut self, _track: Arc<dyn ExternalTrack>) -> Result<()> {
        Ok(())
    }

    fn revoke_plugin_tracks(&mut self, _owner: &str) {}

    fn set_monitor_lut(&mut self, _filter: Option<Arc<dyn MonitorLutFilter>>) -> Result<()> {
        Ok(())
    }
}

fn build_test_app_model(
    dir: &TempAppDir,
    trace: Rc<RefCell<Vec<&'static str>>>,
) -> (AppModel<MockAppSession>, PathBuf, PathBuf, PathBuf) {
    let now = Instant::now();
    let media_file = dir.join("episode-01.mp4");
    std::fs::write(&media_file, b"stub").unwrap();
    let settings_file = dir.join("settings.conf");
    let keymap_file = dir.join("keymap.json");
    let store_dir = dir.join("store");
    std::fs::create_dir_all(&store_dir).unwrap();
    let locations_file = dir.join("locations.json");

    let startup = StartupWorkbench::from_paths(settings_file.clone(), keymap_file);
    let store = Store::load_from_dir(&store_dir);
    let locations = LocationStore::load_from(&locations_file);
    let catalog = CatalogController::with_stores(
        locations,
        store,
        SidebarMode::Files,
        SortBy::Name,
        SortOrder::Asc,
        now,
    );
    let playback = PlaybackOrchestrator::new(MockAppSession::new(media_file.clone(), trace), now);
    let mut app = AppModel::from_parts(playback, catalog, startup.workbench);
    app.apply_startup_session_settings();
    (app, settings_file, store_dir, media_file)
}

#[test]
fn app_model_orchestrates_settings_chrome_style_appearance_reset_and_two_phase_shutdown() {
    let dir = TempAppDir::new("e2e");
    let trace = Rc::new(RefCell::new(Vec::new()));
    let (mut app, settings_file, records_file, media_file) =
        build_test_app_model(&dir, Rc::clone(&trace));
    let now = Instant::now();

    // 1. Fresh defaults: sidebar starts closed, ChromeStyle is Auto -> Standard, OSD TopCenter.
    assert!(!app.settings().directory_open);
    assert_eq!(app.settings().chrome_style, ChromeStylePreference::Auto);
    assert_eq!(app.effective_chrome_style(), ResolvedChromeStyle::Standard);
    assert_eq!(app.effective_osd_anchor(), OsdAnchor::TopCenter);
    assert_eq!(
        app.effective_sidebar_tabs(),
        vec![SidebarMode::Files, SidebarMode::Sources, SidebarMode::Queue]
    );
    assert!(app.playback_mut().set_speed(1.25).error.is_none());

    // 2. Playback & track settings forward to `SessionPort` AND persist to `settings.conf`.
    app.set_hwdec(Hwdec::Off);
    app.set_sub_lang(SubLang::En);
    app.step_sub_scale(0.1);
    app.set_on_eof(OnEof::Loop);
    let (audio_out, _) = app.set_audio_device("dac-usb".into());
    assert!(audio_out.error.is_none());
    let (next_sort, _) = app.cycle_sort();
    assert_eq!(
        Some((app.settings().sort_by, app.settings().sort_order)),
        next_sort
    );
    let (_, now_fav) = app.toggle_current_favorite().unwrap();
    assert!(now_fav);

    // 3. `ResetAppearance` restores Graphite defaults and keeps `WindowSession` healthy.
    let _ = app.set_theme_id("oled").expect("built-in theme");
    let _ = app.set_chrome_style(ChromeStylePreference::Floating);
    let _ = app.workbench_mut().set_osd_anchor(OsdAnchor::BottomCenter);
    let _ = app.workbench_mut().toggle_always_on_top();
    let _ = app.workbench_mut().step_ui_font_scale(0.2);
    let _ = app.workbench_mut().set_ui_font("Inter");
    let _ = app.workbench_mut().set_mono_font("Fira Code");
    assert_eq!(app.effective_chrome_style(), ResolvedChromeStyle::Floating);
    assert_eq!(app.effective_osd_anchor(), OsdAnchor::BottomCenter);

    let reset = app.reset_appearance(now);
    assert!(reset.workbench.theme_changed);
    assert!(reset.workbench.layout_changed);
    assert_eq!(reset.workbench.always_on_top_changed, Some(false));
    assert_eq!(app.settings().theme_id, "graphite");
    assert_eq!(app.settings().chrome_style, ChromeStylePreference::Auto);
    assert_eq!(app.effective_chrome_style(), ResolvedChromeStyle::Standard);
    assert_eq!(app.effective_osd_anchor(), OsdAnchor::TopCenter);
    assert!(!app.settings().always_on_top);
    assert!((app.settings().ui_font_scale - DEFAULT_UI_FONT_SCALE).abs() < 1e-6);
    assert!(app.settings().ui_font.is_empty());
    assert!(app.settings().mono_font.is_empty());
    assert!(app.active_plugin_theme().is_none());

    // 4. Devtools diagnostic snapshots reflect live domain state accurately.
    #[cfg(any(debug_assertions, feature = "devtools"))]
    {
        let applied_filter = app.debug_apply_filter("favorites");
        let st_snap = app.debug_state_snapshot();
        let ui_snap = app.debug_ui_snapshot();
        assert_eq!(st_snap.filter, applied_filter);
        assert!(st_snap.favorite);
        assert_eq!(ui_snap.theme_id, "graphite");
        assert!(!ui_snap.directory_open);
        assert_eq!(ui_snap.chrome_style_pref, ChromeStylePreference::Auto);
        assert_eq!(
            ui_snap.effective_chrome_style,
            ResolvedChromeStyle::Standard
        );
        assert_eq!(
            ui_snap.sidebar_tabs,
            vec![SidebarMode::Files, SidebarMode::Sources, SidebarMode::Queue]
        );
    }

    // 5. Two-phase shutdown coordinator enforces `VideoSurface` drop strictly BEFORE `Session::shutdown()`
    // while persisting `Store` progress and `settings.conf` first.
    let mut coord = WindowShutdownCoordinator::default();
    let run_window_shutdown = |coord: &mut WindowShutdownCoordinator,
                               app: &mut AppModel<MockAppSession>| {
        app.shutdown_with_coordinator(
            coord,
            Some(WindowStateSnapshot {
                normal_origin: Some((-1600.0, 90.0)),
                normal_size: Some((1520.0, 940.0)),
                maximized: true,
                fullscreen: false,
            }),
            now,
            || trace.borrow_mut().push("sleep_preventer_off"),
            || trace.borrow_mut().push("media_keys_drop"),
            || trace.borrow_mut().push("video_surface_drop"),
        )
    };

    assert!(run_window_shutdown(&mut coord, &mut app));
    // Re-entrant quit / Drop invocations are strict no-ops.
    assert!(!run_window_shutdown(&mut coord, &mut app));
    assert_eq!(app.playback.session().shutdown_count.get(), 1);
    assert_eq!(
        *trace.borrow(),
        vec![
            "sleep_preventer_off",
            "media_keys_drop",
            "video_surface_drop",
            "session_shutdown",
        ]
    );

    // Verify `Store` flushed playback progress to `records.tsv` and `settings.conf` persisted state.
    let reloaded_store = Store::load_from_dir(&records_file);
    assert!(reloaded_store.is_favorite(&MediaUri::Local(media_file.clone())));
    assert!(reloaded_store.resume_path(&media_file) > 60.0);

    let disk_settings = Settings::load_from(&settings_file);
    assert_eq!(disk_settings.theme_id, "graphite");
    assert_eq!(disk_settings.volume, Some(72.0));
    assert_eq!(disk_settings.speed, Some(1.25));
    assert_eq!(disk_settings.window_width, Some(1520.0));
    assert_eq!(disk_settings.window_height, Some(940.0));
    assert_eq!(disk_settings.window_x, Some(-1600.0));
    assert_eq!(disk_settings.window_y, Some(90.0));
    assert!(disk_settings.window_maximized);
    assert!(!disk_settings.window_fullscreen);
}

#[test]
fn shutdown_persists_fullscreen_and_respects_disabled_remember_window_size() {
    let dir = TempAppDir::new("window-mode-shutdown");
    let trace = Rc::new(RefCell::new(Vec::new()));
    let (mut app, settings_file, _, _) = build_test_app_model(&dir, Rc::clone(&trace));
    let now = Instant::now();

    // Fullscreen takes precedence over maximized on shutdown persistence.
    app.persist_shutdown_state(
        Some(WindowStateSnapshot {
            normal_origin: Some((180.0, 110.0)),
            normal_size: Some((1400.0, 820.0)),
            maximized: true,
            fullscreen: true,
        }),
        now,
    );
    let saved = Settings::load_from(&settings_file);
    assert_eq!(saved.window_x, Some(180.0));
    assert_eq!(saved.window_y, Some(110.0));
    assert_eq!(saved.window_width, Some(1400.0));
    assert_eq!(saved.window_height, Some(820.0));
    assert!(saved.window_fullscreen);
    assert!(!saved.window_maximized);

    // Turning off `remember_window_size` prevents later shutdowns from mutating window geometry.
    assert!(app.workbench_mut().set_remember_window_size(false).changed);
    app.shutdown_before_surface_drop(
        Some(WindowStateSnapshot {
            normal_origin: Some((0.0, 0.0)),
            normal_size: Some((900.0, 600.0)),
            maximized: false,
            fullscreen: false,
        }),
        now,
    );
    let after_disabled = Settings::load_from(&settings_file);
    assert!(!after_disabled.remember_window_size);
    assert_eq!(after_disabled.window_width, Some(1400.0));
    assert_eq!(after_disabled.window_x, Some(180.0));
    assert!(after_disabled.window_fullscreen);
}

#[test]
fn locale_preference_resolves_and_propagates_across_controllers() {
    use iris_core::locale::{AppLocale, UiLocale};

    let dir = TempAppDir::new("locale");
    let trace = Rc::new(RefCell::new(Vec::new()));
    let (mut app, _, _, _) = build_test_app_model(&dir, trace);

    assert_eq!(app.settings().locale, AppLocale::System);
    assert_eq!(app.ui_locale(Some("zh-Hans-CN")), UiLocale::ZhHans);
    assert_eq!(app.ui_locale(Some("en-US")), UiLocale::En);
    assert_eq!(app.ui_locale(None), UiLocale::En);

    // System tag = en-US switches all controllers to English.
    assert_eq!(
        app.set_system_locale_tag(Some("en-US".into())),
        UiLocale::En
    );
    assert_eq!(app.active_ui_locale(), UiLocale::En);
    assert_eq!(app.playback().locale(), UiLocale::En);
    assert_eq!(app.catalog().locale(), UiLocale::En);
    assert_eq!(app.workbench().resolved_locale(), UiLocale::En);

    assert_eq!(
        app.playback_mut().set_speed(1.5).osd.as_deref(),
        Some("Speed · 1.50×")
    );
    assert_eq!(app.catalog().sidebar_header_title(), "Local Folder");

    // Explicit ZhHans overrides en-US system tag and marks locale_changed.
    let changes = app.set_locale(AppLocale::ZhHans).expect("locale changed");
    assert!(changes.changed && changes.locale_changed);
    assert_eq!(app.active_ui_locale(), UiLocale::ZhHans);
    assert_eq!(
        app.playback_mut().set_speed(1.5).osd.as_deref(),
        Some("倍速 · 1.50×")
    );
    assert_eq!(app.catalog().sidebar_header_title(), "本地目录");
    assert!(app.set_locale(AppLocale::ZhHans).is_none());
}

#[test]
fn effective_sidebar_tabs_hides_empty_plugins_and_auto_falls_back_to_files() {
    let dir = TempAppDir::new("sidebar-tabs");
    let trace = Rc::new(RefCell::new(Vec::new()));
    let (mut app, _, _, _) = build_test_app_model(&dir, trace);

    // 1. With no active plugin panels, `Plugins` tab is hidden and cannot be selected or cycled to.
    assert_eq!(
        app.effective_sidebar_tabs(),
        vec![SidebarMode::Files, SidebarMode::Sources, SidebarMode::Queue]
    );
    app.set_sidebar_mode(SidebarMode::Plugins);
    assert_eq!(app.catalog().sidebar_mode(), SidebarMode::Files);
    assert_eq!(app.cycle_sidebar_mode(), SidebarMode::Sources);
    assert_eq!(app.cycle_sidebar_mode(), SidebarMode::Queue);
    assert_eq!(app.cycle_sidebar_mode(), SidebarMode::Files);
}

#[test]
fn play_queue_eof_auto_advances_across_orders_while_preserving_loop_file_and_single_file_policy() {
    let dir = TempAppDir::new("queue-eof");
    let trace = Rc::new(RefCell::new(Vec::new()));
    let (mut app, _, _, _) = build_test_app_model(&dir, trace);
    let now = Instant::now();

    let t1 = dir.join("track-01.mp4");
    let t2 = dir.join("track-02.mp4");
    let t3 = dir.join("track-03.mp4");
    let standalone = dir.join("standalone.mp4");
    for path in [&t1, &t2, &t3, &standalone] {
        std::fs::write(path, b"stub").unwrap();
    }

    let u1 = MediaUri::Local(t1.clone());
    let u2 = MediaUri::Local(t2.clone());
    let u3 = MediaUri::Local(t3.clone());
    assert!(app.push_queue_item(QueueItem::new(u1.clone(), "Track 1", Kind::Video)));
    assert!(app.push_queue_item(QueueItem::new(u2.clone(), "Track 2", Kind::Video)));
    assert!(app.push_queue_item(QueueItem::new(u3.clone(), "Track 3", Kind::Video)));

    let fire_eof = |app: &mut AppModel<MockAppSession>, path: &Path, loop_file: bool| {
        let sess = app.playback.session_mut();
        sess.local_path = Some(path.to_path_buf());
        sess.state.loaded = true;
        sess.state.ended = false;
        sess.state.loop_file = loop_file;
        app.process_session_updates(vec![SessionEvent::Ended(true)], now)
            .eof_outcome
    };

    // Default setting is `OnEof::Pause`, yet playing inside a non-empty PlayQueue must
    // auto-advance instead of halting on Track 1.
    assert_eq!(app.settings().on_eof, OnEof::Pause);
    assert_eq!(app.queue_order(), QueueOrder::Sequential);
    assert_eq!(fire_eof(&mut app, &t1, false), EofOutcome::SaveAndStepNext);
    assert!(matches!(
        app.step_media(1, false, now),
        StepAction::OpenMediaUri { uri, .. } if uri == u2
    ));
    assert_eq!(fire_eof(&mut app, &t2, false), EofOutcome::SaveAndStepNext);
    assert!(matches!(
        app.step_media(1, false, now),
        StepAction::OpenMediaUri { uri, .. } if uri == u3
    ));
    assert_eq!(fire_eof(&mut app, &t3, false), EofOutcome::SaveAndStepNext);
    assert!(matches!(
        app.step_media(1, false, now),
        StepAction::EndOfQueue
    ));

    // `RepeatAll` wraps from the last queued item back to Track 1 on EOF.
    app.set_queue_order(QueueOrder::RepeatAll);
    assert_eq!(fire_eof(&mut app, &t3, false), EofOutcome::SaveAndStepNext);
    assert!(matches!(
        app.step_media(1, false, now),
        StepAction::OpenMediaUri { uri, .. } if uri == u1
    ));

    // `Shuffle` auto-advances through every queued item in shuffled order before ending.
    app.set_queue_order(QueueOrder::Shuffle);
    let first_shuffle = app
        .catalog()
        .queue()
        .first_for_step(1)
        .expect("non-empty shuffled queue")
        .uri
        .clone();
    let mut visited = vec![first_shuffle.clone()];
    let mut cur_path = first_shuffle
        .as_local_path()
        .expect("local queue item")
        .to_path_buf();
    for _ in 0..2 {
        assert_eq!(
            fire_eof(&mut app, &cur_path, false),
            EofOutcome::SaveAndStepNext
        );
        match app.step_media(1, false, now) {
            StepAction::OpenMediaUri { uri, .. } => {
                cur_path = uri.as_local_path().expect("local queue item").to_path_buf();
                visited.push(uri);
            }
            other => panic!("expected next shuffled queue item, got {other:?}"),
        }
    }
    let unique: BTreeSet<String> = visited.iter().map(MediaUri::to_uri_string).collect();
    assert_eq!(unique.len(), 3);
    assert_eq!(
        fire_eof(&mut app, &cur_path, false),
        EofOutcome::SaveAndStepNext
    );
    assert!(matches!(
        app.step_media(1, false, now),
        StepAction::EndOfQueue
    ));

    // Single-file `loop_file` overrides queue auto-advance.
    assert_eq!(fire_eof(&mut app, &t1, true), EofOutcome::SaveAndSettle);

    // Non-queue standalone file keeps `OnEof::Pause` behavior even when a queue exists.
    assert_eq!(
        fire_eof(&mut app, &standalone, false),
        EofOutcome::SaveAndSettle
    );

    // Removing the currently playing item from the queue preserves queue EOF stepping via gap anchor.
    app.set_queue_order(QueueOrder::Sequential);
    assert!(app.remove_queue_uri(&u2));
    assert_eq!(fire_eof(&mut app, &t2, false), EofOutcome::SaveAndStepNext);
    assert!(matches!(
        app.step_media(1, false, now),
        StepAction::OpenMediaUri { uri, .. } if uri == u3
    ));

    // Empty queue obeys `settings.on_eof` (`Pause` vs `Next`).
    app.clear_queue();
    assert_eq!(fire_eof(&mut app, &t1, false), EofOutcome::SaveAndSettle);
    app.set_on_eof(OnEof::Next);
    assert_eq!(fire_eof(&mut app, &t1, false), EofOutcome::SaveAndStepNext);
}

#[test]
fn effective_shell_config_enforces_user_precedence_and_clamps_shell_metrics() {
    use iris_api::{
        ChromeStyle, DockMode, SidebarEntryPlacement, TitlebarMode, UiShellSpec, UiThemeSpec,
    };
    use iris_core::settings::{
        ChromeStylePreference, FitWindowToVideoPreference, ResolvedChromeStyle,
    };

    use crate::EffectiveShellConfig;

    // 1. Default Auto + no theme -> Standard preset.
    let default_cfg = EffectiveShellConfig::resolve(ChromeStylePreference::Auto, None);
    assert_eq!(default_cfg.chrome_style, ResolvedChromeStyle::Standard);
    assert_eq!(default_cfg.titlebar, TitlebarMode::Docked);
    assert_eq!(default_cfg.dock, DockMode::Docked);
    assert!(!default_cfg.hide_dividers);
    assert!(!default_cfg.viewport_drag_window);
    assert!(!default_cfg.fit_window_to_video);
    assert!(!default_cfg.shows_sidebar_entries());

    // 2. Auto + Minimal preset without shell block applies Minimal defaults.
    let minimal_theme = UiThemeSpec {
        preferred_chrome_style: Some(ChromeStyle::Minimal),
        ..Default::default()
    };
    let minimal_cfg =
        EffectiveShellConfig::resolve(ChromeStylePreference::Auto, Some(&minimal_theme));
    assert_eq!(minimal_cfg.chrome_style, ResolvedChromeStyle::Minimal);
    assert_eq!(minimal_cfg.titlebar, TitlebarMode::Hidden);
    assert_eq!(minimal_cfg.dock, DockMode::BottomHover);
    assert!(minimal_cfg.hide_dividers);
    assert!(minimal_cfg.viewport_drag_window);
    assert!(minimal_cfg.fit_window_to_video);
    assert!(minimal_cfg.shows_sidebar_entries());
    assert!(minimal_cfg.sidebar_entries_at_bottom());

    // 3. Auto + theme.shell overrides preset and clamps metrics cleanly.
    let custom_shell_theme = UiThemeSpec {
        preferred_chrome_style: Some(ChromeStyle::Floating),
        shell: Some(UiShellSpec {
            titlebar: Some(TitlebarMode::Hidden),
            dock: Some(DockMode::Hidden),
            hide_dividers: Some(true),
            sidebar_entries: Some(SidebarEntryPlacement::Top),
            viewport_drag_window: Some(true),
            fit_window_to_video: Some(true),
            sidebar_width: Some(900.0),           // clamps to 640
            floating_dock_max_width: Some(200.0), // clamps to 420
            dock_margin: Some(99.0),              // clamps to 48
        }),
        ..Default::default()
    };
    let custom_cfg =
        EffectiveShellConfig::resolve(ChromeStylePreference::Auto, Some(&custom_shell_theme));
    assert_eq!(custom_cfg.chrome_style, ResolvedChromeStyle::Floating);
    assert_eq!(custom_cfg.titlebar, TitlebarMode::Hidden);
    assert_eq!(custom_cfg.dock, DockMode::Hidden);
    assert!(custom_cfg.hide_dividers);
    assert!(custom_cfg.fit_window_to_video);
    assert!(custom_cfg.shows_sidebar_entries());
    assert!(custom_cfg.sidebar_entries_at_top());
    assert_eq!(custom_cfg.sidebar_width, Some(640.0));
    assert_eq!(custom_cfg.floating_dock_max_width, Some(420.0));
    assert_eq!(custom_cfg.dock_margin, Some(48.0));

    // 4. `floating_dock_max_width: 0.0` is preserved as full-width; low bounds clamp cleanly; NaN ignored.
    let zero_max_theme = UiThemeSpec {
        shell: Some(UiShellSpec {
            sidebar_width: Some(80.0),          // clamps to 160
            floating_dock_max_width: Some(0.0), // stays 0.0 (full width)
            dock_margin: Some(f32::NAN),        // dropped to None
            ..Default::default()
        }),
        ..Default::default()
    };
    let zero_cfg =
        EffectiveShellConfig::resolve(ChromeStylePreference::Auto, Some(&zero_max_theme));
    assert_eq!(zero_cfg.sidebar_width, Some(160.0));
    assert_eq!(zero_cfg.floating_dock_max_width, Some(0.0));
    assert_eq!(zero_cfg.dock_margin, None);

    // 5. Explicit user ChromeStylePreference ALWAYS overrides active plugin `theme.shell`.
    let user_override =
        EffectiveShellConfig::resolve(ChromeStylePreference::Standard, Some(&custom_shell_theme));
    assert_eq!(
        user_override,
        EffectiveShellConfig::preset(ResolvedChromeStyle::Standard)
    );

    // 6. Explicit user FitWindowToVideoPreference overrides both presets and theme.shell.
    assert!(
        default_cfg
            .with_fit_window_to_video(FitWindowToVideoPreference::On)
            .fit_window_to_video
    );
    assert!(
        !minimal_cfg
            .with_fit_window_to_video(FitWindowToVideoPreference::Off)
            .fit_window_to_video
    );
    assert!(
        !custom_cfg
            .with_fit_window_to_video(FitWindowToVideoPreference::Off)
            .fit_window_to_video
    );
    assert!(
        minimal_cfg
            .with_fit_window_to_video(FitWindowToVideoPreference::Auto)
            .fit_window_to_video
    );
}
