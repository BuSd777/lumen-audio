//! Requested and effective output modes are separate. Exclusive is not a
//! certificate of bit-perfect output (hardware/OS capture is still required).
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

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
