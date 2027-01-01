use lofty::{
    TextEncoding,
    config::WriteOptions,
    file::AudioFile,
    id3::v2::{
        BinaryFrame, Frame, FrameId, Id3v2Tag, SyncTextContentType, SynchronizedTextFrame,
        TimestampFormat,
    },
    ogg::tag::VorbisComments,
    prelude::TagExt,
    tag::{ItemKey, Tag, TagType},
};
use player_library::lyrics;
use std::{fs, path::PathBuf};
const LRC: &str = "[00:00.25]Original test line\n[00:01.50]Second test line";
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../player-audio/tests/fixtures")
        .join(name)
}
#[test]
fn sylt_milliseconds_and_mpeg_frames_are_read_from_real_tags() {
    let root = tempfile::tempdir().unwrap();
    for format in [TimestampFormat::MS, TimestampFormat::MPEG] {
        let path = root.path().join(format!("{format:?}.mp3"));
        fs::copy(fixture("tone.mp3"), &path).unwrap();
        let frame = SynchronizedTextFrame::new(
            TextEncoding::UTF8,
            *b"eng",
            format,
            SyncTextContentType::Lyrics,
            None,
            vec![
                (1, "First test line".into()),
                (3, "Second test line".into()),
            ],
        );
        let mut tag = Id3v2Tag::default();
        tag.insert(Frame::Binary(BinaryFrame::new(
            FrameId::new("SYLT").unwrap(),
            frame.as_bytes(WriteOptions::default()).unwrap(),
        )));
        tag.save_to_path(&path, WriteOptions::default()).unwrap();
        let loaded = lyrics::load(&path, None).unwrap();
        assert!(loaded.synchronized, "{format:?}: {loaded:?}");
        let rate = lofty::read_from_path(&path)
            .unwrap()
            .properties()
            .sample_rate()
            .unwrap();
        let expected = if format == TimestampFormat::MS {
            3
        } else {
            (3. * 1152. * 1000. / f64::from(rate)).round() as i64
        };
        assert_eq!(loaded.lines[1].at_ms, expected);
        assert_eq!(loaded.source, "SYLT");
    }
}
#[test]
fn embedded_uslt_vorbis_lyrics_syncedlyrics_and_mp4_without_index_cache() {
    let root = tempfile::tempdir().unwrap();
    for (input, kind, key) in [
        ("tone.wav", TagType::Id3v2, ItemKey::UnsyncLyrics),
        ("tone.flac", TagType::VorbisComments, ItemKey::Lyrics),
        ("tone.ogg", TagType::VorbisComments, ItemKey::Lyrics),
        ("tone.m4a", TagType::Mp4Ilst, ItemKey::Lyrics),
    ] {
        let path = root.path().join(input);
        fs::copy(fixture(input), &path).unwrap();
        let mut tag = Tag::new(kind);
        tag.insert_text(key, LRC.into());
        tag.save_to_path(&path, WriteOptions::default()).unwrap();
        let loaded = lyrics::load(&path, None).unwrap();
        assert!(loaded.synchronized, "{input}: {loaded:?}");
        assert_eq!(loaded.lines[1].at_ms, 1500);
        assert_eq!(loaded.lines[0].text, "Original test line");
    }
    let flac = root.path().join("synced.flac");
    fs::copy(fixture("tone.flac"), &flac).unwrap();
    let mut tag = VorbisComments::default();
    tag.insert("SYNCEDLYRICS".into(), LRC.into());
    tag.save_to_path(&flac, WriteOptions::default()).unwrap();
    let result = lyrics::load(&flac, None).unwrap();
    assert!(result.synchronized, "{result:?}");
    assert!(result.source.contains("SYNCEDLYRICS"));
    fs::write(flac.with_extension("LRC"), "[00:00.10]Sidecar wins").unwrap();
    let result = lyrics::load(&flac, None).unwrap();
    assert_eq!(result.lines[0].text, "Sidecar wins");
    assert_eq!(result.source, "LRC");
}
