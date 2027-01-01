//! Native Rust PCM/FLAC encoders; optional local ffmpeg is a separate opt-in.
use anyhow::{Result, ensure};
use flacenc::{component::BitRepr, error::Verify};
use std::{
    fs::{File, OpenOptions},
    io::Write,
    path::Path,
};

pub fn wav(path: &Path, rate: u32, bits: u8, pcm: &[[f32; 2]]) -> Result<()> {
    ensure!(matches!(bits, 16 | 24), "Choose 16 or 24 bit PCM");
    let file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let mut writer = hound::WavWriter::new(
        std::io::BufWriter::new(file),
        hound::WavSpec {
            channels: 2,
            sample_rate: rate,
            bits_per_sample: u16::from(bits),
            sample_format: hound::SampleFormat::Int,
        },
    )?;
    let scale = (1_i64 << (bits - 1)) as f64;
    for v in pcm.iter().flatten() {
        writer.write_sample((f64::from(*v) * scale).round().clamp(-scale, scale - 1.) as i32)?;
    }
    writer.finalize()?;
    File::open(path)?.sync_all()?;
    Ok(())
}
pub fn flac(path: &Path, rate: u32, bits: u8, pcm: &[[f32; 2]]) -> Result<()> {
    ensure!(matches!(bits, 16 | 24), "Choose 16 or 24 bit FLAC");
    let scale = (1_i64 << (bits - 1)) as f64;
    let samples: Vec<_> = pcm
        .iter()
        .flatten()
        .map(|v| (f64::from(*v) * scale).round().clamp(-scale, scale - 1.) as i32)
        .collect();
    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|(_, e)| anyhow::anyhow!("FLAC configuration: {e:?}"))?;
    let source =
        flacenc::source::MemSource::from_samples(&samples, 2, bits as usize, rate as usize);
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|e| anyhow::anyhow!("FLAC encoding: {e}"))?;
    let mut sink = flacenc::bitsink::ByteSink::new();
    stream.write(&mut sink)?;
    let mut bytes = sink.as_slice().to_vec();
    // RFC 9639 §8.2: the short final block is excluded from the minimum.
    // This encoder emits fixed-size frame numbering, so both declared block
    // sizes must describe the configured block, even for a one-frame file.
    let block_size = u16::try_from(config.block_size)?.to_be_bytes();
    bytes[8..10].copy_from_slice(&block_size);
    bytes[10..12].copy_from_slice(&block_size);
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(())
}
pub fn opus(path: &Path, rate: u32, kbps: u32, pcm: &[[f32; 2]]) -> Result<()> {
    let mut converter = crate::resample::GaplessResampler::new(rate, 48000)?;
    let mut converted = converter.push(pcm)?;
    converted.extend(converter.finish()?);
    let interleaved: Vec<_> = converted.iter().flatten().copied().collect();
    let mut encoder = opus_pure::OpusEncoder::new(48000, 2, opus_pure::Application::Audio)?;
    encoder.bitrate_bps = (kbps * 1000) as i32;
    let file = OpenOptions::new().write(true).create_new(true).open(path)?;
    encoder.encode_ogg(&interleaved, std::io::BufWriter::new(file))?;
    File::open(path)?.sync_all()?;
    Ok(())
}
pub fn vorbis(path: &Path, rate: u32, kbps: u32, pcm: &[[f32; 2]]) -> Result<()> {
    use oxivorbis::{Bitrate, BitrateMode, Channels, Options, SampleRate};
    let rate =
        SampleRate::new(rate).ok_or_else(|| anyhow::anyhow!("Unsupported Vorbis sample rate"))?;
    let bitrate = Bitrate::new(BitrateMode::Average {
        kbps,
        min_kbps: None,
        max_kbps: None,
    });
    let interleaved: Vec<_> = pcm.iter().flatten().copied().collect();
    let bytes = oxivorbis::encode_f32_with_bitrate(
        &interleaved,
        rate,
        Channels::STEREO,
        &Options::default(),
        &bitrate,
    )
    .map_err(|e| anyhow::anyhow!("Vorbis encoding: {e:?}"))?;
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(())
}
