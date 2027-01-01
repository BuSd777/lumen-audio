use lofty::{
    TextEncoding,
    config::WriteOptions,
    id3::v2::{
        BinaryFrame, Frame, FrameId, Id3v2Tag, SyncTextContentType, SynchronizedTextFrame,
        TimestampFormat,
    },
    prelude::TagExt,
};
use player_library::{
    Library, import, lyrics,
    rules::{Field, Operator, Rule, SmartDefinition},
    tags::{self, TagPatch},
    watch::FolderWatcher,
};
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

fn signal(root: &Path, name: &str) -> PathBuf {
    let path = root.join(name);
    let mut w = hound::WavWriter::create(
        &path,
        hound::WavSpec {
            channels: 1,
            sample_rate: 48000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    for i in 0..4800 {
        w.write_sample(((i as f32 * 0.13).sin() * 100.) as i16)
            .unwrap();
    }
    w.finalize().unwrap();
    path.canonicalize().unwrap()
}
fn library(root: &Path) -> Library {
    Library::open(&root.join("index.db"), &root.join("cache")).unwrap()
}
fn cmp(field: Field, op: Operator, value: impl Into<serde_json::Value>) -> Rule {
    Rule::Compare {
        field,
        op,
        value: value.into(),
    }
}
#[test]
fn nested_rules_statistics_migration_and_injection() {
    let tmp = tempfile::tempdir().unwrap();
    let music = tmp.path().join("music");
    fs::create_dir(&music).unwrap();
    let a = signal(&music, "a.wav");
    let b = signal(&music, "b.wav");
    tags::write_tags(
        &a,
        &TagPatch {
            title: Some("Первый".into()),
            artist: Some("Артист".into()),
            genre: Some("Рок".into()),
            year: Some(2020),
            ..Default::default()
        },
    )
    .unwrap();
    tags::write_tags(
        &b,
        &TagPatch {
            title: Some("Второй".into()),
            artist: Some("Артист".into()),
            genre: Some("Ambient".into()),
            year: Some(1995),
            ..Default::default()
        },
    )
    .unwrap();
    let mut db = library(tmp.path());
    db.scan(&music).unwrap();
    let tracks = db.tracks("").unwrap();
    let a = tracks.iter().find(|t| t.title == "Первый").unwrap().id;
    let b = tracks.iter().find(|t| t.title == "Второй").unwrap().id;
    db.rate(a, 5).unwrap();
    assert!(db.rate(a, 6).is_err());
    db.record_play(a, false).unwrap();
    db.record_play(a, true).unwrap();
    let rule = SmartDefinition {
        rule: Rule::All {
            rules: vec![
                cmp(Field::Artist, Operator::Contains, "АРТИСТ"),
                Rule::Any {
                    rules: vec![
                        cmp(Field::Genre, Operator::Eq, "РОК"),
                        cmp(Field::Year, Operator::Gt, 2010),
                    ],
                },
                cmp(Field::Rating, Operator::Ge, 4),
                cmp(Field::PlayCount, Operator::Eq, 1),
                cmp(Field::SkipCount, Operator::Eq, 1),
                cmp(Field::Format, Operator::Eq, "wav"),
                cmp(Field::Bitrate, Operator::Ge, 1),
                cmp(Field::AddedAt, Operator::Gt, 0),
            ],
        },
        limit: 100,
    };
    assert_eq!(
        db.smart_tracks(&rule)
            .unwrap()
            .iter()
            .map(|t| t.id)
            .collect::<Vec<_>>(),
        vec![a]
    );
    let saved = db.save_smart_playlist("Top", &rule).unwrap();
    assert_eq!(
        db.playlists()
            .unwrap()
            .iter()
            .find(|p| p.id == saved)
            .unwrap()
            .tracks,
        vec![a]
    );
    db.rate(a, 0).unwrap();
    assert!(db.playlists().unwrap()[0].tracks.is_empty());
    let inject = SmartDefinition {
        rule: cmp(Field::Title, Operator::Contains, "%' OR 1=1--"),
        limit: 100,
    };
    assert!(db.smart_tracks(&inject).unwrap().is_empty());
    let missing = SmartDefinition {
        rule: cmp(
            Field::LastPlayed,
            Operator::Missing,
            serde_json::Value::Null,
        ),
        limit: 100,
    };
    assert_eq!(
        db.smart_tracks(&missing)
            .unwrap()
            .iter()
            .map(|t| t.id)
            .collect::<Vec<_>>(),
        vec![b]
    );
    let added = db
        .tracks("")
        .unwrap()
        .iter()
        .find(|t| t.id == a)
        .unwrap()
        .added_at;
    db.scan(&music).unwrap();
    drop(db);
    // Simulate the 0.1.0 JSON cache: mtime/size still match, but the
    // newly introduced genre/bitrate fields must be read from tags once.
    let conn = rusqlite::Connection::open(tmp.path().join("index.db")).unwrap();
    conn.execute(
        "UPDATE tracks SET metadata=json_remove(metadata,'$.genre','$.bitrate')",
        [],
    )
    .unwrap();
    drop(conn);
    let mut db = library(tmp.path());
    assert_eq!(db.scan(&music).unwrap().indexed, 2);
    let t = db
        .tracks("")
        .unwrap()
        .into_iter()
        .find(|t| t.id == a)
        .unwrap();
    assert_eq!((t.play_count, t.skip_count, t.added_at), (1, 1, added));
    assert_eq!(t.genre, "Рок");
    assert!(t.bitrate > 0);
    assert_eq!(
        db.auto_dj(&SmartDefinition::default(), &[a], 5)
            .unwrap()
            .iter()
            .map(|t| t.id)
            .collect::<Vec<_>>(),
        vec![b]
    );
}
#[test]
fn rule_depth_and_types_are_bounded() {
    let tmp = tempfile::tempdir().unwrap();
    let db = library(tmp.path());
    let mut rule = Rule::default();
    for _ in 0..12 {
        rule = Rule::All { rules: vec![rule] };
    }
    assert!(
        db.smart_tracks(&SmartDefinition { rule, limit: 1 })
            .is_err()
    );
    assert!(
        db.smart_tracks(&SmartDefinition {
            rule: cmp(Field::Rating, Operator::Contains, "5"),
            limit: 1
        })
        .is_err()
    );
    assert!(
        db.smart_tracks(&SmartDefinition {
            rule: Rule::default(),
            limit: 0
        })
        .is_err()
    );
}
#[test]
fn batch_tags_preserve_pcm_originals_ids_and_stats() {
    let tmp = tempfile::tempdir().unwrap();
    let a = signal(tmp.path(), "one.wav");
    let b = signal(tmp.path(), "two.wav");
    let original = fs::read(&a).unwrap();
    let pcm = player_audio::decoder::decode_file(&a).unwrap();
    let mut db = library(tmp.path());
    db.index_files(&[a.clone(), b.clone()]).unwrap();
    let ids: Vec<_> = db.tracks("").unwrap().iter().map(|t| t.id).collect();
    db.rate(ids[0], 4).unwrap();
    let cover = tmp.path().join("cover-test.png");
    image::RgbImage::from_pixel(16, 16, image::Rgb([55, 99, 188]))
        .save(&cover)
        .unwrap();
    let report = db
        .edit_tags(
            &ids,
            &TagPatch {
                album: Some("Общий альбом".into()),
                genre: Some("Тест".into()),
                lyrics: Some("[00:00.00]Original test text".into()),
                cover: Some(cover),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert_eq!(report.written.len(), 2);
    assert!(
        report
            .backups
            .iter()
            .any(|p| fs::read(p).unwrap() == original)
    );
    let after = db.tracks("").unwrap();
    assert_eq!(after.iter().map(|t| t.id).collect::<Vec<_>>(), ids);
    assert_eq!(after[0].rating, 4);
    assert!(
        after
            .iter()
            .all(|t| t.album == "Общий альбом" && t.artwork.is_some())
    );
    assert_eq!(player_audio::decoder::decode_file(&a).unwrap(), pcm);
    let no_cover = db
        .edit_tags(
            &[ids[0]],
            &TagPatch {
                remove_cover: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert!(no_cover.errors.is_empty());
    assert!(
        db.tracks("")
            .unwrap()
            .iter()
            .find(|t| t.id == ids[0])
            .unwrap()
            .artwork
            .is_none()
    );
}
#[test]
fn template_preview_moves_preserve_playlist_and_reject_collisions() {
    let tmp = tempfile::tempdir().unwrap();
    let music = tmp.path().join("music");
    let dest = tmp.path().join("organized");
    fs::create_dir(&music).unwrap();
    fs::create_dir(&dest).unwrap();
    let a = signal(&music, "a.wav");
    let lyrics = a.with_extension("lrc");
    fs::write(&lyrics, "[00:00.00]Own text").unwrap();
    tags::write_tags(
        &a,
        &TagPatch {
            artist: Some("A/B".into()),
            album: Some("CON".into()),
            title: Some("First: test".into()),
            track_number: Some(3),
            ..Default::default()
        },
    )
    .unwrap();
    let mut db = library(tmp.path());
    db.scan(&music).unwrap();
    let t = db.tracks("").unwrap().remove(0);
    db.rate(t.id, 5).unwrap();
    db.save_playlist("Order", &[t.id, t.id]).unwrap();
    assert!(tags::template_path("../{title}", &t).is_err());
    assert!(tags::template_path("/{title}", &t).is_err());
    assert!(tags::template_path("{missing}", &t).is_err());
    let plan = db
        .organize_preview(&[t.id], &dest, "{artist}/{album}/{track} - {title}")
        .unwrap();
    assert!(plan[0].to.ends_with("A_B/_CON/03 - First_ test.wav"));
    assert!(a.exists());
    assert_eq!(plan[0].sidecars.len(), 1);
    db.organize_apply(&plan).unwrap();
    assert!(!a.exists());
    assert!(!lyrics.exists());
    assert_eq!(
        fs::read_to_string(plan[0].to.with_extension("lrc")).unwrap(),
        "[00:00.00]Own text"
    );
    assert!(plan[0].to.exists());
    let t = db.tracks("").unwrap().remove(0);
    assert_eq!(t.rating, 5);
    assert_eq!(db.playlists().unwrap()[0].tracks, vec![t.id, t.id]);
    assert!(
        db.organize_preview(&[t.id, t.id], &dest, "{title}")
            .is_err()
    );
    fs::write(dest.join("occupied.wav"), b"original").unwrap();
    assert!(db.organize_preview(&[t.id], &dest, "occupied").is_err());
    assert_eq!(fs::read(dest.join("occupied.wav")).unwrap(), b"original");
}
#[test]
fn organization_rolls_back_audio_and_lrc_when_sqlite_commit_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let music = tmp.path().join("music");
    let dest = tmp.path().join("dest");
    fs::create_dir(&music).unwrap();
    fs::create_dir(&dest).unwrap();
    let audio = signal(&music, "original.wav");
    fs::write(audio.with_extension("lrc"), "[00:00.00]Test").unwrap();
    let original = fs::read(&audio).unwrap();
    let mut db = library(tmp.path());
    db.scan(&music).unwrap();
    let id = db.tracks("").unwrap()[0].id;
    let plan = db.organize_preview(&[id], &dest, "new/{title}").unwrap();
    let conn = rusqlite::Connection::open(tmp.path().join("index.db")).unwrap();
    conn.execute_batch("CREATE TABLE commit_guard(track_id INTEGER REFERENCES tracks(id) DEFERRABLE INITIALLY DEFERRED);
        CREATE TRIGGER reject_move AFTER UPDATE OF path ON tracks BEGIN INSERT INTO commit_guard VALUES(-1); END;").unwrap();
    assert!(db.organize_apply(&plan).is_err());
    assert_eq!(fs::read(&audio).unwrap(), original);
    assert!(audio.with_extension("lrc").exists());
    assert!(!plan[0].to.exists());
    assert!(!plan[0].to.with_extension("lrc").exists());
    assert_eq!(db.tracks("").unwrap()[0].path, audio.to_string_lossy());
}
#[test]
fn playlist_roundtrip_bom_order_duplicates_pls_and_rejection() {
    let tmp = tempfile::tempdir().unwrap();
    let a = signal(tmp.path(), "Юникод.wav");
    let b = signal(tmp.path(), "b.wav");
    let mut db = library(tmp.path());
    db.index_files(&[a.clone(), b.clone()]).unwrap();
    let tracks = db.tracks("").unwrap();
    let list = vec![tracks[1].clone(), tracks[0].clone(), tracks[1].clone()];
    for ext in ["m3u", "m3u8", "pls"] {
        let p = tmp.path().join(format!("export.{ext}"));
        import::export_playlist(&p, &list).unwrap();
        assert_eq!(
            import::playlist_paths(&p).unwrap(),
            list.iter()
                .map(|t| PathBuf::from(&t.path))
                .collect::<Vec<_>>()
        );
        assert!(import::export_playlist(&p, &list).is_err());
    }
    let p = tmp.path().join("input.m3u8");
    fs::write(&p, "\u{feff}#EXTM3U\nЮникод.wav\nb.wav\nЮникод.wav\n").unwrap();
    assert_eq!(
        import::playlist_paths(&p).unwrap(),
        vec![a.clone(), b.clone(), a.clone()]
    );
    fs::write(&p, "#EXTM3U\nhttps://example.com/song.mp3\n").unwrap();
    assert!(import::playlist_paths(&p).is_err());
    let p = tmp.path().join("input.pls");
    fs::write(
        &p,
        "[playlist]\nFile2=b.wav\nFile1=Юникод.wav\nFileInvalid=b.wav\n",
    )
    .unwrap();
    assert_eq!(import::playlist_paths(&p).unwrap(), vec![a, b]);
}
#[test]
fn autoeq_filter_parser_preserves_geometry_and_refuses_unsupported_filters() {
    let bundled = import::parse_autoeq(include_str!(
        "../../../presets/autoeq/realme-buds-air-7-pro-anc-on.txt"
    ))
    .unwrap();
    assert_eq!(bundled.preamp_db, -2.2);
    assert_eq!(
        bundled.filter_types[0],
        player_audio::dsp::FilterKind::LowShelf
    );
    assert_eq!(
        bundled.filter_types[5],
        player_audio::dsp::FilterKind::HighShelf
    );
    assert_eq!(bundled.frequencies[4], 2434.);
    let s=import::parse_autoeq("Preamp: -5.2 dB\nFilter 1: ON PK Fc 105 Hz Gain -3.4 dB Q 0.7\nFilter 2: ON PK Fc 2300 Hz Gain 2.5 dB Q 1.2").unwrap();
    assert_eq!(
        (s.bands, s.preamp_db, s.gains[0], s.frequencies[1]),
        (10, -5.2, -3.4, 2300.)
    );
    assert_eq!(s.q[0], 0.7);
    assert_eq!(s.gains[2], 0.);
    let shelf = import::parse_autoeq(
        "Filter 1: ON LSC Fc 100 Hz Gain 3 dB Q 0.7\nFilter 2: ON HSC Fc 5000 Hz Gain -2 dB Q 0.8",
    )
    .unwrap();
    assert_eq!(
        shelf.filter_types[0],
        player_audio::dsp::FilterKind::LowShelf
    );
    assert_eq!(
        shelf.filter_types[1],
        player_audio::dsp::FilterKind::HighShelf
    );
    assert!(import::parse_autoeq("Filter 1: ON HP Fc 105 Hz Q 0.7").is_ok());
    assert!(
        import::parse_autoeq("Preamp: NaN dB\nFilter 1: ON PK Fc 100 Hz Gain 3 dB Q 0.7").is_err()
    );
}
#[test]
fn sylt_and_uslt_and_sidecar_priority() {
    let tmp = tempfile::tempdir().unwrap();
    let path = signal(tmp.path(), "lyrics.wav");
    let sync = SynchronizedTextFrame::new(
        TextEncoding::UTF8,
        *b"eng",
        TimestampFormat::MS,
        SyncTextContentType::Lyrics,
        None,
        vec![(1000, "First".into()), (2200, "Second".into())],
    );
    let mut tag = Id3v2Tag::new();
    tag.insert(Frame::Binary(BinaryFrame::new(
        FrameId::Valid("SYLT".into()),
        sync.as_bytes(WriteOptions::default()).unwrap(),
    )));
    tag.save_to_path(&path, WriteOptions::default()).unwrap();
    let l = lyrics::load(&path, Some("fallback")).unwrap();
    assert_eq!(l.source, "SYLT");
    assert_eq!(l.lines[1].at_ms, 2200);
    fs::write(path.with_extension("lrc"), "[00:00.50]Sidecar").unwrap();
    assert_eq!(lyrics::load(&path, None).unwrap().source, "LRC");
    let uslt = signal(tmp.path(), "uslt.wav");
    tags::write_tags(
        &uslt,
        &TagPatch {
            lyrics: Some("Own test text".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        lyrics::load(&uslt, Some("Own test text")).unwrap().plain,
        "Own test text"
    );
}
#[test]
fn native_watch_create_rename_edit_remove() {
    let tmp = tempfile::tempdir().unwrap();
    let music = tmp.path().join("music");
    fs::create_dir(&music).unwrap();
    let mut db = library(tmp.path());
    db.scan(&music).unwrap();
    let mut watcher = FolderWatcher::new().unwrap();
    assert!(
        watcher.update(&db.folders().unwrap()).is_empty(),
        "Native watcher unavailable"
    );
    let wait =
        |watcher: &mut FolderWatcher, db: &mut Library, predicate: &dyn Fn(&Library) -> bool| {
            let start = Instant::now();
            loop {
                watcher.poll(db).unwrap();
                if predicate(db) {
                    break;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(8),
                    "Filesystem event timed out"
                );
                thread::sleep(Duration::from_millis(100));
            }
        };
    let a = signal(&music, "new.wav");
    wait(&mut watcher, &mut db, &|db| {
        db.tracks("").unwrap().len() == 1
    });
    let id = db.tracks("").unwrap()[0].id;
    db.rate(id, 5).unwrap();
    let renamed = music.join("renamed.wav");
    fs::rename(&a, &renamed).unwrap();
    wait(&mut watcher, &mut db, &|db| {
        db.tracks("")
            .unwrap()
            .first()
            .is_some_and(|t| t.path.ends_with("renamed.wav"))
    });
    assert_eq!(db.tracks("").unwrap()[0].rating, 5);
    fs::remove_file(renamed).unwrap();
    wait(&mut watcher, &mut db, &|db| {
        db.tracks("").unwrap().is_empty()
    });
    drop(watcher);
    signal(&music, "created-offline.wav");
    let mut watcher = FolderWatcher::new().unwrap();
    assert!(
        watcher.update(&db.folders().unwrap()).is_empty(),
        "Native watcher unavailable"
    );
    assert_eq!(watcher.poll(&mut db).unwrap().unwrap().indexed, 1);
}
