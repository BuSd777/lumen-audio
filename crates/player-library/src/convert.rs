//! Serial background conversion with preview, no-clobber publication and cancel.
use crate::{
    Track,
    loudness::{Stamp, stamp},
};
use anyhow::{Context, Result, ensure};
use lofty::{
    config::WriteOptions,
    file::TaggedFileExt,
    prelude::{Accessor, TagExt},
    tag::{ItemKey, Tag},
};
use player_audio::{
    decoder::SegmentDecoder,
    dsp::{Dsp, DspSettings, ReplayGainMode, SharedDsp},
    resample::GaplessResampler,
    transform::{SilenceTrimmer, Tempo},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Wav,
    Flac,
    Opus,
    Vorbis,
    Mp3,
    Aac,
}
impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Opus => "opus",
            Self::Vorbis => "ogg",
            Self::Mp3 => "mp3",
            Self::Aac => "m4a",
        }
    }
    pub fn native(self) -> bool {
        matches!(self, Self::Wav | Self::Flac | Self::Opus | Self::Vorbis)
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub format: Format,
    pub bits: u8,
    pub bitrate_kbps: u32,
    pub template: String,
    pub apply_dsp: bool,
    pub replay_gain: ReplayGainMode,
    pub settings: DspSettings,
    /// Explicitly supplied local executable; never downloaded or silently used.
    pub ffmpeg: Option<PathBuf>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            format: Format::Flac,
            bits: 24,
            bitrate_kbps: 192,
            template: "{album_artist}/{album}/{track} - {title}".into(),
            apply_dsp: false,
            replay_gain: ReplayGainMode::Off,
            settings: DspSettings::default(),
            ffmpeg: None,
        }
    }
}
impl Options {
    fn validate(&self) -> Result<()> {
        ensure!(matches!(self.bits, 16 | 24), "Choose 16 or 24 bit output");
        ensure!(
            (32..=512).contains(&self.bitrate_kbps),
            "Bitrate must be 32–512 kbps"
        );
        self.settings.validate()?;
        ensure!(
            self.format.native()
                || self
                    .ffmpeg
                    .as_ref()
                    .is_some_and(|p| p.is_absolute() && p.is_file()),
            "This codec requires an explicitly selected local ffmpeg executable"
        );
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub track: Track,
    pub destination: PathBuf,
    pub source_stamp: Stamp,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub root: PathBuf,
    pub options: Options,
    pub items: Vec<Item>,
}
pub fn preview(tracks: &[Track], root: &Path, options: Options) -> Result<Plan> {
    options.validate()?;
    ensure!(!tracks.is_empty(), "Select tracks for conversion");
    let root = root.canonicalize()?;
    ensure!(root.is_dir(), "Choose an output folder");
    let mut paths = HashSet::new();
    let mut items = vec![];
    for track in tracks {
        let relative = crate::tags::template_path(&options.template, track)?
            .with_extension(options.format.extension());
        let destination = root.join(relative);
        ensure!(
            paths.insert(destination.clone()) && !destination.exists(),
            "Output collision: {}",
            destination.display()
        );
        ensure!(
            destination != track.queued().path,
            "Conversion cannot replace its source"
        );
        let mut ancestor = destination.parent();
        while let Some(p) = ancestor {
            if p.exists() {
                ensure!(
                    p.canonicalize()?.starts_with(&root),
                    "Output symlink leaves the selected folder"
                );
                break;
            }
            ancestor = p.parent();
        }
        items.push(Item {
            track: track.clone(),
            destination,
            source_stamp: stamp(&track.queued().path)?,
        });
    }
    Ok(Plan {
        root,
        options,
        items,
    })
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}
#[derive(Debug, Clone, Serialize)]
pub struct Job {
    pub id: u64,
    pub status: Status,
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub outputs: Vec<PathBuf>,
    pub errors: Vec<String>,
}
pub struct Queue {
    jobs: Arc<Mutex<Vec<Job>>>,
    controls: Arc<Mutex<BTreeMap<u64, Arc<AtomicBool>>>>,
    tx: mpsc::Sender<(u64, Plan)>,
    next: AtomicU64,
}
impl Default for Queue {
    fn default() -> Self {
        Self::new()
    }
}
impl Queue {
    pub fn new() -> Self {
        let jobs = Arc::new(Mutex::new(Vec::<Job>::new()));
        let controls = Arc::new(Mutex::new(BTreeMap::<u64, Arc<AtomicBool>>::new()));
        let (tx, rx) = mpsc::channel::<(u64, Plan)>();
        let state = jobs.clone();
        let flags = controls.clone();
        thread::Builder::new()
            .name("lumen-converter".into())
            .spawn(move || {
                while let Ok((id, plan)) = rx.recv() {
                    let cancel = flags.lock().unwrap().get(&id).cloned().unwrap();
                    let update = |f: &mut dyn FnMut(&mut Job)| {
                        if let Some(job) = state.lock().unwrap().iter_mut().find(|j| j.id == id) {
                            f(job);
                        }
                    };
                    if cancel.load(Ordering::Acquire) {
                        update(&mut |j| j.status = Status::Cancelled);
                        continue;
                    }
                    update(&mut |j| j.status = Status::Running);
                    for (n, item) in plan.items.iter().enumerate() {
                        if cancel.load(Ordering::Acquire) {
                            break;
                        }
                        update(&mut |j| j.current = item.track.title.clone());
                        match convert_one(item, &plan.options, &plan.root, id, n, &cancel) {
                            Ok(()) => update(&mut |j| j.outputs.push(item.destination.clone())),
                            Err(e) => update(&mut |j| {
                                j.errors.push(format!("{}: {e:#}", item.track.title))
                            }),
                        }
                        update(&mut |j| j.done = n + 1);
                    }
                    update(&mut |j| {
                        j.status = if cancel.load(Ordering::Acquire) {
                            Status::Cancelled
                        } else if j.errors.is_empty() {
                            Status::Completed
                        } else {
                            Status::Failed
                        }
                    });
                }
            })
            .expect("converter worker");
        Self {
            jobs,
            controls,
            tx,
            next: AtomicU64::new(1),
        }
    }
    pub fn enqueue(&self, plan: Plan) -> Result<u64> {
        plan.options.validate()?;
        ensure!(!plan.items.is_empty(), "Empty converter queue");
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.controls
            .lock()
            .unwrap()
            .insert(id, Arc::new(AtomicBool::new(false)));
        self.jobs.lock().unwrap().push(Job {
            id,
            status: Status::Queued,
            done: 0,
            total: plan.items.len(),
            current: String::new(),
            outputs: vec![],
            errors: vec![],
        });
        self.tx.send((id, plan))?;
        Ok(id)
    }
    pub fn jobs(&self) -> Vec<Job> {
        self.jobs.lock().unwrap().clone()
    }
    pub fn cancel(&self, id: u64) -> Result<()> {
        self.controls
            .lock()
            .unwrap()
            .get(&id)
            .context("Unknown conversion job")?
            .store(true, Ordering::Release);
        Ok(())
    }
}
fn render(track: &Track, options: &Options, cancel: &AtomicBool) -> Result<(u32, Vec<[f32; 2]>)> {
    let source = track.queued();
    let mut decoder = SegmentDecoder::open(&source.path, source.region)?;
    let rate = decoder.sample_rate;
    let mut s = if options.apply_dsp {
        options.settings.clone()
    } else {
        DspSettings {
            enabled: false,
            volume: 1.,
            peak_protection: options.replay_gain != ReplayGainMode::Off,
            ..Default::default()
        }
    };
    // Converter gain is independent of the live output volume.
    s.volume = 1.;
    s.replay_gain = options.replay_gain;
    let shared = SharedDsp::default();
    shared.set(&s)?;
    let mut dsp = Dsp::new(rate);
    for _ in 0..rate / 2 {
        dsp.process([0.; 2], source.replay_gain, &shared);
    }
    let pitch = 2_f64.powf(s.pitch_semitones as f64 / 12.);
    let mut tempo = Tempo::new(s.tempo as f64 / pitch);
    let mut src =
        GaplessResampler::new((rate as f64 * s.speed as f64 * pitch).round() as u32, rate)?;
    let mut trim = s
        .silence_trim
        .then(|| SilenceTrimmer::new(s.silence_threshold_db));
    let mut pcm = vec![];
    while let Some(block) = decoder.next_stereo()? {
        ensure!(!cancel.load(Ordering::Acquire), "Conversion cancelled");
        let block = trim.as_mut().map_or(block.clone(), |t| t.push(&block));
        pcm.extend(src.push(&tempo.push(&block))?);
    }
    pcm.extend(src.push(&tempo.finish())?);
    pcm.extend(src.finish()?);
    if options.apply_dsp || options.replay_gain != ReplayGainMode::Off {
        for v in &mut pcm {
            *v = dsp.process(*v, source.replay_gain, &shared);
        }
    }
    ensure!(!pcm.is_empty(), "No non-silent audio to encode");
    Ok((rate, pcm))
}
fn copy_tags(track: &Track, destination: &Path, processed: bool) -> Result<()> {
    let source = lofty::read_from_path(track.queued().path).ok();
    let target = lofty::read_from_path(destination)?;
    let mut tag = Tag::new(target.primary_tag_type());
    if let Some(original) = source
        .as_ref()
        .and_then(|s| s.primary_tag().or_else(|| s.first_tag()))
    {
        for item in original.items() {
            tag.insert(item.clone());
        }
        for pic in original.pictures() {
            tag.push_picture(pic.clone());
        }
    }
    tag.set_title(track.title.clone());
    tag.set_artist(track.artist.clone());
    tag.set_album(track.album.clone());
    tag.set_track(track.track_number);
    tag.set_disk(track.disc);
    tag.set_genre(track.genre.clone());
    if (track.cue.is_some()
        || (tag.get_string(ItemKey::RecordingDate).is_none()
            && tag.get_string(ItemKey::Year).is_none()))
        && let Some(year) = track.year
    {
        tag.insert_text(ItemKey::RecordingDate, year.to_string());
    }
    tag.insert_text(ItemKey::AlbumArtist, track.album_artist.clone());
    if processed {
        for key in [
            ItemKey::ReplayGainTrackGain,
            ItemKey::ReplayGainTrackPeak,
            ItemKey::ReplayGainAlbumGain,
            ItemKey::ReplayGainAlbumPeak,
        ] {
            tag.remove_key(key);
        }
    }
    tag.save_to_path(destination, WriteOptions::default())?;
    lofty::read_from_path(destination)?;
    Ok(())
}
fn convert_one(
    item: &Item,
    options: &Options,
    root: &Path,
    id: u64,
    n: usize,
    cancel: &AtomicBool,
) -> Result<()> {
    ensure!(
        stamp(&item.track.queued().path)? == item.source_stamp,
        "Source changed after preview"
    );
    let parent = item
        .destination
        .parent()
        .context("Output directory missing")?;
    fs::create_dir_all(parent)?;
    ensure!(
        parent.canonicalize()?.starts_with(root),
        "Output directory escaped the selected folder"
    );
    let stage = parent.join(format!(
        ".lumen-convert-{}-{id}-{n}.{}",
        std::process::id(),
        options.format.extension()
    ));
    let intermediate = stage.with_extension("input.wav");
    let result = (|| -> Result<()> {
        let (rate, pcm) = render(&item.track, options, cancel)?;
        ensure!(!cancel.load(Ordering::Acquire), "Conversion cancelled");
        match options.format {
            Format::Wav => player_audio::encode::wav(&stage, rate, options.bits, &pcm)?,
            Format::Flac => player_audio::encode::flac(&stage, rate, options.bits, &pcm)?,
            Format::Opus => player_audio::encode::opus(&stage, rate, options.bitrate_kbps, &pcm)?,
            Format::Vorbis => {
                player_audio::encode::vorbis(&stage, rate, options.bitrate_kbps, &pcm)?
            }
            format => {
                player_audio::encode::wav(&intermediate, rate, options.bits, &pcm)?;
                let codec = match format {
                    Format::Opus => "libopus",
                    Format::Vorbis => "libvorbis",
                    Format::Mp3 => "libmp3lame",
                    Format::Aac => "aac",
                    _ => unreachable!(),
                };
                let mut child = Command::new(options.ffmpeg.as_ref().context("Select ffmpeg")?)
                    .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-n", "-i"])
                    .arg(&intermediate)
                    .args([
                        "-map",
                        "0:a:0",
                        "-c:a",
                        codec,
                        "-b:a",
                        &format!("{}k", options.bitrate_kbps),
                    ])
                    .arg(&stage)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()?;
                loop {
                    if cancel.load(Ordering::Acquire) {
                        let _ = child.kill();
                        let _ = child.wait();
                        anyhow::bail!("Conversion cancelled");
                    }
                    if let Some(status) = child.try_wait()? {
                        ensure!(
                            status.success(),
                            "Local ffmpeg failed for codec {codec}: {status}"
                        );
                        break;
                    }
                    thread::sleep(Duration::from_millis(25));
                }
            }
        }
        ensure!(!cancel.load(Ordering::Acquire), "Conversion cancelled");
        copy_tags(
            &item.track,
            &stage,
            options.apply_dsp || options.replay_gain != ReplayGainMode::Off,
        )?;
        fs::OpenOptions::new()
            .write(true)
            .open(&stage)?
            .sync_all()?;
        // A hard link atomically refuses an existing destination on both platforms.
        fs::hard_link(&stage, &item.destination)
            .context("Publish output without replacing an existing file")?;
        Ok(())
    })();
    let _ = fs::remove_file(&stage);
    let _ = fs::remove_file(&intermediate);
    result
}
