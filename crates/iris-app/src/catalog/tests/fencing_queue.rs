//! Async generation fencing and cross-source play queue / IPC batch planning tests.

use std::path::PathBuf;
use std::time::Instant;

use iris_core::bookmarks::LocationStore;
use iris_core::catalog::{
    CatalogItem, LocalDirectory, MediaFilter, PlayQueue, QueueItem, QueueOrder, SidebarMode,
};
use iris_core::library::{self, FolderEntry, Kind, ScanResult, SortBy, SortOrder};
use iris_core::media_uri::MediaUri;
use iris_core::playlist::PlaylistError;
use iris_core::store::{QueueStoreError, Store};

use super::CatalogRig;
use super::support::LoopbackMediaServer;
use crate::catalog::{
    CatalogController, DirectStreamTarget, OpenMediaBatchAction, PlaylistExportOutcome, StepAction,
    can_step_queue, export_queue_to_m3u8_file, load_playlist_from_path, parse_direct_stream_input,
    plan_open_paths, resolve_queue_paths,
};

#[test]
fn async_generation_fencing_discards_stale_local_refresh_plugin_page_and_favorite_scan() {
    let mut rig = CatalogRig::new("catalog-fencing");
    let folder_a = rig.dir.0.join("FolderA");
    let folder_b = rig.dir.0.join("FolderB");
    std::fs::create_dir_all(&folder_a).unwrap();
    std::fs::create_dir_all(&folder_b).unwrap();
    let file_a1 = folder_a.join("a1.mp4");
    let file_a2 = folder_a.join("a2.mp4");
    let file_b1 = folder_b.join("b1.mp4");
    std::fs::write(&file_a1, b"a1").unwrap();
    std::fs::write(&file_b1, b"b1").unwrap();

    let scan_a = library::scan_local_or_share(&folder_a);
    let scan_b = library::scan_local_or_share(&folder_b);
    rig.catalog.set_local_directory(
        LocalDirectory {
            folder: Some(folder_a.clone()),
            entries: scan_a.entries.clone(),
            subfolders: Vec::new(),
        },
        None,
        None,
    );

    // 1a. Refresh ticket superseded by switching to `folder_b` must be discarded.
    let stale_switch_ticket = rig.catalog.begin_local_directory_refresh().unwrap();
    std::fs::write(&file_a2, b"a2").unwrap();
    let stale_scan_a = stale_switch_ticket.run_scan();
    rig.catalog.set_local_directory(
        LocalDirectory {
            folder: Some(folder_b.clone()),
            entries: scan_b.entries,
            subfolders: Vec::new(),
        },
        None,
        None,
    );
    assert!(!rig.catalog.finish_local_directory_refresh(
        &stale_switch_ticket,
        stale_scan_a.clone(),
        false,
        None,
        None,
    ));
    assert_eq!(rig.catalog.items().len(), 1);
    assert_eq!(rig.catalog.items()[0].name, "b1.mp4");

    // 1b. Two overlapping refreshes on `folder_a`: older ticket rejected without clobbering newer ticket!
    rig.catalog.set_local_directory(
        LocalDirectory {
            folder: Some(folder_a.clone()),
            entries: scan_a.entries,
            subfolders: Vec::new(),
        },
        None,
        None,
    );
    let older_ticket = rig.catalog.begin_local_directory_refresh().unwrap();
    let newer_ticket = rig.catalog.begin_local_directory_refresh().unwrap();
    assert_ne!(older_ticket.generation, newer_ticket.generation);
    assert!(!rig.catalog.finish_local_directory_refresh(
        &older_ticket,
        ScanResult::default(),
        false,
        None,
        None,
    ));
    assert!(!rig.catalog.finish_local_directory_refresh(
        &newer_ticket,
        stale_scan_a.clone(),
        true,
        None,
        None,
    ));
    assert!(rig.catalog.finish_local_directory_refresh(
        &newer_ticket,
        stale_scan_a,
        false,
        None,
        None,
    ));
    assert_eq!(rig.catalog.items().len(), 2);

    // 3. Favorite background scan fencing when favorites mutate mid-scan.
    let uri_a1 = MediaUri::Local(file_a1.clone());
    let uri_b1 = MediaUri::Local(file_b1.clone());
    assert!(rig.catalog.toggle_favorite(&uri_a1, None, None));
    rig.catalog.set_filter(MediaFilter::FavoritesOnly, None);
    let fav_job_1 = rig
        .catalog
        .begin_favorite_scan()
        .expect("scan #1 scheduled");
    assert!(rig.catalog.is_favorite_scan_in_flight());
    assert!(
        rig.catalog.begin_favorite_scan().is_none(),
        "duplicate scan blocked while in flight"
    );

    assert!(rig.catalog.toggle_favorite(&uri_b1, None, None));
    assert!(!rig.catalog.is_favorite_scan_in_flight());
    let fav_job_2 = rig
        .catalog
        .begin_favorite_scan()
        .expect("scan #2 scheduled with bumped generation");
    assert_ne!(fav_job_1.generation(), fav_job_2.generation());

    assert!(!rig.catalog.finish_favorite_scan(fav_job_1.run(), None));
    assert!(rig.catalog.is_favorite_scan_in_flight());
    assert!(rig.catalog.rows().is_empty());

    assert!(rig.catalog.finish_favorite_scan(fav_job_2.run(), None));
    assert!(!rig.catalog.is_favorite_scan_in_flight());
    assert_eq!(rig.catalog.items().len(), 2);

    // 4. `begin_remote_load` cancels superseded token & shares serialized `remote_work_slot`.
    let (cancel_1, slot_1) = rig.catalog.begin_remote_load();
    assert!(rig.catalog.has_remote_load());
    assert!(!cancel_1.is_cancelled());
    let guard = slot_1.try_lock().expect("first probe acquires slot");
    let (cancel_2, slot_2) = rig.catalog.begin_remote_load();
    assert!(cancel_1.is_cancelled());
    assert!(!cancel_2.is_cancelled());
    assert!(slot_2.try_lock().is_none());
    drop(guard);
    assert!(slot_2.try_lock().is_some());
    assert!(rig.catalog.cancel_remote_load());
    assert!(cancel_2.is_cancelled());
    assert!(!rig.catalog.has_remote_load());
}

#[test]
fn cross_source_play_queue_ipc_batch_planning_and_step_priority() {
    let _server = LoopbackMediaServer::start(b"FAKEVIDEO".to_vec());
    let mut rig = CatalogRig::new("catalog-queue-step");
    let media_dir = rig.dir.0.join("QueueMedia");
    std::fs::create_dir_all(&media_dir).unwrap();
    let local_a = media_dir.join("01_intro.mp4");
    let local_b = media_dir.join("02_main.mkv");
    let sub_a = media_dir.join("01_intro.srt");
    let sub_b = media_dir.join("02_main.ASS");
    let pkg = media_dir.join("addon.IRISPLUGIN");
    std::fs::write(&local_a, b"v1").unwrap();
    std::fs::write(&local_b, b"v2").unwrap();
    std::fs::write(&sub_a, b"1").unwrap();
    std::fs::write(&sub_b, b"2").unwrap();
    std::fs::write(&pkg, b"zip").unwrap();

    let batch = plan_open_paths(vec![
        PathBuf::new(),
        sub_a.clone(),
        pkg.clone(),
        local_a.clone(),
        sub_b.clone(),
        local_b.clone(),
    ]);
    assert_eq!(batch.package_to_review, Some(pkg));
    assert_eq!(
        batch.media_action,
        OpenMediaBatchAction::MultiQueue(vec![local_a.clone(), local_b.clone()])
    );
    assert_eq!(batch.subtitles, vec![sub_a, sub_b]);

    let single_plan = plan_open_paths(vec![local_a.clone()]);
    assert_eq!(
        single_plan.media_action,
        OpenMediaBatchAction::SinglePath(local_a.clone())
    );

    assert!(matches!(
        parse_direct_stream_input("   ", None),
        DirectStreamTarget::Empty
    ));
    let local_str = local_a.to_string_lossy().into_owned();
    assert!(matches!(
        parse_direct_stream_input(&local_str, None),
        DirectStreamTarget::LocalPath(p) if p == local_a
    ));
    assert!(matches!(
        parse_direct_stream_input("ftp://files.example.com/a.mp4", None),
        DirectStreamTarget::InvalidScheme
    ));
    match parse_direct_stream_input("https://stream.example.com/live/index.m3u8", None) {
        DirectStreamTarget::Remote(req) => {
            assert!(!req.is_live);
            assert_eq!(req.kind, Kind::Video);
            assert_eq!(req.title, "index.m3u8");
        }
        other => panic!("expected Remote request, got {other:?}"),
    }
    for vod_url in [
        "https://cdn.example.com/olive.mp4",
        "https://cdn.example.com/deliver.mp4",
    ] {
        match parse_direct_stream_input(vod_url, None) {
            DirectStreamTarget::Remote(req) => assert!(!req.is_live, "{vod_url}"),
            other => panic!("expected Remote request for {vod_url}, got {other:?}"),
        }
    }

    let mut standalone_q = PlayQueue::new();
    let u1 = MediaUri::Local(local_a.clone());
    let u2 = MediaUri::Local(local_b.clone());
    assert!(!can_step_queue(&standalone_q, None, 1));
    standalone_q.push(QueueItem::new(u2.clone(), "Main", Kind::Video));
    assert!(can_step_queue(&standalone_q, None, 1));
    assert!(can_step_queue(&standalone_q, Some(&u1), 1));
    assert!(!can_step_queue(&standalone_q, Some(&u2), 1));

    let resolved = resolve_queue_paths(vec![local_a.clone()]);
    assert_eq!(resolved.len(), 1);
    let (added, auto_open) = rig.catalog.extend_queue_with_idle_check(resolved, true);
    assert_eq!(added, 1);
    assert_eq!(auto_open.as_ref().map(|q| &q.uri), Some(&u1));

    let plugin_uri = MediaUri::Plugin {
        plugin_id: "iris.webdav".into(),
        source_id: "nas".into(),
        entry_id: "/Anime/ep2.mkv".into(),
    };
    let http_uri = MediaUri::HttpUrl("https://cdn.example.com/ep3.mp4".into());
    assert!(
        rig.catalog
            .push_queue_item(QueueItem::new(plugin_uri.clone(), "EP2", Kind::Video))
    );
    assert!(
        !rig.catalog
            .push_queue_item(QueueItem::new(plugin_uri.clone(), "EP2 dup", Kind::Video)),
        "duplicate URI rejected"
    );
    assert!(
        rig.catalog
            .push_queue_item(QueueItem::new(http_uri.clone(), "EP3", Kind::Video))
    );
    assert_eq!(rig.catalog.queue().len(), 3);

    // Deletion-gap anchor stepping: removing middle `plugin_uri` steps `plugin_uri + 1 -> http_uri`!
    assert!(rig.catalog.remove_queue_uri(&plugin_uri));
    match rig.catalog.step(
        &mut rig.player,
        &rig.settings,
        Some(&plugin_uri),
        1,
        false,
        Instant::now(),
    ) {
        StepAction::OpenMediaUri { uri, title } => {
            assert_eq!(uri, http_uri);
            assert_eq!(title.as_deref(), Some("EP3"));
        }
        other => panic!("expected OpenMediaUri(http_uri), got {other:?}"),
    }
    match rig.catalog.step(
        &mut rig.player,
        &rig.settings,
        Some(&http_uri),
        1,
        false,
        Instant::now(),
    ) {
        StepAction::EndOfQueue => {}
        other => panic!("expected EndOfQueue without wrap, got {other:?}"),
    }

    rig.catalog.clear_queue();
    let scan = library::scan_local_or_share(&media_dir);
    rig.catalog.set_local_directory(
        LocalDirectory {
            folder: Some(media_dir.clone()),
            entries: scan.entries,
            subfolders: vec![FolderEntry {
                name: "Extras".into(),
                path: media_dir.join("Extras"),
            }],
        },
        Some(&u1),
        Some(local_a.as_path()),
    );
    match rig.catalog.step(
        &mut rig.player,
        &rig.settings,
        Some(&u1),
        1,
        false,
        Instant::now(),
    ) {
        StepAction::OpenCatalogItem(CatalogItem { uri, .. }) => assert_eq!(uri, u2),
        other => panic!("expected OpenCatalogItem(u2), got {other:?}"),
    }
    match rig.catalog.step(
        &mut rig.player,
        &rig.settings,
        Some(&u2),
        1,
        false,
        Instant::now(),
    ) {
        StepAction::EndOfList => {}
        other => panic!("expected EndOfList, got {other:?}"),
    }
    assert_eq!(
        rig.catalog.extend_queue_from_catalog(),
        2,
        "folders skipped when extending queue from catalog"
    );
    assert_eq!(
        rig.catalog.remove_queue_at(0).map(|q| q.uri),
        Some(u1.clone())
    );

    // Non-empty PlayQueue must NOT hijack Prev/Next for unrelated local folders/photos.
    let other_dir = rig.dir.0.join("PhotoTrip");
    std::fs::create_dir_all(&other_dir).unwrap();
    let photo_1 = other_dir.join("01.jpg");
    let photo_2 = other_dir.join("02.jpg");
    std::fs::write(&photo_1, b"jpg1").unwrap();
    std::fs::write(&photo_2, b"jpg2").unwrap();
    let photo_scan = library::scan_local_or_share(&other_dir);
    let p1_uri = MediaUri::Local(photo_1.clone());
    let p2_uri = MediaUri::Local(photo_2.clone());
    rig.catalog.set_local_directory(
        LocalDirectory {
            folder: Some(other_dir),
            entries: photo_scan.entries,
            subfolders: Vec::new(),
        },
        Some(&p1_uri),
        Some(photo_1.as_path()),
    );
    assert!(!rig.catalog.queue().is_empty());
    assert!(rig.catalog.can_step_media(Some(&p1_uri), 1));
    match rig.catalog.step(
        &mut rig.player,
        &rig.settings,
        Some(&p1_uri),
        1,
        false,
        Instant::now(),
    ) {
        StepAction::OpenCatalogItem(CatalogItem { uri, .. }) => assert_eq!(uri, p2_uri),
        other => panic!("expected local photo step to p2, got {other:?}"),
    }
}

#[test]
fn catalog_queue_step_honors_repeat_all_shuffle_reorder_and_insert_next() {
    let mut rig = CatalogRig::new("catalog-queue-order");
    let uri = |n: usize| MediaUri::Local(PathBuf::from(format!("/ord/{n}.mp4")));
    let item = |n: usize| QueueItem::new(uri(n), format!("Clip {n}"), Kind::Video);

    for n in 1..=4 {
        assert!(rig.catalog.push_queue_item(item(n)));
    }
    assert_eq!(rig.catalog.queue_order(), QueueOrder::Sequential);

    // Move Clip 4 to index 0 -> [4, 1, 2, 3].
    assert!(rig.catalog.move_queue_item(3, 0));
    assert_eq!(rig.catalog.queue().get(0).map(|q| &q.uri), Some(&uri(4)));

    // RepeatAll wraps automatically on EOF (`wrap == false`).
    assert_eq!(rig.catalog.cycle_queue_order(), QueueOrder::RepeatAll);
    match rig.catalog.step(
        &mut rig.player,
        &rig.settings,
        Some(&uri(3)),
        1,
        false,
        Instant::now(),
    ) {
        StepAction::OpenMediaUri { uri: got, .. } => assert_eq!(got, uri(4)),
        other => panic!("expected RepeatAll wrap to Clip 4, got {other:?}"),
    }

    // Play Next inserts Clip 9 right after Clip 1.
    rig.catalog.insert_queue_next(Some(&uri(1)), item(9));
    match rig.catalog.step(
        &mut rig.player,
        &rig.settings,
        Some(&uri(1)),
        1,
        false,
        Instant::now(),
    ) {
        StepAction::OpenMediaUri { uri: got, .. } => assert_eq!(got, uri(9)),
        other => panic!("expected insert_queue_next Clip 9, got {other:?}"),
    }

    // Shuffle visits every item once and retraces cleanly in reverse.
    assert_eq!(rig.catalog.cycle_queue_order(), QueueOrder::Shuffle);
    let base_before: Vec<_> = rig
        .catalog
        .queue()
        .items()
        .iter()
        .map(|q| q.uri.clone())
        .collect();
    let first = match rig.catalog.step(
        &mut rig.player,
        &rig.settings,
        None,
        1,
        false,
        Instant::now(),
    ) {
        StepAction::OpenMediaUri { uri: got, .. } => got,
        other => panic!("expected first shuffle item, got {other:?}"),
    };
    let mut visited = vec![first.clone()];
    let mut cur = first;
    while let StepAction::OpenMediaUri { uri: nxt, .. } = rig.catalog.step(
        &mut rig.player,
        &rig.settings,
        Some(&cur),
        1,
        false,
        Instant::now(),
    ) {
        visited.push(nxt.clone());
        cur = nxt;
    }
    assert_eq!(visited.len(), rig.catalog.queue().len());
    // Stepping backwards returns to the second-to-last visited item.
    match rig.catalog.step(
        &mut rig.player,
        &rig.settings,
        Some(&cur),
        -1,
        false,
        Instant::now(),
    ) {
        StepAction::OpenMediaUri { uri: got, .. } => {
            assert_eq!(got, visited[visited.len() - 2]);
        }
        other => panic!("expected reverse shuffle history step, got {other:?}"),
    }
    // Switching back to Sequential keeps original base order intact.
    assert_eq!(rig.catalog.cycle_queue_order(), QueueOrder::Sequential);
    let base_after: Vec<_> = rig
        .catalog
        .queue()
        .items()
        .iter()
        .map(|q| q.uri.clone())
        .collect();
    assert_eq!(base_before, base_after);
}

#[test]
fn persistent_queue_survives_restart_preserves_corrupt_files_and_imports_m3u8() {
    let mut rig = CatalogRig::new("catalog-queue-persist");
    let media_dir = rig.dir.0.join("Library");
    std::fs::create_dir_all(&media_dir).unwrap();
    let clip_a = media_dir.join("01.mp4");
    let track_b = media_dir.join("02.flac");
    std::fs::write(&clip_a, b"v").unwrap();
    std::fs::write(&track_b, b"a").unwrap();

    // 1. Import a local .m3u8 containing BOM, #EXTINF, adversarial schemes, and valid entries.
    let m3u_path = media_dir.join("playlist.m3u8");
    std::fs::write(
        &m3u_path,
        concat!(
            "\u{feff}#EXTM3U\n",
            "#EXTINF:100,Opening Clip\n",
            "01.mp4\n",
            "edl://evil.mp4\n",
            "file:///etc/passwd\n",
            "#EXTINF:200,Theme Track\n",
            "02.flac\n",
            "https://cdn.example.com/public.mp4\n",
        ),
    )
    .unwrap();
    let (loaded_items, skipped) = load_playlist_from_path(&m3u_path).unwrap();
    assert_eq!(skipped, 2);
    assert_eq!(loaded_items.len(), 3);

    let import_out = rig
        .catalog
        .import_playlist_items(loaded_items, skipped, true);
    assert_eq!(import_out.added, 3);
    assert_eq!(import_out.skipped, 2);
    assert!(import_out.auto_open.is_some());

    // Add a tokenized HTTP URL (session-only) and switch queue order, then flush on shutdown.
    let secret_uri =
        MediaUri::HttpUrl("https://cdn.example.com/private.m3u8?token=do_not_persist".into());
    assert!(rig.catalog.push_queue_item(QueueItem::new(
        secret_uri.clone(),
        "Private",
        Kind::Video
    )));
    rig.catalog.set_queue_order(QueueOrder::RepeatAll);
    rig.catalog
        .flush_on_shutdown(None, true, false, Instant::now());

    let queue_file = rig.data_dir().join("queue.json");
    let disk_raw = std::fs::read_to_string(&queue_file).unwrap();
    assert!(!disk_raw.contains("do_not_persist"));

    // Reload a fresh CatalogController against the same data_dir and verify queue restoration!
    let mut restarted = CatalogController::with_stores(
        LocationStore::load_from(&rig.locations_file()),
        Store::load_from_dir(&rig.data_dir()),
        SidebarMode::Files,
        SortBy::Name,
        SortOrder::Asc,
        Instant::now(),
    );
    assert!(!restarted.is_queue_write_blocked());
    assert_eq!(restarted.queue_order(), QueueOrder::RepeatAll);
    assert_eq!(restarted.queue().len(), 3);
    assert!(!restarted.queue().contains(&secret_uri));
    assert_eq!(
        restarted.queue().get(0).map(|q| q.title.as_str()),
        Some("Opening Clip")
    );

    // Export restored queue to .m3u8 and verify roundtrip + HLS manifest rejection.
    let exported_path = media_dir.join("out.m3u8");
    let export_out =
        export_queue_to_m3u8_file(&restarted.queue_items_snapshot(), &exported_path).unwrap();
    assert_eq!(
        export_out,
        PlaylistExportOutcome {
            exported: 3,
            skipped: 0,
        }
    );
    let (reimported, re_skipped) = load_playlist_from_path(&exported_path).unwrap();
    assert_eq!(re_skipped, 0);
    assert_eq!(reimported.len(), 3);

    let hls_path = media_dir.join("hls.m3u8");
    std::fs::write(
        &hls_path,
        "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=800000\nlow.m3u8\n",
    )
    .unwrap();
    assert_eq!(
        load_playlist_from_path(&hls_path),
        Err(PlaylistError::HlsManifestNotSupported)
    );

    // Clearing the persisted queue and saving writes an empty queue.
    restarted.clear_queue();
    assert_eq!(restarted.save_queue(), Ok(true));
    let cleared = CatalogController::with_stores(
        LocationStore::load_from(&rig.locations_file()),
        Store::load_from_dir(&rig.data_dir()),
        SidebarMode::Files,
        SortBy::Name,
        SortOrder::Asc,
        Instant::now(),
    );
    assert!(cleared.queue().is_empty());

    // 2. Fail-Closed corrupt queue.json blocks all future writes and preserves raw bytes untouched.
    let corrupt_payload = r#"{"version":1,"order":"sequential","items":[],"unknown_key":42}"#;
    std::fs::write(&queue_file, corrupt_payload).unwrap();
    let mut blocked = CatalogController::with_stores(
        LocationStore::load_from(&rig.locations_file()),
        Store::load_from_dir(&rig.data_dir()),
        SidebarMode::Files,
        SortBy::Name,
        SortOrder::Asc,
        Instant::now(),
    );
    assert!(blocked.is_queue_write_blocked());
    assert!(blocked.queue().is_empty());
    blocked.push_queue_item(QueueItem::new(
        MediaUri::Local(clip_a),
        "Should Not Overwrite",
        Kind::Video,
    ));
    assert_eq!(blocked.save_queue(), Err(QueueStoreError::WriteBlocked));
    blocked.flush_on_shutdown(None, true, false, Instant::now());
    assert_eq!(
        std::fs::read_to_string(&queue_file).unwrap(),
        corrupt_payload
    );
}
