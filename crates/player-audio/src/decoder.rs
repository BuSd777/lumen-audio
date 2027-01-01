use anyhow::{Context, Result, anyhow, ensure};
use std::{fs::File, path::Path};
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

pub struct Decoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    pub sample_rate: u32,
    scratch: Vec<f32>,
    trim: Option<crate::mp4_trim::Trim>,
    packet_trim: bool,
    opus_delay: u64,
}
impl Decoder {
    pub fn open(path: &Path) -> Result<Self> {
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
            hint.with_extension(ext);
        }
        let source = MediaSourceStream::new(
            Box::new(File::open(path).with_context(|| format!("Cannot open {}", path.display()))?),
            Default::default(),
        );
        let format = symphonia::default::get_probe().probe(
            &hint,
            source,
            FormatOptions::default(),
            MetadataOptions::default(),
        )?;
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
        let decoder =
            codecs.make_audio_decoder(params, &AudioDecoderOptions::default().gapless(true))?;
        let sample_rate = params.sample_rate.context("Unknown sample rate")?;
        let track_id = track.id;
        let is_mp4 = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "m4a" | "mp4" | "alac"));
        let trim = if is_mp4 && track.delay.unwrap_or(0) == 0 {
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
            scratch: vec![],
            trim,
            packet_trim,
            opus_delay,
        })
    }
    /// Bounded packet decode; delay/padding is trimmed by Symphonia's gapless decoder.
    pub fn next_stereo(&mut self) -> Result<Option<Vec<[f32; 2]>>> {
        loop {
            if self.trim.is_some_and(|t| t.frames == 0) {
                return Ok(None);
            }
            let Some(packet) = self.format.next_packet()? else {
                return Ok(None);
            };
            if packet.track_id != self.track_id {
                continue;
            }
            let audio = match self.decoder.decode(&packet) {
                Ok(a) => a,
                Err(Error::DecodeError(e)) => return Err(anyhow!("Corrupt audio packet: {e}")),
                Err(e) => return Err(e.into()),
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
pub fn decode_file(path: &Path) -> Result<(u32, Vec<[f32; 2]>)> {
    let mut decoder = Decoder::open(path)?;
    let mut pcm = Vec::new();
    while let Some(packet) = decoder.next_stereo()? {
        pcm.extend(packet);
    }
    Ok((decoder.sample_rate, pcm))
}
