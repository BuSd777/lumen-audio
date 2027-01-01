use player_audio::{decoder::decode_file, dsp::FilterKind};
use player_library::{
    Library,
    convert::{self, Format, Options, Status},
    import, loudness,
    tags::{self, TagPatch},
};
use std::{
    fs,
    path::Path,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

fn tone(path: &Path, seconds: f32, amplitude: f32) {
    let mut w = hound::WavWriter::create(
        path,
        hound::WavSpec {
            channels: 2,
            sample_rate: 48000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    for i in 0..(48000. * seconds) as usize {
        let v =
            ((std::f32::consts::TAU * 1000. * i as f32 / 48000.).sin() * amplitude * 32767.) as i16;
        w.write_sample(v).unwrap();
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
}
fn library(root: &Path) -> Library {
    Library::open(&root.join("index.db"), &root.join("cache")).unwrap()
}
fn tracks(root: &Path) -> (Library, Vec<player_library::Track>) {
    let source = root.join("source");
    fs::create_dir_all(&source).unwrap();
    tone(&source.join("tone.wav"), 1.2, 0.1);
    let mut db = library(root);
    db.scan(&source).unwrap();
    let tracks = db.tracks("").unwrap();
    (db, tracks)
}
fn wait(queue: &convert::Queue) -> Vec<convert::Job> {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let jobs = queue.jobs();
        if jobs.iter().all(|j| {
            matches!(
                j.status,
                Status::Completed | Status::Failed | Status::Cancelled
            )
        }) {
            return jobs;
        }
        assert!(Instant::now() < deadline, "conversion timeout: {jobs:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
#[test]
fn cue_virtual_metadata_scan_removal_and_queue_regions() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    fs::create_dir(&source).unwrap();
    tone(&source.join("image.wav"), 2., 0.1);
    let sheet = source.join("album.cue");
    fs::write(&sheet,"PERFORMER \"Тест\"\nTITLE \"Образ\"\nREM GENRE Electronic\nREM DATE 2026\nREM DISCID abc\nFILE image.wav WAVE\nTRACK 01 AUDIO\nTITLE First\nINDEX 01 00:00:00\nTRACK 02 AUDIO\nTITLE Second\nINDEX 00 00:00:70\nINDEX 01 00:01:00\n").unwrap();
    let mut db = library(root.path());
    let report = db.scan(&source).unwrap();
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let tracks = db.tracks("").unwrap();
    assert_eq!(tracks.len(), 2);
    assert!(tracks.iter().all(|t| t.album == "Образ"
        && t.artist == "Тест"
        && t.genre == "Electronic"
        && t.year == Some(2026)));
    let first = tracks.iter().find(|t| t.track_number == 1).unwrap();
    let second = tracks.iter().find(|t| t.track_number == 2).unwrap();
    assert_eq!(
        first.queued().path,
        source.join("image.wav").canonicalize().unwrap()
    );
    assert_eq!(first.queued().region.unwrap().end_cd, Some(75));
    assert_eq!(second.queued().region.unwrap().start_cd, 75);
    let report = db
        .edit_tags(
            &[first.id],
            &TagPatch {
                title: Some("do not write image".into()),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(report.written.is_empty() && !report.errors.is_empty());
    let destination = root.path().join("cue-export");
    fs::create_dir(&destination).unwrap();
    let plan = convert::preview(&tracks, &destination, Options::default()).unwrap();
    let queue = convert::Queue::new();
    queue.enqueue(plan).unwrap();
    let jobs = wait(&queue);
    assert_eq!(jobs[0].status, Status::Completed, "{:?}", jobs[0]);
    for output in &jobs[0].outputs {
        use lofty::{file::TaggedFileExt, prelude::Accessor, tag::ItemKey};
        let file = lofty::read_from_path(output).unwrap();
        let tag = file.primary_tag().or_else(|| file.first_tag()).unwrap();
        assert_eq!(tag.album().as_deref(), Some("Образ"));
        assert_eq!(tag.genre().as_deref(), Some("Electronic"));
        assert_eq!(tag.get_string(ItemKey::RecordingDate), Some("2026"));
        assert_eq!(decode_file(output).unwrap().1.len(), 48000);
    }
    fs::remove_file(sheet).unwrap();
    db.scan(&source).unwrap();
    let tracks = db.tracks("").unwrap();
    assert_eq!(tracks.len(), 1);
    assert!(tracks[0].cue.is_none());
}
#[test]
fn replaygain_preview_write_refusal_stale_plan_and_lossless_undo() {
    let root = tempfile::tempdir().unwrap();
    let (mut db, tracks) = tracks(root.path());
    let path = Path::new(&tracks[0].path);
    let original = fs::read(path).unwrap();
    let pcm = decode_file(path).unwrap().1;
    let preview = loudness::scan(&tracks, &AtomicBool::new(false), |_, _| {}).unwrap();
    assert!(preview[0].analysis.gain.track_db.is_some());
    assert_eq!(
        preview[0].analysis.gain.track_db,
        preview[0].analysis.gain.album_db
    );
    let report = loudness::apply(&preview, false);
    assert_eq!(report.written.len(), 1, "{:?}", report.errors);
    assert_eq!(decode_file(path).unwrap().1, pcm);
    db.index_files(&[path.to_owned()]).unwrap();
    assert!(db.tracks("").unwrap()[0].replay_gain.track_db.is_some());
    assert!(!loudness::apply(&preview, true).errors.is_empty());
    let preview =
        loudness::scan(&db.tracks("").unwrap(), &AtomicBool::new(false), |_, _| {}).unwrap();
    assert!(!loudness::apply(&preview, false).errors.is_empty());
    let undone = loudness::undo(&report.written);
    assert_eq!(undone.written.len(), 1, "{:?}", undone.errors);
    assert_eq!(fs::read(path).unwrap(), original);
    assert!(!loudness::undo(&report.written).errors.is_empty());
}
#[test]
fn autoeq_all_five_shapes_roundtrip_and_invalid_input() {
    let s=import::parse_autoeq("Preamp: -4.5 dB\nFilter 1: ON PK Fc 1000 Hz Gain -2 dB Q 1.2\nFilter 2: ON LSQ Fc 100 Hz Gain 3 dB Q 0.7\nFilter 3: ON HSQ Fc 9000 Hz Gain -1 dB Q 0.8\nFilter 4: ON LPQ Fc 18000 Hz Q 0.707\nFilter 5: ON HPQ Fc 20 Hz Q 0.707\nFilter 6: OFF PK Fc 400 Hz Gain 9 dB Q 1\n").unwrap();
    assert_eq!(
        &s.filter_types[..5],
        &[
            FilterKind::Peak,
            FilterKind::LowShelf,
            FilterKind::HighShelf,
            FilterKind::LowPass,
            FilterKind::HighPass
        ]
    );
    let round = import::parse_autoeq(&import::export_autoeq(&s).unwrap()).unwrap();
    assert_eq!(s.gains, round.gains);
    assert_eq!(s.filter_types, round.filter_types);
    assert_eq!(s.q, round.q);
    assert_eq!(s.frequencies, round.frequencies);
    for text in [
        "Filter 1: ON HP Fc 105 Hz Gain 3 dB Q 0.7",
        "Filter 1: ON NOTCH Fc 1000 Hz Gain 2 dB Q 1",
        "Filter 1: ON PK Fc NaN Hz Gain 2 dB Q 1",
        "Filter 1: ON PK Fc 1000 Hz Gain 2 dB Q 0",
    ] {
        assert!(import::parse_autoeq(text).is_err(), "{text}");
    }
    let text = (0..20)
        .map(|i| {
            format!(
                "Filter {}: ON PK Fc {} Hz Gain -1 dB Q 1\n",
                i + 1,
                100 + i * 100
            )
        })
        .collect::<String>();
    let settings = import::parse_autoeq(&text).unwrap();
    assert_eq!(settings.parametric.len(), 5);
    let round = import::parse_autoeq(&import::export_autoeq(&settings).unwrap()).unwrap();
    assert_eq!(round.parametric.len(), 5);
    assert_eq!(round.parametric[4].frequency, 2000.);
}
#[test]
fn replaygain_overwrite_clears_stale_silent_gain() {
    let root = tempfile::tempdir().unwrap();
    let (_db, tracks) = tracks(root.path());
    let path = Path::new(&tracks[0].path);
    tags::write_replaygain(
        path,
        player_audio::dsp::ReplayGain {
            track_db: Some(7.),
            album_db: Some(5.),
            track_peak: Some(0.1),
            album_peak: Some(0.1),
        },
        false,
    )
    .unwrap();
    tags::write_replaygain(
        path,
        player_audio::dsp::ReplayGain {
            track_peak: Some(0.),
            album_peak: Some(0.),
            ..Default::default()
        },
        true,
    )
    .unwrap();
    use lofty::{file::TaggedFileExt, tag::ItemKey};
    let file = lofty::read_from_path(path).unwrap();
    let tag = file.primary_tag().or_else(|| file.first_tag()).unwrap();
    assert!(tag.get_string(ItemKey::ReplayGainTrackGain).is_none());
    assert!(tag.get_string(ItemKey::ReplayGainAlbumGain).is_none());
    assert_eq!(
        tag.get_string(ItemKey::ReplayGainTrackPeak),
        Some("0.00000000")
    );
}
#[test]
fn native_converter_four_formats_tags_artwork_queue_and_no_clobber() {
    let root = tempfile::tempdir().unwrap();
    let (mut db, mut tracks) = tracks(root.path());
    let cover = root.path().join("cover.png");
    image::RgbImage::from_pixel(8, 8, image::Rgb([14, 80, 170]))
        .save(&cover)
        .unwrap();
    db.edit_tags(
        &[tracks[0].id],
        &TagPatch {
            title: Some("Signal".into()),
            album: Some("Test album".into()),
            artist: Some("Fixture".into()),
            cover: Some(cover),
            ..Default::default()
        },
    )
    .unwrap();
    tracks = db.tracks("").unwrap();
    let original = fs::read(&tracks[0].path).unwrap();
    let queue = convert::Queue::new();
    for format in [Format::Wav, Format::Flac, Format::Opus, Format::Vorbis] {
        let out = root.path().join(format!("out-{format:?}"));
        fs::create_dir(&out).unwrap();
        let plan = convert::preview(
            &tracks,
            &out,
            Options {
                format,
                template: "{title}".into(),
                ..Default::default()
            },
        )
        .unwrap();
        queue.enqueue(plan).unwrap();
    }
    let jobs = wait(&queue);
    assert_eq!(jobs.len(), 4);
    for job in jobs {
        assert_eq!(job.status, Status::Completed, "{job:?}");
        let (rate, pcm) =
            decode_file(&job.outputs[0]).unwrap_or_else(|e| panic!("{:?}: {e:#}", job.outputs[0]));
        assert_eq!(rate, 48000);
        assert!(
            (pcm.len() as i64 - 57600).abs() <= 2,
            "{:?}: {} frames",
            job.outputs[0],
            pcm.len()
        );
        assert!(pcm.iter().all(|f| f.iter().all(|v| v.is_finite())));
        use lofty::{file::TaggedFileExt, prelude::Accessor};
        let file = lofty::read_from_path(&job.outputs[0]).unwrap();
        let tag = file.primary_tag().or_else(|| file.first_tag()).unwrap();
        assert_eq!(tag.title().as_deref(), Some("Signal"));
        assert_eq!(tag.pictures().len(), 1);
    }
    assert_eq!(fs::read(&tracks[0].path).unwrap(), original);
    let out = root.path().join("out-Wav");
    assert!(
        convert::preview(
            &tracks,
            &out,
            Options {
                format: Format::Wav,
                template: "{title}".into(),
                ..Default::default()
            }
        )
        .is_err()
    );
}
#[test]
fn converter_applies_gain_and_dsp_independently_of_device_volume() {
    let root = tempfile::tempdir().unwrap();
    let (_db, mut tracks) = tracks(root.path());
    tracks[0].replay_gain.track_db = Some(6.0206);
    let out = root.path().join("processed");
    fs::create_dir(&out).unwrap();
    let source = decode_file(Path::new(&tracks[0].path)).unwrap().1;
    let energy = |pcm: &[[f32; 2]]| {
        (pcm.iter()
            .skip(4800)
            .map(|v| f64::from(v[0]).powi(2))
            .sum::<f64>()
            / (pcm.len() - 4800) as f64)
            .sqrt()
    };
    let plan = convert::preview(
        &tracks,
        &out,
        Options {
            format: Format::Wav,
            apply_dsp: true,
            replay_gain: player_audio::dsp::ReplayGainMode::Track,
            settings: player_audio::dsp::DspSettings {
                enabled: false,
                volume: 0.01,
                peak_protection: false,
                parametric: vec![player_audio::dsp::ParametricBand {
                    frequency: 1000.,
                    gain: -3.0103,
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .unwrap();
    let queue = convert::Queue::new();
    queue.enqueue(plan).unwrap();
    let jobs = wait(&queue);
    assert_eq!(jobs[0].status, Status::Completed, "{:?}", jobs[0]);
    let (_, pcm) = decode_file(&jobs[0].outputs[0]).unwrap();
    assert_eq!(pcm.len(), source.len());
    assert!((energy(&pcm) / energy(&source) - 2_f64.sqrt()).abs() < 0.005);
}
#[test]
fn optional_local_mp3_aac_encoding_uses_explicit_executable() {
    use std::process::{Command, Stdio};
    let executable = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| {
            dir.join(if cfg!(windows) {
                "ffmpeg.exe"
            } else {
                "ffmpeg"
            })
        })
        .find(|p| p.is_file());
    let Some(executable) = executable else {
        eprintln!("Local ffmpeg unavailable; optional codec oracle skipped");
        return;
    };
    assert!(
        Command::new(&executable)
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success()
    );
    let root = tempfile::tempdir().unwrap();
    let (_db, tracks) = tracks(root.path());
    let queue = convert::Queue::new();
    for format in [Format::Mp3, Format::Aac] {
        let out = root.path().join(format!("{format:?}"));
        fs::create_dir(&out).unwrap();
        let plan = convert::preview(
            &tracks,
            &out,
            Options {
                format,
                ffmpeg: Some(executable.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        queue.enqueue(plan).unwrap();
    }
    for job in wait(&queue) {
        assert_eq!(job.status, Status::Completed, "{job:?}");
        let (rate, pcm) = decode_file(&job.outputs[0]).unwrap();
        assert_eq!(rate, 48000);
        assert_eq!(pcm.len(), 57600, "{:?}", job.outputs[0]);
        assert!(
            pcm.iter()
                .all(|v| v.iter().all(|sample| sample.is_finite()))
        );
    }
    let folder = root.path().join("rare");
    fs::create_dir(&folder).unwrap();
    let wma = folder.join("rare.wma");
    assert!(
        Command::new(&executable)
            .args(["-v", "error", "-nostdin", "-n", "-i"])
            .arg(&tracks[0].path)
            .args(["-c:a", "wmav2"])
            .arg(&wma)
            .status()
            .unwrap()
            .success()
    );
    player_audio::decoder::set_external_decoder(Some(executable)).unwrap();
    let mut db = library(root.path());
    let scan = db.scan(&folder).unwrap();
    assert!(scan.errors.is_empty(), "{:?}", scan.errors);
    assert!(
        db.tracks("")
            .unwrap()
            .iter()
            .any(|t| t.path == wma.canonicalize().unwrap().to_string_lossy() && t.duration > 1.)
    );
    player_audio::decoder::set_external_decoder(None).unwrap();
}
#[test]
fn converter_rejects_stale_sources_collisions_traversal_and_cancel() {
    let root = tempfile::tempdir().unwrap();
    let (_db, tracks) = tracks(root.path());
    let out = root.path().join("output");
    fs::create_dir(&out).unwrap();
    for template in ["../{title}", "/absolute/{title}", "{missing}"] {
        assert!(
            convert::preview(
                &tracks,
                &out,
                Options {
                    template: template.into(),
                    ..Default::default()
                }
            )
            .is_err()
        );
    }
    assert!(
        convert::preview(
            &[tracks[0].clone(), tracks[0].clone()],
            &out,
            Options::default()
        )
        .is_err()
    );
    let plan = convert::preview(&tracks, &out, Options::default()).unwrap();
    tags::write_tags(
        Path::new(&tracks[0].path),
        &TagPatch {
            title: Some("changed".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let queue = convert::Queue::new();
    queue.enqueue(plan).unwrap();
    assert_eq!(wait(&queue)[0].status, Status::Failed);
    let mut db = library(root.path());
    db.index_files(&[Path::new(&tracks[0].path).to_owned()])
        .unwrap();
    let current = db.tracks("").unwrap();
    let plan = convert::preview(
        &current,
        &out,
        Options {
            format: Format::Vorbis,
            ..Default::default()
        },
    )
    .unwrap();
    let id = queue.enqueue(plan).unwrap();
    queue.cancel(id).unwrap();
    let jobs = wait(&queue);
    assert_eq!(jobs[1].status, Status::Cancelled);
    assert!(jobs[1].outputs.is_empty());
}
