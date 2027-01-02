//! Requested and effective output modes are separate. Exclusive is not a
//! certificate of bit-perfect output (hardware/OS capture is still required).
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

/// (container bits, valid bits, integer). Direct never silently reduces precision.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn exclusive_formats(bits: Option<u32>, direct: bool) -> Vec<(usize, usize, bool)> {
    let native = match bits {
        Some(16) => vec![(16, 16, true), (32, 16, true)],
        Some(24) => vec![(32, 24, true), (24, 24, true)],
        Some(32) => vec![(32, 32, true)],
        _ => vec![],
    };
    if direct {
        return native;
    }
    let mut formats = native;
    for f in [
        (32, 24, true),
        (24, 24, true),
        (16, 16, true),
        (32, 32, true),
        (32, 32, false),
    ] {
        if !formats.contains(&f) {
            formats.push(f);
        }
    }
    formats
}
/// Integer containers are left aligned, including 16/24 valid bits in 32-bit WASAPI.
#[cfg(any(target_os = "windows", test))]
pub(crate) fn integer_pcm(sample: f32, store: usize, valid: usize) -> [u8; 4] {
    let scale = (1_i64 << (valid - 1)) as f64;
    let sample = if sample.is_finite() {
        f64::from(sample)
    } else {
        0.
    };
    let value = (sample * scale).round().clamp(-scale, scale - 1.) as i64;
    ((value << (store - valid)) as i32).to_le_bytes()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OutputOptions {
    pub exclusive: bool,
    /// Bypass volume/EQ/RG/limiter and disallow crossfade. A matching rate is required.
    pub direct: bool,
    pub crossfade_seconds: f64,
    pub target_rate: Option<u32>,
    pub match_source_rate: bool,
    pub resample_only_down: bool,
    pub buffer_frames: Option<u32>,
}
impl OutputOptions {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.target_rate
                .is_none_or(|r| (8000..=384000).contains(&r)),
            "Invalid output sample rate"
        );
        ensure!(
            self.buffer_frames.is_none_or(|r| (128..=8192).contains(&r)),
            "Output buffer must be 128–8192 frames"
        );
        ensure!(
            self.crossfade_seconds.is_finite() && (0. ..=12.).contains(&self.crossfade_seconds),
            "Crossfade must be 0–12 seconds"
        );
        ensure!(
            !self.direct || (self.exclusive && self.crossfade_seconds == 0.),
            "Direct PCM requires exclusive output and crossfade off"
        );
        Ok(())
    }
}
#[cfg(target_os = "macos")]
pub(crate) mod macos;
#[cfg(target_os = "windows")]
pub(crate) mod wasapi;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_integer_precision_precedes_float_and_direct_refuses_downgrades() {
        assert_eq!(
            exclusive_formats(Some(16), true),
            vec![(16, 16, true), (32, 16, true)]
        );
        assert_eq!(
            exclusive_formats(Some(24), true),
            vec![(32, 24, true), (24, 24, true)]
        );
        assert!(exclusive_formats(None, true).is_empty());
        assert_eq!(
            exclusive_formats(Some(24), false).last(),
            Some(&(32, 32, false))
        );
    }
    #[test]
    fn integer_pcm_roundtrips_all_16_bit_values_and_24_bit_boundaries() {
        for value in i16::MIN..=i16::MAX {
            let sample = f32::from(value) / 32768.;
            let bytes = integer_pcm(sample, 16, 16);
            assert_eq!(i16::from_le_bytes([bytes[0], bytes[1]]), value);
            assert_eq!(
                i32::from_le_bytes(integer_pcm(sample, 32, 16)),
                i32::from(value) << 16
            );
        }
        for value in [
            -8388608, -8388607, -12345, -1, 0, 1, 12345, 8388606, 8388607,
        ] {
            let sample = value as f32 / 8388608.;
            assert_eq!(i32::from_le_bytes(integer_pcm(sample, 32, 24)), value << 8);
            let bytes = integer_pcm(sample, 24, 24);
            let restored = i32::from_le_bytes([0, bytes[0], bytes[1], bytes[2]]) >> 8;
            assert_eq!(restored, value);
        }
    }
    #[test]
    fn one_click_bypass_preserves_filter_curves_and_clears_every_transform() {
        let settings = crate::dsp::DspSettings {
            gains: vec![3.; 10],
            crossfeed: 0.4,
            tempo: 1.2,
            pitch_semitones: 2.,
            ..Default::default()
        };
        let clean = settings.without_processing();
        assert!(clean.transparent());
        assert_eq!(clean.gains, settings.gains);
        assert!(!settings.transparent());
    }
}
