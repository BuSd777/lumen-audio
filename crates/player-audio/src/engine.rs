use crate::{
    decoder::{Decoder, SegmentDecoder},
    dsp::{Dsp, DspSettings, ReplayGain, SharedDsp},
    output::OutputOptions,
    resample::GaplessResampler,
    spectrum::{BINS, Spectrum, VisualizerSignal, WAVE_SAMPLES},
};
use anyhow::{Context, Result, anyhow, ensure};
use cpal::{
    SampleFormat, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{
            AtomicBool, AtomicU32, AtomicU64, AtomicUsize,
            Ordering::{Acquire, Relaxed, Release},
        },
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

const RING_FRAMES: usize = 65536;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueTrack {
    pub id: i64,
    pub path: PathBuf,
    pub replay_gain: ReplayGain,
    #[serde(default)]
    pub region: Option<crate::region::AudioRegion>,
}
#[derive(Clone, Copy)]
struct AudioFrame {
    samples: [f32; 2],
    epoch: u64,
    index: usize,
    position: u64,
    source_rate: u32,
    external: bool,
    rg: ReplayGain,
    other: Option<([f32; 2], ReplayGain)>,
}
#[derive(Debug, Clone, Serialize)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    pub default: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct PlaybackStatus {
    pub playing: bool,
    pub buffering: bool,
    pub index: usize,
    pub position: f64,
    pub sample_rate: u32,
    pub source_rate: u32,
    pub device: String,
    pub backend: String,
    pub underruns: u64,
    pub device_underruns: u64,
    pub buffer_underruns: u64,
    pub stream_opens: u64,
    pub error: Option<String>,
    pub exclusive: bool,
    pub direct_active: bool,
    pub output_notice: Option<String>,
    pub rendered_frames: u64,
    pub output_format: String,
    pub output_bit_depth: u32,
    pub external_decoder: bool,
    pub vu_peak: [f32; 2],
}
struct Shared {
    playing: AtomicBool,
    ready_epoch: AtomicU64,
    epoch: AtomicU64,
    index: AtomicUsize,
    position: AtomicU64,
    rate: AtomicU32,
    source_rate: AtomicU32,
    source_external: AtomicBool,
    underruns: AtomicU64,
    device_underruns: AtomicU64,
    buffer_underruns: AtomicU64,
    opens: AtomicU64,
    ended: AtomicBool,
    running: AtomicBool,
    meter_generation: AtomicU64,
    device: Mutex<String>,
    error: Mutex<Option<String>>,
    dsp: SharedDsp,
    settings: Mutex<DspSettings>,
    spectrum: [AtomicU32; BINS],
    waveform: [AtomicU32; WAVE_SAMPLES],
    crossfade_ms: AtomicU32,
    exclusive_requested: AtomicBool,
    direct_requested: AtomicBool,
    exclusive: AtomicBool,
    backend: Mutex<String>,
    output_notice: Mutex<Option<String>>,
    rendered_frames: AtomicU64,
    output_format: Mutex<String>,
    output_bit_depth: AtomicU32,
    vu_peak: [AtomicU32; 2],
    target_rate: AtomicU32,
    match_source_rate: AtomicBool,
    resample_only_down: AtomicBool,
    buffer_frames: AtomicU32,
}
enum Command {
    Load(Vec<QueueTrack>, usize, f64, u64),
    Device(Option<String>, u64),
    Append(Vec<QueueTrack>),
    Rebuild(u64),
    Shutdown,
}
#[derive(Clone)]
pub struct Engine {
    tx: Sender<Command>,
    shared: Arc<Shared>,
    selected_device: Arc<Mutex<Option<String>>>,
}
impl Engine {
    pub fn new() -> Self {
        let shared = Arc::new(Shared {
            playing: AtomicBool::new(false),
            ready_epoch: AtomicU64::new(u64::MAX),
            epoch: AtomicU64::new(0),
            index: AtomicUsize::new(0),
            position: AtomicU64::new(0),
            rate: AtomicU32::new(48000),
            source_rate: AtomicU32::new(0),
            source_external: AtomicBool::new(false),
            underruns: AtomicU64::new(0),
            device_underruns: AtomicU64::new(0),
            buffer_underruns: AtomicU64::new(0),
            opens: AtomicU64::new(0),
            ended: AtomicBool::new(true),
            running: AtomicBool::new(true),
            meter_generation: AtomicU64::new(0),
            device: Mutex::new(String::new()),
            error: Mutex::new(None),
            dsp: SharedDsp::default(),
            settings: Mutex::new(DspSettings::default()),
            spectrum: std::array::from_fn(|_| AtomicU32::new(0)),
            waveform: std::array::from_fn(|_| AtomicU32::new(0)),
            crossfade_ms: AtomicU32::new(0),
            exclusive_requested: AtomicBool::new(false),
            direct_requested: AtomicBool::new(false),
            exclusive: AtomicBool::new(false),
            backend: Mutex::new("Shared · не запущен".into()),
            output_notice: Mutex::new(None),
            rendered_frames: AtomicU64::new(0),
            output_bit_depth: AtomicU32::new(0),
            output_format: Mutex::new("не согласован".into()),
            vu_peak: std::array::from_fn(|_| AtomicU32::new(0)),
            target_rate: AtomicU32::new(0),
            match_source_rate: AtomicBool::new(false),
            resample_only_down: AtomicBool::new(false),
            buffer_frames: AtomicU32::new(1024),
        });
        let (tx, rx) = mpsc::channel();
        let inner = shared.clone();
        thread::Builder::new()
            .name("lumen-decode".into())
            .spawn(move || run_worker(rx, inner))
            .expect("audio worker");
        Self {
            tx,
            shared,
            selected_device: Arc::new(Mutex::new(None)),
        }
    }
    pub fn load(&self, tracks: Vec<QueueTrack>, index: usize, position: f64) -> Result<()> {
        ensure!(index < tracks.len(), "Empty or invalid queue");
        ensure!(position.is_finite() && position >= 0., "Invalid seek");
        self.shared.ready_epoch.store(u64::MAX, Release);
        let epoch = self
            .shared
            .epoch
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
            + 1;
        self.shared.ended.store(false, Release);
        self.tx
            .send(Command::Load(tracks, index, position, epoch))?;
        Ok(())
    }
    pub fn set_playing(&self, playing: bool) {
        self.shared.playing.store(playing, Release);
    }
    pub fn append(&self, tracks: Vec<QueueTrack>) -> Result<()> {
        self.tx.send(Command::Append(tracks))?;
        Ok(())
    }
    pub fn set_dsp(&self, s: &DspSettings) -> Result<()> {
        self.shared.dsp.set(s)?;
        let mut old = self.shared.settings.lock().unwrap();
        let rebuild = old.speed != s.speed
            || old.tempo != s.tempo
            || old.pitch_semitones != s.pitch_semitones
            || old.silence_trim != s.silence_trim
            || old.silence_threshold_db != s.silence_threshold_db;
        *old = s.clone();
        drop(old);
        if rebuild {
            self.shared.ready_epoch.store(u64::MAX, Release);
            let epoch = self
                .shared
                .epoch
                .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
                + 1;
            self.tx.send(Command::Rebuild(epoch))?;
        }
        Ok(())
    }
    pub fn set_device(&self, id: Option<String>) -> Result<()> {
        *self.selected_device.lock().unwrap() = id.clone();
        self.shared.ready_epoch.store(u64::MAX, Release);
        let epoch = self
            .shared
            .epoch
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
            + 1;
        self.tx.send(Command::Device(id, epoch))?;
        Ok(())
    }
    pub fn set_output_options(&self, options: &OutputOptions) -> Result<()> {
        options.validate()?;
        self.shared
            .target_rate
            .store(options.target_rate.unwrap_or(0), Release);
        self.shared
            .match_source_rate
            .store(options.match_source_rate, Release);
        self.shared
            .resample_only_down
            .store(options.resample_only_down, Release);
        self.shared
            .buffer_frames
            .store(options.buffer_frames.unwrap_or(1024), Release);
        self.shared
            .crossfade_ms
            .store((options.crossfade_seconds * 1000.).round() as u32, Release);
        self.shared
            .exclusive_requested
            .store(options.exclusive, Release);
        self.shared.direct_requested.store(options.direct, Release);
        let device = self.selected_device.lock().unwrap().clone();
        self.set_device(device)
    }
    pub fn spectrum(&self) -> Vec<f32> {
        self.shared
            .spectrum
            .iter()
            .map(|a| f32::from_bits(a.load(Relaxed)))
            .collect()
    }
    pub fn visualizer_signal(&self) -> VisualizerSignal {
        VisualizerSignal {
            waveform: self
                .shared
                .waveform
                .iter()
                .map(|a| f32::from_bits(a.load(Relaxed)))
                .collect(),
            vu_peak: std::array::from_fn(|i| f32::from_bits(self.shared.vu_peak[i].load(Relaxed))),
        }
    }
    pub fn status(&self) -> PlaybackStatus {
        let rate = self.shared.rate.load(Relaxed);
        PlaybackStatus {
            playing: self.shared.playing.load(Acquire),
            buffering: self.shared.ready_epoch.load(Acquire) != self.shared.epoch.load(Acquire)
                && !self.shared.ended.load(Acquire),
            index: self.shared.index.load(Relaxed),
            position: self.shared.position.load(Relaxed) as f64 / rate as f64,
            sample_rate: rate,
            source_rate: self.shared.source_rate.load(Relaxed),
            device: self.shared.device.lock().unwrap().clone(),
            backend: self.shared.backend.lock().unwrap().clone(),
            underruns: self.shared.underruns.load(Relaxed),
            device_underruns: self.shared.device_underruns.load(Relaxed),
            buffer_underruns: self.shared.buffer_underruns.load(Relaxed),
            stream_opens: self.shared.opens.load(Relaxed),
            error: self.shared.error.lock().unwrap().clone(),
            exclusive: self.shared.exclusive.load(Relaxed),
            direct_active: self.shared.direct_requested.load(Relaxed)
                && self.shared.dsp.transparent.load(Relaxed)
                && !self.shared.source_external.load(Relaxed)
                && self.shared.exclusive.load(Relaxed)
                && self.shared.source_rate.load(Relaxed) == rate,
            output_notice: self.shared.output_notice.lock().unwrap().clone(),
            rendered_frames: self.shared.rendered_frames.load(Relaxed),
            output_format: self.shared.output_format.lock().unwrap().clone(),
            output_bit_depth: self.shared.output_bit_depth.load(Relaxed),
            external_decoder: self.shared.source_external.load(Relaxed),
            vu_peak: std::array::from_fn(|i| f32::from_bits(self.shared.vu_peak[i].load(Relaxed))),
        }
    }
    pub fn shutdown(&self) {
        self.shared.running.store(false, Release);
        let _ = self.tx.send(Command::Shutdown);
    }
}
impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

pub fn devices() -> Result<Vec<DeviceInfo>> {
    let host = cpal::default_host();
    let default = host.default_output_device().and_then(|d| d.id().ok());
    host.output_devices()?
        .map(|d| {
            let id = d.id()?;
            let name = d.description()?.name().to_owned();
            Ok(DeviceInfo {
                default: default.as_ref() == Some(&id),
                id: id.to_string(),
                name,
            })
        })
        .collect()
}
struct DeviceStream {
    _shared: Option<Stream>,
    #[cfg(target_os = "macos")]
    _hog: Option<crate::output::macos::HogGuard>,
    #[cfg(target_os = "windows")]
    _exclusive: Option<crate::output::wasapi::ExclusiveStream>,
}
fn open_stream(
    id: Option<&str>,
    source_rate: u32,
    source_bits: Option<u32>,
    shared_fallback: Option<&str>,
    shared: Arc<Shared>,
    consumer: rtrb::Consumer<AudioFrame>,
    meter: rtrb::Producer<f32>,
) -> Result<DeviceStream> {
    let _ = source_bits;
    let host = cpal::default_host();
    let device = match id {
        Some(id) => host
            .device_by_id(&id.parse()?)
            .context("Output device unavailable")?,
        None => host.default_output_device().context("No output device")?,
    };
    let default_config = device.default_output_config()?;
    let mut config = default_config;
    let requested = shared.target_rate.load(Relaxed);
    let requested = if shared.match_source_rate.load(Relaxed)
        || (shared.exclusive_requested.load(Relaxed) && requested == 0)
    {
        source_rate
    } else if requested != 0 {
        requested
    } else {
        config.sample_rate()
    };
    let requested = if shared.resample_only_down.load(Relaxed) {
        requested.min(source_rate)
    } else {
        requested
    };
    shared.exclusive.store(false, Release);
    *shared.output_notice.lock().unwrap() = shared_fallback.map(str::to_owned);
    *shared.backend.lock().unwrap() = if cfg!(target_os = "macos") {
        "CoreAudio · Shared"
    } else if cfg!(target_os = "windows") {
        "WASAPI · Shared"
    } else {
        "CPAL · Shared"
    }
    .into();
    #[cfg(target_os = "macos")]
    let mut hog = None;
    if shared.exclusive_requested.load(Acquire) && shared_fallback.is_none() {
        #[cfg(target_os = "macos")]
        match crate::output::macos::HogGuard::acquire(device.id()?.id(), requested) {
            Ok(guard) => {
                config = cpal::SupportedStreamConfig::new(
                    2,
                    requested,
                    cpal::SupportedBufferSize::Unknown,
                    guard.format,
                );
                *shared.backend.lock().unwrap() = format!("CoreAudio · Hog · {:?}", guard.format);
                shared.exclusive.store(true, Release);
                hog = Some(guard);
            }
            Err(e) => {
                *shared.output_notice.lock().unwrap() = Some(format!("Exclusive → Shared: {e:#}"))
            }
        }
        #[cfg(target_os = "windows")]
        {
            let errors = shared.clone();
            let generation = shared.meter_generation.load(Acquire);
            match crate::output::wasapi::ExclusiveStream::open(
                Some(device.id()?.id().to_owned()),
                requested,
                source_bits,
                shared.direct_requested.load(Relaxed),
                move |e| {
                    if errors.meter_generation.load(Acquire) == generation {
                        *errors.error.lock().unwrap() = Some(e);
                        errors.playing.store(false, Release);
                    }
                },
            ) {
                Ok(exclusive) => {
                    shared.rate.store(requested, Release);
                    *shared.device.lock().unwrap() = device.description()?.name().to_owned();
                    *shared.backend.lock().unwrap() = exclusive.format.clone();
                    *shared.output_format.lock().unwrap() = exclusive.format.clone();
                    shared.output_bit_depth.store(exclusive.valid_bits, Release);
                    shared.exclusive.store(true, Release);
                    exclusive.start(Box::new(renderer::<f32>(
                        2,
                        requested,
                        shared.clone(),
                        consumer,
                        meter,
                    )))?;
                    shared.opens.fetch_add(1, Relaxed);
                    return Ok(DeviceStream {
                        _shared: None,
                        _exclusive: Some(exclusive),
                    });
                }
                Err(e) => {
                    *shared.error.lock().unwrap() = None;
                    *shared.output_notice.lock().unwrap() =
                        Some(format!("Exclusive → Shared: {e:#}"));
                }
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            *shared.output_notice.lock().unwrap() = Some(format!(
                "Exclusive unavailable for this backend at {source_rate} Hz"
            ));
        }
    }
    // Select Shared only after Exclusive has had its chance. CPAL/WASAPI may
    // enumerate U8 first: source bit depth is not an output SampleFormat.
    // A successful native exclusive path does not depend on Shared capabilities.
    #[cfg(target_os = "macos")]
    let choose_shared = hog.is_none();
    #[cfg(not(target_os = "macos"))]
    let choose_shared = true;
    if choose_shared {
        use crate::output_policy::{Candidate, SampleKind, select_shared};
        let ranges: Vec<_> = device.supported_output_configs()?.collect();
        let mut candidates = vec![Candidate {
            kind: SampleKind::from(default_config.sample_format()),
            channels: default_config.channels(),
            min_rate: default_config.sample_rate(),
            max_rate: default_config.sample_rate(),
        }];
        candidates.extend(ranges.iter().map(|r| Candidate {
            kind: SampleKind::from(r.sample_format()),
            channels: r.channels(),
            min_rate: r.min_sample_rate(),
            max_rate: r.max_sample_rate(),
        }));
        let (index, rate) = select_shared(&candidates, requested, default_config.sample_rate())
            .context("Устройство не предоставляет поддерживаемый Shared-формат F32/F64/I32/I24/I16; проверьте драйвер и выбранный выход")?;
        config = if index == 0 {
            default_config
        } else {
            ranges[index - 1]
                .try_with_sample_rate(rate)
                .context("Выбранная частота исчезла из capabilities устройства")?
        };
    }
    let rate = config.sample_rate();
    shared
        .output_bit_depth
        .store(config.sample_format().bits_per_sample(), Release);
    *shared.output_format.lock().unwrap() =
        format!("{} ch · {:?}", config.channels(), config.sample_format());
    let mut stream_config = config.config();
    if let cpal::SupportedBufferSize::Range { min, max } = *config.buffer_size() {
        // Playback is not a low-latency monitoring workload. A 1024-frame
        // hardware callback has more scheduling headroom during native window
        // transitions than a device's smallest/default quantum.
        stream_config.buffer_size =
            cpal::BufferSize::Fixed(shared.buffer_frames.load(Relaxed).clamp(min, max));
    }
    #[cfg(target_os = "macos")]
    crate::output::macos::prepare_rate(device.id()?.id(), rate)?;
    let name = device.description()?.name().to_owned();
    shared.rate.store(rate, Release);
    *shared.device.lock().unwrap() = name;
    let stream = match config.sample_format() {
        SampleFormat::F32 => {
            build_stream::<f32>(&device, stream_config, shared.clone(), consumer, meter)
        }
        SampleFormat::F64 => {
            build_stream::<f64>(&device, stream_config, shared.clone(), consumer, meter)
        }
        SampleFormat::I16 => {
            build_stream::<i16>(&device, stream_config, shared.clone(), consumer, meter)
        }
        SampleFormat::I32 => {
            build_stream::<i32>(&device, stream_config, shared.clone(), consumer, meter)
        }
        SampleFormat::I24 => {
            build_stream::<cpal::I24>(&device, stream_config, shared.clone(), consumer, meter)
        }
        other => Err(anyhow!("Unsupported device format: {other:?}")),
    }?;
    stream.play()?;
    #[cfg(target_os = "macos")]
    if let Some(guard) = hog.as_ref() {
        guard.verify()?;
    }
    shared.opens.fetch_add(1, Relaxed);
    Ok(DeviceStream {
        _shared: Some(stream),
        #[cfg(target_os = "macos")]
        _hog: hog,
        #[cfg(target_os = "windows")]
        _exclusive: None,
    })
}
fn build_stream<T: cpal::SizedSample + cpal::FromSample<f32> + 'static>(
    device: &cpal::Device,
    config: StreamConfig,
    shared: Arc<Shared>,
    consumer: rtrb::Consumer<AudioFrame>,
    meter: rtrb::Producer<f32>,
) -> Result<Stream> {
    let mut render = renderer::<T>(
        config.channels as usize,
        config.sample_rate,
        shared.clone(),
        consumer,
        meter,
    );
    let errors = shared.clone();
    let generation = shared.meter_generation.load(Acquire);
    Ok(device.build_output_stream(
        config,
        move |output: &mut [T], _: &cpal::OutputCallbackInfo| render(output),
        move |error| stream_error(&errors, generation, error),
        None,
    )?)
}
fn stream_error(shared: &Shared, generation: u64, error: cpal::Error) {
    // CoreAudio disconnect/rate notifications can arrive after the old stream
    // was dropped. They must never stop or count xruns against its successor.
    if shared.meter_generation.load(Acquire) != generation {
        return;
    }
    if error.kind() == cpal::ErrorKind::Xrun {
        // CPAL also reports hardware processor overloads. Count them alongside
        // ring starvation, without permanently pausing an otherwise live stream.
        shared.underruns.fetch_add(1, Relaxed);
        shared.device_underruns.fetch_add(1, Relaxed);
    } else {
        *shared.error.lock().unwrap() = Some(error.to_string());
        shared.playing.store(false, Release);
    }
}
fn renderer<T: cpal::SizedSample + cpal::FromSample<f32>>(
    channels: usize,
    rate: u32,
    shared: Arc<Shared>,
    mut consumer: rtrb::Consumer<AudioFrame>,
    mut meter: rtrb::Producer<f32>,
) -> impl FnMut(&mut [T]) + Send {
    let mut dsp = Dsp::new(rate);
    let generation = shared.meter_generation.load(Acquire);
    move |output| {
        if shared.meter_generation.load(Acquire) != generation {
            output.fill(T::from_sample(0.));
            return;
        }
        let mut underrun = false;
        for frame in output.chunks_mut(channels) {
            // A seek may happen during this callback. Never discard frames
            // belonging to a newer generation on the basis of a stale read.
            let epoch = shared.epoch.load(Acquire);
            discard_stale(&mut consumer, epoch);
            let mut sample = [0.; 2];
            if shared.playing.load(Acquire) && shared.ready_epoch.load(Acquire) == epoch {
                if consumer.peek().is_ok_and(|f| f.epoch == epoch) {
                    let f = consumer.pop().expect("single consumer peeked frame");
                    sample = if shared.direct_requested.load(Relaxed)
                        && shared.dsp.transparent.load(Relaxed)
                        && !f.external
                        && shared.exclusive.load(Relaxed)
                        && f.source_rate == rate
                        && f.other.is_none()
                    {
                        f.samples
                    } else {
                        dsp.process_mixed(f.samples, f.rg, f.other, &shared.dsp)
                    };
                    shared.index.store(f.index, Relaxed);
                    shared.position.store(f.position + 1, Relaxed);
                    shared.source_rate.store(f.source_rate, Relaxed);
                    shared.source_external.store(f.external, Relaxed);
                    shared.rendered_frames.fetch_add(1, Relaxed);
                } else if shared.epoch.load(Acquire) != epoch {
                    // Control changed while this frame was being rendered.
                } else if shared.ended.load(Acquire) {
                    shared.playing.store(false, Release);
                } else {
                    underrun = true;
                }
            }
            let mono = (sample[0] + sample[1]) * 0.5;
            for (dst, value) in shared.vu_peak.iter().zip(sample) {
                let previous = f32::from_bits(dst.load(Relaxed));
                dst.store(value.abs().max(previous * 0.9998).to_bits(), Relaxed);
            }
            let _ = meter.push(mono);
            for (i, out) in frame.iter_mut().enumerate() {
                *out = T::from_sample(if channels == 1 {
                    mono
                } else if i < 2 {
                    sample[i]
                } else {
                    0.
                });
            }
        }
        if underrun {
            shared.underruns.fetch_add(1, Relaxed);
            shared.buffer_underruns.fetch_add(1, Relaxed);
        }
    }
}
fn discard_stale(consumer: &mut rtrb::Consumer<AudioFrame>, epoch: u64) {
    while consumer.peek().is_ok_and(|f| f.epoch < epoch) {
        let _ = consumer.pop();
    }
}

#[derive(Clone, Copy)]
struct Marker {
    at: u64,
    index: usize,
    offset: u64,
    source_rate: u32,
    external: bool,
    rg: ReplayGain,
    ratio: f64,
}
struct PlaybackSource {
    native_format: Option<(u32, Option<u32>)>,
    format_boundary: Option<usize>,
    tracks: Vec<QueueTrack>,
    next_index: usize,
    decoder: Option<SegmentDecoder>,
    reusable: Option<SegmentDecoder>,
    converter: Option<GaplessResampler>,
    converter_base: u64,
    output_cursor: u64,
    markers: VecDeque<Marker>,
    rate: u32,
    epoch: u64,
    seek_frames: u64,
    seek_seconds: f64,
    settings: DspSettings,
    configured: bool,
    tempo: crate::transform::Tempo,
    trimmer: Option<crate::transform::SilenceTrimmer>,
    trim_leading: u64,
    flushed: bool,
}
impl PlaybackSource {
    fn new(tracks: Vec<QueueTrack>, index: usize, seek: f64, rate: u32, epoch: u64) -> Self {
        Self {
            native_format: None,
            format_boundary: None,
            tracks,
            next_index: index,
            decoder: None,
            reusable: None,
            converter: None,
            converter_base: 0,
            output_cursor: 0,
            markers: VecDeque::new(),
            rate,
            epoch,
            seek_frames: 0,
            seek_seconds: seek,
            settings: DspSettings::default(),
            configured: false,
            tempo: crate::transform::Tempo::new(1.),
            trimmer: None,
            trim_leading: 0,
            flushed: false,
        }
    }
    fn tag(&mut self, pcm: Vec<[f32; 2]>) -> Vec<AudioFrame> {
        pcm.into_iter()
            .map(|samples| {
                while self.markers.len() > 1 && self.markers[1].at <= self.output_cursor {
                    self.markers.pop_front();
                }
                let m = *self.markers.front().expect("track marker");
                let frame = AudioFrame {
                    samples,
                    epoch: self.epoch,
                    index: m.index,
                    position: (self.output_cursor.saturating_sub(m.at) as f64 * m.ratio).round()
                        as u64
                        + m.offset,
                    source_rate: m.source_rate,
                    external: m.external,
                    rg: m.rg,
                    other: None,
                };
                self.output_cursor += 1;
                frame
            })
            .collect()
    }
    fn next_block(&mut self) -> Result<Option<Vec<AudioFrame>>> {
        loop {
            if self.decoder.is_none() {
                if self.next_index >= self.tracks.len() {
                    if let Some(mut converter) = self.converter.take() {
                        let pcm = converter.finish()?;
                        if !pcm.is_empty() {
                            return Ok(Some(self.tag(pcm)));
                        }
                    }
                    return Ok(None);
                }
                let decoder = if let Some(mut decoder) = self.reusable.take() {
                    decoder.set_region(self.tracks[self.next_index].region.unwrap_or_default());
                    decoder
                } else {
                    SegmentDecoder::open(
                        &self.tracks[self.next_index].path,
                        self.tracks[self.next_index].region,
                    )?
                };
                if self
                    .native_format
                    .is_some_and(|format| format != (decoder.sample_rate, decoder.bit_depth()))
                {
                    self.format_boundary = Some(self.next_index);
                    return Ok(None);
                }
                let pitch = 2_f64.powf(self.settings.pitch_semitones as f64 / 12.);
                let input_rate = (decoder.sample_rate as f64 * self.settings.speed as f64 * pitch)
                    .round() as u32;
                if self
                    .converter
                    .as_ref()
                    .is_some_and(|r| r.input_rate != input_rate)
                {
                    let mut old = self.converter.take().unwrap();
                    let tail = old.finish()?;
                    self.converter_base += old.target_frames();
                    if !tail.is_empty() {
                        return Ok(Some(self.tag(tail)));
                    }
                }
                if self.converter.is_none() {
                    self.converter = Some(GaplessResampler::new(input_rate, self.rate)?);
                }
                let at = self.converter_base + self.converter.as_ref().unwrap().target_frames();
                self.markers.push_back(Marker {
                    at,
                    index: self.next_index,
                    offset: (self.seek_seconds * self.rate as f64).round() as u64,
                    source_rate: decoder.sample_rate,
                    external: decoder.uses_external(),
                    rg: self.tracks[self.next_index].replay_gain,
                    ratio: (self.settings.speed * self.settings.tempo) as f64,
                });
                self.seek_frames = (self.seek_seconds * decoder.sample_rate as f64).round() as u64;
                self.seek_seconds = 0.;
                self.tempo = crate::transform::Tempo::new(self.settings.tempo as f64 / pitch);
                self.trimmer = self.settings.silence_trim.then(|| {
                    crate::transform::SilenceTrimmer::new(self.settings.silence_threshold_db)
                });
                self.trim_leading = 0;
                self.flushed = false;
                self.decoder = Some(decoder);
                self.next_index += 1;
            }
            match self.decoder.as_mut().unwrap().next_stereo()? {
                Some(pcm) => {
                    let skip = self.seek_frames.min(pcm.len() as u64) as usize;
                    self.seek_frames -= skip as u64;
                    let trimmed = self
                        .trimmer
                        .as_mut()
                        .map_or_else(|| pcm[skip..].to_vec(), |t| t.push(&pcm[skip..]));
                    if let Some(trimmer) = &self.trimmer {
                        let marker = self.markers.back_mut().expect("current track marker");
                        let offset = (trimmer.leading as f64 * self.rate as f64
                            / self.decoder.as_ref().unwrap().sample_rate as f64)
                            .round() as u64;
                        marker.offset += offset - self.trim_leading;
                        self.trim_leading = offset;
                    }
                    let transformed = self.tempo.push(&trimmed);
                    let output = self.converter.as_mut().unwrap().push(&transformed)?;
                    if !output.is_empty() {
                        return Ok(Some(self.tag(output)));
                    }
                }
                None => {
                    if !self.flushed {
                        self.flushed = true;
                        if let Some(t) = self.trimmer.as_mut() {
                            t.finish();
                        }
                        let tail = self.tempo.finish();
                        let output = self.converter.as_mut().unwrap().push(&tail)?;
                        if !output.is_empty() {
                            return Ok(Some(self.tag(output)));
                        }
                    }
                    let previous = &self.tracks[self.next_index - 1];
                    let contiguous = self.tracks.get(self.next_index).is_some_and(|next| {
                        previous.path == next.path
                            && previous.region.zip(next.region).is_some_and(|(a, b)| {
                                a.end_cd == Some(b.start_cd)
                                    && a.postgap_cd == 0
                                    && b.pregap_cd == 0
                            })
                    });
                    let decoder = self.decoder.take();
                    if contiguous {
                        self.reusable = decoder;
                    }
                }
            }
        }
    }
}
/// A bounded output-rate tail and next-track head. Zero fade delegates unchanged
/// to the continuous decoder/SRC timeline. Short tracks never lose their tail.
struct TransitionSource {
    source: PlaybackSource,
    input: VecDeque<AudioFrame>,
    tail: VecDeque<AudioFrame>,
    index: Option<usize>,
    fade_frames: usize,
    eof: bool,
}
impl TransitionSource {
    fn new(source: PlaybackSource, seconds: f64) -> Self {
        let fade_frames = (seconds * source.rate as f64).round() as usize;
        Self {
            source,
            input: VecDeque::new(),
            tail: VecDeque::new(),
            index: None,
            fade_frames,
            eof: false,
        }
    }
    fn frame(&mut self) -> Result<Option<AudioFrame>> {
        if self.input.is_empty() && !self.eof {
            match self.source.next_block()? {
                Some(block) => self.input.extend(block),
                None => self.eof = true,
            }
        }
        Ok(self.input.pop_front())
    }
    fn next_block(&mut self) -> Result<Option<Vec<AudioFrame>>> {
        if self.fade_frames == 0 {
            return self.source.next_block();
        }
        let mut output = Vec::new();
        while output.len() < 2048 {
            let Some(frame) = self.frame()? else {
                output.extend(self.tail.drain(..));
                break;
            };
            if self.index.is_some_and(|i| i != frame.index) {
                let mut head = vec![frame];
                while head.len() < self.fade_frames {
                    let Some(next) = self.frame()? else {
                        break;
                    };
                    if next.index != frame.index {
                        self.input.push_front(next);
                        break;
                    }
                    head.push(next);
                }
                let count = head.len().min(self.tail.len());
                let prefix = self.tail.len() - count;
                output.extend(self.tail.drain(..prefix));
                for (n, mut incoming) in head.drain(..count).enumerate() {
                    let outgoing = self.tail.pop_front().expect("overlap tail");
                    // Linear amplitude preserves coherent signal level; endpoints
                    // meet the unmodified source without a gain discontinuity.
                    let mix = if count <= 1 {
                        1.
                    } else {
                        n as f32 / (count - 1) as f32
                    };
                    incoming.samples = incoming.samples.map(|v| v * mix);
                    incoming.other = Some((outgoing.samples.map(|v| v * (1. - mix)), outgoing.rg));
                    output.push(incoming);
                }
                self.tail.extend(head);
                self.index = Some(frame.index);
            } else {
                self.index = Some(frame.index);
                self.tail.push_back(frame);
                if self.tail.len() > self.fade_frames {
                    output.push(self.tail.pop_front().unwrap());
                }
            }
        }
        Ok((!output.is_empty()).then_some(output))
    }
}
fn run_worker(rx: Receiver<Command>, shared: Arc<Shared>) {
    let mut stream = None;
    let mut producer: Option<rtrb::Producer<AudioFrame>> = None;
    let mut source: Option<TransitionSource> = None;
    let mut pending = VecDeque::new();
    let mut device = None;
    let mut loaded: Option<Vec<QueueTrack>> = None;
    let mut production_epoch = 0;
    let mut primed_frames = 0;
    let mut shared_fallback = None;
    let mut native_next = None;
    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                Command::Shutdown => return,
                Command::Append(tracks) => {
                    if let Some(queue) = loaded.as_mut() {
                        let next = queue.len();
                        queue.extend(tracks);
                        if let Some(src) = source.as_mut() {
                            src.source.tracks = queue.clone();
                        } else if next < queue.len() {
                            source = Some(TransitionSource::new(
                                PlaybackSource::new(
                                    queue.clone(),
                                    next,
                                    0.,
                                    shared.rate.load(Relaxed),
                                    production_epoch,
                                ),
                                f64::from(shared.crossfade_ms.load(Relaxed)) / 1000.,
                            ));
                            shared.ended.store(false, Release);
                        }
                    }
                }
                Command::Rebuild(epoch) => {
                    native_next = None;
                    if let Some(tracks) = loaded.as_ref() {
                        let index = shared.index.load(Relaxed).min(tracks.len() - 1);
                        let seek =
                            shared.position.load(Relaxed) as f64 / shared.rate.load(Relaxed) as f64;
                        source = Some(TransitionSource::new(
                            PlaybackSource::new(
                                tracks.clone(),
                                index,
                                seek,
                                shared.rate.load(Relaxed),
                                epoch,
                            ),
                            f64::from(shared.crossfade_ms.load(Relaxed)) / 1000.,
                        ));
                        production_epoch = epoch;
                        primed_frames = 0;
                        pending.clear();
                        shared.ended.store(false, Release);
                    }
                }
                Command::Device(id, epoch) => {
                    native_next = None;
                    device = id;
                    shared_fallback = None;
                    shared.meter_generation.fetch_add(1, Release);
                    stream = None;
                    producer = None;
                    *shared.error.lock().unwrap() = None;
                    shared.ready_epoch.store(u64::MAX, Release);
                    production_epoch = epoch;
                    primed_frames = 0;
                    if let Some(tracks) = loaded.as_ref() {
                        let index = shared.index.load(Relaxed).min(tracks.len() - 1);
                        let position =
                            shared.position.load(Relaxed) as f64 / shared.rate.load(Relaxed) as f64;
                        source = Some(TransitionSource::new(
                            PlaybackSource::new(
                                tracks.clone(),
                                index,
                                position,
                                shared.rate.load(Relaxed),
                                epoch,
                            ),
                            f64::from(shared.crossfade_ms.load(Relaxed)) / 1000.,
                        ));
                        shared.ended.store(false, Release);
                    }
                    pending.clear();
                }
                Command::Load(tracks, index, seek, epoch) => {
                    native_next = None;
                    if shared.exclusive_requested.load(Acquire)
                        && shared.match_source_rate.load(Acquire)
                    {
                        shared.meter_generation.fetch_add(1, Release);
                        stream = None;
                        producer = None;
                        shared_fallback = None;
                    }
                    if epoch != shared.epoch.load(Acquire) {
                        continue;
                    }
                    production_epoch = epoch;
                    primed_frames = 0;
                    loaded = Some(tracks.clone());
                    shared.ended.store(false, Release);
                    *shared.error.lock().unwrap() = None;
                    shared.index.store(index, Relaxed);
                    shared
                        .position
                        .store((seek * shared.rate.load(Relaxed) as f64) as u64, Relaxed);
                    source = Some(TransitionSource::new(
                        PlaybackSource::new(tracks, index, seek, shared.rate.load(Relaxed), epoch),
                        f64::from(shared.crossfade_ms.load(Relaxed)) / 1000.,
                    ));
                    pending.clear();
                }
            }
        }
        if let Some(index) = native_next
            && producer
                .as_ref()
                .is_some_and(|p| p.slots() == p.buffer().capacity())
            && let Some(tracks) = loaded.as_ref()
        {
            shared.meter_generation.fetch_add(1, Release);
            stream = None;
            producer = None;
            shared_fallback = None;
            native_next = None;
            pending.clear();
            primed_frames = 0;
            production_epoch = shared
                .epoch
                .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
                + 1;
            shared.ready_epoch.store(u64::MAX, Release);
            shared.ended.store(false, Release);
            shared.index.store(index, Release);
            shared.position.store(0, Release);
            shared.playing.store(true, Release);
            source = Some(TransitionSource::new(
                PlaybackSource::new(
                    tracks.clone(),
                    index,
                    0.,
                    shared.rate.load(Relaxed),
                    production_epoch,
                ),
                0.,
            ));
        }
        if stream.is_none() && source.is_some() {
            shared.meter_generation.fetch_add(1, Release);
            // A rate change constructs a sinc table before its first output.
            // Keep four seconds ahead even without a fade, so UI snapshots and
            // a debug build cannot consume the entire old-rate tail meanwhile.
            let base_capacity = RING_FRAMES.max(4 * shared.rate.load(Relaxed) as usize);
            let fade_capacity = (shared.crossfade_ms.load(Relaxed) as usize + 2000)
                * shared.rate.load(Relaxed) as usize
                / 1000;
            let capacity = if shared.crossfade_ms.load(Relaxed) > 0 {
                base_capacity.max(fade_capacity)
            } else {
                base_capacity
            };
            let (p, c) = rtrb::RingBuffer::new(capacity);
            let (meter_tx, mut meter_rx) = rtrb::RingBuffer::new(8192);
            let (source_rate, source_bits) = source
                .as_ref()
                .and_then(|s| s.source.tracks.get(s.source.next_index))
                .and_then(|t| Decoder::open(&t.path).ok())
                .map_or((48000, None), |d| (d.sample_rate, d.bit_depth));
            let was_playing = shared.playing.load(Acquire);
            match open_stream(
                device.as_deref(),
                source_rate,
                source_bits,
                shared_fallback.as_deref(),
                shared.clone(),
                c,
                meter_tx,
            ) {
                Ok(s) => {
                    let rate = shared.rate.load(Relaxed);
                    if let Some(src) = source.as_mut() {
                        src.source.rate = rate;
                        if cfg!(target_os = "windows")
                            && shared.direct_requested.load(Relaxed)
                            && shared.exclusive.load(Relaxed)
                        {
                            src.source.native_format = Some((source_rate, source_bits));
                        }
                        src.fade_frames =
                            (f64::from(shared.crossfade_ms.load(Relaxed)) * rate as f64 / 1000.)
                                .round() as usize;
                    }
                    producer = Some(p);
                    stream = Some(s);
                    let meters = shared.clone();
                    let generation = shared.meter_generation.load(Acquire);
                    thread::Builder::new()
                        .name("lumen-fft".into())
                        .spawn(move || {
                            let mut spectrum = Spectrum::new();
                            let interval = Duration::from_nanos(1_000_000_000 / 60);
                            let mut deadline = Instant::now();
                            while meters.running.load(Acquire)
                                && meters.meter_generation.load(Acquire) == generation
                            {
                                while let Ok(s) = meter_rx.pop() {
                                    spectrum.push(s);
                                }
                                for (dst, value) in
                                    meters.spectrum.iter().zip(spectrum.analyze(rate))
                                {
                                    dst.store(value.to_bits(), Relaxed);
                                }
                                for (dst, value) in meters.waveform.iter().zip(spectrum.waveform())
                                {
                                    dst.store(value.to_bits(), Relaxed);
                                }
                                deadline += interval;
                                let now = Instant::now();
                                if now > deadline + interval {
                                    deadline = now;
                                }
                                thread::sleep(deadline.saturating_duration_since(now));
                            }
                        })
                        .expect("FFT worker");
                }
                Err(e) if shared.exclusive_requested.load(Acquire) && shared_fallback.is_none() => {
                    // A device can grant Hog/Exclusive yet reject stream
                    // construction or Start. The failed stream and guard have
                    // been dropped; retry once with a fresh shared ring.
                    shared_fallback = Some(format!("Exclusive → Shared: {e:#}"));
                    shared.exclusive.store(false, Release);
                    *shared.error.lock().unwrap() = None;
                    shared.playing.store(was_playing, Release);
                }
                Err(e) => {
                    *shared.error.lock().unwrap() = Some(format!("{e:#}"));
                    shared.playing.store(false, Release);
                    source = None;
                }
            }
        }
        if let Some(src) = source.as_mut()
            && !src.source.configured
        {
            src.source.settings = shared.settings.lock().unwrap().clone();
            src.source.configured = true;
        }
        if let Some(p) = producer.as_mut()
            && native_next.is_none()
        {
            let mut budget = 16384;
            while p.slots() > 0 && budget > 0 {
                if let Some(frame) = pending.pop_front() {
                    let _ = p.push(frame);
                    primed_frames += 1;
                    budget -= 1;
                    continue;
                }
                let Some(src) = source.as_mut() else {
                    break;
                };
                match src.next_block() {
                    Ok(Some(block)) => {
                        pending.extend(block);
                    }
                    Ok(None) => {
                        native_next = src.source.format_boundary;
                        source = None;
                        shared.ended.store(true, Release);
                        break;
                    }
                    Err(e) => {
                        *shared.error.lock().unwrap() = Some(format!("{e:#}"));
                        source = None;
                        shared.ended.store(true, Release);
                        break;
                    }
                }
            }
            if production_epoch == shared.epoch.load(Acquire)
                && (primed_frames >= (shared.rate.load(Relaxed) as usize / 4).max(4096)
                    || (shared.ended.load(Acquire) && primed_frames > 0))
            {
                shared.ready_epoch.store(production_epoch, Release);
            }
        }
        thread::sleep(Duration::from_millis(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_source_stops_before_a_native_rate_or_precision_boundary() {
        let temp = tempfile::tempdir().unwrap();
        let mut tracks = vec![];
        for (i, (rate, bits)) in [(44100, 16), (48000, 24)].into_iter().enumerate() {
            let path = temp.path().join(format!("{i}.wav"));
            let mut writer = hound::WavWriter::create(
                &path,
                hound::WavSpec {
                    channels: 2,
                    sample_rate: rate,
                    bits_per_sample: bits,
                    sample_format: hound::SampleFormat::Int,
                },
            )
            .unwrap();
            for n in 0..256 {
                writer.write_sample::<i32>(n - 128).unwrap();
                writer.write_sample::<i32>(128 - n).unwrap();
            }
            writer.finalize().unwrap();
            tracks.push(QueueTrack {
                id: i as i64,
                path,
                replay_gain: ReplayGain::default(),
                region: None,
            });
        }
        let mut source = PlaybackSource::new(tracks, 0, 0., 44100, 0);
        source.settings = DspSettings::default().without_processing();
        source.native_format = Some((44100, Some(16)));
        let mut frames = vec![];
        while let Some(block) = source.next_block().unwrap() {
            frames.extend(block);
        }
        assert_eq!(frames.len(), 256);
        assert!(
            frames
                .iter()
                .all(|f| f.index == 0 && f.source_rate == 44100)
        );
        assert_eq!(source.format_boundary, Some(1));
    }
    #[test]
    fn device_overload_is_counted_while_fatal_device_error_stops_playback() {
        let engine = Engine::new();
        engine.set_playing(true);
        stream_error(&engine.shared, 0, cpal::ErrorKind::Xrun.into());
        assert_eq!(engine.status().underruns, 1);
        assert_eq!(engine.status().device_underruns, 1);
        assert_eq!(engine.status().buffer_underruns, 0);
        assert!(engine.status().playing);
        engine.shared.meter_generation.store(1, Release);
        stream_error(&engine.shared, 0, cpal::ErrorKind::StreamInvalidated.into());
        stream_error(&engine.shared, 0, cpal::ErrorKind::Xrun.into());
        assert!(engine.status().playing && engine.status().error.is_none());
        assert_eq!(engine.status().underruns, 1);
        stream_error(
            &engine.shared,
            1,
            cpal::ErrorKind::DeviceNotAvailable.into(),
        );
        assert!(!engine.status().playing);
        assert!(engine.status().error.is_some());
        engine.shutdown();
    }
    fn constant_tracks(root: &std::path::Path, lengths: &[usize]) -> Vec<QueueTrack> {
        lengths
            .iter()
            .enumerate()
            .map(|(n, length)| {
                let path = root.join(format!("constant-{n}.wav"));
                let mut wav = hound::WavWriter::create(
                    &path,
                    hound::WavSpec {
                        channels: 2,
                        sample_rate: 48000,
                        bits_per_sample: 32,
                        sample_format: hound::SampleFormat::Float,
                    },
                )
                .unwrap();
                for _ in 0..*length {
                    wav.write_sample(0.2_f32).unwrap();
                    wav.write_sample(-0.2_f32).unwrap();
                }
                wav.finalize().unwrap();
                QueueTrack {
                    id: n as i64,
                    path,
                    replay_gain: ReplayGain::default(),
                    region: None,
                }
            })
            .collect()
    }
    #[test]
    fn zero_crossfade_preserves_gapless_pcm_and_markers() {
        let tmp = tempfile::tempdir().unwrap();
        let tracks = constant_tracks(tmp.path(), &[5000, 7000]);
        let mut source = TransitionSource::new(PlaybackSource::new(tracks, 0, 0., 48000, 1), 0.);
        let mut frames = vec![];
        while let Some(block) = source.next_block().unwrap() {
            frames.extend(block);
        }
        assert_eq!(frames.len(), 12000);
        assert!(
            frames
                .iter()
                .all(|f| f.samples == [0.2, -0.2] && f.other.is_none())
        );
        assert_eq!(
            (
                frames[4999].index,
                frames[5000].index,
                frames[5000].position
            ),
            (0, 1, 0)
        );
    }
    #[test]
    fn crossfade_has_exact_overlap_endpoints_and_no_coherent_gain_step() {
        let tmp = tempfile::tempdir().unwrap();
        let tracks = constant_tracks(tmp.path(), &[9600, 14400]);
        let mut source = TransitionSource::new(PlaybackSource::new(tracks, 0, 0., 48000, 1), 0.1);
        let mut frames = vec![];
        while let Some(block) = source.next_block().unwrap() {
            frames.extend(block);
        }
        assert_eq!(frames.len(), 19200);
        assert_eq!(frames.iter().filter(|f| f.other.is_some()).count(), 4800);
        assert_eq!(frames[4800].samples, [0., -0.]);
        assert_eq!(frames[9599].samples, [0.2, -0.2]);
        assert_eq!(frames[4800].position, 0);
        assert_eq!(frames[9600].position, 4800);
        for f in frames {
            let sum = f.samples[0] + f.other.map(|(v, _)| v[0]).unwrap_or(0.);
            assert!((sum - 0.2).abs() < 1e-7);
        }
    }
    #[test]
    fn crossfade_handles_tracks_shorter_than_requested_fade_without_dropping_tail() {
        let tmp = tempfile::tempdir().unwrap();
        let tracks = constant_tracks(tmp.path(), &[100, 30, 20]);
        let mut source = TransitionSource::new(PlaybackSource::new(tracks, 0, 0., 48000, 1), 1.);
        let mut frames = vec![];
        while let Some(block) = source.next_block().unwrap() {
            frames.extend(block);
        }
        // First overlap consumes all 30 frames of track 2. Track 3 then remains
        // audible in full, rather than losing the unpaired head or old tail.
        assert_eq!(frames.len(), 120);
        assert_eq!(frames.last().unwrap().index, 2);
        assert_eq!(frames.last().unwrap().position, 19);
        assert!(
            frames
                .iter()
                .all(|f| f.samples.iter().all(|v| v.is_finite()))
        );
    }
    #[test]
    fn direct_renderer_requires_transparent_dsp_and_matching_exclusive_rate() {
        let engine = Engine::new();
        let shared = engine.shared.clone();
        shared.direct_requested.store(true, Release);
        shared.exclusive.store(true, Release);
        shared.ready_epoch.store(0, Release);
        shared.playing.store(true, Release);
        shared
            .dsp
            .set(&DspSettings {
                enabled: false,
                volume: 1.,
                peak_protection: false,
                ..Default::default()
            })
            .unwrap();
        let (mut tx, rx) = rtrb::RingBuffer::new(4);
        let (meter, _) = rtrb::RingBuffer::new(4);
        let f = AudioFrame {
            samples: [0.99, -0.99],
            epoch: 0,
            index: 0,
            position: 0,
            source_rate: 48000,
            external: false,
            rg: ReplayGain {
                track_db: Some(-10.),
                ..Default::default()
            },
            other: None,
        };
        tx.push(f).ok().unwrap();
        let mut render = renderer::<f32>(2, 48000, shared.clone(), rx, meter);
        let mut output = [0.; 2];
        render(&mut output);
        assert_eq!(output, [0.99, -0.99]);
        shared.dsp.set(&DspSettings::default()).unwrap();
        tx.push(f).ok().unwrap();
        render(&mut output);
        assert!(output[0] < 0.99);
        shared.exclusive.store(false, Release);
        tx.push(f).ok().unwrap();
        render(&mut output);
        assert!(output[0] < 0.99);
        engine.shutdown();
    }
    #[test]
    fn cue_image_boundaries_are_sample_exact_without_decoder_reset() {
        let root = tempfile::tempdir().unwrap();
        let tracks = constant_tracks(root.path(), &[48000]);
        let mut a = tracks[0].clone();
        a.region = Some(crate::region::AudioRegion {
            start_cd: 0,
            end_cd: Some(37),
            ..Default::default()
        });
        let mut b = a.clone();
        b.id = 2;
        b.region = Some(crate::region::AudioRegion {
            start_cd: 37,
            end_cd: None,
            ..Default::default()
        });
        let mut source = PlaybackSource::new(vec![a, b], 0, 0., 48000, 1);
        let mut out = vec![];
        while let Some(block) = source.next_block().unwrap() {
            out.extend(block);
        }
        assert_eq!(out.len(), 48000);
        assert_eq!(out.iter().position(|f| f.index == 1), Some(37 * 48000 / 75));
        assert!(out.iter().all(|f| f.samples == out[0].samples));
    }
    #[test]
    fn trimmed_position_keeps_source_time_including_seek() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("silence.wav");
        let mut pcm = vec![[0.; 2]; 4800];
        pcm.extend(vec![[0.1; 2]; 4800]);
        pcm.extend(vec![[0.; 2]; 4800]);
        crate::encode::wav(&path, 48000, 16, &pcm).unwrap();
        let track = QueueTrack {
            id: 1,
            path,
            replay_gain: Default::default(),
            region: None,
        };
        for seek in [0., 0.05] {
            let mut source = PlaybackSource::new(vec![track.clone()], 0, seek, 48000, 1);
            source.settings.silence_trim = true;
            let mut frames = vec![];
            while let Some(block) = source.next_block().unwrap() {
                frames.extend(block);
            }
            assert_eq!(frames.len(), 4800);
            assert_eq!(frames[0].position, 4800);
            assert_eq!(frames.last().unwrap().position, 9599);
        }
    }
    #[test]
    fn stale_callback_cannot_discard_future_seek_frames() {
        let (mut p, mut c) = rtrb::RingBuffer::new(8);
        let frame = |epoch| AudioFrame {
            samples: [0.1; 2],
            epoch,
            index: 0,
            position: 0,
            source_rate: 48000,
            external: false,
            rg: ReplayGain::default(),
            other: None,
        };
        assert!(p.push(frame(1)).is_ok());
        assert!(p.push(frame(2)).is_ok());
        discard_stale(&mut c, 2);
        assert_eq!(c.peek().unwrap().epoch, 2);
        discard_stale(&mut c, 1);
        assert_eq!(c.pop().unwrap().epoch, 2);
    }
    #[test]
    fn adjacent_files_use_one_continuous_timeline() {
        let temp = tempfile::tempdir().unwrap();
        let mut tracks = vec![];
        for part in 0..2 {
            let path = temp.path().join(format!("{part}.wav"));
            let mut wav = hound::WavWriter::create(
                &path,
                hound::WavSpec {
                    channels: 1,
                    sample_rate: 48000,
                    bits_per_sample: 32,
                    sample_format: hound::SampleFormat::Float,
                },
            )
            .unwrap();
            for i in 0..4096 {
                wav.write_sample((part * 4096 + i) as f32 / 20000.).unwrap();
            }
            wav.finalize().unwrap();
            tracks.push(QueueTrack {
                id: part,
                path,
                replay_gain: Default::default(),
                region: None,
            });
        }
        let mut source = PlaybackSource::new(tracks, 0, 0., 48000, 1);
        let mut frames = vec![];
        while let Some(block) = source.next_block().unwrap() {
            frames.extend(block);
        }
        assert_eq!(frames.len(), 8192);
        for (i, f) in frames.iter().enumerate() {
            assert!((f.samples[0] - i as f32 / 20000.).abs() < 1e-7);
        }
        assert_eq!(frames[4095].index, 0);
        assert_eq!(frames[4096].index, 1);
        assert_eq!(frames[4096].position, 0);
    }
}
