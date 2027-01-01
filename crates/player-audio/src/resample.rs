use anyhow::{Result, ensure};
use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};
use std::collections::VecDeque;

/// Stateful SRC spans adjacent tracks at the same source rate. Only end-of-queue
/// or a source rate change flushes it. The algorithmic delay is removed once.
pub struct GaplessResampler {
    inner: Option<SincFixedIn<f32>>,
    pending: VecDeque<[f32; 2]>,
    pub input_rate: u32,
    output_rate: u32,
    input_frames: u64,
    output_frames: u64,
    delay: usize,
}
impl GaplessResampler {
    pub fn new(input_rate: u32, output_rate: u32) -> Result<Self> {
        ensure!(input_rate > 0 && output_rate > 0, "Invalid sample rate");
        let inner = if input_rate == output_rate {
            None
        } else {
            Some(SincFixedIn::new(
                output_rate as f64 / input_rate as f64,
                1.,
                SincInterpolationParameters {
                    sinc_len: 256,
                    f_cutoff: 0.95,
                    interpolation: SincInterpolationType::Cubic,
                    oversampling_factor: 256,
                    window: WindowFunction::BlackmanHarris2,
                },
                1024,
                2,
            )?)
        };
        let delay = inner.as_ref().map_or(0, Resampler::output_delay);
        Ok(Self {
            inner,
            pending: VecDeque::new(),
            input_rate,
            output_rate,
            input_frames: 0,
            output_frames: 0,
            delay,
        })
    }
    pub fn target_frames(&self) -> u64 {
        ((self.input_frames as f64 * self.output_rate as f64) / self.input_rate as f64).round()
            as u64
    }
    pub fn push(&mut self, frames: &[[f32; 2]]) -> Result<Vec<[f32; 2]>> {
        self.input_frames += frames.len() as u64;
        if self.inner.is_none() {
            self.output_frames += frames.len() as u64;
            return Ok(frames.to_vec());
        }
        self.pending.extend(frames);
        let mut output = Vec::new();
        while self.pending.len() >= 1024 {
            output.extend(self.process_chunk()?);
        }
        Ok(output)
    }
    fn process_chunk(&mut self) -> Result<Vec<[f32; 2]>> {
        let mut planes = vec![vec![0.; 1024]; 2];
        for i in 0..1024 {
            let frame = self.pending.pop_front().unwrap_or([0.; 2]);
            planes[0][i] = frame[0];
            planes[1][i] = frame[1];
        }
        let output = self
            .inner
            .as_mut()
            .expect("SRC present")
            .process(&planes, None)?;
        let mut result = Vec::with_capacity(output[0].len());
        for (&l, &r) in output[0].iter().zip(&output[1]) {
            if self.delay > 0 {
                self.delay -= 1;
            } else if self.output_frames < self.target_frames() {
                result.push([l, r]);
                self.output_frames += 1;
            }
        }
        Ok(result)
    }
    pub fn finish(&mut self) -> Result<Vec<[f32; 2]>> {
        let mut output = vec![];
        if self.inner.is_some() {
            while self.output_frames < self.target_frames() {
                output.extend(self.process_chunk()?);
            }
        }
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn src_exact_length_and_preserved_boundary() {
        let source: Vec<_> = (0..8820)
            .map(|i| [(std::f32::consts::TAU * 440. * i as f32 / 44100.).sin() * 0.1; 2])
            .collect();
        let mut all = GaplessResampler::new(44100, 48000).unwrap();
        let mut a = all.push(&source).unwrap();
        a.extend(all.finish().unwrap());
        let mut split = GaplessResampler::new(44100, 48000).unwrap();
        let mut b = split.push(&source[..4410]).unwrap();
        b.extend(split.push(&source[4410..]).unwrap());
        b.extend(split.finish().unwrap());
        assert_eq!(a.len(), 9600);
        assert_eq!(a, b);
        assert!((a[4800][0] - a[4799][0]).abs() < 0.01);
    }
    #[test]
    fn bypass_is_bit_exact() {
        let a = [[0.1, -0.2], [0.3, -0.4]];
        let mut r = GaplessResampler::new(48000, 48000).unwrap();
        assert_eq!(r.push(&a).unwrap(), a);
        assert!(r.finish().unwrap().is_empty());
    }
}
