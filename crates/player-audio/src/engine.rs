use crate::{
    decoder::Decoder,
    dsp::{Dsp, DspSettings, ReplayGain, SharedDsp},
    resample::GaplessResampler,
    spectrum::{BINS, Spectrum},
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
}
#[derive(Clone, Copy)]
struct AudioFrame {
    samples: [f32; 2],
    epoch: u64,
    index: usize,
    position: u64,
    source_rate: u32,
    rg: ReplayGain,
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
    pub stream_opens: u64,
    pub error: Option<String>,
}
struct Shared {
    playing: AtomicBool,
    ready_epoch: AtomicU64,
    epoch: AtomicU64,
    index: AtomicUsize,
    position: AtomicU64,
    rate: AtomicU32,
    source_rate: AtomicU32,
    underruns: AtomicU64,
    opens: AtomicU64,
    ended: AtomicBool,
    running: AtomicBool,
    meter_generation: AtomicU64,
    device: Mutex<String>,
    error: Mutex<Option<String>>,
    dsp: SharedDsp,
    spectrum: [AtomicU32; BINS],
}
enum Command {
    Load(Vec<QueueTrack>, usize, f64, u64),
    Device(Option<String>, u64),
    Shutdown,
}
#[derive(Clone)]
pub struct Engine {
    tx: Sender<Command>,
    shared: Arc<Shared>,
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
            underruns: AtomicU64::new(0),
            opens: AtomicU64::new(0),
            ended: AtomicBool::new(true),
            running: AtomicBool::new(true),
            meter_generation: AtomicU64::new(0),
            device: Mutex::new(String::new()),
            error: Mutex::new(None),
            dsp: SharedDsp::default(),
            spectrum: std::array::from_fn(|_| AtomicU32::new(0)),
        });
        let (tx, rx) = mpsc::channel();
        let inner = shared.clone();
        thread::Builder::new()
            .name("lumen-decode".into())
            .spawn(move || run_worker(rx, inner))
            .expect("audio worker");
        Self { tx, shared }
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
    pub fn set_dsp(&self, s: &DspSettings) -> Result<()> {
        self.shared.dsp.set(s)
    }
    pub fn set_device(&self, id: Option<String>) -> Result<()> {
        self.shared.ready_epoch.store(u64::MAX, Release);
        let epoch = self
            .shared
            .epoch
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
            + 1;
        self.tx.send(Command::Device(id, epoch))?;
        Ok(())
    }
    pub fn spectrum(&self) -> Vec<f32> {
        self.shared
            .spectrum
            .iter()
            .map(|a| f32::from_bits(a.load(Relaxed)))
            .collect()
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
            backend: if cfg!(target_os = "macos") {
                "CoreAudio · Shared"
            } else if cfg!(target_os = "windows") {
                "WASAPI · Shared"
            } else {
                "CPAL · Shared"
            }
            .into(),
            underruns: self.shared.underruns.load(Relaxed),
            stream_opens: self.shared.opens.load(Relaxed),
            error: self.shared.error.lock().unwrap().clone(),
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
fn open_stream(
    id: Option<&str>,
    shared: Arc<Shared>,
    consumer: rtrb::Consumer<AudioFrame>,
    meter: rtrb::Producer<f32>,
) -> Result<Stream> {
    let host = cpal::default_host();
    let device = match id {
        Some(id) => host
            .device_by_id(&id.parse()?)
            .context("Output device unavailable")?,
        None => host.default_output_device().context("No output device")?,
    };
    let config = device.default_output_config()?;
    let rate = config.sample_rate();
    let name = device.description()?.name().to_owned();
    shared.rate.store(rate, Release);
    *shared.device.lock().unwrap() = name;
    let stream = match config.sample_format() {
        SampleFormat::F32 => {
            build_stream::<f32>(&device, config.into(), shared.clone(), consumer, meter)
        }
        SampleFormat::F64 => {
            build_stream::<f64>(&device, config.into(), shared.clone(), consumer, meter)
        }
        SampleFormat::I16 => {
            build_stream::<i16>(&device, config.into(), shared.clone(), consumer, meter)
        }
        SampleFormat::I32 => {
            build_stream::<i32>(&device, config.into(), shared.clone(), consumer, meter)
        }
        other => Err(anyhow!("Unsupported device format: {other:?}")),
    }?;
    stream.play()?;
    shared.opens.fetch_add(1, Relaxed);
    Ok(stream)
}
fn build_stream<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    shared: Arc<Shared>,
    mut consumer: rtrb::Consumer<AudioFrame>,
    mut meter: rtrb::Producer<f32>,
) -> Result<Stream> {
    let channels = config.channels as usize;
    let mut dsp = Dsp::new(config.sample_rate);
    let errors = shared.clone();
    Ok(device.build_output_stream(
        config,
        move |output: &mut [T], _: &cpal::OutputCallbackInfo| {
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
                        sample = dsp.process(f.samples, f.rg, &shared.dsp);
                        shared.index.store(f.index, Relaxed);
                        shared.position.store(f.position + 1, Relaxed);
                        shared.source_rate.store(f.source_rate, Relaxed);
                    } else if shared.epoch.load(Acquire) != epoch {
                        // Control changed while this frame was being rendered.
                    } else if shared.ended.load(Acquire) {
                        shared.playing.store(false, Release);
                    } else {
                        underrun = true;
                    }
                }
                let mono = (sample[0] + sample[1]) * 0.5;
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
            }
        },
        move |error| {
            // Error callbacks are outside the real-time render closure.
            *errors.error.lock().unwrap() = Some(error.to_string());
            errors.playing.store(false, Release);
        },
        None,
    )?)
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
    rg: ReplayGain,
}
struct PlaybackSource {
    tracks: Vec<QueueTrack>,
    next_index: usize,
    decoder: Option<Decoder>,
    converter: Option<GaplessResampler>,
    converter_base: u64,
    output_cursor: u64,
    markers: VecDeque<Marker>,
    rate: u32,
    epoch: u64,
    seek_frames: u64,
    seek_seconds: f64,
}
impl PlaybackSource {
    fn new(tracks: Vec<QueueTrack>, index: usize, seek: f64, rate: u32, epoch: u64) -> Self {
        Self {
            tracks,
            next_index: index,
            decoder: None,
            converter: None,
            converter_base: 0,
            output_cursor: 0,
            markers: VecDeque::new(),
            rate,
            epoch,
            seek_frames: 0,
            seek_seconds: seek,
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
                    position: self.output_cursor.saturating_sub(m.at) + m.offset,
                    source_rate: m.source_rate,
                    rg: m.rg,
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
                let decoder = Decoder::open(&self.tracks[self.next_index].path)?;
                if self
                    .converter
                    .as_ref()
                    .is_some_and(|r| r.input_rate != decoder.sample_rate)
                {
                    let mut old = self.converter.take().unwrap();
                    let tail = old.finish()?;
                    self.converter_base += old.target_frames();
                    if !tail.is_empty() {
                        return Ok(Some(self.tag(tail)));
                    }
                }
                if self.converter.is_none() {
                    self.converter = Some(GaplessResampler::new(decoder.sample_rate, self.rate)?);
                }
                let at = self.converter_base + self.converter.as_ref().unwrap().target_frames();
                self.markers.push_back(Marker {
                    at,
                    index: self.next_index,
                    offset: (self.seek_seconds * self.rate as f64).round() as u64,
                    source_rate: decoder.sample_rate,
                    rg: self.tracks[self.next_index].replay_gain,
                });
                self.seek_frames = (self.seek_seconds * decoder.sample_rate as f64).round() as u64;
                self.seek_seconds = 0.;
                self.decoder = Some(decoder);
                self.next_index += 1;
            }
            match self.decoder.as_mut().unwrap().next_stereo()? {
                Some(pcm) => {
                    let skip = self.seek_frames.min(pcm.len() as u64) as usize;
                    self.seek_frames -= skip as u64;
                    let output = self.converter.as_mut().unwrap().push(&pcm[skip..])?;
                    if !output.is_empty() {
                        return Ok(Some(self.tag(output)));
                    }
                }
                None => {
                    self.decoder = None;
                }
            }
        }
    }
}
fn run_worker(rx: Receiver<Command>, shared: Arc<Shared>) {
    let mut stream = None;
    let mut producer = None;
    let mut source: Option<PlaybackSource> = None;
    let mut pending = VecDeque::new();
    let mut device = None;
    let mut loaded: Option<Vec<QueueTrack>> = None;
    let mut production_epoch = 0;
    let mut primed_frames = 0;
    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                Command::Shutdown => return,
                Command::Device(id, epoch) => {
                    device = id;
                    shared.meter_generation.fetch_add(1, Release);
                    stream = None;
                    producer = None;
                    shared.ready_epoch.store(u64::MAX, Release);
                    production_epoch = epoch;
                    primed_frames = 0;
                    if let Some(tracks) = loaded.as_ref() {
                        let index = shared.index.load(Relaxed).min(tracks.len() - 1);
                        let position =
                            shared.position.load(Relaxed) as f64 / shared.rate.load(Relaxed) as f64;
                        source = Some(PlaybackSource::new(
                            tracks.clone(),
                            index,
                            position,
                            shared.rate.load(Relaxed),
                            epoch,
                        ));
                        shared.ended.store(false, Release);
                    }
                    pending.clear();
                }
                Command::Load(tracks, index, seek, epoch) => {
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
                    source = Some(PlaybackSource::new(
                        tracks,
                        index,
                        seek,
                        shared.rate.load(Relaxed),
                        epoch,
                    ));
                    pending.clear();
                }
            }
        }
        if stream.is_none() && source.is_some() {
            let (p, c) = rtrb::RingBuffer::new(RING_FRAMES);
            let (meter_tx, mut meter_rx) = rtrb::RingBuffer::new(8192);
            match open_stream(device.as_deref(), shared.clone(), c, meter_tx) {
                Ok(s) => {
                    let rate = shared.rate.load(Relaxed);
                    if let Some(src) = source.as_mut() {
                        src.rate = rate;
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
                Err(e) => {
                    *shared.error.lock().unwrap() = Some(e.to_string());
                    shared.playing.store(false, Release);
                    source = None;
                }
            }
        }
        if let Some(p) = producer.as_mut() {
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
                        source = None;
                        shared.ended.store(true, Release);
                        break;
                    }
                    Err(e) => {
                        *shared.error.lock().unwrap() = Some(e.to_string());
                        source = None;
                        shared.ended.store(true, Release);
                        break;
                    }
                }
            }
            if production_epoch == shared.epoch.load(Acquire)
                && (primed_frames >= 4096 || (shared.ended.load(Acquire) && primed_frames > 0))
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
    fn stale_callback_cannot_discard_future_seek_frames() {
        let (mut p, mut c) = rtrb::RingBuffer::new(8);
        let frame = |epoch| AudioFrame {
            samples: [0.1; 2],
            epoch,
            index: 0,
            position: 0,
            source_rate: 48000,
            rg: ReplayGain::default(),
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
