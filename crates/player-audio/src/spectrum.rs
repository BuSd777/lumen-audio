use rustfft::{Fft, FftPlanner, num_complex::Complex};
use std::sync::Arc;
pub const FFT_SIZE: usize = 2048;
pub const BINS: usize = 96;
pub const WAVE_SAMPLES: usize = 256;
#[derive(serde::Serialize, Clone)]
pub struct VisualizerSignal {
    pub waveform: Vec<f32>,
    pub vu_peak: [f32; 2],
}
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
    // Latest contiguous PCM samples, without FFT reconstruction or decimation.
    pub fn waveform(&self) -> [f32; WAVE_SAMPLES] {
        std::array::from_fn(|i| {
            self.history[(self.cursor + FFT_SIZE - WAVE_SAMPLES + i) % FFT_SIZE]
        })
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
    fn waveform_preserves_signed_pcm_and_ring_order() {
        let mut spectrum = Spectrum::new();
        assert_eq!(spectrum.waveform(), [0.; WAVE_SAMPLES]);
        for i in 0..FFT_SIZE + 73 {
            spectrum.push((i as f32 - FFT_SIZE as f32) / FFT_SIZE as f32);
        }
        let wave = spectrum.waveform();
        for (i, sample) in wave.iter().enumerate() {
            assert_eq!(
                *sample,
                (73. - WAVE_SAMPLES as f32 + i as f32) / FFT_SIZE as f32
            );
        }
        assert!(wave[0] < 0. && wave[WAVE_SAMPLES - 1] > 0.);
    }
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
