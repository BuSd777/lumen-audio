//! ReplayGain 2: BS.1770 gated integrated loudness, reference -18 LUFS.
//! EBU R128 uses the same measurement with a -23 LUFS target.
use crate::{decoder::Decoder, dsp::ReplayGain, region::AudioRegion};
use anyhow::{Result, ensure};
use ebur128::{EbuR128, Mode};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoudnessResult {
    pub integrated_lufs: Option<f64>,
    pub true_peak: f64,
    pub frames: u64,
    pub sample_rate: u32,
    pub gain: ReplayGain,
}
pub struct Measurement {
    pub result: LoudnessResult,
    meter: EbuR128,
}
pub fn analyze(
    path: &Path,
    region: Option<AudioRegion>,
    cancel: &AtomicBool,
) -> Result<Measurement> {
    let mut decoder = Decoder::open(path)?;
    let rate = decoder.sample_rate;
    let mut meter = EbuR128::new(decoder.channels, rate, Mode::I | Mode::TRUE_PEAK)?;
    let start = region.map_or(0, |r| r.start(rate));
    let end = region.and_then(|r| r.end(rate)).unwrap_or(u64::MAX);
    let mut cursor = 0_u64;
    let mut frames = 0;
    while let Some(pcm) = decoder.next_stereo()? {
        ensure!(!cancel.load(Ordering::Acquire), "Loudness scan cancelled");
        let lo = start.saturating_sub(cursor).min(pcm.len() as u64) as usize;
        let hi = end.saturating_sub(cursor).min(pcm.len() as u64) as usize;
        cursor += pcm.len() as u64;
        if hi > lo {
            let interleaved: Vec<_> = if decoder.channels == 1 {
                pcm[lo..hi].iter().map(|v| v[0]).collect()
            } else {
                pcm[lo..hi].iter().flatten().copied().collect()
            };
            meter.add_frames_f32(&interleaved)?;
            frames += (hi - lo) as u64;
        }
        if cursor >= end {
            break;
        }
    }
    ensure!(frames > 0, "Empty audio region");
    let lufs = meter
        .loudness_global()?
        .is_finite()
        .then(|| meter.loudness_global().unwrap());
    let peak = if decoder.channels == 1 {
        meter.true_peak(0)?
    } else {
        meter.true_peak(0)?.max(meter.true_peak(1)?)
    };
    Ok(Measurement {
        result: LoudnessResult {
            integrated_lufs: lufs,
            true_peak: peak,
            frames,
            sample_rate: rate,
            gain: ReplayGain {
                track_db: lufs.map(|l| (-18. - l) as f32),
                track_peak: Some(peak as f32),
                ..Default::default()
            },
        },
        meter,
    })
}
/// Album loudness is gated energy across tracks, never an average of dB gains.
pub fn album(measurements: &mut [Measurement]) -> Result<()> {
    let lufs = EbuR128::loudness_global_multiple(measurements.iter().map(|m| &m.meter))?;
    let peak = measurements
        .iter()
        .map(|m| m.result.true_peak)
        .fold(0., f64::max);
    for m in measurements {
        m.result.gain.album_db = lufs.is_finite().then_some((-18. - lufs) as f32);
        m.result.gain.album_peak = Some(peak as f32);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mono_calibration_and_intersample_true_peak() {
        let root = tempfile::tempdir().unwrap();
        let make = |name: &str, hz: f32, phase: f32| {
            let path = root.path().join(name);
            let mut writer = hound::WavWriter::create(
                &path,
                hound::WavSpec {
                    channels: 1,
                    sample_rate: 48000,
                    bits_per_sample: 32,
                    sample_format: hound::SampleFormat::Float,
                },
            )
            .unwrap();
            let mut peak = 0_f32;
            for i in 0..3 * 48000 {
                let sample = 0.1
                    * (std::f64::consts::TAU * f64::from(hz) * f64::from(i) / 48000.
                        + f64::from(phase))
                    .sin() as f32;
                peak = peak.max(sample.abs());
                writer.write_sample(sample).unwrap();
            }
            writer.finalize().unwrap();
            (
                analyze(&path, None, &AtomicBool::new(false))
                    .unwrap()
                    .result,
                peak,
            )
        };
        let (mono, _) = make("mono.wav", 1000., 0.);
        assert!((mono.integrated_lufs.unwrap() + 23.01).abs() < 0.15);
        let (intersample, sample_peak) =
            make("intersample.wav", 12000., std::f32::consts::FRAC_PI_4);
        assert!(intersample.true_peak > f64::from(sample_peak) * 1.25);
        assert!((intersample.true_peak - 0.1).abs() < 0.01);
    }
    #[test]
    fn reference_sine_gain_album_gating_and_silence() {
        let root = tempfile::tempdir().unwrap();
        let make = |name: &str, amplitude: f32| {
            let path = root.path().join(name);
            let mut w = hound::WavWriter::create(
                &path,
                hound::WavSpec {
                    channels: 2,
                    sample_rate: 48000,
                    bits_per_sample: 32,
                    sample_format: hound::SampleFormat::Float,
                },
            )
            .unwrap();
            for i in 0..48000 * 3 {
                let v = amplitude * (std::f32::consts::TAU * 1000. * i as f32 / 48000.).sin();
                w.write_sample(v).unwrap();
                w.write_sample(v).unwrap();
            }
            w.finalize().unwrap();
            path
        };
        let cancel = AtomicBool::new(false);
        let mut m = vec![
            analyze(&make("a.wav", 0.1), None, &cancel).unwrap(),
            analyze(&make("b.wav", 0.05), None, &cancel).unwrap(),
        ];
        assert!((m[0].result.integrated_lufs.unwrap() + 20.).abs() < 0.15);
        assert!((m[0].result.true_peak - 0.1).abs() < 0.002);
        assert!(
            (m[1].result.gain.track_db.unwrap() - m[0].result.gain.track_db.unwrap() - 6.0206)
                .abs()
                < 0.02
        );
        album(&mut m).unwrap();
        assert_eq!(m[0].result.gain.album_db, m[1].result.gain.album_db);
        assert!((m[0].result.gain.album_db.unwrap() - 4.04).abs() < 0.2);
        let silence = analyze(&make("silence.wav", 0.), None, &cancel).unwrap();
        assert!(silence.result.integrated_lufs.is_none());
        assert!(silence.result.gain.track_db.is_none());
        assert!(analyze(&make("cancel.wav", 0.1), None, &AtomicBool::new(true)).is_err());
    }
}
