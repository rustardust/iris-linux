mod fencing_queue;
mod persistence;
mod support;

use std::path::PathBuf;
use std::time::Instant;

use self::support::{FakePlayer, TempDir};
use super::{CatalogController, CatalogCounts, DirRow};
use iris_core::bookmarks::LocationStore;
use iris_core::catalog::{LocalDirectory, MediaFilter, SidebarMode};
use iris_core::library::{self, SortBy, SortOrder};
use iris_core::media_uri::MediaUri;
use iris_core::settings::Settings;
use iris_core::store::Store;

pub(super) struct CatalogRig {
    dir: TempDir,
    catalog: CatalogController,
    player: FakePlayer,
    settings: Settings,
}

impl CatalogRig {
    fn new(label: &str) -> Self {
        let dir = TempDir::new(label);
        let data_dir = dir.0.join("app-data");
        std::fs::create_dir_all(&data_dir).unwrap();
        let now = Instant::now();
        let locations = LocationStore::load_from(&data_dir.join("locations.json"));
        let store = Store::load_from_dir(&data_dir);
        let catalog = CatalogController::with_stores(
            locations,
            store,
            SidebarMode::Files,
            SortBy::Name,
            SortOrder::Asc,
            now,
        );
        Self {
            dir,
            catalog,
            player: FakePlayer::default(),
            settings: Settings::default(),
        }
    }

    fn data_dir(&self) -> PathBuf {
        self.dir.0.join("app-data")
    }

    fn locations_file(&self) -> PathBuf {
        self.data_dir().join("locations.json")
    }
}

#[test]
fn local_directory_browsing_sorting_filtering_filmstrip_and_cached_parent_scan() {
    let mut rig = CatalogRig::new("catalog-local-browse");
    let media_root = rig.dir.0.join("Library").join("SummerTrip");
    std::fs::create_dir_all(media_root.join("SubB")).unwrap();
    std::fs::create_dir_all(media_root.join("SubA")).unwrap();

    let clip = media_root.join("b_clip.mp4");
    let song = media_root.join("a_song.mp3");
    let pic_z = media_root.join("z_pic.jpg");
    let pic_m = media_root.join("m_pic.png");
    let pic_y = media_root.join("y_pic.webp");
    std::fs::write(&clip, vec![b'v'; 4096]).unwrap();
    std::fs::write(&song, vec![b'a'; 1024]).unwrap();
    std::fs::write(&pic_z, vec![b'p'; 512]).unwrap();
    std::fs::write(&pic_m, vec![b'p'; 2048]).unwrap();
    std::fs::write(&pic_y, vec![b'p'; 256]).unwrap();

    let mut scan = library::scan_local_or_share(&media_root);
    for entry in &mut scan.entries {
        entry.modified_secs = match entry.name.as_str() {
            "a_song.mp3" => 100,
            "b_clip.mp4" => 500,
            "m_pic.png" => 300,
            "y_pic.webp" => 400,
            "z_pic.jpg" => 200,
            _ => 1,
        };
    }
    let local_dir = LocalDirectory {
        folder: Some(media_root.clone()),
        entries: scan.entries,
        subfolders: scan.subfolders,
    };

    let current_pic_uri = MediaUri::Local(pic_m.clone());
    rig.catalog
        .set_local_directory(local_dir, Some(&current_pic_uri), Some(pic_m.as_path()));

    assert_eq!(
        rig.catalog.counts(),
        CatalogCounts {
            video: 1,
            audio: 1,
            photo: 3,
            favorite: 0,
        }
    );
    assert_eq!(rig.catalog.counts().total_media(), 5);
    assert_eq!(rig.catalog.playable_count(), 5);
    assert_eq!(rig.catalog.current_playable_number(), Some(3));
    assert_eq!(rig.catalog.sidebar_header_title(), "SummerTrip");
    assert_eq!(rig.catalog.titlebar_folder_label(false), "SummerTrip");
    assert_eq!(
        rig.catalog
            .photo_counter_strings(Some(&current_pic_uri), true, true),
        ("3".to_owned(), "5".to_owned())
    );

    assert_eq!(
        rig.catalog.rows().first(),
        Some(&DirRow::Up {
            parent_local: media_root.parent().map(PathBuf::from),
        })
    );
    let item_names = |c: &CatalogController| -> Vec<String> {
        c.items().iter().map(|i| i.name.clone()).collect()
    };
    assert_eq!(
        item_names(&rig.catalog),
        vec![
            "SubA",
            "SubB",
            "a_song.mp3",
            "b_clip.mp4",
            "m_pic.png",
            "y_pic.webp",
            "z_pic.jpg"
        ]
    );
    assert_eq!(
        rig.catalog.current_row_index(Some(&current_pic_uri)),
        Some(5)
    );

    assert_eq!(
        rig.catalog.photo_paths(),
        &[pic_m.clone(), pic_y.clone(), pic_z.clone()]
    );
    assert_eq!(rig.catalog.filmstrip_index(), 0);
    assert_eq!(
        rig.catalog.prioritized_filmstrip_window(true, true),
        vec![pic_m.clone(), pic_y.clone(), pic_z.clone()]
    );
    assert!(
        rig.catalog
            .prioritized_filmstrip_window(false, true)
            .is_empty()
    );
    assert!(
        rig.catalog
            .prioritized_filmstrip_window(true, false)
            .is_empty()
    );

    // Cycle through all 6 workspace sort states; folders remain pinned first in every mode.
    let s1 = rig.catalog.cycle_sort(Some(&current_pic_uri), Some(&pic_m));
    assert_eq!(s1, Some((SortBy::Name, SortOrder::Desc)));
    assert_eq!(
        &item_names(&rig.catalog)[..3],
        &["SubB", "SubA", "z_pic.jpg"]
    );

    let s2 = rig.catalog.cycle_sort(Some(&current_pic_uri), Some(&pic_m));
    assert_eq!(s2, Some((SortBy::Modified, SortOrder::Desc)));
    assert_eq!(item_names(&rig.catalog)[2], "b_clip.mp4");

    let s3 = rig.catalog.cycle_sort(Some(&current_pic_uri), Some(&pic_m));
    assert_eq!(s3, Some((SortBy::Modified, SortOrder::Asc)));
    assert_eq!(item_names(&rig.catalog)[2], "a_song.mp3");

    let s4 = rig.catalog.cycle_sort(Some(&current_pic_uri), Some(&pic_m));
    assert_eq!(s4, Some((SortBy::Size, SortOrder::Desc)));
    assert_eq!(item_names(&rig.catalog)[2], "b_clip.mp4");

    let s5 = rig.catalog.cycle_sort(Some(&current_pic_uri), Some(&pic_m));
    assert_eq!(s5, Some((SortBy::Size, SortOrder::Asc)));
    assert_eq!(item_names(&rig.catalog)[2], "y_pic.webp");

    let s6 = rig.catalog.cycle_sort(Some(&current_pic_uri), Some(&pic_m));
    assert_eq!(s6, Some((SortBy::Name, SortOrder::Asc)));

    rig.catalog
        .set_filter(MediaFilter::Photo, Some(&current_pic_uri));
    assert!(!matches!(
        rig.catalog.rows().first(),
        Some(DirRow::Up { .. })
    ));
    assert_eq!(
        item_names(&rig.catalog),
        vec!["m_pic.png", "y_pic.webp", "z_pic.jpg"]
    );

    rig.catalog
        .set_filter(MediaFilter::All, Some(&current_pic_uri));
    rig.catalog.set_search_query("clip", Some(&current_pic_uri));
    assert_eq!(item_names(&rig.catalog), vec!["b_clip.mp4"]);
    assert_eq!(rig.catalog.current_playable_number(), None);
    assert!(rig.catalog.photo_paths().is_empty());

    // Filtering photos updates filmstrip photo_paths and filmstrip_index to match filtered items.
    rig.catalog
        .set_search_query("pic", Some(&MediaUri::Local(pic_z.clone())));
    assert_eq!(
        rig.catalog.photo_paths(),
        &[pic_m.clone(), pic_y.clone(), pic_z.clone()]
    );
    assert_eq!(rig.catalog.filmstrip_index(), 2);
    rig.catalog
        .set_search_query("z_pic", Some(&MediaUri::Local(pic_z.clone())));
    assert_eq!(rig.catalog.photo_paths(), std::slice::from_ref(&pic_z));
    assert_eq!(rig.catalog.filmstrip_index(), 0);

    rig.catalog.clear_search_query(Some(&current_pic_uri));
    assert!(matches!(
        rig.catalog.rows().first(),
        Some(DirRow::Up { .. })
    ));
    assert_eq!(rig.catalog.current_playable_number(), Some(3));
    assert_eq!(
        rig.catalog.photo_paths(),
        &[pic_m.clone(), pic_y.clone(), pic_z.clone()]
    );
    assert_eq!(rig.catalog.filmstrip_index(), 0);

    let cached = rig
        .catalog
        .cached_parent_scan(&clip)
        .expect("sibling reuses cached scan");
    assert_eq!(cached.0, media_root);
    assert_eq!(cached.1.entries.len(), 5);
    assert!(
        rig.catalog
            .cached_parent_scan(&media_root.join("SubA").join("other.mp4"))
            .is_none()
    );
}

#[test]
fn catalog_cache_coherence_lazy_index_favorites_and_unicode_search() {
    use crate::catalog::StepAction;
    use iris_core::library::{Entry, Kind};
    use iris_core::settings::Settings;

    let dir = TempDir::new("cache-coherence");
    let now = Instant::now();
    let mut player = support::FakePlayer::default();
    let settings = Settings::default();
    let mut catalog = CatalogController::with_stores(
        LocationStore::load_from(&dir.0.join("locations.json")),
        Store::load_from_dir(&dir.0.join("store")),
        SidebarMode::Files,
        SortBy::Name,
        SortOrder::Asc,
        now,
    );

    let folder = dir.0.join("media");
    std::fs::create_dir_all(&folder).unwrap();
    let files = [
        ("Alpha_01.mkv", Kind::Video, 100),
        ("İstanbul_Clip.mkv", Kind::Video, 300),
        ("Kelvin_Audio.flac", Kind::Audio, 200),
        ("Σίγμα_Photo.png", Kind::Photo, 150),
        ("中文影片_Mix.mp4", Kind::Video, 400),
    ];
    let entries: Vec<Entry> = files
        .iter()
        .enumerate()
        .map(|(i, (name, kind, size))| {
            let p = folder.join(name);
            std::fs::write(&p, b"x").unwrap();
            Entry {
                path: p,
                name: (*name).into(),
                kind: *kind,
                size: *size,
                modified_secs: 1000 + i as u64,
            }
        })
        .collect();
    let local_dir = LocalDirectory {
        folder: Some(folder.clone()),
        entries,
        subfolders: Vec::new(),
    };
    let alpha_uri = MediaUri::Local(folder.join("Alpha_01.mkv"));
    let sigma_uri = MediaUri::Local(folder.join("Σίγμα_Photo.png"));

    catalog.set_local_directory(local_dir.clone(), Some(&alpha_uri), None);
    assert_eq!(catalog.playable_count(), 5);
    assert_eq!(catalog.current_playable_number(), Some(1));
    assert_eq!(catalog.current_row_index(Some(&alpha_uri)), Some(1));

    // Stepping updates cleanly via lazy uri_slots & playable_indices.
    match catalog.step(&mut player, &settings, Some(&alpha_uri), 1, true, now) {
        StepAction::OpenCatalogItem(it) => assert_ne!(it.uri, alpha_uri),
        other => panic!("expected OpenCatalogItem step, got {other:?}"),
    }

    // Same-folder install_local_directory + rebuild_rows hits the O(1) cache fast path and updates selection.
    catalog.set_local_directory(local_dir, Some(&sigma_uri), None);
    assert_eq!(catalog.filmstrip_index(), 0);
    assert_eq!(
        catalog.current_row_index(Some(&sigma_uri)),
        catalog
            .rows()
            .iter()
            .position(|r| matches!(r, DirRow::Item(it) if it.uri == sigma_uri))
    );

    // In-place re-sort invalidates lazy uri_slots so row_index and step reflect the new order.
    catalog.set_sort(SortBy::Size, SortOrder::Desc, Some(&alpha_uri), None);
    assert_eq!(catalog.items()[0].name, "中文影片_Mix.mp4");
    assert_eq!(catalog.items().last().unwrap().name, "Alpha_01.mkv");
    assert_eq!(
        catalog.current_row_index(Some(&alpha_uri)),
        Some(catalog.rows().len() - 1)
    );
    match catalog.step(&mut player, &settings, Some(&alpha_uri), 1, true, now) {
        StepAction::OpenCatalogItem(it) => assert_eq!(it.name, "中文影片_Mix.mp4"),
        other => panic!("expected wrapped OpenCatalogItem to largest file, got {other:?}"),
    }

    // Toggle favorite in All filter updates store without dropping current rows, and FavoritesOnly reflects it.
    assert!(catalog.toggle_favorite(&alpha_uri, Some(&alpha_uri), None));
    assert_eq!(catalog.items().len(), 5);
    assert_eq!(catalog.counts().favorite, 1);

    // Unicode + mixed CJK/ASCII search parity against `.to_lowercase().contains(...)`.
    for query in ["alpha", "i", "k", "σ", "中文", "mix", "CLIP"] {
        catalog.set_search_query(query, None);
        let q_lo = query.to_lowercase();
        let expected: Vec<&str> = files
            .iter()
            .map(|(n, _, _)| *n)
            .filter(|n| n.to_lowercase().contains(&q_lo))
            .collect();
        let mut actual: Vec<&str> = catalog.items().iter().map(|i| i.name.as_str()).collect();
        let mut exp_sorted = expected;
        actual.sort_unstable();
        exp_sorted.sort_unstable();
        assert_eq!(actual, exp_sorted, "search mismatch for query `{query}`");
    }
}
