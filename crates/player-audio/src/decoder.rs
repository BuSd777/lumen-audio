use anyhow::{Context, Result, anyhow, ensure};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Stdio},
    sync::RwLock,
};
use symphonia::core::{
    codecs::{
        audio::{AudioDecoder, AudioDecoderOptions},
        registry::CodecRegistry,
    },
    common::Tier,
    errors::Error,
    formats::{FormatOptions, FormatReader, TrackType, probe::Hint},
    io::MediaSourceStream,
    meta::MetadataOptions,
};
use symphonia_opus::OpusDecoder;

struct NativeDecoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    pub sample_rate: u32,
    pub channels: u32,
    pub bit_depth: Option<u32>,
    scratch: Vec<f32>,
    trim: Option<crate::mp4_trim::Trim>,
    packet_trim: bool,
    opus_delay: u64,
    expected_frames: Option<u64>,
    emitted: u64,
}
impl NativeDecoder {
    pub fn open(path: &Path) -> Result<Self> {
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
            hint.with_extension(ext);
        }
        let remote = path
            .to_str()
            .is_some_and(|s| s.starts_with("http://") || s.starts_with("https://"));
        let source = if remote {
            let (source, ext) = crate::network::NetworkSource::open(path.to_str().unwrap())?;
            if !ext.is_empty() {
                hint.with_extension(&ext);
            }
            MediaSourceStream::new(Box::new(source), Default::default())
        } else {
            let file =
                File::open(path).with_context(|| format!("Cannot open {}", path.display()))?;
            MediaSourceStream::new(Box::new(file), Default::default())
        };
        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                source,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .context("Audio format probe")?;
        let track = format
            .default_track(TrackType::Audio)
            .context("No audio track")?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .context("No audio parameters")?;
        let mut codecs = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut codecs);
        codecs.register_audio_decoder_at_tier::<OpusDecoder>(Tier::Fallback);
        let packet_trim = params.codec == symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;
        let decoder = codecs
            .make_audio_decoder(params, &AudioDecoderOptions::default().gapless(true))
            .context("Create audio decoder")?;
        let sample_rate = params.sample_rate.context("Unknown sample rate")?;
        let channels = params.channels.as_ref().map_or(2, |c| c.count() as u32);
        let bit_depth = params.bits_per_sample;
        let track_id = track.id;
        let expected_frames =
            if params.codec == symphonia::core::codecs::audio::well_known::CODEC_ID_FLAC {
                track.num_frames.filter(|n| *n > 0)
            } else {
                None
            };
        let is_mp4 = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "m4a" | "mp4" | "alac"));
        let trim = if !remote && is_mp4 && track.delay.unwrap_or(0) == 0 {
            crate::mp4_trim::read(path, track_id, sample_rate)?
        } else {
            None
        };
        let opus_delay = if packet_trim {
            u64::from(track.delay.unwrap_or(0))
        } else {
            0
        };
        Ok(Self {
            format,
            decoder,
            track_id,
            sample_rate,
            channels,
            bit_depth,
            scratch: vec![],
            trim,
            packet_trim,
            opus_delay,
            expected_frames,
            emitted: 0,
        })
    }
    /// Bounded packet decode; delay/padding is trimmed by Symphonia's gapless decoder.
    pub fn next_stereo(&mut self) -> Result<Option<Vec<[f32; 2]>>> {
        loop {
            if self.expected_frames == Some(self.emitted) {
                return Ok(None);
            }
            if self.trim.is_some_and(|t| t.frames == 0) {
                return Ok(None);
            }
            let Some(packet) = self.format.next_packet().with_context(|| {
                format!(
                    "Demux after {} PCM frames (expected {:?})",
                    self.emitted, self.expected_frames
                )
            })?
            else {
                return Ok(None);
            };
            if packet.track_id != self.track_id {
                continue;
            }
            let audio = match self.decoder.decode(&packet) {
                Ok(a) => a,
                Err(Error::DecodeError(e)) => return Err(anyhow!("Corrupt audio packet: {e}")),
                Err(e) => return Err(anyhow!("Decode after {} frames: {e}", self.emitted)),
            };
            ensure!(
                audio.spec().rate() == self.sample_rate,
                "Mid-stream sample rate change is unsupported"
            );
            let channels = audio.spec().channels().count();
            ensure!(
                (1..=2).contains(&channels),
                "Only mono/stereo sources are supported; multichannel needs an explicit downmix"
            );
            self.scratch.resize(audio.samples_interleaved(), 0.);
            audio.copy_to_slice_interleaved(&mut self.scratch);
            let (skip, take) = if let Some(trim) = self.trim.as_mut() {
                let skip = trim.skip.min(audio.frames() as u64) as usize;
                trim.skip -= skip as u64;
                let take = trim.frames.min((audio.frames() - skip) as u64) as usize;
                trim.frames -= take as u64;
                (skip, take)
            } else if self.packet_trim {
                let skip =
                    (packet.trim_start.get().max(self.opus_delay) as usize).min(audio.frames());
                self.opus_delay = self.opus_delay.saturating_sub(skip as u64);
                let end = (packet.trim_end.get() as usize).min(audio.frames() - skip);
                (skip, audio.frames() - skip - end)
            } else {
                (0, audio.frames())
            };
            if take == 0 {
                continue;
            }
            self.emitted += take as u64;
            let result = self
                .scratch
                .chunks_exact(channels)
                .skip(skip)
                .take(take)
                .map(|s| [s[0], *s.get(1).unwrap_or(&s[0])])
                .collect();
            return Ok(Some(result));
        }
    }
}
static EXTERNAL_DECODER: RwLock<Option<PathBuf>> = RwLock::new(None);
pub fn set_external_decoder(path: Option<PathBuf>) -> Result<()> {
    ensure!(
        path.as_ref().is_none_or(|p| p.is_absolute() && p.is_file()),
        "External decoder must be an existing absolute executable path"
    );
    *EXTERNAL_DECODER.write().unwrap() = path;
    Ok(())
}
struct ExternalDecoder {
    child: Child,
    stdout: ChildStdout,
}
impl Drop for ExternalDecoder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
pub struct Decoder {
    pub bit_depth: Option<u32>,
    native: Option<NativeDecoder>,
    external: Option<ExternalDecoder>,
    wavpack: std::vec::IntoIter<[f32; 2]>,
    pub sample_rate: u32,
    pub channels: u32,
}
impl Decoder {
    pub fn open(path: &Path) -> Result<Self> {
        match Self::open_native(path) {
            Ok(decoder) => Ok(decoder),
            Err(original) => {
                if path
                    .to_str()
                    .is_some_and(|s| s.starts_with("http://") || s.starts_with("https://"))
                {
                    return Err(original);
                }
                let ffmpeg = EXTERNAL_DECODER.read().unwrap().clone();
                let Some(ffmpeg) = ffmpeg else {
                    return Err(original);
                };
                let mut child = Command::new(ffmpeg)
                    .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-i"])
                    .arg(path)
                    .args([
                        "-map", "0:a:0", "-vn", "-ac", "2", "-ar", "48000", "-f", "f32le", "pipe:1",
                    ])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                    .with_context(|| {
                        format!(
                            "Native decoding failed ({original}); external decoder could not start"
                        )
                    })?;
                let stdout = child
                    .stdout
                    .take()
                    .context("External decoder has no PCM pipe")?;
                Ok(Self {
                    native: None,
                    external: Some(ExternalDecoder { child, stdout }),
                    wavpack: vec![].into_iter(),
                    bit_depth: None,
                    sample_rate: 48000,
                    channels: 2,
                })
            }
        }
    }
    fn open_native(path: &Path) -> Result<Self> {
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("wv"))
        {
            let bytes = std::fs::read(path)?;
            let mut length = 0;
            while bytes.get(length..length + 4) == Some(b"wvpk") {
                ensure!(bytes.len() - length >= 32, "Truncated WavPack header");
                let size = u32::from_le_bytes(bytes[length + 4..length + 8].try_into().unwrap())
                    as usize
                    + 8;
                ensure!(
                    size >= 32 && size <= bytes.len() - length,
                    "Truncated WavPack block"
                );
                length += size;
            }
            ensure!(
                length == bytes.len()
                    || bytes[length..].starts_with(b"APETAGEX")
                    || bytes[length..].starts_with(b"TAG"),
                "Unexpected data between WavPack blocks"
            );
            let bytes = &bytes[..length];
            wavicle::StreamInfo::scan(bytes).map_err(|e| anyhow!("WavPack stream: {e}"))?;
            let stream = wavicle::decode_stream(bytes).map_err(|e| {
                anyhow!("Native WavPack: {e}; hybrid/DSD/legacy need an optional external decoder")
            })?;
            ensure!(
                (1..=2).contains(&stream.channels),
                "Unsupported WavPack channel count"
            );
            let scale = 2_f64.powi(stream.bits_per_sample as i32 - 1);
            let sample = |v: i32| {
                if stream.is_float {
                    f32::from_bits(v as u32)
                } else {
                    (f64::from(v) / scale) as f32
                }
            };
            let pcm: Vec<_> = stream
                .samples
                .chunks_exact(stream.channels as usize)
                .map(|v| [sample(v[0]), sample(*v.get(1).unwrap_or(&v[0]))])
                .collect();
            return Ok(Self {
                native: None,
                external: None,
                wavpack: pcm.into_iter(),
                bit_depth: (!stream.is_float).then_some(stream.bits_per_sample),
                sample_rate: stream.sample_rate,
                channels: stream.channels,
            });
        }
        let native = NativeDecoder::open(path)?;
        let sample_rate = native.sample_rate;
        let channels = native.channels;
        let bit_depth = native.bit_depth;
        Ok(Self {
            bit_depth,
            native: Some(native),
            external: None,
            wavpack: vec![].into_iter(),
            sample_rate,
            channels,
        })
    }
    pub fn uses_external(&self) -> bool {
        self.external.is_some()
    }
    pub fn next_stereo(&mut self) -> Result<Option<Vec<[f32; 2]>>> {
        if let Some(native) = self.native.as_mut() {
            return native.next_stereo();
        }
        if let Some(external) = self.external.as_mut() {
            let mut bytes = vec![0_u8; 4096 * 8];
            let mut count = 0;
            while count < bytes.len() {
                let n = external.stdout.read(&mut bytes[count..])?;
                if n == 0 {
                    break;
                }
                count += n;
            }
            ensure!(
                count % 8 == 0,
                "External decoder returned incomplete PCM frames"
            );
            if count == 0 {
                ensure!(external.child.wait()?.success(), "External decoder failed");
                return Ok(None);
            }
            let pcm = bytes[..count]
                .as_chunks::<8>()
                .0
                .iter()
                .map(|v| {
                    [
                        f32::from_le_bytes(v[..4].try_into().unwrap()),
                        f32::from_le_bytes(v[4..].try_into().unwrap()),
                    ]
                })
                .collect();
            return Ok(Some(pcm));
        }
        let block: Vec<_> = self.wavpack.by_ref().take(4096).collect();
        Ok((!block.is_empty()).then_some(block))
    }
}
pub fn decode_file(path: &Path) -> Result<(u32, Vec<[f32; 2]>)> {
    let mut decoder = Decoder::open(path)?;
    let mut pcm = Vec::new();
    while let Some(packet) = decoder.next_stereo()? {
        pcm.extend(packet);
    }
    Ok((decoder.sample_rate, pcm))
}

/// A bounded virtual track, retaining the unread packet tail for a contiguous
/// track in the same CUE image. No seek, decoder reset or padding at that boundary.
pub struct SegmentDecoder {
    decoder: Decoder,
    pub sample_rate: u32,
    pub channels: u32,
    region: crate::region::AudioRegion,
    cursor: u64,
    pending: Vec<[f32; 2]>,
    pre: u64,
    post: u64,
}
impl SegmentDecoder {
    pub fn bit_depth(&self) -> Option<u32> {
        self.decoder.bit_depth
    }
    pub fn open(path: &Path, region: Option<crate::region::AudioRegion>) -> Result<Self> {
        let decoder = Decoder::open(path)?;
        let sample_rate = decoder.sample_rate;
        let channels = decoder.channels;
        let mut s = Self {
            decoder,
            sample_rate,
            channels,
            region: Default::default(),
            cursor: 0,
            pending: vec![],
            pre: 0,
            post: 0,
        };
        s.set_region(region.unwrap_or_default());
        Ok(s)
    }
    pub fn uses_external(&self) -> bool {
        self.decoder.uses_external()
    }
    pub fn set_region(&mut self, region: crate::region::AudioRegion) {
        self.region = region;
        self.pre = region.pregap_cd * u64::from(self.sample_rate) / 75;
        self.post = region.postgap_cd * u64::from(self.sample_rate) / 75;
    }
    pub fn next_stereo(&mut self) -> Result<Option<Vec<[f32; 2]>>> {
        if self.pre > 0 {
            let n = self.pre.min(4096);
            self.pre -= n;
            return Ok(Some(vec![[0.; 2]; n as usize]));
        }
        loop {
            let end = self.region.end(self.sample_rate).unwrap_or(u64::MAX);
            if self.cursor >= end {
                break;
            }
            let pcm = if self.pending.is_empty() {
                let Some(pcm) = self.decoder.next_stereo()? else {
                    break;
                };
                pcm
            } else {
                std::mem::take(&mut self.pending)
            };
            let skip = self
                .region
                .start(self.sample_rate)
                .saturating_sub(self.cursor)
                .min(pcm.len() as u64) as usize;
            let take = end
                .saturating_sub(self.cursor + skip as u64)
                .min((pcm.len() - skip) as u64) as usize;
            self.cursor += (skip + take) as u64;
            if skip + take < pcm.len() {
                self.pending.extend_from_slice(&pcm[skip + take..]);
            }
            if take > 0 {
                return Ok(Some(pcm[skip..skip + take].to_vec()));
            }
        }
        if self.post > 0 {
            let n = self.post.min(4096);
            self.post -= n;
            return Ok(Some(vec![[0.; 2]; n as usize]));
        }
        Ok(None)
    }
}
