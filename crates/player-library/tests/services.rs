use player_library::{
    Library, duplicates,
    online::{self, OnlineLibrary},
    storage, sync,
    tags::{self, TagPatch},
};
use std::{fs, path::Path};
fn library(root: &Path) -> Library {
    Library::open(&root.join("library.db"), &root.join("covers")).unwrap()
}
fn signal(root: &Path, name: &str) -> std::path::PathBuf {
    let path = root.join(name);
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../player-audio/tests/fixtures/tone.wav"),
        &path,
    )
    .unwrap();
    path.canonicalize().unwrap()
}
#[test]
fn radio_playlists_validate_urls_preserve_pls_order_and_reject_hls() {
    let base = online::url("https://example.invalid/radio/list.m3u").unwrap();
    let m3u = online::parse_playlist(
        "#EXTM3U\n#EXTINF:-1,Test station\n../stream.mp3\nhttps://second.invalid/aac\n",
        &base,
    )
    .unwrap();
    assert_eq!(
        m3u[0],
        (
            "Test station".into(),
            "https://example.invalid/stream.mp3".into()
        )
    );
    let pls = online::parse_playlist("[playlist]\nFile2=https://b.invalid/\nTitle1=First\nFile1=https://a.invalid/\nNumberOfEntries=2\n", &base).unwrap();
    assert_eq!(pls[0].0, "First");
    assert!(pls[1].1.contains("b.invalid"));
    assert!(
        online::parse_playlist("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\na.m3u8", &base).is_err()
    );
    for address in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "https://user:pass@example.invalid/",
    ] {
        assert!(online::url(address).is_err());
    }
}
#[test]
fn podcast_rss_atom_refresh_bookmarks_and_offline_persistence() {
    let base = online::url("https://example.invalid/feed.xml").unwrap();
    let rss = r#"<?xml version="1.0"?><rss xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel><title>Signals &amp; stories</title><item><guid>one</guid><title>Quiet <![CDATA[test]]> &amp; pause</title><enclosure url="/one.mp3" type="audio/mpeg"/><itunes:duration>01:02:03</itunes:duration></item></channel></rss>"#;
    let mut lib = OnlineLibrary::default();
    let id = lib.merge_feed(base.as_str(), rss, &base).unwrap();
    assert_eq!(lib.subscriptions[0].title, "Signals & stories");
    assert_eq!(lib.episodes[0].duration, 3723.);
    assert!(lib.episodes[0].title.contains("test"));
    let episode = lib.episodes[0].id;
    assert!(episode < 0 && id < 0 && id != episode);
    assert!(lib.checkpoint(episode, 123.5));
    assert!(!lib.checkpoint(episode, f64::NAN));
    lib.merge_feed(base.as_str(), &rss.replace("one.mp3", "one-new.mp3"), &base)
        .unwrap();
    assert_eq!(lib.episodes.len(), 1);
    assert_eq!(lib.episodes[0].position, 123.5);
    assert_eq!(lib.episodes[0].id, episode);
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("online.json");
    storage::save(&path, &lib).unwrap();
    let restored: OnlineLibrary = storage::load(&path).unwrap();
    assert_eq!(restored.episodes[0].position, 123.5);
    let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>Atom test</title><entry><id>atom-1</id><title>Episode</title><link rel="enclosure" href="audio.ogg"/></entry></feed>"#;
    let (_, entries) = online::parse_feed(atom, &base).unwrap();
    assert_eq!(entries[0].url, "https://example.invalid/audio.ogg");
    assert!(
        online::parse_feed(
            "<!DOCTYPE rss [<!ENTITY x SYSTEM 'file:///etc/passwd'>]><rss/>",
            &base
        )
        .is_err()
    );
    assert!(online::parse_feed("<html><title>No podcast</title></html>", &base).is_err());
}
#[test]
fn journal_undo_preserves_ids_playlists_sidecars_and_refuses_changed_content() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let target = root.path().join("organized");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    let original = signal(&source, "signal.wav");
    fs::write(original.with_extension("lrc"), "[00:00.00]Quiet test").unwrap();
    let mut lib = library(root.path());
    lib.scan(&source).unwrap();
    let track = lib.tracks("").unwrap().remove(0);
    lib.save_playlist("Repeated", &[track.id, track.id])
        .unwrap();
    let plan = lib
        .organize_preview(&[track.id], &target, "{artist}/{title}")
        .unwrap();
    assert!(original.exists());
    assert!(!plan[0].to.exists());
    let id = lib.organize_logged(&plan).unwrap();
    assert!(!original.exists());
    assert!(plan[0].to.exists());
    let contents = fs::read(&plan[0].to).unwrap();
    fs::write(&plan[0].to, b"changed").unwrap();
    assert!(lib.organize_undo(id).is_err());
    assert!(!original.exists());
    fs::write(&plan[0].to, contents).unwrap();
    lib.organize_undo(id).unwrap();
    assert!(original.exists());
    assert!(original.with_extension("lrc").exists());
    assert_eq!(lib.tracks("").unwrap()[0].id, track.id);
    assert_eq!(lib.playlists().unwrap()[0].tracks, vec![track.id, track.id]);
    assert_eq!(lib.organize_history().unwrap()[0].status, "undone");
    // Simulate a crash after moving audio, before moving the sidecar or committing SQLite.
    fs::rename(&original, &plan[0].to).unwrap();
    let db = rusqlite::Connection::open(root.path().join("library.db")).unwrap();
    db.execute(
        "UPDATE organize_journal SET status='prepared' WHERE id=?1",
        [id],
    )
    .unwrap();
    lib.scan(&source).unwrap();
    lib.sync_paths(std::slice::from_ref(&original)).unwrap();
    assert_eq!(lib.tracks("").unwrap()[0].id, track.id);
    lib.organize_undo(id).unwrap();
    assert!(original.exists());
}
#[test]
fn duplicates_report_exact_bytes_and_metadata_across_duration_rounding_boundaries() {
    let root = tempfile::tempdir().unwrap();
    let a = signal(root.path(), "a.wav");
    let b = root.path().join("b.wav");
    fs::copy(a, b).unwrap();
    let mut lib = library(root.path());
    lib.scan(root.path()).unwrap();
    let mut tracks = lib.tracks("").unwrap();
    tracks[0].title = " Same  title ".into();
    tracks[1].title = "same title".into();
    tracks[0].artist = "ARTIST".into();
    tracks[1].artist = "artist".into();
    tracks[0].duration = 99.49;
    tracks[1].duration = 99.51;
    let report = duplicates::find(&tracks, true);
    assert_eq!(report.groups.len(), 2);
    assert_eq!(report.hashed, 2);
    assert!(report.errors.is_empty());
    assert!(report.groups.iter().any(|g| g.basis.contains("SHA-256")));
    assert!(tracks.iter().all(|t| Path::new(&t.path).exists()));
}
#[test]
fn device_sync_preview_apply_idempotence_ownership_and_stale_sources() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let device = root.path().join("device");
    fs::create_dir(&source).unwrap();
    fs::create_dir(&device).unwrap();
    let path = signal(&source, "signal.wav");
    tags::write_tags(
        &path,
        &TagPatch {
            title: Some("Tone".into()),
            artist: Some("Test Signals".into()),
            album: Some("Fixture".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let mut lib = library(root.path());
    lib.scan(&source).unwrap();
    let tracks = lib.tracks("").unwrap();
    let plan = sync::preview(&tracks, &device, "Test", "pixel7a").unwrap();
    assert_eq!(plan.conflicts, 0);
    assert!(!device.join("Lumen Sync").exists());
    let report = sync::apply(&plan).unwrap();
    assert_eq!(report.copied, 2);
    assert!(path.exists());
    let playlist = fs::read_to_string(device.join("Lumen Sync/Test.m3u8")).unwrap();
    assert!(playlist.contains("Music/Test Signals/Fixture/00 - Tone.wav"));
    assert!(!playlist.contains(source.to_str().unwrap()));
    let plan = sync::preview(&tracks, &device, "Test", "poco_f1").unwrap();
    assert!(plan.items.iter().all(|i| i.action == "unchanged"));
    assert_eq!(sync::apply(&plan).unwrap().unchanged, 2);
    let dest = device.join("Lumen Sync").join(&plan.items[0].relative);
    fs::write(&dest, b"user edited").unwrap();
    let conflict = sync::preview(&tracks, &device, "Test", "folder").unwrap();
    assert_eq!(conflict.conflicts, 1);
    assert!(sync::apply(&conflict).is_err());
    assert_eq!(fs::read(&dest).unwrap(), b"user edited");
    let fresh = root.path().join("fresh");
    fs::create_dir(&fresh).unwrap();
    let plan = sync::preview(&tracks, &fresh, "Test", "folder").unwrap();
    fs::write(&path, b"source changed").unwrap();
    assert!(sync::apply(&plan).is_err());
    assert!(!fresh.join("Lumen Sync").exists());
}
#[test]
fn application_state_is_atomic_private_and_corruption_is_preserved() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("state.json");
    storage::save(&path, &vec![1, 2]).unwrap();
    storage::save(&path, &vec![3]).unwrap();
    assert_eq!(storage::load::<Vec<u32>>(&path).unwrap(), vec![3]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    fs::write(&path, b"broken").unwrap();
    assert!(storage::load::<Vec<u32>>(&path).is_err());
    assert_eq!(fs::read(path).unwrap(), b"broken");
}
