use rustfft::{Fft, FftPlanner, num_complex::Complex};
use std::sync::Arc;
pub const FFT_SIZE: usize = 2048;
pub const BINS: usize = 96;
pub struct Spectrum {
    fft: Arc<dyn Fft<f32>>,
    buffer: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    history: Vec<f32>,
    cursor: usize,
}
impl Default for Spectrum {
    fn default() -> Self {
        Self::new()
    }
}
impl Spectrum {
    pub fn new() -> Self {
        let fft = FftPlanner::<f32>::new().plan_fft_forward(FFT_SIZE);
        let scratch = vec![Complex::default(); fft.get_inplace_scratch_len()];
        Self {
            fft,
            scratch,
            buffer: vec![Complex::default(); FFT_SIZE],
            history: vec![0.; FFT_SIZE],
            cursor: 0,
        }
    }
    pub fn push(&mut self, sample: f32) {
        self.history[self.cursor] = sample;
        self.cursor = (self.cursor + 1) % FFT_SIZE;
    }
    pub fn analyze(&mut self, rate: u32) -> [f32; BINS] {
        for i in 0..FFT_SIZE {
            self.buffer[i] = Complex::new(
                self.history[(self.cursor + i) % FFT_SIZE]
                    * (0.5
                        - 0.5 * (std::f32::consts::TAU * i as f32 / (FFT_SIZE - 1) as f32).cos()),
                0.,
            );
        }
        self.fft
            .process_with_scratch(&mut self.buffer, &mut self.scratch);
        std::array::from_fn(|i| {
            let low = (20. * 1000_f32.powf(i as f32 / BINS as f32) * FFT_SIZE as f32 / rate as f32)
                .floor() as usize;
            let high = (20. * 1000_f32.powf((i + 1) as f32 / BINS as f32) * FFT_SIZE as f32
                / rate as f32)
                .ceil() as usize;
            let peak = self.buffer
                [low.clamp(1, FFT_SIZE / 2 - 1)..high.max(low + 1).min(FFT_SIZE / 2)]
                .iter()
                .map(|v| v.norm() * 4. / FFT_SIZE as f32)
                .fold(0_f32, f32::max);
            ((20. * peak.max(1e-6).log10() + 84.) / 84.).clamp(0., 1.)
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fft_finds_test_tone() {
        let mut fft = Spectrum::new();
        for i in 0..FFT_SIZE {
            fft.push((std::f32::consts::TAU * 1000. * i as f32 / 48000.).sin());
        }
        let s = fft.analyze(48000);
        let max = s
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        let f = 20. * 1000_f32.powf(max as f32 / BINS as f32);
        assert!((850. ..1100.).contains(&f));
    }
}
